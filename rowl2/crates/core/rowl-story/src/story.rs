use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use rowl_schema::{
    FieldType, HistoryEntry, IfFalse, ModInfo, Position, Scope, Value, VarOp, VarType, Variable,
    Variables,
};
use rowl_util::Id;

use crate::book::{ChoiceOption, Line, SceneScript, StoryBook, StoryScene, When, may_change};
use crate::choice::{Late, Menu, OptionState, Shown, choice_menu};
use crate::problem::{StoryError, StoryProblem};

/// Scenes without anything to show that may follow each other before the story stops anyway.
const MAX_SILENT: usize = 10_000;
/// Entries kept in the trail and the history, so that saves of long games stay small.
const MAX_PAST: usize = 1_000;

/// The script engine as the story sees it.
///
/// A script keeps nothing between two calls: what has to last is in the variables. So a loaded
/// game, a step back and the bot all see what the player saw.
pub trait StoryScripts: Send + Sync {
    /// Whether a condition holds that [`crate::Condition`] cannot compute. `variable` looks a
    /// variable up by name.
    fn holds(&self, source: &str, variable: &dyn Fn(&str) -> Option<Value>)
    -> Result<bool, String>;

    /// Calls the function of `script` for `moment`. When there is an error, the story forgets
    /// every change the call made.
    fn run(
        &self,
        script: &SceneScript,
        moment: ScriptMoment,
        host: &mut dyn ScriptHost,
    ) -> Result<(), String>;
}

/// When a script of a scene runs. Loading and going back are none of these.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScriptMoment {
    /// The story came into the scene; before its first line and its conditions.
    Enter,
    /// The line with this number, counted from 1 over the whole scene, is on the screen.
    Line(usize),
    /// The player chose the option with this number, counted from 1 over all of them.
    Choice(usize, Id),
    /// The story goes on to another scene. Not when the game ends, starts anew or is loaded.
    Exit,
}

/// The game as a script sees it. The texts of errors are for the author.
pub trait ScriptHost {
    /// The value of a variable; `None` when no variable has the name.
    fn get(&self, name: &str) -> Option<Value>;

    /// Changes a variable. Numbers and texts are turned into its type if nothing gets lost.
    fn set(&mut self, name: &str, value: &Value) -> Result<(), String>;

    /// Changes a variable as the component `rowl.set_variables` does. What is removed from a map
    /// may be told as the key or as the value.
    fn apply(&mut self, name: &str, op: VarOp, key: &str, value: &Value) -> Result<(), String>;

    /// The title of the scene.
    fn scene(&self) -> &str;

    /// What a field of an object of the scene holds, as in `look("lamp", "sprite.opacity")`.
    fn look(&self, object: &str, field: &str) -> Result<Value, String>;

    /// Changes such a field, within some seconds where that can be seen.
    fn change(
        &mut self,
        object: &str,
        field: &str,
        value: &Value,
        by: Pace<'_>,
    ) -> Result<(), String>;

    /// Asks for a sound, or for silence, with the fields of the event `rowl.story.sound`.
    fn sound(&mut self, sound: BTreeMap<String, Value>);

    /// The next random number. It is the same again after loading and going back.
    fn dice(&mut self) -> u64;
}

/// How fast something changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pace<'a> {
    /// 0 is at once.
    pub seconds: f64,
    /// The name of a curve; none is linear.
    pub easing: &'a str,
}

/// By component, the fields that are not as in the scene file.
type State = BTreeMap<Id, BTreeMap<String, Value>>;

/// What a script did so far; the story takes it over when it succeeds.
struct Draft<'a> {
    book: &'a StoryBook,
    owner: Option<&'a Arc<ModInfo>>,
    scene: &'a StoryScene,
    values: Vec<Value>,
    state: State,
    dice: u64,
    orders: Vec<StoryEvent>,
}

