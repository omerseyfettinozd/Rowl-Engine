//! Modules, their order, what they may register, and what systems may touch.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use rowl_module::{
    Access, Assembly, EventPolicy, EventRecord, EventSink, EventTypeDesc, FrameTime, Module,
    ModuleId, ModuleKind, ModuleManifest, RegisterErrorKind as Kind, Registrar, SetupCtx, Stage,
    System, SystemCtx, SystemDesc, SystemError,
};
use rowl_scene::{Commands, PreparedQuery, QuerySpec, Scene};
use rowl_schema::{ComponentSchema, Document, Value};
use rowl_util::{Coded, Id, Severity};

type Register = Box<dyn FnMut(&mut Registrar<'_>) -> Result<(), Kind> + Send>;

struct TestModule(ModuleManifest, Register);

impl Module for TestModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.0
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), Kind> {
        (self.1)(registrar)
    }
}

fn id(name: &str) -> ModuleId {
    name.parse().unwrap()
}

fn module(
    name: &str,
    kind: ModuleKind,
    depends: &[&str],
    register: impl FnMut(&mut Registrar<'_>) -> Result<(), Kind> + Send + 'static,
) -> Box<dyn Module> {
    let manifest = ModuleManifest {
        id: id(name),
        version: "1".into(),
        depends: depends.iter().map(|name| id(name)).collect(),
        kind,
    };
    Box::new(TestModule(manifest, Box::new(register)))
}

fn component(name: &str, requires: &str, fields: &str) -> ComponentSchema {
    let text = format!(
        r#"{{"format":"rowl.component-schema/1","type":"{name}","version":1,"label":"L","requires":[{requires}],"fields":[{fields}]}}"#
    );
    ComponentSchema::from_json(text.as_bytes()).unwrap()
}

fn event(name: &str) -> EventTypeDesc {
    let fields = r#"{"name":"n","type":"int","default":5}"#;
    EventTypeDesc {
        name: name.into(),
        fields: component("t.fields", "", fields).fields,
        private: Vec::new(),
        policy: EventPolicy::default(),
    }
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

fn idle() -> impl System {
    Run(|_: &mut SystemCtx<'_>| Ok(()))
}

fn system(name: &str, stage: Stage, after: &[&str], before: &[&str]) -> SystemDesc {
    let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    SystemDesc {
        after: names(after),
        before: names(before),
        ..SystemDesc::new(name, stage, Access::new())
    }
}

/// The errors of a build as (module, kind).
fn errors(modules: Vec<Box<dyn Module>>) -> Vec<(String, Kind)> {
    let errors = Assembly::build(modules).unwrap_err();
    errors
        .into_iter()
        .map(|e| (e.module.to_string(), e.kind))
        .collect()
}

fn ok(_: &mut Registrar<'_>) -> Result<(), Kind> {
    Ok(())
}

use ModuleKind::{Builtin, Content, Project, Script};

#[test]
fn modules_register_in_a_fixed_order() {
    let build = || {
        Assembly::build(vec![
            module("z.mod", Content, &["a.mod"], ok),
            module("a.mod", Script, &[], ok),
            module("my.game", Project, &[], ok),
            module("rowl.b", Builtin, &["rowl.c"], ok),
            module("rowl.c", Builtin, &[], ok),
            module("rowl.a", Builtin, &[], ok),
        ])
        .unwrap()
    };
    let names = |assembly: &Assembly| -> Vec<String> {
        assembly.modules.iter().map(|m| m.id.to_string()).collect()
    };
    let expected = ["rowl.a", "rowl.c", "rowl.b", "my.game", "a.mod", "z.mod"];
    assert_eq!(names(&build()), expected);
    assert_eq!(names(&build()), expected);
}

#[test]
fn module_lists_that_cannot_work_are_refused() {
    let found = errors(vec![
        module("rowl.a", Builtin, &["rowl.none"], ok),
        module("rowl.a", Builtin, &[], ok),
    ]);
    assert_eq!(
        found,
        [
            ("rowl.a".to_owned(), Kind::DuplicateModule),
            ("rowl.a".to_owned(), Kind::MissingModule(id("rowl.none"))),
        ]
    );
    let found = errors(vec![
        module("rowl.a", Builtin, &["rowl.b"], ok),
        module("rowl.b", Builtin, &["rowl.a"], ok),
        module("rowl.c", Builtin, &[], ok),
    ]);
    let cycle = |name: &str| (name.to_owned(), Kind::ModuleCycle);
    assert_eq!(found, [cycle("rowl.a"), cycle("rowl.b")]);
}

#[test]
fn names_belong_to_their_module() {
    // (kind, component name, allowed); the module is `au.mod`, or `rowl.mod` when built in.
    for (kind, name, allowed) in [
        (Builtin, "rowl.x", true),
        (Builtin, "au.x", false),
        (Project, "my.x", true),
        (Project, "rowl.x", false),
        (Content, "au.mod.x", true),
        (Content, "au.x", false),
        (Content, "au.modx.y", false),
        (Content, "rowl.x", false),
        (Script, "au.mod.x", true),
        (Script, "rowl.mod.x", false),
    ] {
        let of = if kind == Builtin {
            "rowl.mod"
        } else {
            "au.mod"
        };
        let result = Assembly::build(vec![module(of, kind, &[], move |r| {
            r.component(component(name, "", "")).map(|_| ())
        })]);
        let kinds = result.map(|_| ()).map_err(|e| e[0].kind.clone());
        let expected = if allowed {
            Ok(())
        } else {
            Err(Kind::Namespace(name.into()))
        };
        assert_eq!(kinds, expected, "{kind:?} {name}");
    }
    // Nobody can take the engine's name for a whole module.
    let found = errors(vec![module("rowl.fake", Script, &[], |r| {
        r.event(event("rowl.fake.e")).map(|_| ())
    })]);
    assert_eq!(found[0].1, Kind::Namespace("rowl.fake.e".into()));
    // Event and system names have the same form as component types.
    let found = errors(vec![module("rowl.m", Builtin, &[], |r| {
        r.event(event("rowl.Bad name")).map(|_| ())
    })]);
    assert_eq!(found[0].1, Kind::Namespace("rowl.Bad name".into()));
}

#[test]
fn mods_bring_data_not_code() {
    type Case = (
        ModuleKind,
        &'static str,
        fn(&mut Registrar<'_>) -> Result<(), Kind>,
    );
    let cases: [Case; 6] = [
        (Script, "system", |r| {
            r.system(system("au.mod.s", Stage::Script, &[], &[]), idle())
        }),
        (Project, "system", |r| {
            r.system(system("au.mod.s", Stage::Script, &[], &[]), idle())
        }),
        (Script, "service", |r| r.service(Arc::new(1_u8))),
        (Script, "resource", |r| r.resource(1_u8)),
        (Content, "event type", |r| {
            r.event(event("au.mod.e")).map(|_| ())
        }),
        (Content, "resource", |r| r.resource(1_u8)),
    ];
    for (kind, what, register) in cases {
        let found = errors(vec![module("au.mod", kind, &[], register)]);
        assert_eq!(found, [("au.mod".to_owned(), Kind::NotAllowed(what))]);
    }
    let events = Assembly::build(vec![
        module("au.mod", Script, &[], |r| {
            r.event(event("au.mod.e")).map(|_| ())
        }),
        module("my.game", Project, &[], |r| {
            r.event(event("my.e")).map(|_| ())
        }),
    ])
    .unwrap();
    assert_eq!(events.event("my.e").unwrap().index(), 0);
    assert_eq!(events.event("au.mod.e").unwrap().index(), 1);
    assert_eq!(events.event("au.mod.f"), None);
}

trait Greeter: Send + Sync {
    fn greet(&self) -> &'static str;
}

struct Hello;

impl Greeter for Hello {
    fn greet(&self) -> &'static str {
        "hello"
    }
}

#[test]
fn everything_missing_is_reported_at_once() {
    let found = errors(vec![
        module("rowl.a", Builtin, &[], |r| {
            r.needs_service::<dyn Greeter>();
            let fields = r#"{"name":"a","type":"asset:imag"},{"name":"b","type":"list<ref:scnee>"},{"name":"c","type":"ref:scene"},{"name":"d","type":"asset:font"},
                {"name":"s","type":"list<struct>","fields":[{"name":"t","type":"ref:x"}]}"#;
            r.component(component("rowl.x", r#""rowl.none""#, fields))?;
            r.system(
                system("rowl.s", Stage::Anim, &["rowl.t"], &["rowl.u"]),
                idle(),
            )?;
            r.system(system("rowl.t", Stage::Audio, &[], &[]), idle())?;
            r.system(system("rowl.v", Stage::Story, &["rowl.w"], &[]), idle())?;
            r.system(system("rowl.w", Stage::Story, &["rowl.v"], &[]), idle())
        }),
        module("rowl.b", Builtin, &[], |r| r.lookup("rowl.y").map(|_| ())),
        module("rowl.c", Builtin, &[], |r| {
            r.lookup_event("rowl.y").map(|_| ())
        }),
    ]);
    let kinds: Vec<_> = found.iter().map(|(_, kind)| kind.clone()).collect();
    assert_eq!(
        (
            found[0].0.as_str(),
            found[1].0.as_str(),
            found[2].0.as_str()
        ),
        ("rowl.b", "rowl.c", "rowl.a")
    );
    assert!(matches!(&kinds[0], Kind::Schema(_)), "{kinds:?}");
    assert_eq!(
        kinds[1..],
        [
            Kind::UnknownEvent("rowl.y".into()),
            Kind::MissingComponent("rowl.none".into()),
            Kind::UnknownKind("asset:imag".into()),
            Kind::UnknownKind("list<ref:scnee>".into()),
            Kind::UnknownKind("ref:x".into()),
            Kind::MissingService(std::any::type_name::<dyn Greeter>()),
            Kind::UnknownSystem("rowl.t".into()),
            Kind::UnknownSystem("rowl.u".into()),
            Kind::SystemCycle("rowl.v".into()),
            Kind::SystemCycle("rowl.w".into()),
        ]
    );
    let twice: Vec<Register> = vec![
        Box::new(|r| {
            r.event(event("rowl.e"))
                .and(r.event(event("rowl.e")))
                .map(|_| ())
        }),
        Box::new(|r| {
            r.system(system("rowl.e", Stage::Anim, &[], &[]), idle())?;
            r.system(system("rowl.e", Stage::Story, &[], &[]), idle())
        }),
    ];
    for register in twice {
        let found = errors(vec![module("rowl.a", Builtin, &[], register)]);
        assert_eq!(found[0].1, Kind::Duplicate("rowl.e".into()));
    }
    let found = errors(vec![module("rowl.a", Builtin, &[], |r| {
        r.service::<dyn Greeter>(Arc::new(Hello))?;
        r.service::<dyn Greeter>(Arc::new(Hello))
    })]);
    assert!(matches!(found[0].1, Kind::Duplicate(_)));
    let found = errors(vec![
        module("rowl.a", Builtin, &[], |r| r.resource(1_u8)),
        module("rowl.b", Builtin, &[], |r| r.resource(2_u8)),
    ]);
    assert_eq!(found, [("rowl.b".to_owned(), Kind::Duplicate("u8".into()))]);
    let error = Assembly::build(vec![module("rowl.a", Builtin, &["rowl.b"], ok)]).unwrap_err();
    assert_eq!(
        error[0].to_string(),
        "module `rowl.a`: needs the module `rowl.b`"
    );
    assert_eq!(
        (error[0].code().as_str(), error[0].severity()),
        ("module.register", Severity::Fatal)
    );
}

#[test]
fn systems_run_by_stage_wish_and_registration() {
    let mut assembly = Assembly::build(vec![
        module("rowl.b", Builtin, &[], |r| {
            r.system(
                system("rowl.b.first", Stage::Anim, &[], &["rowl.a.x"]),
                idle(),
            )?;
            r.system(system("rowl.b.input", Stage::Input, &[], &[]), idle())
        }),
        module("rowl.a", Builtin, &[], |r| {
            r.system(system("rowl.a.last", Stage::RenderPrep, &[], &[]), idle())?;
            r.system(system("rowl.a.x", Stage::Anim, &[], &[]), idle())?;
            r.system(
                system("rowl.a.late", Stage::Anim, &["rowl.a.y"], &[]),
                idle(),
            )?;
            r.system(system("rowl.a.y", Stage::Anim, &[], &[]), idle())
        }),
    ])
    .unwrap();
    let names: Vec<_> = assembly
        .systems
        .iter()
        .map(|slot| slot.desc.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "rowl.b.input",
            "rowl.a.y",
            "rowl.a.late",
            "rowl.b.first",
            "rowl.a.x",
            "rowl.a.last"
        ]
    );
    assert_eq!(assembly.stage(Stage::Anim).0.len(), 4);
    assert_eq!(assembly.stage(Stage::Input).0[0].desc.name, "rowl.b.input");
    assert!(assembly.stage(Stage::Story).0.is_empty());
    assert!(Stage::ALL.is_sorted());
}

type Log = Arc<Mutex<Vec<String>>>;

/// Runs whole frames of an assembly, as the runtime does.
fn frames(assembly: &mut Assembly, scene: &mut Scene, count: u64, log: &Log) {
    let mut bus = assembly.event_bus();
    for slot in &mut assembly.systems {
        slot.setup(scene, &assembly.services, &mut assembly.resources)
            .unwrap();
    }
    for frame in 1..=count {
        bus.begin_frame(frame);
        for stage in Stage::ALL {
            let mut commands = Commands::default();
            for slot in &mut assembly.systems {
                if slot.desc.stage == stage {
                    let time = FrameTime {
                        frame,
                        ..FrameTime::default()
                    };
                    let done = slot.run(
                        scene,
                        &mut commands,
                        &mut bus,
                        &mut assembly.resources,
                        time,
                    );
                    if let Err(error) = done {
                        log.lock()
                            .unwrap()
                            .push(format!("{}: {error}", slot.desc.name));
                    }
                }
            }
            scene.apply(commands);
        }
    }
}

#[test]
fn events_reach_later_stages_now_and_earlier_ones_next_frame() {
    let log = Log::default();
    let shared = Arc::clone(&log);
    let mut assembly = Assembly::build(vec![module("rowl.m", Builtin, &[], move |r| {
        let e = r.event(event("rowl.e"))?;
        let other = r.event(event("rowl.other"))?;
        // Two listeners in the emitter's own stage, one on each side of it.
        for (name, stage) in [
            ("rowl.story", Stage::Story),
            ("rowl.anim_a", Stage::Anim),
            ("rowl.emit", Stage::Anim),
            ("rowl.anim_b", Stage::Anim),
            ("rowl.audio", Stage::Audio),
            ("rowl.lazy", Stage::RenderPrep),
        ] {
            let access = if name == "rowl.emit" {
                Access::new().emits(e).emits(other)
            } else {
                Access::new().listens(e)
            };
            let log = Arc::clone(&shared);
            let run = Run(move |cx: &mut SystemCtx<'_>| {
                if name == "rowl.emit" {
                    if cx.time.frame < 3 {
                        let n = Value::Int(i64::try_from(cx.time.frame).unwrap());
                        cx.events.emit(e, BTreeMap::from([("n".into(), n)]))?;
                        cx.events.emit(other, BTreeMap::new())?;
                    }
                    return Ok(());
                }
                // By its first look, everything is older than the last frame and gone.
                if name == "rowl.lazy" && cx.time.frame < 4 {
                    return Ok(());
                }
                for event in cx.events.read() {
                    log.lock().unwrap().push(format!(
                        "{name} {} sees {} of {}",
                        cx.time.frame, event.seq, event.frame
                    ));
                }
                assert!(cx.events.read().is_empty());
                Ok(())
            });
            r.system(SystemDesc::new(name, stage, access), run)?;
        }
        Ok(())
    })])
    .unwrap();
    let mut scene = Scene::new(Arc::clone(&assembly.schemas));
    frames(&mut assembly, &mut scene, 5, &log);
    assert_eq!(
        *log.lock().unwrap(),
        [
            "rowl.audio 1 sees 0 of 1",
            "rowl.story 2 sees 0 of 1",
            "rowl.anim_a 2 sees 0 of 1",
            "rowl.anim_b 2 sees 0 of 1",
            "rowl.audio 2 sees 2 of 2",
            "rowl.story 3 sees 2 of 2",
            "rowl.anim_a 3 sees 2 of 2",
            "rowl.anim_b 3 sees 2 of 2",
        ]
    );
}

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<(String, EventRecord)>>>);

impl EventSink for Sink {
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord) {
        self.0
            .lock()
            .unwrap()
            .push((desc.name.clone(), event.clone()));
    }
}

#[test]
fn the_bus_checks_fills_and_forgets() {
    let assembly = Assembly::build(vec![module("rowl.m", Builtin, &[], |r| {
        r.event(event("rowl.e")).map(|_| ())
    })])
    .unwrap();
    let kind = assembly.event("rowl.e").unwrap();
    let mut bus = assembly.event_bus();
    let sink = Sink::default();
    let mut sinks: Vec<Box<dyn EventSink>> = vec![Box::new(sink.clone())];
    let source = id("rowl.m");
    bus.begin_frame(1);
    bus.emit(&source, None, kind, BTreeMap::new()).unwrap();
    let bad = BTreeMap::from([("n".into(), Value::Bool(true))]);
    assert_eq!(
        bus.emit(&source, None, kind, bad),
        Err(vec!["n: does not fit `int`".into()])
    );
    bus.drain_to(&mut sinks);
    assert_eq!(sink.0.lock().unwrap().len(), 1);
    bus.begin_frame(2);
    bus.emit(&source, Some(Stage::Story), kind, BTreeMap::new())
        .unwrap();
    bus.drain_to(&mut sinks);
    bus.begin_frame(3);
    bus.drain_to(&mut sinks);
    let seen = sink.0.lock().unwrap();
    let brief: Vec<_> = seen
        .iter()
        .map(|(name, e)| (name.as_str(), e.seq, e.frame, e.stage))
        .collect();
    assert_eq!(
        brief,
        [("rowl.e", 0, 1, None), ("rowl.e", 1, 2, Some(Stage::Story))]
    );
    assert_eq!(
        seen[0].1.data,
        BTreeMap::from([("n".into(), Value::Int(5))])
    );
    assert_eq!(seen[0].1.source, source);
    // An id of a larger assembly is refused.
    let empty = Assembly::build(Vec::new()).unwrap();
    assert!(
        empty
            .event_bus()
            .emit(&source, None, kind, BTreeMap::new())
            .is_err()
    );
}

struct Counter(PreparedQueryLater);
type PreparedQueryLater = Option<PreparedQuery>;

impl System for Counter {
    fn setup(&mut self, cx: &mut SetupCtx<'_>) -> Result<(), SystemError> {
        assert_eq!(cx.services.get::<dyn Greeter>().unwrap().greet(), "hello");
        self.0 = Some(cx.prepare(QuerySpec::new()));
        Ok(())
    }

    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let found = cx.scene.query(self.0.as_mut().unwrap());
        assert_eq!(found.len(), cx.scene.objects().len());
        *cx.res.get_mut::<usize>()? += found.len();
        Ok(())
    }
}

