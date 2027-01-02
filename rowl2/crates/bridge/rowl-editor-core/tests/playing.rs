//! The game that an author plays in the editor.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rowl_editor_core::{EditError, Playing};
use rowl_game::Files;
use rowl_util::Id;
use serde_json::{Value as Json, json};

type Texts = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

fn id(name: &str) -> String {
    Id::v5(
        Id::from_bytes([7; 16]).unwrap_or_else(|_| Id::new_v7()),
        name,
    )
    .to_string()
}

fn lines(texts: &[&str]) -> Json {
    let lines = texts.iter();
    let lines = lines.map(|text| json!({"content_id": id(text), "text": text}));
    json!({"id": id(&format!("says {}", texts[0])), "type": "rowl.dialogue",
        "data": {"lines": lines.collect::<Vec<_>>()}})
}

fn scene(name: &str, components: Json) -> (String, Vec<u8>) {
    let object = json!({"id": id(&format!("{name}/o")), "name": "o", "components": components});
    let scene = json!({"format": "rowl.scene/1", "id": id(name), "title": name,
        "chapter": id("chapter"), "objects": [object], "flow": {}});
    (
        format!("chapters/c/{name}.scene.json"),
        scene.to_string().into_bytes(),
    )
}

struct Room {
    folder: PathBuf,
    texts: Texts,
    playing: Playing,
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Scene `a` has the lines one, two and three and asks for the way to `b`, which has four.
fn room(name: &str) -> Room {
    let folder = std::env::temp_dir().join(format!("rowl-play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("assets")).unwrap();
    std::fs::write(folder.join("assets/white.png"), WHITE).unwrap();
    let gold = |op: &str, value: i64| {
        json!({"id": id("adds"), "type": "rowl.set_variables",
            "data": {"ops": [{"var": id("gold"), "op": op, "value": value}]}})
    };
    let option = |name: &str, when: &str| {
        json!({"id": id(name), "to": id("b"), "when": when,
        "text": name})
    };
    let asks = json!({"id": id("asks"), "type": "rowl.choice",
        "data": {"options": [option("rich", "gold > 10"), option("go", "")]}});
    let mut texts = BTreeMap::from([
        scene(
            "a",
            json!([gold("add", 5), lines(&["one", "two", "three"]), asks]),
        ),
        scene("b", json!([lines(&["four"])])),
    ]);
    let files = [
        (
            "project.rowl.json",
            json!({"format": "rowl.project/1", "id": id("game"), "name": "g",
            "version": "1", "start_scene": id("a"), "resolution": [640, 360], "revision": 0}),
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
    ];
    texts.extend(files.map(|(path, text)| (path.to_owned(), text.to_string().into_bytes())));
    let texts = Texts::new(Mutex::new(texts));
    let known = Arc::clone(&texts);
    let playing = Playing::new(Files::open(&folder).unwrap(), move || {
        known.lock().unwrap().clone()
    });
    Room {
        folder,
        texts,
        playing,
    }
}

impl Room {
    fn order(&self, order: Json) -> Result<Json, EditError> {
        self.playing.order(serde_json::from_value(order).unwrap())
    }

    fn told(&self, order: Json) -> Json {
        self.order(order).unwrap()
    }

    fn start(&self, more: Json) -> Json {
        let mut order = json!({"play": "start", "size": [320, 180], "muted": true});
        let all = order.as_object_mut().unwrap();
        all.extend(more.as_object().unwrap().clone());
        self.told(order)
    }

    fn until(&self, what: &str, reached: impl Fn(&Json) -> bool) -> Json {
        let begin = Instant::now();
        loop {
            let now = self.told(json!({"play": "now"}));
            if reached(&now) {
                return now;
            }
            assert!(begin.elapsed() < Duration::from_secs(20), "{what}: {now}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn change(&self, change: impl FnOnce(&mut BTreeMap<String, Vec<u8>>)) {
        change(&mut self.texts.lock().unwrap());
        self.playing.changed();
    }
}

fn gold(state: &Json) -> &Json {
    assert_eq!(state["variables"][0]["name"], "gold");
    &state["variables"][0]["value"]
}

#[test]
fn a_game_goes_line_by_line() {
    let room = room("lines");
    let none = room.told(json!({"play": "now"}));
    assert_eq!(none, json!({"running": false, "error": null}));
    // Nobody is there to hear this.
    assert_eq!(room.told(json!({"play": "step"})), none);

    let state = room.start(json!({"scene": id("a")}));
    let is = |state: &Json, line: &str| assert_eq!(state["line"], id(line), "{state}");
    is(&state, "one");
    assert_eq!(
        (&state["speed"], &state["fullscreen"]),
        (&json!(1.0), &json!(false))
    );
    assert_eq!(
        (&state["running"], &state["paused"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(
        (&state["scene"], &state["index"]),
        (&json!(id("a")), &json!(0))
    );
    assert_eq!(gold(&state), 5);
    is(&room.told(json!({"play": "step"})), "two");
    let state = room.told(json!({"play": "step"}));
    is(&state, "three");
    assert_eq!(state["component"], id("says one"));
    is(&room.told(json!({"play": "back"})), "two");
    room.told(json!({"play": "step"}));
    let state = room.told(json!({"play": "step"}));
    assert_eq!(
        (&state["line"], &state["component"]),
        (&Json::Null, &json!(id("asks")))
    );
    let options = json!([{"id": id("rich"), "open": false, "hidden": true},
        {"id": id("go"), "open": true, "hidden": false}]);
    assert_eq!(state["options"], options);
    // A question does not go away by itself.
    assert_eq!(room.told(json!({"play": "step"}))["options"], options);
    let state = room.told(json!({"play": "choose", "option": 0}));
    is(&state, "four");
    assert_eq!(
        (&state["options"], &state["over"]),
        (&json!([]), &json!(false))
    );
    assert_eq!(room.told(json!({"play": "step"}))["over"], true);
    assert_eq!(room.told(json!({"play": "stop"})), none);
}

#[test]
fn a_game_begins_anywhere_and_stops_where_it_shall() {
    let room = room("stops");
    let state = room.start(
        json!({"scene": id("a"), "line": id("three"), "values": {"gold": 20},
        "stops": [id("b"), id("asks")]}),
    );
    assert_eq!(
        (&state["line"], gold(&state)),
        (&json!(id("three")), &json!(25))
    );
    assert_eq!(state["paused"], false);
    let state = room.told(json!({"play": "step"}));
    assert_eq!(
        (&state["paused"], &state["stopped"]),
        (&json!(true), &json!(id("asks")))
    );
    assert_eq!(state["options"][0]["open"], true);
    let state = room.told(json!({"play": "go_on"}));
    assert_eq!(
        (&state["paused"], &state["stopped"]),
        (&json!(false), &Json::Null)
    );
    let state = room.told(json!({"play": "choose", "option": 1}));
    assert_eq!(
        (&state["scene"], &state["stopped"]),
        (&json!(id("b")), &json!(id("b")))
    );

    // It stands still for the hand of the player, too.
    let click = json!([{"input": "key", "code": "Enter", "down": true}]);
    room.told(json!({"play": "stops", "ids": []}));
    for _ in 0..3 {
        room.told(json!({"play": "input", "all": click}));
        assert_eq!(room.told(json!({"play": "pause"}))["over"], false);
    }
    room.told(json!({"play": "go_on"}));
    room.told(json!({"play": "input", "all": click}));
    room.until("the end", |state| state["over"] == true);

    // A line by itself, and the first one of the game.
    let state = room.start(json!({"scene": id("a"), "stops": [id("one")]}));
    assert_eq!(
        (&state["paused"], &state["stopped"]),
        (&json!(false), &Json::Null)
    );
    room.until("the stop", |state| state["stopped"] == id("one"));
    let gone =
        room.order(json!({"play": "start", "size": [1, 1], "scene": id("gone"), "muted": true}));
    assert!(matches!(gone, Err(EditError::Picture(_))), "{gone:?}");
    assert_eq!(room.told(json!({"play": "now"}))["running"], false);
}

#[test]
fn variables_change_while_it_is_played() {
    let room = room("values");
    room.start(json!({"scene": id("a"), "line": id("three")}));
    let state = room.told(json!({"play": "set", "name": "gold", "value": 11}));
    assert_eq!(gold(&state), 11);
    let state = room.told(json!({"play": "step"}));
    assert_eq!(state["options"][0]["open"], true);
    for (name, value) in [("gold", json!("a lot")), ("silver", json!(1))] {
        let done = room.order(json!({"play": "set", "name": name, "value": value}));
        assert!(matches!(done, Err(EditError::Invalid(_))), "{done:?}");
    }
    assert_eq!(gold(&room.told(json!({"play": "now"}))), 11);
}

#[test]
fn what_all_saves_share_stays_for_the_next_game() {
    let room = room("lasting");
    let all = |gold: &str| {
        let text = json!({"format": "rowl.variables/1", "variables": [
            {"id": id("ends"), "name": "ends", "type": "int", "default": 1, "scope": "persistent"},
            {"id": id("gold"), "name": "gold", "type": "int", "default": 0, "scope": gold}]});
        ("variables.json".to_owned(), text.to_string().into_bytes())
    };
    room.texts.lock().unwrap().extend([all("game")]);
    let ends = |state: &Json| state["variables"][0]["value"].clone();
    let state = room.start(json!({"scene": id("a"), "line": id("three")}));
    assert_eq!((ends(&state), &state["lasting"]), (json!(1), &json!(true)));
    room.told(json!({"play": "set", "name": "ends", "value": 7}));
    room.told(json!({"play": "set", "name": "gold", "value": 30}));
    room.told(json!({"play": "stop"}));

    // In the middle of the story, and as for a player.
    let state = room.start(json!({"scene": id("a"), "line": id("three")}));
    assert_eq!(ends(&state), 7);
    assert_eq!(state["variables"][1]["value"], 5);
    room.start(json!({}));
    let state = room.until("the title has it", |state| ends(state) == 7);
    assert_eq!(state["running"], true);

    // As for a new player, while it is played and while it is not.
    room.start(json!({"scene": id("a"), "line": id("three")}));
    assert_eq!(ends(&room.told(json!({"play": "forget"}))), 1);
    room.told(json!({"play": "set", "name": "ends", "value": 9}));
    room.told(json!({"play": "stop"}));
    room.told(json!({"play": "forget"}));
    let state = room.start(json!({"scene": id("a"), "line": id("three")}));
    assert_eq!(ends(&state), 1);
}

#[test]
fn a_change_of_the_story_is_seen_at_once() {
    let room = room("changes");
    room.start(json!({"scene": id("a"), "line": id("two")}));
    room.told(json!({"play": "set", "name": "gold", "value": 30}));
    // A line more above does not move the story.
    let more = |all: &[&str]| scene("a", json!([lines(all)]));
    room.change(|texts| texts.extend([more(&["zero", "one", "two", "three"])]));
    let state = room.until("the new line", |state| state["index"] == 2);
    assert_eq!(
        (&state["line"], gold(&state)),
        (&json!(id("two")), &json!(30))
    );
    assert_eq!(state["stale"], Json::Null);

    // As long as the files make no sense the game stays what it was.
    let mut kept = None;
    room.change(|texts| kept = texts.insert("project.rowl.json".to_owned(), b"{".to_vec()));
    let state = room.until("the mistake", |state| state["stale"] != Json::Null);
    assert_eq!(state["line"], id("two"));
    room.change(|texts| {
        texts.insert("project.rowl.json".to_owned(), kept.unwrap());
        texts.remove("chapters/c/b.scene.json");
        texts.extend([more(&["one", "two"])]);
    });
    let state = room.until("the way back", |state| state["index"] == 1);
    assert_eq!(state["stale"], Json::Null);
}

#[test]
fn the_picture_has_the_size_that_is_asked_for() {
    let room = room("picture");
    room.start(json!({"scene": id("a")}));
    let seen = |size: [u32; 2]| {
        let begin = Instant::now();
        while room.playing.look(|frame| frame.size) != size {
            assert!(begin.elapsed() < Duration::from_secs(20), "no picture");
            std::thread::sleep(Duration::from_millis(5));
        }
        room.playing.look(|frame| {
            assert_eq!(frame.rgba.len(), size[0] as usize * size[1] as usize * 4);
            frame.number
        })
    };
    let first = seen([320, 180]);
    assert!(first > 0);
    room.told(json!({"play": "size", "size": [200, 100]}));
    let second = seen([200, 100]);
    assert!(second > first);
    // Nobody takes the last picture of one game for the first one of another.
    room.told(json!({"play": "stop"}));
    assert!(room.playing.look(|frame| frame.rgba.is_empty()));
    room.start(json!({"scene": id("b")}));
    assert!(seen([320, 180]) > second);
}

#[test]
fn what_is_held_is_let_go_of_when_it_stands_still() {
    let room = room("held");
    let key = |down: bool| {
        json!({"play": "input",
        "all": [{"input": "key", "code": "ControlLeft", "down": down}]})
    };
    room.start(json!({"scene": id("a"), "stops": [id("two")]}));
    // The key skips what the player knows already, and nothing is known yet; so it is only held.
    room.told(key(true));
    room.told(json!({"play": "pause"}));
    room.told(key(false));
    room.told(json!({"play": "go_on"}));
    let state = room.told(json!({"play": "now"}));
    assert_eq!(state["line"], id("one"));

    // Whatever would go on by itself does not while it stands still.
    let auto = json!([{"input": "key", "code": "KeyA", "down": true}]);
    room.told(json!({"play": "speed", "times": 16}));
    room.told(json!({"play": "input", "all": auto}));
    let state = room.until("the mark", |state| state["stopped"] == id("two"));
    assert_eq!(state["speed"], 16.0);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(room.told(json!({"play": "now"}))["line"], id("two"));
    room.told(json!({"play": "go_on"}));
    room.until("the next line", |state| state["line"] == id("three"));
}

#[test]
fn a_line_is_enough_to_begin_and_an_end_is_told() {
    let room = room("ends");
    // Without a scene it is one of the first scene.
    let state = room.start(json!({"line": id("two")}));
    assert_eq!(state["line"], id("two"));
    room.start(json!({"scene": id("b")}));
    room.told(json!({"play": "step"}));
    let state = room.told(json!({"play": "now"}));
    assert_eq!(state["over"], true);
    room.change(|texts| texts.extend([scene("b", json!([lines(&["four", "five"])]))]));
    room.until("why it stays", |state| state["stale"] == "over");
    // The place where it is goes away; as with a save it goes on at the start of the chapter.
    room.start(json!({"scene": id("b")}));
    room.change(|texts| drop(texts.remove("chapters/c/b.scene.json")));
    room.until("the chapter", |state| state["line"] == id("one"));

    // The game needs no beginning of its own to try a scene.
    room.change(|texts| {
        let project = json!({"format": "rowl.project/1", "id": id("game"), "name": "g",
            "version": "1", "resolution": [640, 360], "revision": 0});
        texts.insert(
            "project.rowl.json".to_owned(),
            project.to_string().into_bytes(),
        );
        texts.extend([scene("a", json!([lines(&["one"])]))]);
    });
    assert_eq!(room.start(json!({"scene": id("a")}))["line"], id("one"));
    let nowhere = room.order(json!({"play": "start", "size": [1, 1], "muted": true}));
    assert!(matches!(nowhere, Err(EditError::Picture(_))), "{nowhere:?}");
}

#[test]
fn without_a_place_it_begins_as_for_a_player() {
    let room = room("title");
    let state = room.start(json!({}));
    assert_eq!(
        (&state["screen"], &state["scene"]),
        (&json!("title"), &Json::Null)
    );
    let play = json!([{"input": "key", "code": "ArrowDown", "down": true},
        {"input": "key", "code": "Enter", "down": true}]);
    room.told(json!({"play": "input", "all": play}));
    let state = room.until("the first line", |state| state["line"] == id("one"));
    assert_eq!(state["screen"], Json::Null);
    // The game may ask for all of the screen; the editor gives it.
    let all = json!([{"input": "key", "code": "F11", "down": true}]);
    room.told(json!({"play": "input", "all": all}));
    room.until("all of the screen", |state| state["fullscreen"] == true);
    let pause = json!([{"input": "key", "code": "Escape", "down": true}]);
    room.told(json!({"play": "input", "all": pause}));
    room.until("the pause", |state| state["screen"] == "pause");
}

/// A picture of one white pixel.
const WHITE: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 255, 255, 63, 0, 5,
    254, 2, 254, 13, 239, 70, 184, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[test]
fn a_scene_that_flashes_too_often_is_told() {
    let room = room("flashes");
    // It comes and goes once in so many seconds.
    let blinks = |seconds: f64| {
        let key = |at: f64, value: f64| json!({"at": seconds * at, "value": value});
        let keys = [key(0.0, 0.0), key(0.5, 1.0), key(1.0, 0.0)];
        let part = |kind: &str, data: Json| json!({"id": id(kind), "type": kind, "data": data});
        // What is said stands before it and is no part of it.
        let (path, text) = scene(
            "a",
            json!([
                part("rowl.transform", json!({"size": [640, 360]})),
                part(
                    "rowl.sprite",
                    json!({"image": "asset:white.png", "fit": "stretch"})
                ),
                part(
                    "rowl.animation",
                    json!({"repeat": "again",
                    "tracks": [{"channel": "opacity", "keys": keys}]})
                )
            ]),
        );
        let mut whole: Json = serde_json::from_slice(&text).unwrap();
        let says = json!({"id": id("a/says"), "name": "says", "components": [lines(&["one"])]});
        whole["objects"].as_array_mut().unwrap().push(says);
        (path, whole.to_string().into_bytes())
    };
    let shows = |seconds: f64| {
        let (path, text) = blinks(seconds);
        room.texts.lock().unwrap().insert(path, text);
        room.start(json!({"scene": id("a")}))
    };
    assert_eq!(shows(1.0)["flashes"], json!([]));
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(room.told(json!({"play": "now"}))["flashes"], json!([]));

    shows(0.15);
    let state = room.until("the warning", |state| state["flashes"] != json!([]));
    assert_eq!(
        state["flashes"],
        json!([{"scene": id("a"), "kind": "light"}])
    );
    assert_eq!(state["problems"], json!([]));
    // It is gone as soon as the author has made it slower.
    let (path, text) = blinks(1.0);
    room.change(|texts| {
        texts.insert(path, text);
    });
    room.until("the new scene", |state| state["flashes"] == json!([]));
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(room.told(json!({"play": "now"}))["flashes"], json!([]));
}