impl<'a> Draft<'a> {
    /// The type of a variable that the script may change, and what it holds.
    fn open_variable(&mut self, name: &str) -> Result<(&'a VarType, &mut Value), String> {
        let at = self.book.variable(name);
        let variable = at.and_then(|at| self.book.variables().get(at));
        let old = at.and_then(|at| self.values.get_mut(at));
        let (Some(variable), Some(old)) = (variable, old) else {
            return Err(format!("no variable is named `{name}`"));
        };
        may_change(self.owner, variable)?;
        Ok((&variable.type_name, old))
    }
}

impl ScriptHost for Draft<'_> {
    fn get(&self, name: &str) -> Option<Value> {
        let value = self.book.variable(name).and_then(|at| self.values.get(at));
        value.or_else(|| self.book.given(name)).cloned()
    }

    fn set(&mut self, name: &str, value: &Value) -> Result<(), String> {
        let (kind, old) = self.open_variable(name)?;
        let fraction = match value {
            Value::Float(number) => number.fract() != 0.0,
            Value::Text(text) => text.parse::<f64>().is_ok_and(|n| n.fract() != 0.0),
            _ => false,
        };
        let new = match (kind, value) {
            (VarType::Int, _) if fraction => None,
            // An empty table of a script may be either.
            (VarType::Map(_), Value::List(items)) if items.is_empty() => {
                Some(Value::Map(BTreeMap::new()))
            }
            _ => kind.convert(value),
        };
        *old = new.ok_or_else(|| format!("the value does not fit `{name}`, which is `{kind}`"))?;
        Ok(())
    }

    fn apply(&mut self, name: &str, op: VarOp, key: &str, value: &Value) -> Result<(), String> {
        if op == VarOp::Set {
            return self.set(name, value);
        }
        let (kind, old) = self.open_variable(name)?;
        let key = match (op, value) {
            (VarOp::Remove, Value::Text(value)) if key.is_empty() => value,
            _ => key,
        };
        let done = kind.apply(old, op, key, value);
        done.map_err(|why| format!("`{name}`: {why}"))
    }

    fn scene(&self) -> &str {
        &self.scene.doc().title
    }

    fn look(&self, object: &str, field: &str) -> Result<Value, String> {
        let place = self.book.field(self.scene, object, field)?;
        let name = &place.field.name;
        let changed = self.state.get(&place.component.id);
        if let Some(value) = changed.and_then(|fields| fields.get(name)) {
            return Ok(value.clone());
        }
        let mut data = place.component.data.clone();
        place.schema.fill(&mut data);
        Ok(data.remove(name).unwrap_or(Value::Null))
    }

    fn change(
        &mut self,
        object: &str,
        field: &str,
        value: &Value,
        by: Pace<'_>,
    ) -> Result<(), String> {
        let from = self.look(object, field)?;
        let place = self.book.field(self.scene, object, field)?;
        let (object, component, schema) = (place.object, place.component, place.field);
        if !schema.saved {
            return Err(format!("`{field}` cannot be changed while the game runs"));
        }
        let value = match (&schema.type_name, value) {
            // An empty table of a script may be either.
            (FieldType::Struct, Value::List(items)) if items.is_empty() => {
                Value::Map(BTreeMap::new())
            }
            _ => value.clone(),
        };
        if !schema.accepts(&value) {
            let kind = &schema.type_name;
            return Err(format!(
                "the value does not fit `{field}`, which is `{kind}`"
            ));
        }
        let fields = self.state.entry(component.id).or_default();
        fields.insert(schema.name.clone(), value.clone());
        self.orders.push(StoryEvent::Change {
            scene: self.scene.id,
            object,
            component: component.id,
            field: format!("{}.{}", component.type_name, schema.name),
            from,
            value,
            seconds: by.seconds,
            easing: by.easing.to_owned(),
        });
        Ok(())
    }

    fn sound(&mut self, sound: BTreeMap<String, Value>) {
        self.orders.push(StoryEvent::Sound {
            scene: self.scene.id,
            sound,
        });
    }

    fn dice(&mut self) -> u64 {
        // SplitMix64, whose whole memory is one number.
        self.dice = self.dice.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.dice ^ (self.dice >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
}

/// What happened in the story, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum StoryEvent {
    /// The story left a scene.
    Exit {
        /// The scene.
        scene: Id,
        /// The option or edge it took; `None` when a new game started.
        by: Option<Id>,
    },
    /// The story came into a scene and its variable changes have run.
    Enter(Id),
    /// The story continues in a scene after loading or going back. Enter effects must not run,
    /// nor exit effects of the scene before.
    Resume {
        /// The scene.
        scene: Id,
        /// [`Past::state`].
        state: BTreeMap<Id, BTreeMap<String, Value>>,
    },
    /// A line is on the screen.
    Line {
        /// Its scene.
        scene: Id,
        /// The line.
        line: Line,
        /// It was on the screen before the save or step back; effects must not run again.
        again: bool,
    },
    /// The player has to choose; see [`Story::menu`].
    Menu(Id),
    /// The player chose.
    Chosen {
        /// The scene of the choice.
        scene: Id,
        /// The option.
        option: Id,
    },
    /// A script changed a field of the scene.
    Change {
        /// The scene.
        scene: Id,
        /// The object.
        object: Id,
        /// The component.
        component: Id,
        /// Its type and the field, as `rowl.transform.position`.
        field: String,
        /// What it was before.
        from: Value,
        /// What it is now.
        value: Value,
        /// How long it takes to be seen.
        seconds: f64,
        /// The curve in which it changes.
        easing: String,
    },
    /// A script asked for a sound or for silence; see [`ScriptHost::sound`].
    Sound {
        /// The scene.
        scene: Id,
        /// The fields of the event.
        sound: BTreeMap<String, Value>,
    },
    /// The story ended in this scene.
    End(Id),
    /// Something does not work.
    Problem(StoryProblem),
}

