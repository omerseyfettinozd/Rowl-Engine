use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_module::{
    Access, EventPolicy, EventTypeDesc, EventTypeId, Module, ModuleKind, ModuleManifest,
    RegisterErrorKind, Registrar, SetupCtx, Stage, System, SystemCtx, SystemDesc, SystemError,
};
use rowl_schema::{ComponentSchema, Document, FieldSchema, FieldType, ProjectSet, Value};
use rowl_util::{Coded, ErrorCode, Id, Severity};

use crate::book::StoryBook;
use crate::story::{Story, StoryEvent, StoryScripts};

const SCHEMAS: [&str; 4] = [
    include_str!("../../../../schemas/rowl.dialogue.json"),
    include_str!("../../../../schemas/rowl.choice.json"),
    include_str!("../../../../schemas/rowl.hotspot.json"),
    include_str!("../../../../schemas/rowl.set_variables.json"),
];

/// The system that moves the story on. Systems that change the [`Story`] resource run before it.
pub const FLOW: &str = "rowl.story.flow";

/// Brings the story into a game: the components for lines, choices and variables, the [`Story`]
/// resource and its events.
///
/// All that it obeys may bring a `seed`, with which the random numbers of scripts are always the
/// same. It obeys `rowl.story.start` (optionally in the scene `scene`; with `replay` it is a visit
/// that whoever saves the game leaves out), `rowl.story.advance` and
/// `rowl.story.choose` with the option's id as `option`.
#[derive(Debug)]
pub struct StoryModule {
    manifest: ModuleManifest,
    project: Arc<ProjectSet>,
}

impl StoryModule {
    /// The story of `project`.
    pub fn new(project: Arc<ProjectSet>) -> Result<Self, RegisterErrorKind> {
        let bad = |_| RegisterErrorKind::Namespace("rowl.story".to_owned());
        let manifest = ModuleManifest {
            id: "rowl.story".parse().map_err(bad)?,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            depends: Vec::new(),
            kind: ModuleKind::Builtin,
        };
        Ok(Self { manifest, project })
    }
}

/// An event type; those with `scripts` may be handled by scripts.
fn event(
    registrar: &mut Registrar<'_>,
    name: &str,
    fields: &[(&str, FieldType)],
    scripts: bool,
) -> Result<EventTypeId, RegisterErrorKind> {
    let fields = fields.iter();
    registrar.event(EventTypeDesc {
        name: name.to_owned(),
        fields: fields
            .map(|(name, kind)| FieldSchema::new(*name, kind.clone()))
            .collect(),
        private: Vec::new(),
        policy: EventPolicy {
            scripts,
            editor: true,
            telemetry: true,
        },
    })
}

