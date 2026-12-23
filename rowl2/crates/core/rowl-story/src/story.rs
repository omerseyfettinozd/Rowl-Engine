use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use rowl_schema::{HistoryEntry, Position, Scope, Value, VarType, Variable, Variables};
use rowl_util::Id;

use crate::book::{ChoiceOption, Line, SceneScript, StoryBook, StoryScene, When};
use crate::choice::{Menu, OptionState, Shown, choice_menu};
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
        variables: &mut dyn ScriptVariables,
    ) -> Result<(), String>;
}

/// When a script of a scene runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScriptMoment {
    /// The story came into the scene; before its first line and its conditions.
    Enter,
    /// The line with this number, counted from 1 over the whole scene, is on the screen.
    Line(usize),
    /// The story goes on to another scene. Not when the game ends, starts anew or is loaded.
    Exit,
}

/// The variables as a script sees them.
pub trait ScriptVariables {
    /// The value; `None` when no variable has the name.
    fn get(&self, name: &str) -> Option<Value>;

    /// Changes a variable. Numbers and texts are turned into its type if nothing gets lost.
    fn set(&mut self, name: &str, value: &Value) -> Result<(), String>;
}

/// The values while a script runs; the story takes them over when it succeeds.
struct Draft<'a> {
    book: &'a StoryBook,
    values: Vec<Value>,
}

impl ScriptVariables for Draft<'_> {
    fn get(&self, name: &str) -> Option<Value> {
        self.values.get(self.book.variable(name)?).cloned()
    }

    fn set(&mut self, name: &str, value: &Value) -> Result<(), String> {
        let at = self.book.variable(name);
        let kind = at.and_then(|at| self.book.variables().get(at));
        let old = at.and_then(|at| self.values.get_mut(at));
        let (Some(variable), Some(old)) = (kind, old) else {
            return Err(format!("no variable is named `{name}`"));
        };
        let kind = &variable.type_name;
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
        start.is_some_and(|scene| self.start_at(scene))
    }

    /// Starts a new game in some scene, as the editor does. `false` when it does not exist.
    pub fn start_at(&mut self, scene: Id) -> bool {
        if self.book.scene(scene).is_none() {
            return false;
        }
        self.fill(Scope::Game, &BTreeMap::new());
        self.clear_past();
        self.enter(scene, None);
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
        let state = past.state;
        self.events.push(StoryEvent::Resume { scene, state });
        self.now = Some((scene, At::Still));
        let line = line.min(there.lines.len().saturating_sub(1));
        if there.lines.is_empty() {
            self.ask(there);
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
                if self.ask(scene) != Asked::Open {
                    self.leave(scene);
                }
            }
            At::Menu(_) | At::End => {}
        }
    }

    /// Chooses an option. `false`, and no change, when it is not open.
    pub fn choose(&mut self, option: Id) -> bool {
        let book = Arc::clone(&self.book);
        let wanted =
            |(other, shown): &(&ChoiceOption, Shown)| other.id == option && *shown == Shown::Open;
        let found = self.menu().and_then(|mut menu| menu.find(wanted));
        let Some(to) = found.map(|(option, _)| option.to) else {
            return false;
        };
        let Some(scene) = self.scene().and_then(|scene| book.scene(scene.id)) else {
            return false;
        };
        let event = StoryEvent::Chosen {
            scene: scene.id,
            option,
        };
        self.events.push(event);
        match to {
            Some(to) => self.enter(to, Some(option)),
            None => self.leave(scene),
        }
        true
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

    /// The value of a variable.
    pub fn variable(&self, name: &str) -> Option<&Value> {
        self.values.get(self.book.variable(name)?)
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
            When::Condition(condition) => {
                match condition.holds(|name| self.values.get(self.book.variable(name)?)) {
                    Ok(holds) => return holds,
                    Err(error) => StoryError::Eval(error),
                }
            }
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

    fn show(&mut self, scene: &StoryScene, at: usize, again: bool) {
        self.now = Some((scene.id, At::Line(at)));
        let Some(&line) = scene.lines.get(at) else {
            return;
        };
        if let Some(id) = line.id.filter(|_| !again) {
            keep_last(&mut self.history);
            self.history.push(HistoryEntry {
                scene: scene.id,
                line: id,
                extra: BTreeMap::new(),
            });
        }
        let event = StoryEvent::Line {
            scene: scene.id,
            line,
            again,
        };
        self.events.push(event);
        if !again {
            self.run_scripts(scene, ScriptMoment::Line(at + 1));
        }
    }

    /// Opens the menu of the scene, if it has one.
    fn ask(&mut self, scene: &StoryScene) -> Asked {
        let Some(choice) = &scene.choice else {
            return Asked::NoChoice;
        };
        let mut states = Vec::new();
        for option in &choice.options {
            states.push(OptionState {
                passes: self.holds(scene, option.id, &option.when),
                if_false: option.if_false,
                always: option.always,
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
            Some((next, by)) => self.enter(next, Some(by)),
            None => self.end(scene.id),
        }
    }

    fn end(&mut self, scene: Id) {
        self.now = Some((scene, At::End));
        self.events.push(StoryEvent::End(scene));
    }

    fn enter(&mut self, mut next: Id, mut by: Option<Id>) {
        let book = Arc::clone(&self.book);
        for passed in 0.. {
            // Every link was checked when the book was made.
            let Some(scene) = book.scene(next) else {
                return;
            };
            if let Some((old, _)) = self.now.take() {
                // A new game has its fresh variables already.
                if let Some(old) = by.and_then(|_| book.scene(old)) {
                    self.run_scripts(old, ScriptMoment::Exit);
                }
                self.events.push(StoryEvent::Exit { scene: old, by });
            }
            self.now = Some((next, At::Still));
            keep_last(&mut self.trail);
            self.trail.push(next);
            self.change_variables(scene);
            self.run_scripts(scene, ScriptMoment::Enter);
            self.events.push(StoryEvent::Enter(next));
            if !scene.lines.is_empty() {
                return self.show(scene, 0, false);
            }
            match self.ask(scene) {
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

    fn run_scripts(&mut self, scene: &StoryScene, moment: ScriptMoment) {
        let mut scripts: Vec<&SceneScript> = scene.scripts.iter().collect();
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
                book: &self.book,
                values: self.values.clone(),
            };
            match engine.run(script, moment, &mut draft) {
                Ok(()) => self.values = draft.values,
                Err(error) => {
                    self.report(scene, script.component, StoryError::ScriptFailed(error));
                }
            }
        }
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