/// Where a loaded game continues.
#[derive(Clone, Debug, Default)]
pub struct Past {
    /// Values of the `game` scope; missing ones get their default.
    pub variables: BTreeMap<Id, Value>,
    /// Scenes visited.
    pub trail: Vec<Id>,
    /// Lines shown.
    pub history: Vec<HistoryEntry>,
    /// Changed fields of the scene's components, for whoever holds the live scene.
    pub state: BTreeMap<Id, BTreeMap<String, Value>>,
}

#[derive(Clone, Debug, PartialEq)]
enum At {
    Line(usize),
    /// A scene without lines, or one that already asked in vain.
    Still,
    Menu(Vec<Shown>),
    End,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Asked {
    Open,
    NoChoice,
    /// No option can be chosen; the story goes on along the scene's exits.
    InVain,
}

/// A running story: what is on the screen, the variables and the way here.
///
/// It knows nothing of time, pictures or files, so a bot can play it as fast as it computes.
#[derive(Clone)]
pub struct Story {
    book: Arc<StoryBook>,
    scripts: Option<Arc<dyn StoryScripts>>,
    now: Option<(Id, At)>,
    /// One per declared variable.
    values: Vec<Value>,
    trail: Vec<Id>,
    history: Vec<HistoryEntry>,
    /// What scripts changed in the scene.
    state: State,
    dice: u64,
    events: Vec<StoryEvent>,
}

impl fmt::Debug for Story {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Story")
            .field("now", &self.now)
            .field("values", &self.values)
            .finish_non_exhaustive()
    }
}

fn keep_last<T>(list: &mut Vec<T>) {
    // Cutting many at once keeps this cheap on average.
    if list.len() >= 2 * MAX_PAST {
        list.drain(..list.len() - MAX_PAST);
    }
}

fn last<T>(list: &[T]) -> &[T] {
    &list[list.len().saturating_sub(MAX_PAST)..]
}

