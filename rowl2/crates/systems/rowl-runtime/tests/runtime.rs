//! Whole frames without a window: order, errors, scenes, and mods as equals of the engine.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use rowl_module::{
    Access, EventPolicy, EventRecord, EventSink, EventTypeDesc, Module, ModuleId, ModuleKind,
    ModuleManifest, RegisterErrorKind, Registrar, SetupCtx, Stage, System, SystemCtx, SystemDesc,
    SystemError,
};
use rowl_runtime::{BuildError, DataModule, Runtime, RuntimeBuilder, TelemetryEvents};
use rowl_scene::QuerySpec;
use rowl_schema::{ComponentSchema, Document, FieldSchema, FieldType, Scene as SceneDoc, Value};
use rowl_util::{ErrorCode, Id, Severity};

type Register = Box<dyn FnMut(&mut Registrar<'_>) -> Result<(), RegisterErrorKind> + Send>;

struct TestModule(ModuleManifest, Register);

impl Module for TestModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.0
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        (self.1)(registrar)
    }
}

fn manifest(name: &str, kind: ModuleKind, depends: &[&str]) -> ModuleManifest {
    let id = |name: &str| -> ModuleId { name.parse().unwrap() };
    ModuleManifest {
        id: id(name),
        version: "1".into(),
        depends: depends.iter().map(|name| id(name)).collect(),
        kind,
    }
}

fn builtin(
    name: &str,
    register: impl FnMut(&mut Registrar<'_>) -> Result<(), RegisterErrorKind> + Send + 'static,
) -> TestModule {
    TestModule(manifest(name, ModuleKind::Builtin, &[]), Box::new(register))
}

struct Run<F>(F);

impl<F> System for Run<F>
where
    F: FnMut(&mut SystemCtx<'_>) -> Result<(), SystemError> + Send + 'static,
{
    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        (self.0)(cx)
    }
}

/// Keeps every event as one line of text.
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<String>>>);

impl EventSink for Events {
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord) {
        let mut line = format!(
            "{} {} {:?} {}",
            event.seq, event.frame, event.stage, desc.name
        );
        for (name, value) in &event.data {
            write!(line, " {name}={}", serde_json::to_string(value).unwrap()).unwrap();
        }
        self.0.lock().unwrap().push(line);
    }
}

impl Events {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

fn event(name: &str, private: &[&str]) -> EventTypeDesc {
    EventTypeDesc {
        name: name.into(),
        fields: vec![
            FieldSchema::new("n", FieldType::Int),
            FieldSchema::new("text", FieldType::Text),
        ],
        private: private.iter().map(|name| (*name).to_owned()).collect(),
        policy: EventPolicy {
            telemetry: true,
            ..EventPolicy::default()
        },
    }
}

fn component(name: &str) -> ComponentSchema {
    let text = format!(
        r#"{{"format":"rowl.component-schema/1","type":"{name}","version":1,"label":"L","fields":[{{"name":"n","type":"int","saved":true}},{{"name":"image","type":"asset:image"}}]}}"#
    );
    ComponentSchema::from_json(text.as_bytes()).unwrap()
}

fn scene(id: Id, kinds: &[&str]) -> SceneDoc {
    let objects: Vec<String> = (0..)
        .zip(kinds)
        .map(|(n, kind)| {
            format!(
                r#"{{"id":"{}","name":"o{n}","components":[{{"id":"{}","type":"{kind}","data":{{"n":{n}}}}}]}}"#,
                Id::legacy_node(id, n),
                Id::legacy_node(id, 100 + n),
            )
        })
        .collect();
    let text = format!(
        r#"{{"format":"rowl.scene/1","id":"{id}","title":"t","chapter":"{id}","objects":[{}]}}"#,
        objects.join(",")
    );
    SceneDoc::from_json(text.as_bytes()).unwrap()
}

fn scene_id() -> Id {
    "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap()
}

fn fail(code: &'static str, severity: Severity) -> SystemError {
    SystemError {
        code: ErrorCode::new(code),
        message: "m".into(),
        severity,
    }
}

/// Counts up `n` of every component of one type and reports the changed ones.
struct Bump {
    kind: String,
    prepared: Option<rowl_scene::PreparedQuery>,
}

impl System for Bump {
    fn setup(&mut self, cx: &mut SetupCtx<'_>) -> Result<(), SystemError> {
        let kind = cx.scene.schemas().lookup(&self.kind).unwrap();
        self.prepared = Some(cx.prepare(QuerySpec::new().changed(kind)));
        Ok(())
    }

    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let kind = cx.scene.objects().schemas().lookup(&self.kind).unwrap();
        for object in cx.scene.query(self.prepared.as_mut().unwrap()) {
            let mut component = cx.scene.get_mut(object, kind)?.unwrap();
            let n = 10 * i64::try_from(cx.time.frame).unwrap();
            component.set_by_name("n", &Value::Int(n)).unwrap();
        }
        Ok(())
    }
}

