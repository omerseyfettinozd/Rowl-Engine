use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_schema::{
    Chat, Component, ComponentSchema, FieldSchema, IfFalse, Item, ModInfo, Object, ProjectFile,
    ProjectSet, Scene as SceneDoc, SchemaRegistry, Scope, Value, VarOp, Variable, Variables,
};
use rowl_util::Id;

use crate::choice::Late;
use crate::condition::{Condition, ConditionErrorKind};
use crate::problem::{StoryError, StoryProblem};

pub(crate) const DIALOGUE: &str = "rowl.dialogue";
pub(crate) const CHOICE: &str = "rowl.choice";
pub(crate) const HOTSPOT: &str = "rowl.hotspot";
pub(crate) const SET_VARIABLES: &str = "rowl.set_variables";
pub(crate) const SCRIPT: &str = "rowl.script";

/// When an option or edge is open.
#[derive(Clone, Debug, PartialEq)]
pub enum When {
    /// No condition.
    Always,
    /// Computed by the engine.
    Condition(Condition),
    /// Only the script engine can compute this text.
    Script(String),
    /// Broken; reported when the book was made.
    Never,
}

/// How long a choice waits, if it does not wait forever.
fn seconds(data: &BTreeMap<String, Value>) -> Option<f32> {
    let seconds = match data.get("seconds")? {
        Value::Float(seconds) => *seconds,
        Value::Int(seconds) => *seconds as f64,
        _ => return None,
    };
    (seconds > 0.0).then(|| seconds.clamp(0.1, 3600.0) as f32)
}

/// One line of a scene.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Line {
    /// The dialogue component that holds it.
    pub component: Id,
    /// Its position among the lines of that component.
    pub index: usize,
    /// Its content id.
    pub id: Option<Id>,
    /// The conversation on a phone that it is a message of.
    pub chat: Option<Id>,
}

/// One option of a choice.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceOption {
    /// Its id; one made from its position when the file has none.
    pub id: Id,
    /// The scene it leads to; without one the scene's own ways on are taken.
    pub to: Option<Id>,
    /// Its condition.
    pub when: When,
    /// What happens when the condition fails; `None` takes the project's setting.
    pub if_false: Option<IfFalse>,
    /// The way out when no option holds.
    pub always: bool,
    /// What it is for when time is over.
    pub late: Late,
    /// It is a place in the scene, whose component has the same id, and not in the menu.
    pub is_spot: bool,
    /// After a message on a phone, its text is the answer of the player.
    pub sends: bool,
    /// The [`Item::key`] of what the player has to use there.
    pub needs: Option<String>,
    /// What it needs is no longer in the bag afterwards.
    pub takes: bool,
    /// The key of what the player gets there; while they carry it, the option is not there.
    pub gives: Option<String>,
    /// The scene goes on asking.
    pub stays: bool,
}

/// The choice at the end of a scene: a menu, places in the scene, or both.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// The component that holds it; the first place where there is no menu.
    pub component: Id,
    /// In the order of the file, first those of the menu.
    pub options: Vec<ChoiceOption>,
    /// The seconds that the player has; `None` for as long as they want.
    pub seconds: Option<f32>,
}

/// A way on from a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    /// Id of the edge.
    pub id: Id,
    /// An existing scene.
    pub to: Id,
    /// Its condition.
    pub when: When,
}

/// A change of a variable on entering a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// The component that asks for it.
    pub component: Id,
    /// Index in [`StoryBook::variables`].
    pub variable: usize,
    /// What to do.
    pub op: VarOp,
    /// The entry of a map.
    pub key: String,
    /// The operand.
    pub value: Value,
}

/// A script of a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneScript {
    /// The component that holds it.
    pub component: Id,
    /// The mod it comes from; `None` for those of the game.
    pub owner: Option<Arc<ModInfo>>,
    /// The text of the script; when it is blank, `file` is used.
    pub code: String,
    /// The script file below `assets/`, such as `scripts/shop.luau`.
    pub file: Option<String>,
    /// The function to call on entering. When blank, `on_enter` is called if there is one.
    pub on_enter: String,
    /// The same for every line, with `on_line`.
    pub on_line: String,
    /// The same for leaving, with `on_exit`.
    pub on_exit: String,
}