impl Story {
    /// A story that has not started. All variables have their defaults.
    pub fn new(book: Arc<StoryBook>, scripts: Option<Arc<dyn StoryScripts>>) -> Self {
        let values = defaults(&book, None, &BTreeMap::new());
        Self {
            values: values.into_iter().flatten().collect(),
            book,
            scripts,
            now: None,
            trail: Vec::new(),
            history: Vec::new(),
            state: State::new(),
            dice: 0,
            events: Vec::new(),
        }
    }

    /// The story being told.
    pub fn book(&self) -> &Arc<StoryBook> {
        &self.book
    }

    /// What happened since the last call.
    pub fn take_events(&mut self) -> Vec<StoryEvent> {
        std::mem::take(&mut self.events)
    }

    /// Puts in the values that last from game to game, before the story starts or continues.
    pub fn set_persistent(&mut self, saved: &BTreeMap<Id, Value>) {
        self.fill(Scope::Persistent, saved);
    }

    fn fill(&mut self, scope: Scope, saved: &BTreeMap<Id, Value>) {
        let new = defaults(&self.book, Some(scope), saved);
        for (value, new) in self.values.iter_mut().zip(new) {
            if let Some(new) = new {
                *value = new;
            }
        }
    }

    /// Starts a new game. `false` when the project has no start scene.
    pub fn start(&mut self) -> bool {
        let start = self.book.start();
        start.is_some_and(|scene| self.start_at(scene, None, &BTreeMap::new()))
    }

    /// Starts a new game in some scene, as the editor does. `false` when it does not exist. With a
    /// `line` the scene begins with that one, or with its menu when it is the id of what asks;
    /// scripts of the lines before do not run. `values` are what variables begin with instead of
    /// their defaults, by name.
    pub fn start_at(
        &mut self,
        scene: Id,
        line: Option<Id>,
        values: &BTreeMap<String, Value>,
    ) -> bool {
        if self.book.scene(scene).is_none() {
            return false;
        }
        self.fill(Scope::Game, &BTreeMap::new());
        for (name, value) in values {
            self.set_variable(name, value);
        }
        self.clear_past();
        self.enter(scene, None, line);
        true
    }

    /// Continues a loaded game at a line of a scene; enter effects do not run. `false`, and no
    /// change, when the scene does not exist.
    pub fn resume(&mut self, scene: Id, line: usize, past: Past) -> bool {
        let book = Arc::clone(&self.book);
        let Some(there) = book.scene(scene) else {
            return false;
        };
        self.fill(Scope::Game, &past.variables);
        self.trail = past.trail;
        self.history = past.history;
        let dice = Id::from_bytes(DICE).ok();
        if let Some(Value::Int(dice)) = dice.and_then(|id| past.variables.get(&id)) {
            self.dice = dice.cast_unsigned();
        }
        let state = past.state;
        self.state.clone_from(&state);
        self.events.push(StoryEvent::Resume { scene, state });
        self.now = Some((scene, At::Still));
        let line = line.min(there.lines.len().saturating_sub(1));
        if there.lines.is_empty() {
            self.ask(there, false);
        } else {
            self.show(there, line, true);
        }
        true
    }

    /// Goes on by one click. Does nothing while the player has to choose or after the end.
    pub fn advance(&mut self) {
        let book = Arc::clone(&self.book);
        let Some((scene, at)) = &self.now else { return };
        let Some(scene) = book.scene(*scene) else {
            return;
        };
        match *at {
            At::Line(line) if line + 1 < scene.lines.len() => self.show(scene, line + 1, false),
            At::Line(_) | At::Still => {
                if self.ask(scene, false) != Asked::Open {
                    self.leave(scene);
                }
            }
            At::Menu(_) | At::End => {}
        }
    }