#[test]
fn systems_touch_only_what_they_declared() {
    let log = Log::default();
    let shared = Arc::clone(&log);
    let mut assembly = Assembly::build(vec![module("rowl.m", Builtin, &[], move |r| {
        let a = r.component(component("rowl.a", "", r#"{"name":"n","type":"int"}"#))?;
        let b = r.component(component("rowl.b", "", ""))?;
        let c = r.component(component("rowl.c", "", ""))?;
        let n = r.field::<i64>("rowl.a", "n")?;
        let e = r.event(event("rowl.e"))?;
        r.resource(0_usize)?;
        r.resource("text")?;
        r.service::<dyn Greeter>(Arc::new(Hello))?;
        r.needs_service::<dyn Greeter>();
        let spawn = Run(move |cx: &mut SystemCtx<'_>| {
            if cx.time.frame == 1 {
                let object = cx.commands.spawn(Id::new_v7(), "o", None);
                cx.commands.insert(object, a, BTreeMap::new());
            }
            assert!(cx.time.frame > 1 || cx.scene.objects().is_empty());
            Ok(())
        });
        r.system(system("rowl.spawn", Stage::Story, &[], &[]), spawn)?;
        let access = Access::new().writes_res::<usize>();
        r.system(
            SystemDesc::new("rowl.count", Stage::Script, access),
            Counter(None),
        )?;
        let log = Arc::clone(&shared);
        let mut query = None;
        let touch = Run(move |cx: &mut SystemCtx<'_>| {
            let object = *query.get_or_insert_with(|| {
                // Any object will do; there is only one.
                cx.scene.objects().iter_ids().next().unwrap()
            });
            let say = |error: SystemError| log.lock().unwrap().push(error.to_string());
            cx.scene
                .get_mut(object, a)?
                .unwrap()
                .set(n, &Value::Int(3))
                .unwrap();
            assert_eq!(cx.scene.get(object, a)?.unwrap().read(n), Some(3));
            assert!(cx.scene.get(object, b)?.is_none());
            say(cx.scene.get_mut(object, b).unwrap_err());
            say(cx.scene.get(object, c).unwrap_err());
            assert_eq!(*cx.res.get::<usize>()?, 1);
            say(cx.res.get_mut::<usize>().unwrap_err());
            say(cx.res.get::<&str>().unwrap_err());
            say(cx.res.get::<u8>().unwrap_err());
            say(cx.events.emit(e, BTreeMap::new()).unwrap_err());
            Err(SystemError::from_coded(&rowl_scene::SceneError::Gone))
        });
        let access = Access::new()
            .writes(a)
            .reads(b)
            .reads_res::<usize>()
            .reads_res::<u8>();
        r.system(SystemDesc::new("rowl.touch", Stage::Anim, access), touch)?;
        let access = Access::new().emits(e);
        let bad = Run(move |cx: &mut SystemCtx<'_>| {
            cx.events
                .emit(e, BTreeMap::from([("z".into(), Value::Null)]))
        });
        r.system(SystemDesc::new("rowl.bad", Stage::Audio, access), bad)
    })])
    .unwrap();
    let mut scene = Scene::new(Arc::clone(&assembly.schemas));
    frames(&mut assembly, &mut scene, 1, &log);
    let no =
        |what: &str| format!("module.undeclared_access: {what} is not in the system's `Access`");
    let log = log.lock().unwrap();
    assert_eq!(
        log[..7],
        [
            no("component `rowl.b`"),
            no("component `rowl.c`"),
            no("resource `usize`"),
            no("resource `&str`"),
            no("resource `u8`"),
            no("event `rowl.e`"),
            "rowl.touch: scene.gone: the object is gone".to_owned(),
        ]
    );
    assert!(
        log[7].starts_with("rowl.bad: module.bad_event: z: unknown field"),
        "{}",
        log[7]
    );
    assert_eq!(log.len(), 8);
    assert_eq!(assembly.resources.get::<usize>(), Some(&1));
}