/// The story part of a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct StoryScene {
    /// The scene.
    pub id: Id,
    /// Its chapter.
    pub chapter: Id,
    /// Run on entering, in order.
    pub changes: Vec<Change>,
    /// Run after the changes, in order.
    pub scripts: Vec<SceneScript>,
    /// Lines of all its dialogues, in object order.
    pub lines: Vec<Line>,
    /// Asked after the last line.
    pub choice: Option<Choice>,
    /// Tried in order after the lines and the choice.
    pub exits: Vec<Exit>,
    /// Whether there is anything to look at; the story does not stop in other scenes.
    pub shows: bool,
    doc: Arc<SceneDoc>,
}

impl StoryScene {
    /// The whole scene.
    pub fn doc(&self) -> &Arc<SceneDoc> {
        &self.doc
    }

    /// The components that are switched on, on objects that are, in object order.
    pub fn components(&self) -> impl Iterator<Item = &Component> {
        active(&self.doc)
    }
}

/// A field in a scene.
pub(crate) struct Place<'a> {
    pub object: Id,
    pub component: &'a Component,
    pub schema: &'a ComponentSchema,
    pub field: &'a FieldSchema,
}

/// A list of the mods and additional packages that are switched on, for conditions such as
/// `has(installed_mods, "ada.night")`.
pub const INSTALLED_MODS: &str = "installed_mods";

/// The story of a project, checked and ready to play. Cheap to share, never changes.
#[derive(Debug)]
pub struct StoryBook {
    scenes: BTreeMap<Id, StoryScene>,
    variables: Vec<Variable>,
    names: BTreeMap<String, usize>,
    /// The mods that are loaded, as a list of their names.
    installed: Value,
    /// They run in every scene: that of the game, and those of its mods.
    scripts: Vec<SceneScript>,
    schemas: SchemaRegistry,
    start: Option<Id>,
    if_false: IfFalse,
    items: Vec<Item>,
    bag: String,
    chats: Vec<Chat>,
    problems: Vec<StoryProblem>,
}

/// The variable for what the player carries, if the project names no other one.
const BAG: &str = "inventory";

impl StoryBook {
    /// Reads the story out of a project. What does not work is left out and listed in
    /// [`StoryBook::problems`]. `schemas` tells which components can be seen.
    pub fn new(project: &ProjectSet, schemas: &SchemaRegistry) -> Self {
        let declared = project.files().find_map(|(_, file)| match file {
            ProjectFile::Variables(Variables { variables, .. }) => Some(variables.clone()),
            _ => None,
        });
        let variables = declared.unwrap_or_default();
        let items = project.files().filter_map(|(_, file)| match file {
            ProjectFile::Items(items) => Some(items),
            _ => None,
        });
        let items: Vec<_> = items.collect();
        let bag = items.iter().map(|all| all.variable.trim());
        let bag = bag.into_iter().find(|name| !name.is_empty()).unwrap_or(BAG);
        let chats = project.files().filter_map(|(_, file)| match file {
            ProjectFile::Chats(all) => Some(&all.chats),
            _ => None,
        });
        let chats = chats.flatten().cloned();
        let installed = project.mods().iter();
        let installed = installed.map(|one| Value::Text(one.id.clone()));
        let names = (0..).zip(&variables);
        let names = names.map(|(at, variable)| (variable.name.clone(), at));
        let info = project.project();
        let start = info.and_then(|info| info.start_scene);
        let mut book = Self {
            scenes: BTreeMap::new(),
            names: names.collect(),
            installed: Value::List(installed.collect()),
            variables,
            scripts: scripts(project),
            schemas: schemas.clone(),
            start: start.and_then(|scene| project.resolve_scene(scene)),
            if_false: info.map_or(IfFalse::Hidden, |info| info.if_false),
            bag: bag.to_owned(),
            chats: chats.collect(),
            items: items
                .iter()
                .flat_map(|all| &all.items)
                .map(|item| Item {
                    // Without a word of its own it still is another one than the rest.
                    key: match item.key.trim() {
                        "" => item.id.to_string(),
                        key => key.to_owned(),
                    },
                    ..item.clone()
                })
                .collect(),
            problems: Vec::new(),
        };
        for (path, file) in project.files() {
            if let ProjectFile::Scene(scene) = file {
                let scene = Reader {
                    book: &mut book,
                    owner: project.owner_of(path),
                    project,
                    schemas,
                    scene: scene.id,
                }
                .read(scene);
                book.scenes.insert(scene.id, scene);
            }
        }
        book
    }