    /// Chooses an option. `false`, and no change, when it is not open.
    pub fn choose(&mut self, option: Id) -> bool {
        let book = Arc::clone(&self.book);
        let wanted = |(other, shown): &(&ChoiceOption, Shown)| {
            other.id == option && matches!(shown, Shown::Open | Shown::Late)
        };
        let found = self.menu().and_then(|mut menu| menu.find(wanted));
        let Some((chosen, _)) = found else {
            return false;
        };
        let (to, stays) = (chosen.to, chosen.stays);
        // One that opened because nothing else did asks for nothing.
        let taken = chosen.needs.clone().filter(|_| chosen.takes);
        let taken = taken.filter(|item| self.carries(item));
        let given = chosen.gives.clone();
        let Some(scene) = self.scene().and_then(|scene| book.scene(scene.id)) else {
            return false;
        };
        if chosen.sends && self.line().is_some_and(|line| line.chat.is_some()) {
            self.remember(scene.id, option);
        }
        let event = StoryEvent::Chosen {
            scene: scene.id,
            option,
        };
        self.events.push(event);
        let options = scene.choice.iter().flat_map(|choice| &choice.options);
        let number = options.take_while(|other| other.id != option).count() + 1;
        let orders = self.run_scripts(scene, ScriptMoment::Choice(number, option));
        self.events.extend(orders);
        for (op, item) in [(VarOp::Remove, taken), (VarOp::Push, given)] {
            // A script may have done it already.
            if let Some(item) = item
                && self.carries(&item) == (op == VarOp::Remove)
            {
                self.pack(scene, option, op, item);
            }
        }
        // Once nothing is left to do here, the story goes on as without it.
        if stays && self.ask(scene, true) == Asked::Open {
            return true;
        }
        match to {
            Some(to) => self.enter(to, Some(option), None),
            None => self.leave(scene),
        }
        true
    }

    /// The keys of what the player carries, the newest last.
    pub fn bag(&self) -> impl Iterator<Item = &str> {
        let all = match self.variable(self.book.bag()) {
            Some(Value::List(all)) => all.as_slice(),
            _ => &[],
        };
        all.iter().filter_map(|item| match item {
            Value::Text(item) => Some(item.as_str()),
            _ => None,
        })
    }

    /// Whether the player has something with them.
    pub fn carries(&self, item: &str) -> bool {
        self.bag().any(|own| own == item)
    }

    /// Puts something into the bag, or takes it out.
    fn pack(&mut self, scene: &StoryScene, place: Id, op: VarOp, item: String) {
        let book = Arc::clone(&self.book);
        let bag = book.variable(book.bag());
        let (Some(kind), Some(value)) = (
            bag.and_then(|at| book.variables().get(at)),
            bag.and_then(|at| self.values.get_mut(at)),
        ) else {
            return;
        };
        let item = Value::Text(item);
        if let Err(error) = kind.type_name.apply(value, op, "", &item) {
            self.report(scene, place, StoryError::Refused(error));
        }
    }

    /// The scene on the screen; `None` before the start.
    pub fn scene(&self) -> Option<&StoryScene> {
        self.book.scene(self.now.as_ref()?.0)
    }

    /// The line on the screen; the last one while the player chooses and after the end.
    pub fn line(&self) -> Option<&Line> {
        self.scene()?.lines.get(self.line_index())
    }

    fn line_index(&self) -> usize {
        match &self.now {
            Some((_, At::Line(line))) => *line,
            _ => self
                .scene()
                .map_or(0, |scene| scene.lines.len().saturating_sub(1)),
        }
    }

    /// The options, while the player has to choose.
    pub fn menu(&self) -> Option<impl Iterator<Item = (&ChoiceOption, Shown)>> {
        let Some((_, At::Menu(shown))) = &self.now else {
            return None;
        };
        let choice = self.scene()?.choice.as_ref()?;
        Some(choice.options.iter().zip(shown.iter().copied()))
    }

    /// The seconds that the player has to choose; `None` for as long as they want.
    pub fn seconds(&self) -> Option<f32> {
        let choice = self.scene()?.choice.as_ref()?;
        self.menu().and(choice.seconds)
    }