impl Module for StoryModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.manifest
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        for text in SCHEMAS {
            let schema = ComponentSchema::from_json(text.as_bytes());
            let bad =
                |error: rowl_schema::DocError| RegisterErrorKind::Namespace(error.to_string());
            registrar.component(schema.map_err(bad)?)?;
        }
        let scene = ("scene", FieldType::Id);
        let line = [
            scene.clone(),
            ("line", FieldType::Id),
            ("component", FieldType::Id),
            ("index", FieldType::Int),
            ("again", FieldType::Bool),
        ];
        let choice = [scene.clone(), ("option", FieldType::Id)];
        let seed = ("seed", FieldType::Any);
        let choose = [choice[1].clone(), seed.clone()];
        let problem = [
            scene.clone(),
            ("place", FieldType::Id),
            ("code", FieldType::Text),
            ("message", FieldType::Text),
        ];
        let change = [
            scene.clone(),
            ("object", FieldType::Id),
            ("component", FieldType::Id),
            ("field", FieldType::Text),
            ("from", FieldType::Any),
            ("value", FieldType::Any),
            ("seconds", FieldType::Float),
            ("easing", FieldType::Text),
        ];
        // What the script does not say is `null`; `any` is the only type that can tell.
        let sound = [
            scene.clone(),
            ("stop", FieldType::Bool),
            ("asset", FieldType::Asset("audio".to_owned())),
            ("channel", FieldType::Text),
            ("bed", FieldType::Any),
            ("gain", FieldType::Any),
            ("pitch", FieldType::Any),
            ("delay", FieldType::Any),
            ("seconds", FieldType::Any),
            ("slot", FieldType::Any),
            ("loop", FieldType::Any),
            ("filter", FieldType::Text),
        ];
        // `line` is that to begin with, `values` are those of variables by their names. `replay`
        // is for the module that saves.
        let start = [
            scene.clone(),
            seed.clone(),
            ("line", FieldType::Id),
            ("values", FieldType::Any),
            ("replay", FieldType::Bool),
        ];
        let scene = [scene];
        let flow = Flow {
            project: Arc::clone(&self.project),
            loaded: None,
            start: event(registrar, "rowl.story.start", &start, false)?,
            advance: event(registrar, "rowl.story.advance", &[seed], false)?,
            choose: event(registrar, "rowl.story.choose", &choose, false)?,
            enter: event(registrar, "rowl.scene.enter", &scene, true)?,
            exit: event(registrar, "rowl.scene.exit", &scene, true)?,
            resume: event(registrar, "rowl.scene.resume", &scene, true)?,
            line: event(registrar, "rowl.story.line_shown", &line, true)?,
            menu: event(registrar, "rowl.story.menu_shown", &scene, true)?,
            chosen: event(registrar, "rowl.story.choice_made", &choice, true)?,
            end: event(registrar, "rowl.story.end", &scene, true)?,
            change: event(registrar, "rowl.scene.change", &change, false)?,
            sound: event(registrar, "rowl.story.sound", &sound, false)?,
            problem: event(registrar, "rowl.story.problem", &problem, false)?,
        };
        let mut access = Access::new().writes_res::<Story>();
        for kind in [flow.start, flow.advance, flow.choose] {
            access = access.listens(kind);
        }
        for kind in [
            flow.enter,
            flow.exit,
            flow.resume,
            flow.line,
            flow.menu,
            flow.chosen,
            flow.end,
            flow.change,
            flow.sound,
            flow.problem,
        ] {
            access = access.emits(kind);
        }
        registrar.system(SystemDesc::new(FLOW, Stage::Story, access), flow)
    }
}

struct Flow {
    project: Arc<ProjectSet>,
    /// The scene whose objects are live.
    loaded: Option<Id>,
    start: EventTypeId,
    advance: EventTypeId,
    choose: EventTypeId,
    enter: EventTypeId,
    exit: EventTypeId,
    resume: EventTypeId,
    line: EventTypeId,
    menu: EventTypeId,
    chosen: EventTypeId,
    end: EventTypeId,
    change: EventTypeId,
    sound: EventTypeId,
    problem: EventTypeId,
}

fn id(id: Id) -> Value {
    Value::Text(id.to_string())
}

/// The scene a `rowl.story.start` event begins with; `None` when it starts nothing.
pub fn start_scene(book: &StoryBook, data: &BTreeMap<String, Value>) -> Option<Id> {
    match data.get("scene") {
        None | Some(Value::Null) => book.start(),
        Some(_) => read_id(data, "scene"),
    }
    .filter(|scene| book.scene(*scene).is_some())
}

fn read_id(data: &BTreeMap<String, Value>, name: &str) -> Option<Id> {
    match data.get(name) {
        Some(Value::Text(text)) => text.parse().ok(),
        _ => None,
    }
}