    /// The scene a new game starts in.
    pub fn start(&self) -> Option<Id> {
        self.start
    }

    /// A scene by id.
    pub fn scene(&self, id: Id) -> Option<&StoryScene> {
        self.scenes.get(&id)
    }

    /// Every scene, by id.
    pub fn scenes(&self) -> impl ExactSizeIterator<Item = &StoryScene> {
        self.scenes.values()
    }

    /// The conversations on a phone, in the author's order.
    pub fn chats(&self) -> &[Chat] {
        &self.chats
    }

    /// Every variable in the author's order.
    pub fn variables(&self) -> &[Variable] {
        &self.variables
    }

    /// Where a variable is in [`Self::variables`]; with a doubled name, the one that is used.
    pub fn variable(&self, name: &str) -> Option<usize> {
        self.names.get(name).copied()
    }

    /// What can be read like a variable but is none, so that no save keeps an old one:
    /// [`INSTALLED_MODS`]. A variable with that name hides it.
    pub fn given(&self, name: &str) -> Option<&Value> {
        (name == INSTALLED_MODS && !self.names.contains_key(name)).then_some(&self.installed)
    }

    pub(crate) fn knows(&self, name: &str) -> bool {
        self.names.contains_key(name) || self.given(name).is_some()
    }

    /// The scripts that run in every scene: first that of the project, whose `component` is the
    /// project, and then those of its mods.
    pub fn scripts(&self) -> &[SceneScript] {
        &self.scripts
    }

    /// The component of a scene that has a field, by names as in `camera.zoom`; those of the
    /// engine need no `rowl.` in front. The text says what is wrong.
    pub(crate) fn field<'a>(
        &'a self,
        scene: &'a StoryScene,
        object: &str,
        field: &'a str,
    ) -> Result<Place<'a>, String> {
        let mut objects = scene.doc.objects.iter();
        let found = objects.find(|other| other.name == object);
        let found = found.ok_or_else(|| format!("no object of this scene is named `{object}`"))?;
        let (kind, name) = field
            .rsplit_once('.')
            .ok_or_else(|| format!("`{field}` is no field; one looks like `transform.position`"))?;
        let own = format!("rowl.{kind}");
        let mut components = found.components.iter();
        let component = components.find(|component| {
            let known = component.type_name.as_str();
            known == own || known == kind
        });
        let component = component.ok_or_else(|| format!("`{object}` has no `{kind}`"))?;
        let schema = self.schemas.lookup(component.type_name.as_str()).ok();
        let schema = schema.and_then(|kind| self.schemas.get(kind));
        let place = schema.and_then(|schema| {
            let mut fields = schema.fields.iter();
            Some(Place {
                object: found.id,
                component,
                schema,
                field: fields.find(|known| known.name == name)?,
            })
        });
        place.ok_or_else(|| format!("`{kind}` has no field `{name}`"))
    }

    /// What a player can carry, in the order of the author.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The name of the variable for what the player carries.
    pub fn bag(&self) -> &str {
        &self.bag
    }

    /// The project's setting for options whose condition fails.
    pub fn if_false(&self) -> IfFalse {
        self.if_false
    }

    /// What does not work, in the order of the scenes.
    pub fn problems(&self) -> &[StoryProblem] {
        &self.problems
    }
}