    /// What is chosen when time is over: the option that is only for that, else one that is for that
    /// too, else the first one.
    pub fn late(&self) -> Option<Id> {
        self.seconds()?;
        let open = |(_, shown): &(&ChoiceOption, Shown)| matches!(shown, Shown::Open | Shown::Late);
        let all: Vec<_> = self.menu()?.filter(open).map(|(own, _)| own).collect();
        let asked = |late| all.iter().find(move |own| own.late == late);
        let late = asked(Late::Only).or_else(|| asked(Late::Too));
        Some(late.or(all.first())?.id)
    }

    /// Whether the story has ended.
    pub fn is_over(&self) -> bool {
        matches!(self.now, Some((_, At::End)))
    }

    /// The place to save; `None` before the start.
    pub fn position(&self) -> Option<Position> {
        let scene = self.scene()?;
        Some(Position {
            chapter: Some(scene.chapter),
            scene: scene.id,
            line: self.line().and_then(|line| line.id),
            line_index: u32::try_from(self.line_index()).unwrap_or(u32::MAX),
            extra: BTreeMap::new(),
        })
    }

    /// Scenes visited, oldest first; very old ones are gone.
    pub fn trail(&self) -> &[Id] {
        last(&self.trail)
    }

    /// Lines shown, oldest first; very old ones are gone.
    pub fn history(&self) -> &[HistoryEntry] {
        last(&self.history)
    }

    /// Forgets the trail and the history, for tools that keep many copies of a story.
    pub fn clear_past(&mut self) {
        self.trail.clear();
        self.history.clear();
    }

    /// The values of a scope by variable id, for saving.
    pub fn values(&self, scope: Scope) -> BTreeMap<Id, Value> {
        let all = self.book.variables().iter().zip(&self.values);
        let of_scope = all.filter(|(variable, _)| variable.scope == scope);
        of_scope
            .map(|(variable, value)| (variable.id, value.clone()))
            .collect()
    }

    /// Where the random numbers of scripts are, to be kept among the variables of a save.
    pub fn dice(&self) -> Option<(Id, Value)> {
        let id = Id::from_bytes(DICE).ok()?;
        Some((id, Value::Int(self.dice.cast_signed())))
    }

    /// Lets scripts see other random numbers from now on; for a new game.
    pub fn shake(&mut self, seed: u64) {
        self.dice = seed;
    }

    /// The value of a variable.
    pub fn variable(&self, name: &str) -> Option<&Value> {
        let value = self.book.variable(name).and_then(|at| self.values.get(at));
        value.or_else(|| self.book.given(name))
    }

    /// Sets a variable. `false`, and no change, when it does not exist or `value` does not fit.
    pub fn set_variable(&mut self, name: &str, value: &Value) -> bool {
        let Some(at) = self.book.variable(name) else {
            return false;
        };
        let kind = self.book.variables().get(at);
        let stored = kind.and_then(|variable| variable.type_name.store(value));
        match (self.values.get_mut(at), stored) {
            (Some(old), Some(new)) => {
                *old = new;
                true
            }
            _ => false,
        }
    }

    fn report(&mut self, scene: &StoryScene, place: Id, error: StoryError) {
        self.events.push(StoryEvent::Problem(StoryProblem {
            scene: scene.id,
            place,
            error,
        }));
    }

    fn holds(&mut self, scene: &StoryScene, place: Id, when: &When) -> bool {
        let failed = match when {
            When::Always => return true,
            When::Never => return false,
            When::Condition(condition) => match condition.holds(|name| self.variable(name)) {
                Ok(holds) => return holds,
                Err(error) => StoryError::Eval(error),
            },
            When::Script(source) => {
                let result = self
                    .scripts
                    .as_ref()
                    .map(|scripts| scripts.holds(source, &|name| self.variable(name).cloned()));
                match result {
                    Some(Ok(holds)) => return holds,
                    Some(Err(error)) => StoryError::Script(error),
                    None => StoryError::NeedsScript,
                }
            }
        };
        self.report(scene, place, failed);
        false
    }

