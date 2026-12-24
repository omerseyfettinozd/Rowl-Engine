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
            json!({"format": "rowl.variables/1", "variables": [{"id": id("gold"),
            "name": "gold", "type": "int", "default": 0, "scope": "game"}]}),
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
