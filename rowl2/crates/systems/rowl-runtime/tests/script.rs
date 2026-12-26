//! A game with scripts in the engine: what they print and break is told, and loading or going
//! back gives what the player saw.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rowl_module::{EventRecord, EventSink, EventTypeDesc};
use rowl_platform::MemoryStorage;
use rowl_runtime::{Runtime, RuntimeBuilder};
use rowl_save::{SaveModule, SaveSetup};
use rowl_schema::{ProjectSet, Value};
use rowl_script::{Limits, LuauScripts, ScriptModule};
use rowl_story::{Story, StoryModule};
use rowl_util::Id;
use serde_json::json;

fn id(name: &str) -> String {
    let space: Id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap();
    Id::v5(space, name).to_string()
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);

impl EventSink for Log {
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord) {
        let field = match desc.name.as_str() {
            "rowl.script.print" => "text",
            "rowl.story.problem" | "rowl.engine.error" | "rowl.save.failed" => "message",
            _ => return,
        };
        if let Some(Value::Text(text)) = event.data.get(field) {
            self.0.lock().unwrap().push(text.clone());
        }
    }
}

/// One scene with three lines and a script.
fn game(code: &str, log: &Log) -> Runtime {
    game_with(code, &json!([]), log)
}

/// The same with changes that need no script.
fn game_with(code: &str, ops: &serde_json::Value, log: &Log) -> Runtime {
    let variable = |name: &str, kind: &str, default: serde_json::Value| json!({"id": id(name), "name": name, "type": kind, "default": default, "scope": "game"});
    let line = |n: u8| json!({"content_id": id(&format!("line {n}")), "text": "."});
    let object = |kind: &str, data| {
        json!({"id": id(&format!("{kind} object")), "name": kind,
        "components": [{"id": id(kind), "type": kind, "data": data}]})
    };
    let files = [
        (
            "project.rowl.json",
            json!({"format": "rowl.project/1", "id": id("game"), "name": "g",
            "version": "1", "start_scene": id("a"), "resolution": [1920, 1080], "revision": 0}),
        ),
        (
            "variables.json",
            json!({"format": "rowl.variables/1", "variables": [
                variable("gold", "int", json!(0)),
                variable("speed", "float", json!(0.5)),
                variable("met", "bool", json!(false)),
                variable("bag", "list<string>", json!(["map", "rope", "map"])),
                variable("love", "map<string,int>", json!({"ada": 1, "can": 2})),
            ]}),
        ),
        (
            "chapters/c/chapter.json",
            json!({"format": "rowl.chapter/1", "id": id("chapter"),
            "title": "c", "start_scene": id("a"), "order": 0}),
        ),
        (
            "chapters/c/a.scene.json",
            json!({"format": "rowl.scene/1", "id": id("a"),
            "title": "a", "chapter": id("chapter"), "flow": {"next": []}, "objects": [
                object("rowl.dialogue", json!({"lines": [line(1), line(2), line(3)]})),
                object("rowl.script", json!({"code": code})),
                object("rowl.set_variables", json!({"ops": ops})),
            ]}),
        ),
    ];
    let files = files.map(|(path, json)| (path, serde_json::to_vec(&json).unwrap()));
    let project = ProjectSet::load(files.iter().map(|(path, bytes)| (*path, &**bytes)));
    assert!(project.problems().is_empty(), "{:?}", project.problems());
    let project = Arc::new(project);
    let setup = SaveSetup {
        storage: Arc::new(MemoryStorage::default()),
        store: None,
        device: id("device").parse().unwrap(),
        secret: Vec::new(),
        clock: Box::new(Duration::default),
    };
    let limits = Limits {
        time: Duration::from_secs(1),
        ..Limits::default()
    };
    let scripts = LuauScripts::new(limits, |_| Err("no files".to_owned())).unwrap();
    RuntimeBuilder::new()
        .module(SaveModule::new(Arc::clone(&project), setup).unwrap())
        .module(StoryModule::new(project).unwrap())
        .module(ScriptModule::new(Arc::new(scripts)).unwrap())
        .sink(log.clone())
        .build()
        .unwrap()
}

fn send(runtime: &mut Runtime, name: &str, slot: Option<&str>) {
    let kind = runtime.assembly().event(name).unwrap();
    let data = slot.map(|slot| ("slot".to_owned(), Value::Text(slot.to_owned())));
    runtime.emit(kind, BTreeMap::from_iter(data)).unwrap();
    for _ in 0..2 {
        runtime.frame(0.1).unwrap();
    }
}