/// A game whose component type comes from `owner`; the system is the same.
fn game(kind: &'static str, owner: DataModule) -> Runtime {
    let mut system = builtin("rowl.test", move |r| {
        let id = r.lookup(kind)?;
        let access = Access::new().writes(id);
        let bump = Bump {
            kind: kind.into(),
            prepared: None,
        };
        r.system(SystemDesc::new("rowl.test.bump", Stage::Anim, access), bump)
    });
    system.0.depends = vec![owner.manifest().id.clone()];
    RuntimeBuilder::new()
        .module(system)
        .module(owner)
        .build()
        .unwrap()
}

#[test]
fn a_mod_component_behaves_like_a_built_in_one() {
    let mut states = Vec::new();
    for (kind, owner) in [
        (
            "rowl.thing",
            manifest("rowl.things", ModuleKind::Builtin, &[]),
        ),
        (
            "author.mod.thing",
            manifest("author.mod", ModuleKind::Content, &[]),
        ),
    ] {
        let mut game = game(
            kind,
            DataModule::new(owner, vec![component(kind)], Vec::new()),
        );
        let doc = scene(scene_id(), &[kind, kind]);
        game.load_scene(&doc);
        for _ in 0..3 {
            game.frame(0.5).unwrap();
        }
        let state = game.scene().state();
        assert_eq!(state.len(), 2);
        // A save goes back into a fresh game.
        game.unload_scene(scene_id());
        assert!(game.scene().is_empty());
        game.load_scene(&doc);
        game.scene_mut().restore(&state);
        assert_eq!(game.scene().state(), state);
        assert!((game.time().total - 1.5).abs() < 1e-9);
        states.push(state);
    }
    assert_eq!(states[0], states[1]);
}

fn noisy_game(events: &Events) -> Runtime {
    let first = builtin("rowl.a", |r| {
        let e = r.event(event("rowl.a.tick", &[]))?;
        let run = move |cx: &mut SystemCtx<'_>| {
            let n = Value::Int(i64::try_from(cx.time.frame).unwrap());
            cx.events.emit(e, BTreeMap::from([("n".into(), n)]))?;
            Err(fail("a.often", Severity::Recoverable))
        };
        let access = Access::new().emits(e);
        r.system(
            SystemDesc::new("rowl.a.run", Stage::Story, access),
            Run(run),
        )
    });
    let second = builtin("rowl.b", |r| {
        let run = |cx: &mut SystemCtx<'_>| {
            if cx.time.frame == 1 {
                let parent = cx.commands.spawn(scene_id(), "p", None);
                cx.commands.spawn(scene_id(), "again", Some(parent));
            }
            Ok(())
        };
        r.system(
            SystemDesc::new("rowl.b.run", Stage::Story, Access::new()),
            Run(run),
        )
    });
    let builder = RuntimeBuilder::new().module(second).module(first);
    builder.sink(events.clone()).build().unwrap()
}