fn scripts(project: &ProjectSet) -> Vec<SceneScript> {
    let Some(info) = project.project() else {
        return Vec::new();
    };
    let script = |component, file: &str, owner| {
        let file = file.strip_prefix("asset:").unwrap_or(file);
        (!file.is_empty()).then(|| SceneScript {
            component,
            owner,
            code: String::new(),
            file: Some(file.to_owned()),
            on_enter: String::new(),
            on_line: String::new(),
            on_exit: String::new(),
        })
    };
    let own = info.script.as_deref();
    let own = own.and_then(|file| script(info.id, file, None));
    let mods = project.mods().iter().filter_map(|one| {
        let place = Id::v5(info.id, &format!("mod:{}", one.id));
        script(place, one.script.as_deref()?, Some(Arc::clone(one)))
    });
    own.into_iter().chain(mods).collect()
}

struct Reader<'a> {
    book: &'a mut StoryBook,
    /// The mod that the scene comes from.
    owner: Option<&'a Arc<ModInfo>>,
    project: &'a ProjectSet,
    schemas: &'a SchemaRegistry,
    scene: Id,
}

fn text<'v>(data: &'v BTreeMap<String, Value>, name: &str) -> &'v str {
    match data.get(name) {
        Some(Value::Text(text)) => text,
        _ => "",
    }
}

fn id(data: &BTreeMap<String, Value>, name: &str) -> Option<Id> {
    text(data, name).parse().ok()
}

/// The entries of a list of structs.
fn entries<'v>(
    data: &'v BTreeMap<String, Value>,
    name: &str,
) -> impl Iterator<Item = (usize, &'v BTreeMap<String, Value>)> {
    let list = match data.get(name) {
        Some(Value::List(list)) => list.as_slice(),
        _ => &[],
    };
    let entries = list.iter().enumerate();
    entries.filter_map(|(at, entry)| match entry {
        Value::Map(entry) => Some((at, entry)),
        _ => None,
    })
}