    /// Keeps a line, or an option that was the answer to a message, for the history.
    fn remember(&mut self, scene: Id, line: Id) {
        keep_last(&mut self.history);
        self.history.push(HistoryEntry {
            scene,
            line,
            extra: BTreeMap::new(),
        });
    }

    fn show(&mut self, scene: &StoryScene, at: usize, again: bool) {
        self.now = Some((scene.id, At::Line(at)));
        let Some(&line) = scene.lines.get(at) else {
            return;
        };
        if let Some(id) = line.id.filter(|_| !again) {
            self.remember(scene.id, id);
        }
        let event = StoryEvent::Line {
            scene: scene.id,
            line,
            again,
        };
        self.events.push(event);
        if !again {
            let orders = self.run_scripts(scene, ScriptMoment::Line(at + 1));
            self.events.extend(orders);
        }
    }

    /// Opens the menu of the scene, if it has one.
    /// `again` is after a choice that stays here; then nothing opens only so that the game goes on.
    fn ask(&mut self, scene: &StoryScene, again: bool) -> Asked {
        let Some(choice) = &scene.choice else {
            return Asked::NoChoice;
        };
        let mut states = Vec::new();
        for option in &choice.options {
            let has = option.needs.as_ref().is_none_or(|item| self.carries(item));
            let got = option.gives.as_ref().is_some_and(|item| self.carries(item));
            let holds = self.holds(scene, option.id, &option.when);
            let if_false = match (has, got) {
                (_, true) => Some(IfFalse::Hidden),
                // Whoever lacks something sees where it belongs.
                (false, _) if holds => Some(IfFalse::Locked),
                _ => option.if_false,
            };
            states.push(OptionState {
                passes: holds && has && !got,
                if_false,
                always: option.always,
                late: match choice.seconds {
                    Some(_) => option.late,
                    None => Late::No,
                },
            });
        }
        let menu = choice_menu(&states, self.book.if_false(), !scene.exits.is_empty());
        let all_false = !matches!(
            menu,
            Menu::Options {
                all_false: false,
                ..
            }
        );
        if all_false && again {
            return Asked::InVain;
        }
        if all_false {
            self.report(scene, choice.component, StoryError::AllFalse);
        }
        match menu {
            Menu::Options { shown, .. } => {
                self.now = Some((scene.id, At::Menu(shown)));
                self.events.push(StoryEvent::Menu(scene.id));
                Asked::Open
            }
            Menu::Continue => Asked::InVain,
        }
    }

    /// The target of the first exit that is open, and the exit.
    fn way_on(&mut self, scene: &StoryScene) -> Option<(Id, Id)> {
        for exit in &scene.exits {
            if self.holds(scene, exit.id, &exit.when) {
                return Some((exit.to, exit.id));
            }
        }
        if !scene.exits.is_empty() {
            self.report(scene, scene.id, StoryError::NoWayOn);
        }
        None
    }

    fn leave(&mut self, scene: &StoryScene) {
        match self.way_on(scene) {
            Some((next, by)) => self.enter(next, Some(by), None),
            None => self.end(scene.id),
        }
    }

    fn end(&mut self, scene: Id) {
        self.now = Some((scene, At::End));
        self.events.push(StoryEvent::End(scene));
    }