fn gold(runtime: &Runtime) -> &Value {
    let story: &Story = runtime.assembly().resources.get().unwrap();
    story.variable("gold").unwrap()
}

#[test]
fn loading_and_going_back_give_what_the_player_saw() {
    let log = Log::default();
    let code = "function on_line(n)
        rowl.var_set('gold', rowl.var_get('gold') * 10 + n)
        print('line', n)
        if n == 3 then error('no more') end
    end";
    let mut runtime = game(code, &log);
    send(&mut runtime, "rowl.story.start", None);
    send(&mut runtime, "rowl.story.advance", None);
    assert_eq!(gold(&runtime), &Value::Int(12));
    send(&mut runtime, "rowl.save.write", Some("one"));
    send(&mut runtime, "rowl.save.back", None);
    assert_eq!(gold(&runtime), &Value::Int(1));
    // The line is shown anew, so its script runs again and comes to the same.
    send(&mut runtime, "rowl.story.advance", None);
    assert_eq!(gold(&runtime), &Value::Int(12));
    send(&mut runtime, "rowl.story.advance", None);
    // The script failed there, so it changed nothing.
    assert_eq!(gold(&runtime), &Value::Int(12));
    send(&mut runtime, "rowl.save.back", None);
    send(&mut runtime, "rowl.save.back", None);
    assert_eq!(gold(&runtime), &Value::Int(1));
    send(&mut runtime, "rowl.save.load", Some("one"));
    assert_eq!(gold(&runtime), &Value::Int(12));
    let failed = "the script failed: script:4: no more";
    let expected = ["line\t1", "line\t2", "line\t2", failed, "line\t3"];
    assert_eq!(*log.0.lock().unwrap(), expected);
}

/// `rowl.var_change` does what the component does, so an author can go from one to the other.
#[test]
fn a_script_changes_variables_as_the_component_does() {
    let op = |var: &str, op: &str, key: &str, value: serde_json::Value| json!({"var": id(var), "op": op, "key": key, "value": value});
    let cases = [
        ("'gold', 'set', 5", op("gold", "set", "", json!(5))),
        ("'gold', 'add', 5", op("gold", "add", "", json!(5))),
        ("'gold', 'sub', 5", op("gold", "sub", "", json!(5))),
        ("'speed', 'add', 2", op("speed", "add", "", json!(2))),
        ("'met', 'toggle'", op("met", "toggle", "", json!(null))),
        ("'bag', 'push', 'key'", op("bag", "push", "", json!("key"))),
        (
            "'bag', 'remove', 'map'",
            op("bag", "remove", "", json!("map")),
        ),
        ("'bag', 'remove', 'x'", op("bag", "remove", "", json!("x"))),
        (
            "'love', 'set_key', 7, 'ada'",
            op("love", "set_key", "ada", json!(7)),
        ),
        (
            "'love', 'remove', 'ada'",
            op("love", "remove", "ada", json!(null)),
        ),
        (
            "'love', 'remove', nil, 'ada'",
            op("love", "remove", "ada", json!(null)),
        ),
    ];
    let names = ["gold", "speed", "met", "bag", "love"];
    let values = |mut runtime: Runtime| {
        send(&mut runtime, "rowl.story.start", None);
        let story: &Story = runtime.assembly().resources.get().unwrap();
        names.map(|name| story.variable(name).unwrap().clone())
    };
    let log = Log::default();
    let untouched = values(game("", &log));
    for (code, op) in cases {
        let written = values(game(
            &format!("function on_enter() rowl.var_change({code}) end"),
            &log,
        ));
        assert_eq!(written, values(game_with("", &json!([op]), &log)), "{code}");
        assert_eq!(written == untouched, code.contains("'x'"), "{code}");
    }
    assert!(log.0.lock().unwrap().is_empty(), "{:?}", log.0);
    // What does not fit changes nothing and is told with its line.
    for (code, why) in [
        ("'gold', 'push', 1", "`gold`: `push` does not work on `int`"),
        (
            "'gold', 'add', 'x'",
            "`gold`: value of `add` does not fit `int`",
        ),
        (
            "'gold', 'add', 0.5",
            "`gold`: value of `add` does not fit `int`",
        ),
        ("'gold', 'plus', 1", "`gold`: there is no change `plus`"),
        ("'gol', 'add', 1", "no variable is named `gol`"),
    ] {
        log.0.lock().unwrap().clear();
        let code = format!("rowl.var_set('met', true)\nrowl.var_change({code})");
        assert_eq!(values(game(&code, &log)), untouched, "{code}");
        let told = log.0.lock().unwrap().join("\n");
        assert!(told.contains(why) && told.contains(":2:"), "{told}");
    }
}