impl System for Flow {
    fn setup(&mut self, cx: &mut SetupCtx<'_>) -> Result<(), SystemError> {
        let book = Arc::new(StoryBook::new(&self.project, cx.scene.schemas()));
        let scripts = cx.services.get::<dyn StoryScripts>();
        cx.resources.insert(Story::new(book, scripts));
        Ok(())
    }

    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let story = cx.res.get_mut::<Story>()?;
        let mut refused = None;
        for event in cx.events.read() {
            let seed = match event.data.get("seed") {
                Some(Value::Int(seed)) => Some(seed.cast_unsigned()),
                _ => None,
            };
            if let Some(seed) = seed {
                story.shake(seed);
            }
            if event.kind == self.advance {
                story.advance();
            } else if event.kind == self.choose {
                if let Some(option) = read_id(&event.data, "option") {
                    story.choose(option);
                }
            } else if let Some(scene) = start_scene(story.book(), &event.data) {
                if seed.is_none() {
                    // The last bytes of such an id are random.
                    story.shake(u128::from_be_bytes(Id::new_v7().to_bytes()) as u64);
                }
                let line = read_id(&event.data, "line");
                let values = match event.data.get("values") {
                    Some(Value::Map(values)) => values.clone(),
                    _ => BTreeMap::new(),
                };
                story.start_at(scene, line, &values);
            } else {
                refused = Some(SystemError {
                    code: ErrorCode::new("story.no_start"),
                    message: "a new game was asked for in a scene that does not exist".to_owned(),
                    severity: Severity::Recoverable,
                });
            }
        }
        let events = story.take_events();
        let mut moved = false;
        let mut saved = BTreeMap::<Id, BTreeMap<String, Value>>::new();
        for event in events {
            let (kind, scene, more) = match event {
                StoryEvent::Exit { scene, .. } => (self.exit, scene, vec![]),
                StoryEvent::Enter(scene) => {
                    moved = true;
                    saved.clear();
                    (self.enter, scene, vec![])
                }
                StoryEvent::Resume { scene, state } => {
                    moved = true;
                    saved = state;
                    (self.resume, scene, vec![])
                }
                StoryEvent::Line { scene, line, again } => {
                    let index = Value::Int(i64::try_from(line.index).unwrap_or(i64::MAX));
                    let more = vec![
                        ("line", line.id.map_or(Value::Null, id)),
                        ("component", id(line.component)),
                        ("index", index),
                        ("again", Value::Bool(again)),
                    ];
                    (self.line, scene, more)
                }
                StoryEvent::Menu(scene) => (self.menu, scene, vec![]),
                StoryEvent::Chosen { scene, option } => {
                    (self.chosen, scene, vec![("option", id(option))])
                }
                StoryEvent::Change {
                    scene,
                    object,
                    component,
                    field,
                    from,
                    value,
                    seconds,
                    easing,
                } => {
                    let name = field.rsplit('.').next().unwrap_or_default().to_owned();
                    let fields = saved.entry(component).or_default();
                    fields.insert(name, value.clone());
                    let more = vec![
                        ("object", id(object)),
                        ("component", id(component)),
                        ("field", Value::Text(field)),
                        ("from", from),
                        ("value", value),
                        ("seconds", Value::Float(seconds)),
                        ("easing", Value::Text(easing)),
                    ];
                    (self.change, scene, more)
                }
                StoryEvent::Sound { scene, sound } => {
                    let mut data = sound;
                    data.insert("scene".to_owned(), id(scene));
                    cx.events.emit(self.sound, data)?;
                    continue;
                }
                StoryEvent::End(scene) => (self.end, scene, vec![]),
                StoryEvent::Problem(problem) => {
                    let more = vec![
                        ("place", id(problem.place)),
                        ("code", Value::Text(problem.error.code().to_string())),
                        ("message", Value::Text(problem.error.to_string())),
                    ];
                    (self.problem, problem.scene, more)
                }
            };
            let more = more.into_iter().chain([("scene", id(scene))]);
            let data = more.map(|(name, value)| (name.to_owned(), value));
            cx.events.emit(kind, data.collect())?;
        }
        if moved {
            if let Some(old) = self.loaded.take() {
                cx.commands.unload(old);
            }
            // Scenes that show nothing were passed by; only the last one is on the screen.
            if let Some(scene) = story.scene() {
                self.loaded = Some(scene.id);
                cx.commands.load(Arc::clone(scene.doc()));
            }
        }
        // Those of a scene that is gone already belong to nothing.
        cx.commands.restore(saved);
        refused.map_or(Ok(()), Err)
    }
}
