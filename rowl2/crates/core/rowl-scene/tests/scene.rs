//! Objects and components without a Rust type of their own. Also run under Miri.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_scene::{Commands, EntityId, PreparedQuery, QuerySpec, Scene, SceneError, Target};
use rowl_schema::{
    ComponentSchema, ComponentTypeId, Document, Scene as SceneDoc, SchemaRegistry, Value,
};
use rowl_util::{Coded, Id};

fn id(n: i64) -> Id {
    Id::legacy_node("3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap(), n)
}

fn data(json: &str) -> BTreeMap<String, Value> {
    serde_json::from_str(json).unwrap()
}

/// `t.all` has every kind of field, `t.needs` requires it, `t.top` requires `t.needs`.
fn registry() -> Arc<SchemaRegistry> {
    let mut registry = SchemaRegistry::default();
    for (name, requires, fields) in [
        (
            "t.all",
            "",
            r##"{"name":"on","type":"bool","saved":true},{"name":"n","type":"int","default":7,"saved":true},{"name":"x","type":"float"},
            {"name":"p","type":"vec2"},{"name":"s","type":"string","default":"hi"},{"name":"c","type":"color","default":"#000000"},
            {"name":"a","type":"asset:image"},{"name":"r","type":"ref:scene"},{"name":"l","type":"list<struct>","fields":[{"name":"y","type":"int"}]},{"name":"v","type":"any"}"##,
        ),
        (
            "t.needs",
            r#""t.all""#,
            r#"{"name":"l","type":"list<int>"}"#,
        ),
        ("t.top", r#""t.needs""#, ""),
    ] {
        let text = format!(
            r#"{{"format":"rowl.component-schema/1","type":"{name}","version":1,"label":"L","requires":[{requires}],"fields":[{fields}]}}"#
        );
        let schema = ComponentSchema::from_json(text.as_bytes()).unwrap();
        registry.register(schema).unwrap();
    }
    Arc::new(registry)
}

struct Test {
    scene: Scene,
    all: ComponentTypeId,
    needs: ComponentTypeId,
    top: ComponentTypeId,
}

fn new() -> Test {
    let schemas = registry();
    let kind = |name| schemas.lookup(name).unwrap();
    Test {
        all: kind("t.all"),
        needs: kind("t.needs"),
        top: kind("t.top"),
        scene: Scene::new(Arc::clone(&schemas)),
    }
}

/// Objects as (id, parent, active, components); component ids are 100 * object + position.
type Obj<'a> = (i64, Option<i64>, bool, &'a [(&'a str, &'a str)]);

fn doc(scene: i64, objects: &[Obj]) -> SceneDoc {
    let objects: Vec<String> = objects
        .iter()
        .map(|(n, parent, active, components)| {
            let components: Vec<String> = (0..)
                .zip(*components)
                .map(|(i, (kind, data))| {
                    format!(
                        r#"{{"id":"{}","type":"{kind}","enabled":true,"data":{data}}}"#,
                        id(n * 100 + i)
                    )
                })
                .collect();
            let parent = parent.map_or("null".to_owned(), |p| format!("\"{}\"", id(p)));
            format!(
                r#"{{"id":"{}","name":"o{n}","active":{active},"parent":{parent},"components":[{}]}}"#,
                id(*n),
                components.join(",")
            )
        })
        .collect();
    let text = format!(
        r#"{{"format":"rowl.scene/1","id":"{}","title":"t","chapter":"{}","objects":[{}]}}"#,
        id(scene),
        id(0),
        objects.join(",")
    );
    SceneDoc::from_json(text.as_bytes()).unwrap()
}

impl Test {
    fn load(&mut self, scene: i64, objects: &[Obj]) -> Vec<SceneError> {
        self.scene.load(&doc(scene, objects))
    }

    fn at(&self, n: i64) -> EntityId {
        self.scene.by_id(id(n)).unwrap()
    }

    fn run(&self, query: &mut PreparedQuery) -> Vec<String> {
        let found = self.scene.query(query);
        found
            .map(|o| self.scene.name(o.id()).unwrap().to_owned())
            .collect()
    }
}

#[test]
fn every_kind_of_field_reads_and_writes() {
    let mut t = new();
    let r = id(5);
    let json = format!(
        r##"{{"on":true,"n":-3,"x":18446744073709551615,"p":[1,2.5],"s":"ş","c":"#ffcc00","a":"asset:a.png","r":"{r}","l":[{{"y":1}},{{}}],"v":{{"k":null}}}}"##
    );
    assert_eq!(t.load(1, &[(10, None, true, &[("t.all", &json)])]), []);
    let schemas = Arc::clone(t.scene.schemas());
    let object = t.at(10);
    let on = schemas.field::<bool>("t.all", "on").unwrap();
    let n = schemas.field::<i64>("t.all", "n").unwrap();
    let x = schemas.field::<f64>("t.all", "x").unwrap();
    let p = schemas.field::<[f64; 2]>("t.all", "p").unwrap();
    let s = schemas.field::<String>("t.all", "s").unwrap();
    let c = schemas.field::<String>("t.all", "c").unwrap();
    let a = schemas.field::<Option<String>>("t.all", "a").unwrap();
    let rf = schemas.field::<Option<Id>>("t.all", "r").unwrap();
    let l = schemas.field::<Value>("t.all", "l").unwrap();
    let any_n = schemas.field::<Value>("t.all", "n").unwrap();

    let component = t.scene.component(object, t.all).unwrap();
    assert_eq!((component.id(), component.is_enabled()), (id(1000), true));
    assert_eq!(component.read(on), Some(true));
    assert_eq!(component.read(n), Some(-3));
    assert_eq!(component.read(x), Some(18_446_744_073_709_551_615.0));
    assert_eq!(component.read(p), Some([1.0, 2.5]));
    assert_eq!(
        (component.read(s), component.read(c)),
        (Some("ş"), Some("#ffcc00"))
    );
    assert_eq!(component.read(a), Some(Some("asset:a.png")));
    assert_eq!(component.read(rf), Some(Some(r)));
    let list = data(r#"{"l":[{"y":1},{"y":0}]}"#)["l"].clone();
    assert_eq!(
        (component.json(l), component.read(l)),
        (Some(&list), Some(list.clone()))
    );
    assert_eq!(
        (component.json(any_n), component.read(any_n)),
        (None, Some(Value::Int(-3)))
    );

    // Every value comes back as it went in.
    let mut component = t.scene.component_mut(object, t.all).unwrap();
    for (name, value) in data(
        r##"{"on":false,"n":4,"x":0.5,"p":[0.0,-1.0],"s":"","c":"#00000000","a":null,"r":null,"l":[],"v":3}"##,
    ) {
        component.set_by_name(&name, &value).unwrap();
        let field = schemas.field::<Value>("t.all", &name).unwrap();
        assert_eq!(component.as_ref().read(field), Some(value), "{name}");
    }
    let bad = component.set(n, &Value::Float(1.0)).unwrap_err();
    assert_eq!(
        bad.to_string(),
        format!("component {}: n: does not fit `int`", id(1000))
    );
    assert_eq!(bad.code().as_str(), "scene.bad_field");
    assert_eq!(component.as_ref().read(n), Some(4));
    let unknown = component.set_by_name("z", &Value::Null);
    assert_eq!(unknown, Err(SceneError::NotThere));

    // A field of another component type is refused, not misread.
    t.scene.apply({
        let mut commands = Commands::default();
        commands.insert(object, t.needs, BTreeMap::new());
        commands
    });
    let first = schemas.field::<Value>("t.needs", "l").unwrap();
    let other = t.scene.component(object, t.needs).unwrap();
    assert_eq!(other.json(first), Some(&Value::List(Vec::new())));
    let mine = t.scene.component(object, t.all).unwrap();
    assert_eq!(mine.json(first), None);
    assert_eq!(
        schemas.field::<Value>("t.all", "on").map(|f| other.json(f)),
        Ok(None)
    );
    assert_eq!((other.read(n), other.json(l)), (None, None));
    let mut other = t.scene.component_mut(object, t.needs).unwrap();
    assert_eq!(other.set(n, &Value::Int(1)), Err(SceneError::NotThere));
}

#[test]
fn loading_reports_what_it_leaves_out() {
    let mut t = new();
    let problems = t.load(
        1,
        &[
            (
                10,
                None,
                true,
                &[
                    ("t.all", r#"{"n":"x","s":"kept"}"#),
                    ("t.all", "{}"),
                    ("t.new", "{}"),
                ],
            ),
            (10, None, true, &[]),
        ],
    );
    assert_eq!(
        problems,
        [
            SceneError::BadField(id(1000), "n: does not fit `int`".into()),
            SceneError::DuplicateComponent(id(10), "t.all".parse().unwrap()),
            SceneError::UnknownComponent(id(1002), "t.new".parse().unwrap()),
            SceneError::DuplicateObject(id(10)),
        ]
    );
    let schemas = Arc::clone(t.scene.schemas());
    let component = t.scene.component(t.at(10), t.all).unwrap();
    assert_eq!(component.id(), id(1000));
    assert_eq!(
        component.read(schemas.field::<i64>("t.all", "n").unwrap()),
        Some(7)
    );
    assert_eq!(
        component.read(schemas.field::<String>("t.all", "s").unwrap()),
        Some("kept")
    );
}

#[test]
fn queries_see_active_objects_in_creation_order() {
    let mut t = new();
    let one: &[(&str, &str)] = &[("t.all", "{}")];
    let both: &[(&str, &str)] = &[("t.all", "{}"), ("t.needs", "{}")];
    // The child comes first in the file; 13 hangs below an inactive parent.
    let objects: &[Obj] = &[
        (11, Some(10), true, both),
        (10, None, true, one),
        (12, None, false, one),
        (13, Some(12), true, one),
        (14, None, true, &[]),
    ];
    assert_eq!(t.load(1, objects), []);
    assert_eq!(t.scene.len(), 5);
    assert_eq!(t.scene.parent(t.at(11)), Some(t.at(10)));
    let mut all = t.scene.prepare(QuerySpec::new());
    let mut with = t.scene.prepare(QuerySpec::new().with(t.all));
    let mut without = t
        .scene
        .prepare(QuerySpec::new().with(t.all).without(t.needs));
    assert_eq!(t.run(&mut all), ["o11", "o10", "o14"]);
    assert_eq!(t.run(&mut with), ["o11", "o10"]);
    assert_eq!(t.run(&mut without), ["o10"]);

    t.scene.set_active(t.at(12), true).unwrap();
    assert_eq!(t.run(&mut with), ["o11", "o10", "o12", "o13"]);
    t.scene.set_active(t.at(10), false).unwrap();
    assert!(!t.scene.is_active(t.at(11)) && t.scene.is_active(t.at(12)));
    assert_eq!(t.run(&mut with), ["o12", "o13"]);
    t.scene.set_active(t.at(10), true).unwrap();

    let eleven = t.at(11);
    t.scene
        .component_mut(eleven, t.needs)
        .unwrap()
        .set_enabled(false);
    assert_eq!(t.run(&mut without), ["o11", "o10", "o12", "o13"]);
    assert!(!t.scene.component(eleven, t.needs).unwrap().is_enabled());
    // Removing a component moves the object in memory but not in the order.
    let mut commands = Commands::default();
    commands.remove(t.at(11), t.needs);
    assert_eq!(t.scene.apply(commands), []);
    assert_eq!(t.run(&mut with), ["o11", "o10", "o12", "o13"]);
    let mut query = t.scene.prepare(QuerySpec::new().with(t.all));
    let first = t.scene.query(&mut query).next().unwrap();
    assert!(first.get(t.all).is_some() && first.get(t.needs).is_none());
}

#[test]
fn every_query_sees_each_change_once() {
    let mut t = new();
    let one: &[(&str, &str)] = &[("t.all", "{}")];
    t.load(1, &[(10, None, true, one), (11, None, true, one)]);
    let mut a = t.scene.prepare(QuerySpec::new().changed(t.all));
    let mut b = t.scene.prepare(QuerySpec::new().changed(t.all));
    assert_eq!(t.run(&mut a), ["o10", "o11"]);
    assert_eq!(t.run(&mut a), [""; 0]);
    let (object, all) = (t.at(11), t.all);
    let set = |t: &mut Test, n| {
        let mut component = t.scene.component_mut(object, all).unwrap();
        component.set_by_name("n", &Value::Int(n)).unwrap();
    };
    set(&mut t, 7);
    assert_eq!(t.run(&mut a), [""; 0], "the same value is no change");
    set(&mut t, 8);
    assert_eq!(t.run(&mut a), ["o11"]);
    set(&mut t, 9);
    assert_eq!(t.run(&mut a), ["o11"]);
    assert_eq!(t.run(&mut b), ["o10", "o11"]);
    t.scene
        .component_mut(object, all)
        .unwrap()
        .set_enabled(true);
    assert_eq!(t.run(&mut b), [""; 0]);
}

#[test]
fn commands_change_the_structure_in_order() {
    let mut t = new();
    let mut commands = Commands::default();
    assert!(commands.is_empty());
    let parent = commands.spawn(id(20), "p", None);
    let child = commands.spawn(id(21), "c", Some(parent));
    commands.insert(child, t.top, BTreeMap::new());
    commands.insert(child, t.all, data(r#"{"n":1,"on":3}"#));
    let mut later = Commands::default();
    later.spawn(id(20), "twice", None);
    later.remove(child, t.needs);
    later.remove(parent, t.needs);
    later.spawn(id(22), "x", Some(Target::Id(id(99))));
    later.despawn(Target::Id(id(98)));
    commands.append(&mut later);
    assert!(later.is_empty() && !commands.is_empty());
    let problems = t.scene.apply(commands);
    assert_eq!(problems.len(), 6);
    assert!(
        matches!(&problems[0], SceneError::BadField(_, reason) if reason == "on: does not fit `bool`")
    );
    assert_eq!(
        problems[1..],
        [
            SceneError::DuplicateObject(id(20)),
            SceneError::Required("t.top".parse().unwrap()),
            SceneError::NotThere,
            SceneError::Gone,
            SceneError::Gone,
        ]
    );
    assert!(!t.scene.is_empty());
    let (parent, child) = (t.at(20), t.at(21));
    assert_eq!(
        t.scene.components(child).collect::<Vec<_>>(),
        [t.all, t.needs, t.top]
    );
    assert_eq!(t.scene.parent(child), Some(parent));
    assert_eq!(t.scene.id_of(child), Some(id(21)));

    // Replacing keeps the identity that saves use.
    let before = t.scene.component(child, t.all).unwrap().id();
    let mut commands = Commands::default();
    commands.insert(child, t.all, BTreeMap::new());
    assert_eq!(t.scene.apply(commands), []);
    assert_eq!(t.scene.component(child, t.all).unwrap().id(), before);

    // A child can go alone; its parent forgets it.
    let mut commands = Commands::default();
    let extra = commands.spawn(id(23), "e", Some(parent.into()));
    commands.despawn(extra);
    assert_eq!(t.scene.apply(commands), []);
    t.scene.set_active(parent, false).unwrap();
    assert!(!t.scene.is_active(child));

    let mut commands = Commands::default();
    commands.despawn(parent);
    commands.insert(child, t.all, BTreeMap::new());
    assert_eq!(t.scene.apply(commands), [SceneError::Gone]);
    assert!(t.scene.is_empty());
    assert!(t.scene.component(child, t.all).is_none());
    assert_eq!(t.scene.set_active(child, true), Err(SceneError::Gone));
    // The place in memory is used again, but an old handle does not find the new object.
    let mut commands = Commands::default();
    commands.spawn(id(30), "n", None);
    commands.spawn(id(31), "n", None);
    t.scene.apply(commands);
    assert_eq!((t.scene.name(parent), t.scene.name(child)), (None, None));
}

#[test]
fn unloading_takes_only_its_own_scene() {
    let mut t = new();
    let one: &[(&str, &str)] = &[("t.all", r#"{"s":"long enough to need memory of its own"}"#)];
    t.load(1, &[(10, None, true, one), (11, Some(10), true, one)]);
    t.load(2, &[(12, None, true, one)]);
    let mut commands = Commands::default();
    commands.spawn(id(13), "below", Some(t.at(11).into()));
    commands.spawn(id(14), "free", None);
    t.scene.apply(commands);
    t.scene.unload(id(1));
    let mut all = t.scene.prepare(QuerySpec::new());
    assert_eq!(t.run(&mut all), ["o12", "free"]);
    assert_eq!(t.load(1, &[(10, None, true, one)]), []);
    assert_eq!(t.run(&mut all), ["o12", "free", "o10"]);
}

#[test]
fn a_cycle_of_parents_is_cut() {
    let mut t = new();
    let problems = t.load(
        1,
        &[
            (10, Some(11), true, &[]),
            (11, Some(10), true, &[]),
            (12, Some(12), true, &[]),
        ],
    );
    let bad = |n| SceneError::BadParent(id(n));
    assert_eq!(problems, [bad(11), bad(12)]);
    assert_eq!(t.load(2, &[(20, Some(99), true, &[])]), [bad(20)]);
    t.scene.unload(id(2));
    assert_eq!(t.scene.parent(t.at(10)), Some(t.at(11)));
    assert_eq!(t.scene.parent(t.at(11)), None);
    assert_eq!(t.scene.parent(t.at(12)), None);
    t.scene.unload(id(1));
    assert!(t.scene.is_empty());
}

#[test]
fn state_holds_only_saved_changes() {
    let mut t = new();
    let scene: &[Obj] = &[
        (10, None, true, &[("t.all", "{}")]),
        (11, None, true, &[("t.all", "{}")]),
    ];
    t.load(1, scene);
    assert!(t.scene.state().is_empty());
    let object = t.at(11);
    let mut component = t.scene.component_mut(object, t.all).unwrap();
    component.set_by_name("n", &Value::Int(9)).unwrap();
    component
        .set_by_name("s", &Value::Text("not saved".into()))
        .unwrap();
    let mut state = t.scene.state();
    let expected = [(id(1100), data(r#"{"n":9}"#))];
    assert_eq!(state.clone().into_iter().collect::<Vec<_>>(), expected);

    state.insert(id(77), data(r#"{"n":1}"#));
    state.insert(id(1000), data(r#"{"n":"x","s":"no","on":true}"#));
    let mut t = new();
    t.load(1, scene);
    t.scene.restore(&state);
    let after: Vec<_> = t.scene.state().into_iter().collect();
    let mut expected = vec![
        (id(1000), data(r#"{"on":true}"#)),
        (id(1100), data(r#"{"n":9}"#)),
    ];
    expected.sort_by_key(|(id, _)| *id);
    assert_eq!(after, expected);
}

#[test]
fn handles_survive_as_bits() {
    let mut t = new();
    t.load(1, &[(10, None, true, &[])]);
    let object = t.at(10);
    assert_eq!(EntityId::from_bits(object.to_bits()), Some(object));
    assert_eq!(
        EntityId::from_bits(u64::MAX).and_then(|o| t.scene.id_of(o)),
        None
    );
}

#[test]
fn a_replaced_component_keeps_its_changes_in_the_save() {
    let mut t = new();
    t.load(1, &[(10, None, true, &[("t.all", r#"{"n":1,"on":true}"#)])]);
    let object = t.at(10);
    let replace = |t: &mut Test, json: &str| {
        let mut commands = Commands::default();
        commands.insert(object, t.all, data(json));
        assert_eq!(t.scene.apply(commands), []);
        t.scene.state().remove(&id(1000)).unwrap_or_default()
    };
    assert_eq!(replace(&mut t, r#"{"n":1,"on":true}"#), data("{}"));
    assert_eq!(replace(&mut t, r#"{"n":5,"on":true}"#), data(r#"{"n":5}"#));
    // Back at the first value, but a save made in between may say otherwise.
    assert_eq!(replace(&mut t, r#"{"n":1,"on":true}"#), data(r#"{"n":1}"#));
}

#[test]
fn a_change_while_switched_off_is_seen_later() {
    let mut t = new();
    let one: &[(&str, &str)] = &[("t.all", "{}")];
    t.load(
        1,
        &[
            (10, None, true, &[]),
            (11, Some(10), true, one),
            (12, None, true, one),
        ],
    );
    let (parent, child) = (t.at(10), t.at(11));
    let mut query = t.scene.prepare(QuerySpec::new().changed(t.all));
    assert_eq!(t.run(&mut query), ["o11", "o12"]);
    t.scene.set_active(parent, false).unwrap();
    let mut component = t.scene.component_mut(child, t.all).unwrap();
    component.set_by_name("n", &Value::Int(1)).unwrap();
    assert_eq!(t.run(&mut query), [""; 0]);
    t.scene.set_active(parent, true).unwrap();
    assert_eq!(t.run(&mut query), ["o11"]);
    // Switching on what is on already is no change.
    t.scene.set_active(parent, true).unwrap();
    assert_eq!(t.run(&mut query), [""; 0]);
}