    fn enter(&mut self, mut next: Id, mut by: Option<Id>, mut line: Option<Id>) {
        let book = Arc::clone(&self.book);
        for passed in 0.. {
            // Every link was checked when the book was made.
            let Some(scene) = book.scene(next) else {
                return;
            };
            if let Some((old, _)) = self.now.take() {
                // A new game has its fresh variables already.
                if let Some(old) = by.and_then(|_| book.scene(old)) {
                    let orders = self.run_scripts(old, ScriptMoment::Exit);
                    self.events.extend(orders);
                }
                self.events.push(StoryEvent::Exit { scene: old, by });
            }
            self.now = Some((next, At::Still));
            keep_last(&mut self.trail);
            self.trail.push(next);
            self.change_variables(scene);
            self.state.clear();
            let orders = self.run_scripts(scene, ScriptMoment::Enter);
            self.events.push(StoryEvent::Enter(next));
            self.events.extend(orders);
            let first = line.take();
            let asks = first.is_some_and(|line| {
                let choice = scene.choice.as_ref();
                choice.is_some_and(|choice| choice.component == line)
            });
            if !scene.lines.is_empty() && !asks {
                let lines = scene.lines.iter();
                let at =
                    first.and_then(|first| lines.clone().position(|own| own.id == Some(first)));
                return self.show(scene, at.unwrap_or(0), false);
            }
            match self.ask(scene, false) {
                Asked::Open => return,
                Asked::NoChoice if scene.shows => return,
                Asked::NoChoice | Asked::InVain => {}
            }
            if passed == MAX_SILENT {
                return self.report(scene, scene.id, StoryError::Endless);
            }
            match self.way_on(scene) {
                Some((to, exit)) => (next, by) = (to, Some(exit)),
                None => return self.end(scene.id),
            }
        }
    }

    /// Runs the scripts of a scene, and tells what they asked for.
    fn run_scripts(&mut self, scene: &StoryScene, moment: ScriptMoment) -> Vec<StoryEvent> {
        let book = Arc::clone(&self.book);
        let mut orders = Vec::new();
        let mut scripts: Vec<&SceneScript> = book.scripts().iter().collect();
        scripts.extend(&scene.scripts);
        if moment == ScriptMoment::Exit {
            // What came first goes last, like brackets.
            scripts.reverse();
        }
        for script in scripts {
            let Some(engine) = &self.scripts else {
                self.report(scene, script.component, StoryError::NeedsScript);
                continue;
            };
            let mut draft = Draft {
                book: &book,
                owner: script.owner.as_ref(),
                scene,
                values: self.values.clone(),
                state: self.state.clone(),
                dice: self.dice,
                orders: Vec::new(),
            };
            match engine.run(script, moment, &mut draft) {
                Ok(()) => {
                    (self.values, self.state, self.dice) = (draft.values, draft.state, draft.dice);
                    orders.append(&mut draft.orders);
                }
                Err(error) => {
                    self.report(scene, script.component, StoryError::ScriptFailed(error));
                }
            }
        }
        orders
    }

    fn change_variables(&mut self, scene: &StoryScene) {
        let book = Arc::clone(&self.book);
        for change in &scene.changes {
            let kind = book.variables().get(change.variable);
            let value = self.values.get_mut(change.variable);
            let (Some(variable), Some(value)) = (kind, value) else {
                continue;
            };
            let kind = &variable.type_name;
            if let Err(error) = kind.apply(value, change.op, &change.key, &change.value) {
                self.report(scene, change.component, StoryError::Refused(error));
            }
        }
    }
}

/// Under which the random numbers stand among the variables of a save.
const DICE: [u8; 16] = *b"rowl.dice.number";

/// By variable, the value to start with; `None` for variables of another scope.
fn defaults(
    book: &StoryBook,
    scope: Option<Scope>,
    saved: &BTreeMap<Id, Value>,
) -> Vec<Option<Value>> {
    let declared = Variables {
        variables: book.variables().to_vec(),
        extra: BTreeMap::new(),
    };
    let mut values = BTreeMap::new();
    for wanted in [Scope::Game, Scope::Persistent] {
        if scope.is_none_or(|scope| scope == wanted) {
            values.append(&mut declared.restore(wanted, saved));
        }
    }
    let one = |variable: &Variable| {
        scope.is_none_or(|scope| scope == variable.scope).then(|| {
            // Two variables with one id are reported by the project; neither may be left out.
            let value = values.get(&variable.id).cloned();
            let fits = value.filter(|value| variable.type_name.accepts(value));
            fits.unwrap_or_else(|| variable.default.clone())
        })
    };
    book.variables().iter().map(one).collect()
}