impl Reader<'_> {
    fn report(&mut self, place: Id, error: StoryError) {
        let scene = self.scene;
        let problem = StoryProblem {
            scene,
            place,
            error,
        };
        self.book.problems.push(problem);
    }

    fn read(mut self, scene: &SceneDoc) -> StoryScene {
        let mut read = StoryScene {
            id: scene.id,
            chapter: scene.chapter,
            changes: Vec::new(),
            scripts: Vec::new(),
            lines: Vec::new(),
            choice: None,
            exits: Vec::new(),
            shows: false,
            doc: Arc::new(scene.clone()),
        };
        for component in active(scene) {
            self.component(component, &mut read);
        }
        for spot in active(scene).filter(|own| own.type_name.as_str() == HOTSPOT) {
            let option = self.spot(spot);
            let choice = read.choice.get_or_insert(Choice {
                component: spot.id,
                options: Vec::new(),
                seconds: None,
            });
            choice.options.push(option);
        }
        if let Some(choice) = &read.choice {
            let late = |option: &ChoiceOption| option.late != Late::No;
            if choice.seconds.is_some() && !choice.options.iter().any(late) {
                self.report(choice.component, StoryError::NobodyLate);
            }
        }
        for edge in &scene.flow.next {
            if let Some(to) = self.target(edge.id, &edge.to.to_string()) {
                let when = self.when(edge.id, edge.when.as_deref().unwrap_or(""));
                let id = edge.id;
                read.exits.push(Exit { id, to, when });
            }
        }
        read
    }

    fn component(&mut self, component: &Component, scene: &mut StoryScene) {
        let (place, data) = (component.id, &component.data);
        match component.type_name.as_str() {
            DIALOGUE => {
                let chat = self.chat(place, data);
                for (index, line) in entries(data, "lines") {
                    let id = id(line, "content_id");
                    if id.is_none() {
                        self.report(place, StoryError::LineWithoutId);
                    }
                    scene.lines.push(Line {
                        component: place,
                        index,
                        id,
                        chat,
                    });
                }
            }
            CHOICE if scene.choice.is_some() => self.report(place, StoryError::SecondChoice),
            CHOICE => {
                let options = entries(data, "options");
                let options = options.map(|(at, option)| self.option(place, at, option));
                scene.choice = Some(Choice {
                    component: place,
                    options: options.collect(),
                    seconds: seconds(data),
                });
            }
            SET_VARIABLES => {
                for (_, op) in entries(data, "ops") {
                    match self.change(place, op) {
                        Ok(change) => scene.changes.push(change),
                        Err(what) => self.report(place, StoryError::BadOperation(what)),
                    }
                }
            }
            SCRIPT => {
                let own = |name| text(data, name).trim().to_owned();
                let file = text(data, "file");
                let file = file.strip_prefix("asset:").unwrap_or(file);
                let script = SceneScript {
                    component: place,
                    owner: self.owner.cloned(),
                    code: text(data, "code").to_owned(),
                    file: Some(file.to_owned()).filter(|file| !file.is_empty()),
                    on_enter: own("on_enter"),
                    on_line: own("on_line"),
                    on_exit: own("on_exit"),
                };
                // A new component that the author has not filled in yet does nothing.
                if script.file.is_some() || !script.code.trim().is_empty() {
                    scene.scripts.push(script);
                }
            }
            _ => {}
        }
        let kind = self.schemas.lookup(component.type_name.as_str()).ok();
        let schema = kind.and_then(|kind| self.schemas.get(kind));
        let category = schema.and_then(|schema| schema.category.as_deref());
        scene.shows |= !matches!(category, Some("logic" | "audio"));
    }

    /// A place in the scene that can be chosen.
    fn spot(&mut self, spot: &Component) -> ChoiceOption {
        let mut data = spot.data.clone();
        data.insert("id".to_owned(), Value::Text(spot.id.to_string()));
        let option = self.option(spot.id, 0, &data);
        let is = |name| data.get(name) == Some(&Value::Bool(true));
        let takes = is("takes");
        let (needs, mut gives) = (
            self.item(spot.id, &data, "item"),
            self.item(spot.id, &data, "gives"),
        );
        let packs = takes && needs.is_some() || gives.is_some();
        let bag = self.book.variable(&self.book.bag);
        let bag = bag.and_then(|at| self.book.variables.get(at));
        let refused = bag.and_then(|bag| may_change(self.owner, bag).err());
        let refused = refused.filter(|_| packs);
        let may = refused.is_none();
        if let Some(what) = refused {
            self.report(spot.id, StoryError::BadOperation(what));
            gives = None;
        }
        ChoiceOption {
            // Most of them are not to be found before their time.
            if_false: option.if_false.or(Some(IfFalse::Hidden)),
            is_spot: true,
            sends: false,
            needs,
            takes: takes && may,
            gives,
            stays: is("stays"),
            ..option
        }
    }

    fn option(&mut self, choice: Id, at: usize, data: &BTreeMap<String, Value>) -> ChoiceOption {
        let own = id(data, "id").unwrap_or_else(|| Id::v5(choice, &format!("option:{at}")));
        let mut when = self.when(own, text(data, "when"));
        let to = Some(text(data, "to")).filter(|to| !to.is_empty());
        let to = to.and_then(|to| {
            let found = self.target(own, to);
            if found.is_none() {
                when = When::Never;
            }
            found
        });
        ChoiceOption {
            id: own,
            to,
            when,
            if_false: match text(data, "if_false") {
                "hidden" => Some(IfFalse::Hidden),
                "locked" => Some(IfFalse::Locked),
                _ => None,
            },
            always: data.get("always") == Some(&Value::Bool(true)),
            late: match text(data, "late") {
                "too" => Late::Too,
                "only" => Late::Only,
                _ => Late::No,
            },
            is_spot: false,
            sends: data.get("sends") != Some(&Value::Bool(false)),
            needs: None,
            takes: false,
            gives: None,
            stays: false,
        }
    }

    /// The conversation that the lines of a component belong to.
    fn chat(&mut self, place: Id, data: &BTreeMap<String, Value>) -> Option<Id> {
        let wanted = text(data, "chat").trim();
        if wanted.is_empty() {
            return None;
        }
        let chat = wanted.parse::<Id>().ok();
        let chat = chat.filter(|id| self.book.chats.iter().any(|own| own.id == *id));
        if chat.is_none() {
            self.report(place, StoryError::UnknownChat(wanted.to_owned()));
        }
        chat
    }

    /// The key of the item that a field names by its id.
    fn item(&mut self, place: Id, data: &BTreeMap<String, Value>, field: &str) -> Option<String> {
        let wanted = text(data, field).trim();
        if wanted.is_empty() {
            return None;
        }
        let item = wanted.parse::<Id>().ok();
        let item = self.book.items.iter().find(|own| Some(own.id) == item);
        let Some(key) = item.map(|item| item.key.clone()) else {
            self.report(place, StoryError::UnknownItem(wanted.to_owned()));
            // Nobody has it, so what needs it stays shut.
            return (field == "item").then(|| wanted.to_owned());
        };
        let bag = self.book.variable(&self.book.bag);
        let bag = bag.and_then(|at| self.book.variables.get(at));
        let example = Value::List(vec![Value::Text(key.clone())]);
        if !bag.is_some_and(|own| own.type_name.accepts(&example)) {
            self.report(place, StoryError::NoBag(self.book.bag.clone()));
        }
        Some(key)
    }

    fn change(&self, component: Id, data: &BTreeMap<String, Value>) -> Result<Change, String> {
        let wanted = text(data, "var");
        let id = wanted.parse::<Id>().ok();
        let mut variables = self.book.variables.iter();
        let variable = variables.position(|variable| Some(variable.id) == id);
        let op = match text(data, "op") {
            "" => VarOp::Set,
            op => op.parse().map_err(|e| format!("`{op}`: {e}"))?,
        };
        let variable = variable.ok_or_else(|| format!("no variable has the id `{wanted}`"))?;
        may_change(self.owner, &self.book.variables[variable])?;
        Ok(Change {
            component,
            variable,
            op,
            key: text(data, "key").to_owned(),
            value: data.get("value").cloned().unwrap_or(Value::Null),
        })
    }

    fn target(&mut self, place: Id, to: &str) -> Option<Id> {
        let scene = to.parse().ok();
        let found = scene.and_then(|scene| self.project.resolve_scene(scene));
        if found.is_none() {
            self.report(place, StoryError::DeadLink(to.to_owned()));
        }
        found
    }

    fn when(&mut self, place: Id, source: &str) -> When {
        if source.trim().is_empty() {
            return When::Always;
        }
        match Condition::parse(source) {
            Ok(condition) => {
                let mut unknown = condition.variables();
                unknown.retain(|name| !self.book.knows(name));
                for name in unknown {
                    let error = crate::EvalError::UnknownVariable(name.to_owned());
                    self.report(place, StoryError::Eval(error));
                }
                When::Condition(condition)
            }
            Err(error) if error.kind == ConditionErrorKind::Unsupported => {
                When::Script(source.to_owned())
            }
            Err(error) => {
                self.report(place, StoryError::Condition(error));
                When::Never
            }
        }
    }
}

/// Whether something of a mod, or of the game itself, may change a variable.
pub(crate) fn may_change(owner: Option<&Arc<ModInfo>>, variable: &Variable) -> Result<(), String> {
    match owner {
        Some(owner) if variable.scope == Scope::Persistent && !owner.persistent => Err(format!(
            "the mod `{}` may not change `{}`: it does not ask for `persistent_vars`",
            owner.id, variable.name
        )),
        _ => Ok(()),
    }
}

fn active(scene: &SceneDoc) -> impl Iterator<Item = &Component> {
    let objects = scene.objects.iter().filter(|object| runs(scene, object));
    let components = objects.flat_map(|object| &object.components);
    components.filter(|component| component.enabled)
}

/// Whether an object and everything above it is active.
fn runs(scene: &SceneDoc, object: &Object) -> bool {
    let mut open = Some(object);
    // A cycle of parents ends the search as well.
    for _ in 0..=scene.objects.len() {
        match open {
            Some(object) if !object.active => return false,
            Some(object) => {
                let parent = object.parent;
                open = scene.objects.iter().find(|other| Some(other.id) == parent);
            }
            None => break,
        }
    }
    true
}
