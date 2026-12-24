//! Measures scenes and frames: `cargo run --release -p rowl-runtime --example bench_runtime`.
//! The tasks are those of `spikes/ecs`; run it again after every upgrade of bevy_ecs (ADR 0002).
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Instant;

use rowl_module::{
    Access, Module, ModuleKind, ModuleManifest, RegisterErrorKind, Registrar, SetupCtx, Stage,
    System, SystemCtx, SystemDesc, SystemError,
};
use rowl_runtime::{Runtime, RuntimeBuilder};
use rowl_scene::{PreparedQuery, QuerySpec};
use rowl_schema::{
    ComponentSchema, ComponentTypeId, Document, Field, FieldSchema, FieldType, Scene, Value,
};
use rowl_util::Id;

/// Prints the median and the 99th percentile in milliseconds.
fn measure(name: &str, count: usize, mut run: impl FnMut(usize)) {
    let time = |n| {
        let start = Instant::now();
        run(n);
        start.elapsed().as_secs_f64() * 1000.0
    };
    let mut times: Vec<f64> = (0..count).map(time).collect();
    times.sort_by(f64::total_cmp);
    let (median, p99) = (times[count / 2], times[count * 99 / 100]);
    println!("{name:<44} median {median:>8.4} ms   p99 {p99:>8.4} ms");
}

struct Bench(ModuleManifest);

impl Module for Bench {
    fn manifest(&self) -> &ModuleManifest {
        &self.0
    }

    fn register(&mut self, r: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        let mut schema = |name: &str, fields: Vec<FieldSchema>| {
            let text = format!(
                r#"{{"format":"rowl.component-schema/1","type":"{name}","version":1,"label":"l","fields":[]}}"#
            );
            let schema = ComponentSchema::from_json(text.as_bytes()).expect("a valid schema");
            r.component(ComponentSchema { fields, ..schema })
        };
        let kind = schema(
            "rowl.place",
            vec![
                FieldSchema::new("position", FieldType::Vec2),
                FieldSchema::new("image", FieldType::Asset("image".into())),
                FieldSchema::new("layer", FieldType::Int),
            ],
        )?;
        let mut intensity = FieldSchema::new("intensity", FieldType::Float);
        intensity.saved = true;
        schema("rowl.weather", vec![intensity])?;
        let mover = Mover {
            kind,
            position: r.field("rowl.place", "position")?,
            found: None,
        };
        let access = Access::new().writes(kind);
        r.system(SystemDesc::new("rowl.move", Stage::Anim, access), mover)
    }
}

/// Moves every object in every frame.
struct Mover {
    kind: ComponentTypeId,
    position: Field<[f64; 2]>,
    found: Option<PreparedQuery>,
}

impl System for Mover {
    fn setup(&mut self, cx: &mut SetupCtx<'_>) -> Result<(), SystemError> {
        self.found = Some(cx.prepare(QuerySpec::new().with(self.kind)));
        Ok(())
    }

    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let Some(found) = &mut self.found else {
            return Ok(());
        };
        for object in cx.scene.query(found) {
            if let Some(mut place) = cx.scene.get_mut(object, self.kind)? {
                let [x, y] = place.as_ref().read(self.position).unwrap_or_default();
                let next = Value::List(vec![Value::Float(x + 0.5), Value::Float(y)]);
                place.set(self.position, &next).expect("two numbers");
            }
        }
        Ok(())
    }
}

fn scene_text(seed: i64, objects: i64) -> String {
    let game: Id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b"
        .parse()
        .expect("an id");
    let id = |n: i64| Id::legacy_node(game, seed * 10_000_000 + n);
    let mut text = format!(
        r#"{{"format":"rowl.scene/1","id":"{}","title":"s","chapter":"{game}","objects":["#,
        id(0)
    );
    for n in 1..=objects {
        let gap = if n == 1 { "" } else { "," };
        let _ = write!(
            text,
            r#"{gap}{{"id":"{}","name":"object {n}","components":[{{"id":"{}","type":"rowl.place","data":{{"position":[{n}.5,340.0],"image":"asset:images/character-{n}.png","layer":{}}}}},{{"id":"{}","type":"rowl.weather","data":{{"intensity":0.5}}}}]}}"#,
            id(n),
            id(1_000_000 + n),
            n % 8,
            id(2_000_000 + n),
        );
    }
    text + "]}"
}

fn read(text: &str) -> Scene {
    Scene::from_json(text.as_bytes()).expect("a valid scene")
}

fn game() -> Runtime {
    let manifest = ModuleManifest {
        id: "rowl.bench".parse().expect("a module name"),
        version: "1".into(),
        depends: Vec::new(),
        kind: ModuleKind::Builtin,
    };
    let built = RuntimeBuilder::new().module(Bench(manifest)).build();
    built.expect("modules that fit")
}

fn main() {
    let mut empty = game();
    measure("empty frame", 10_000, |_| {
        empty.frame(0.016).expect("no error")
    });

    let mut big = game();
    big.load_scene(&read(&scene_text(1, 10_000)));
    measure("frame that moves 10,000 objects", 300, |_| {
        big.frame(0.016).expect("no error")
    });

    let text = scene_text(2, 2_500);
    println!("large scene: {:.2} MB", text.len() as f64 / 1_048_576.0);
    let mut runtime = game();
    let scene = read(&text);
    measure("  read the file", 50, |_| drop(read(&text)));
    measure("  replace it with itself", 50, |_| {
        runtime.unload_scene(scene.id);
        runtime.load_scene(&scene);
    });
    let weather = runtime
        .scene()
        .schemas()
        .lookup("rowl.weather")
        .expect("registered");
    let objects: Vec<_> = runtime.scene().iter_ids().collect();
    for object in objects {
        let mut component = runtime
            .scene_mut()
            .component_mut(object, weather)
            .expect("there");
        component
            .set_by_name("intensity", &Value::Float(0.7))
            .expect("a number");
    }
    let mut state = BTreeMap::new();
    measure("  collect its state, everything changed", 50, |_| {
        state = runtime.scene().state()
    });
    measure("  restore it", 50, |_| runtime.scene_mut().restore(&state));

    let scenes = [read(&scene_text(3, 40)), read(&scene_text(4, 40))];
    let mut runtime = game();
    runtime.load_scene(&scenes[1]);
    measure("scene change with 40 objects, first frame", 2_000, |n| {
        runtime.unload_scene(scenes[(n + 1) % 2].id);
        runtime.load_scene(&scenes[n % 2]);
        runtime.frame(0.016).expect("no error");
    });
    assert_eq!(runtime.scene().len(), 40);
}