#[test]
fn the_same_input_gives_the_same_events() {
    let run = || {
        let events = Events::default();
        let mut game = noisy_game(&events);
        let tick = game.assembly().event("rowl.a.tick").unwrap();
        for _ in 0..5 {
            game.emit(tick, BTreeMap::new()).unwrap();
            game.frame(1.0 / 60.0).unwrap();
        }
        events.take()
    };
    let events = run();
    assert_eq!(events, run());
    let brief = |line: &String| line.split(" message").next().unwrap().to_owned();
    let error = |count: u32| format!(r#"rowl.engine.error code="a.often" count={count}"#);
    assert_eq!(
        events.iter().map(brief).collect::<Vec<_>>(),
        [
            r#"0 1 None rowl.a.tick n=0 text="""#.to_owned(),
            r#"1 1 Some(Story) rowl.a.tick n=1 text="""#.to_owned(),
            format!("2 1 Some(Story) {}", error(1)),
            r#"3 1 Some(Story) rowl.engine.error code="scene.duplicate_object" count=1"#.to_owned(),
            r#"4 2 None rowl.a.tick n=0 text="""#.to_owned(),
            r#"5 2 Some(Story) rowl.a.tick n=2 text="""#.to_owned(),
            format!("6 2 Some(Story) {}", error(2)),
            r#"7 3 None rowl.a.tick n=0 text="""#.to_owned(),
            r#"8 3 Some(Story) rowl.a.tick n=3 text="""#.to_owned(),
            r#"9 4 None rowl.a.tick n=0 text="""#.to_owned(),
            r#"10 4 Some(Story) rowl.a.tick n=4 text="""#.to_owned(),
            format!("11 4 Some(Story) {}", error(4)),
            r#"12 5 None rowl.a.tick n=0 text="""#.to_owned(),
            r#"13 5 Some(Story) rowl.a.tick n=5 text="""#.to_owned(),
        ]
    );
    assert!(events[2].ends_with(r#"severity="recoverable" system="rowl.a.run""#));
    assert!(events[3].ends_with(r#"severity="recoverable" system="rowl.b.run""#));
}

#[test]
fn outside_events_are_checked() {
    let mut game = noisy_game(&Events::default());
    let tick = game.assembly().event("rowl.a.tick").unwrap();
    let bad = BTreeMap::from([("n".to_owned(), Value::Null)]);
    assert_eq!(
        game.emit(tick, bad),
        Err(vec!["n: does not fit `int`".to_owned()])
    );
}

#[test]
fn a_fatal_error_stops_the_game_at_once() {
    let events = Events::default();
    let ran = Arc::new(Mutex::new(0));
    let after = Arc::clone(&ran);
    let module = builtin("rowl.a", move |r| {
        let stop = |cx: &mut SystemCtx<'_>| {
            if cx.time.frame == 2 {
                return Err(fail("a.dead", Severity::Fatal));
            }
            Err(fail("a.warned", Severity::Warn))
        };
        let after = Arc::clone(&after);
        let count = move |_: &mut SystemCtx<'_>| {
            *after.lock().unwrap() += 1;
            Ok(())
        };
        let later = count.clone();
        r.system(
            SystemDesc::new("rowl.a.stop", Stage::Story, Access::new()),
            Run(stop),
        )?;
        r.system(
            SystemDesc::new("rowl.a.same", Stage::Story, Access::new()),
            Run(count),
        )?;
        r.system(
            SystemDesc::new("rowl.a.later", Stage::Anim, Access::new()),
            Run(later),
        )
    });
    let mut game = RuntimeBuilder::new()
        .module(module)
        .sink(events.clone())
        .build()
        .unwrap();
    game.frame(1.0).unwrap();
    assert_eq!(*ran.lock().unwrap(), 2);
    let dead = Err(fail("a.dead", Severity::Fatal));
    assert_eq!(game.frame(1.0), dead);
    assert_eq!(game.frame(1.0), dead);
    assert_eq!(*ran.lock().unwrap(), 2);
    assert_eq!(game.time().frame, 2);
    let events = events.take();
    assert_eq!(events.len(), 2);
    assert!(events[0].contains(r#"severity="warn""#));
    assert!(events[1].contains(r#"severity="fatal""#));
}

#[test]
fn a_game_that_cannot_start_says_why() {
    let schemas = vec![component("rowl.thing")];
    let owner = manifest("au.mod", ModuleKind::Content, &["au.other"]);
    let error = RuntimeBuilder::new()
        .module(DataModule::new(owner, schemas.clone(), Vec::new()))
        .build();
    let error = error.unwrap_err();
    assert_eq!(
        error.to_string(),
        "module `au.mod`: needs the module `au.other`"
    );
    let two = ["a.x", "a.y"].map(|name| manifest(name, ModuleKind::Content, &[]));
    let two = two.map(|m| DataModule::new(m, schemas.clone(), Vec::new()));
    let builder = two
        .into_iter()
        .fold(RuntimeBuilder::new(), RuntimeBuilder::module);
    let text = builder.build().unwrap_err().to_string();
    assert_eq!(
        text,
        "module `a.x`: may not register `rowl.thing`\nmodule `a.y`: may not register `rowl.thing`"
    );

    struct Broken;
    impl System for Broken {
        fn setup(&mut self, _: &mut SetupCtx<'_>) -> Result<(), SystemError> {
            Err(fail("a.setup", Severity::Fatal))
        }

        fn run(&mut self, _: &mut SystemCtx<'_>) -> Result<(), SystemError> {
            Ok(())
        }
    }
    let module = builtin("rowl.a", |r| {
        r.system(
            SystemDesc::new("rowl.a.b", Stage::Anim, Access::new()),
            Broken,
        )
    });
    let error = RuntimeBuilder::new().module(module).build().unwrap_err();
    assert!(matches!(&error, BuildError::Setup(name, _) if name == "rowl.a.b"));
    assert_eq!(error.to_string(), "system `rowl.a.b`: a.setup: m");
}

#[test]
fn problems_of_a_scene_are_events() {
    let events = Events::default();
    let mut game = RuntimeBuilder::new().sink(events.clone()).build().unwrap();
    game.load_scene(&scene(scene_id(), &["au.unknown"]));
    assert_eq!(game.scene().len(), 1);
    game.frame(0.0).unwrap();
    let events = events.take();
    assert_eq!(events.len(), 1);
    assert!(events[0].starts_with(r#"0 1 None rowl.engine.error code="scene.unknown_component""#));
}

#[test]
fn the_clock_ignores_nonsense() {
    let mut game = RuntimeBuilder::new().build().unwrap();
    for delta in [0.25, -1.0, f64::NAN, f64::INFINITY, 0.25] {
        game.frame(delta).unwrap();
    }
    assert_eq!(game.time().frame, 5);
    assert!((game.time().total - 0.5).abs() < 1e-9);
    assert!((game.time().delta - 0.25).abs() < 1e-9);
}

#[test]
fn telemetry_gets_events_without_private_fields() {
    use tracing_subscriber::layer::SubscriberExt as _;

    let sink = rowl_telemetry::MemorySink::default();
    let (layer, handle) = rowl_telemetry::Builder::new("test", "1")
        .sink(sink.clone())
        .build();
    let dispatch = tracing::Dispatch::new(tracing_subscriber::registry().with(layer));
    tracing::dispatcher::with_default(&dispatch, || {
        let mut quiet = event("my.quiet", &[]);
        quiet.policy.telemetry = false;
        let events = vec![event("my.typed", &["text"]), quiet];
        let owner = manifest("my.game", ModuleKind::Project, &[]);
        let mut game = RuntimeBuilder::new()
            .module(DataModule::new(owner, Vec::new(), events))
            .sink(TelemetryEvents)
            .build()
            .unwrap();
        for name in ["my.quiet", "my.typed"] {
            let kind = game.assembly().event(name).unwrap();
            let text = Value::Text("secret".into());
            let data = BTreeMap::from([("text".into(), text), ("n".into(), Value::Int(3))]);
            game.emit(kind, data).unwrap();
        }
        game.frame(0.0).unwrap();
    });
    assert!(handle.flush(std::time::Duration::from_secs(5)));
    let records = sink.records();
    assert_eq!(records.len(), 1, "{records:?}");
    let data = r#""data":{"event":"my.typed","seq":1,"frame":1,"source":"rowl.engine","data":"{\"n\":3}"}"#;
    assert!(records[0].contains(data), "{}", records[0]);
}
