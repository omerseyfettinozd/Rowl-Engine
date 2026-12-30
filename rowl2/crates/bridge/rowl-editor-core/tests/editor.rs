//! A project folder is opened and changed as the editor does it.
#![deny(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use rowl_editor_core::{Command, EditError, Editor, ScreenLook, StyleLook, Trial, View};
use rowl_schema::Value;
use rowl_stage::Shot;
use rowl_util::Id;
use serde_json::{Value as Json, json};

fn ask(editor: &mut Editor, question: Json) -> Result<Json, EditError> {
    editor.ask(serde_json::from_value(question).unwrap())
}

fn undo(editor: &mut Editor) -> Result<Json, EditError> {
    editor.run(Command::Undo)
}

fn redo(editor: &mut Editor) -> Result<Json, EditError> {
    editor.run(Command::Redo)
}

/// A folder that goes away with the test.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const GAME: &str = "00000000-0000-7000-8000-000000000001";
const CHAPTER: &str = "00000000-0000-7000-8000-000000000002";
const SCENE: &str = "00000000-0000-7000-8000-00000000000a";
const OTHER: &str = "00000000-0000-7000-8000-00000000000b";
const OBJECT: &str = "00000000-0000-7000-8000-0000000000a1";
const SAYS: &str = "00000000-0000-7000-8000-0000000000a2";
const PLACE: &str = "00000000-0000-7000-8000-0000000000a3";

const FILE: &str = "chapters/c/a.scene.json";
/// Written by hand: the order of the keys and the spaces are those of a person.
const TEXT: &str = r#"{
  "format": "rowl.scene/1",
  "title": "Bahçe", "id": "00000000-0000-7000-8000-00000000000a",
  "chapter": "00000000-0000-7000-8000-000000000002",
  "objects": [
    { "id": "00000000-0000-7000-8000-0000000000a1", "name": "Diyalog",
      "components": [
        { "id": "00000000-0000-7000-8000-0000000000a3", "type": "rowl.transform",
          "data": { "position": [80, 500], "size": [1100, 180] } },
        { "id": "00000000-0000-7000-8000-0000000000a2", "type": "rowl.dialogue",
          "data": {
            "lines": [
              {"content_id": "00000000-0000-7000-8000-0000000000c1", "text": "Merhaba."},
              {"content_id": "00000000-0000-7000-8000-0000000000c2", "text": "\u0130yi misin?"}
            ],
            "speaker": "Ay\u015fe"
          }
        }
      ]
    }
  ],
  "flow": { "next": [ {"id": "00000000-0000-7000-8000-0000000000e1", "to": "00000000-0000-7000-8000-00000000000b"} ] }
}
"#;

fn id(text: &str) -> Id {
    text.parse().unwrap()
}

fn project(test: &str) -> Folder {
    let name = format!("rowl-editor-{test}-{}", Id::new_v7());
    let folder = Folder(std::env::temp_dir().join(name));
    let project = json!({"format": "rowl.project/1", "id": GAME, "name": "Oyun", "version": "1",
        "start_scene": SCENE, "resolution": [1280, 720], "revision": 0});
    let chapter = json!({"format": "rowl.chapter/1", "id": CHAPTER, "title": "Bir",
        "start_scene": SCENE, "order": 0});
    let other = json!({"format": "rowl.scene/1", "id": OTHER, "title": "Son", "chapter": CHAPTER});
    let files = [
        ("project.rowl.json", project.to_string()),
        ("chapters/c/chapter.json", chapter.to_string()),
        ("chapters/c/b.scene.json", other.to_string()),
        (FILE, TEXT.to_owned()),
    ];
    for (path, text) in files {
        folder.write(path, &text);
    }
    folder
}

impl Folder {
    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn scene(&self) -> String {
        fs::read_to_string(self.0.join(FILE)).unwrap()
    }

    fn open(&self) -> Editor {
        Editor::open(&self.0).unwrap()
    }
}

#[test]
fn a_project_is_shown_as_lists() {
    let folder = project("lists");
    let mut editor = folder.open();
    let outline = ask(&mut editor, json!({"ask": "outline"})).unwrap();
    assert_eq!(outline["project"]["name"], "Oyun");
    assert_eq!(outline["project"]["start_scene"], SCENE);
    assert_eq!(
        outline["chapters"],
        json!([{"id": CHAPTER, "title": "Bir",
        "path": "chapters/c/chapter.json", "selectable": false}])
    );
    assert_eq!(
        outline["scenes"][0],
        json!({"id": SCENE, "title": "Bahçe", "path": FILE,
        "chapter": CHAPTER})
    );
    assert_eq!(outline["scenes"].as_array().unwrap().len(), 2);
    let scene = ask(&mut editor, json!({"ask": "scene", "id": SCENE})).unwrap();
    assert_eq!(scene["objects"][0]["name"], "Diyalog");
    assert_eq!(
        scene["objects"][0]["components"][1],
        json!({"id": SAYS, "type": "rowl.dialogue",
        "enabled": true})
    );
    let says = ask(&mut editor, json!({"ask": "component", "id": SAYS})).unwrap();
    assert_eq!(says["object"], OBJECT);
    assert_eq!(says["data"]["speaker"], "Ayşe");
    let fields = says["fields"].as_array().unwrap();
    assert!(fields.iter().any(|field| field["name"] == "lines"));
    assert_eq!(
        ask(&mut editor, json!({"ask": "problems"})).unwrap(),
        json!([])
    );
    for (wrong, is_scene) in [
        (OBJECT, true),
        (GAME, true),
        (SCENE, false),
        (OBJECT, false),
    ] {
        let found = if is_scene {
            ask(&mut editor, json!({"ask": "scene", "id": wrong}))
        } else {
            ask(&mut editor, json!({"ask": "component", "id": wrong}))
        };
        assert!(matches!(found, Err(EditError::NotFound(_))), "{wrong}");
    }
}

#[test]
fn one_line_changes_and_nothing_else() {
    let folder = project("line");
    let mut editor = folder.open();
    let new = "Günaydın \"dostum\"";
    editor
        .set(id(SAYS), "/data/lines/0/text", Some(&json!(new)), false)
        .unwrap();
    let line = TEXT.replace("\"Merhaba.\"", "\"Günaydın \\\"dostum\\\"\"");
    assert_eq!(folder.scene(), line);
    // It is found at once, without being read again from the disk.
    assert_eq!(
        ask(&mut editor, json!({"ask": "component", "id": SAYS})).unwrap()["data"]["lines"][0]["text"],
        new
    );
    editor
        .set(id(SCENE), "/title", Some(&json!("Avlu")), false)
        .unwrap();
    assert_eq!(folder.scene(), line.replace("Bahçe", "Avlu"));
    assert_eq!(
        ask(&mut editor, json!({"ask": "outline"})).unwrap()["scenes"][0]["title"],
        "Avlu"
    );
    // A field that was not there, and is not there again.
    editor
        .set(id(SAYS), "/data/auto_advance", Some(&json!(true)), false)
        .unwrap();
    assert!(
        folder
            .scene()
            .contains("            \"auto_advance\": true")
    );
    editor
        .set(id(SAYS), "/data/auto_advance", None, false)
        .unwrap();
    assert_eq!(folder.scene(), line.replace("Bahçe", "Avlu"));
    // What is there already is no change.
    editor
        .set(id(SCENE), "/title", Some(&json!("Avlu")), false)
        .unwrap();
    assert_eq!(editor.steps(), [4, 0]);
}

#[test]
fn changes_are_taken_back_and_done_again() {
    let folder = project("undo");
    let mut editor = folder.open();
    assert!(matches!(undo(&mut editor), Err(EditError::Nothing)));
    let say = |editor: &mut Editor, text: &str, join| {
        editor
            .set(id(SAYS), "/data/lines/0/text", Some(&json!(text)), join)
            .unwrap();
        folder.scene()
    };
    let one = say(&mut editor, "a", false);
    say(&mut editor, "ab", true);
    let two = say(&mut editor, "abc", true);
    assert_eq!(editor.steps(), [1, 0]);
    let three = say(&mut editor, "d", false);
    let undone = undo(&mut editor).unwrap();
    assert_eq!(undone["about"], format!("{SAYS}/data/lines/0/text"));
    assert_eq!(folder.scene(), two);
    undo(&mut editor).unwrap();
    assert_eq!(folder.scene(), TEXT);
    assert_eq!(editor.steps(), [0, 2]);
    redo(&mut editor).unwrap();
    redo(&mut editor).unwrap();
    assert_eq!(folder.scene(), three);
    assert!(matches!(redo(&mut editor), Err(EditError::Nothing)));
    undo(&mut editor).unwrap();
    // Something new: what was taken back is gone. It does not join what is older than that.
    say(&mut editor, "a", false);
    assert_eq!(folder.scene(), one);
    assert_eq!(editor.steps(), [2, 0]);
    // Another value is never joined.
    editor
        .set(id(PLACE), "/data/position/0", Some(&json!(81)), true)
        .unwrap();
    assert_eq!(editor.steps(), [3, 0]);
}

#[test]
fn what_would_be_wrong_is_refused() {
    let folder = project("wrong");
    let mut editor = folder.open();
    let wrong = [
        (SAYS, "/data/speaker", json!(5)),
        (SAYS, "/data/lines", json!("text")),
        (SCENE, "/objects", json!(3)),
        (SCENE, "/id", json!(OTHER)),
        (SCENE, "/format", json!("rowl.scene/2")),
        (OBJECT, "/active", json!("yes")),
        (SCENE, "/objects/0/id", json!(OTHER)),
        (OBJECT, "", json!({"id": OTHER})),
    ];
    for (what, path, value) in wrong {
        let done = editor.set(id(what), path, Some(&value), false);
        assert!(
            matches!(done, Err(EditError::Invalid(_))),
            "{path}: {done:?}"
        );
    }
    assert!(matches!(
        editor.set(id(SCENE), "/title", None, false),
        Err(EditError::Invalid(_))
    ));
    // The object is not gone when nothing in it was named.
    assert!(matches!(
        editor.set(id(OBJECT), "", None, false),
        Err(EditError::Invalid(_))
    ));
    for (what, path) in [
        (SAYS, "/data/lines/9/text"),
        (SAYS, "/data/lines/00/text"),
        (SAYS, "data"),
        (GAME.replace('1', "9").as_str(), "/name"),
    ] {
        let done = editor.set(id(what), path, Some(&json!("x")), false);
        assert!(
            matches!(done, Err(EditError::NotFound(_))),
            "{path}: {done:?}"
        );
    }
    assert_eq!(folder.scene(), TEXT);
    assert_eq!(editor.steps(), [0, 0]);
}

#[test]
fn a_mistake_that_is_there_does_not_stop_other_changes() {
    let folder = project("mistake");
    folder.write(FILE, &TEXT.replace("[1100, 180]", "\"big\""));
    let mut editor = folder.open();
    let problems = ask(&mut editor, json!({"ask": "problems"})).unwrap();
    assert_eq!(problems.as_array().unwrap().len(), 1, "{problems}");
    assert_eq!(problems[0]["file"], FILE);
    editor
        .set(id(SCENE), "/title", Some(&json!("Avlu")), false)
        .unwrap();
    editor
        .set(id(PLACE), "/data/size", Some(&json!([1, 2])), false)
        .unwrap();
    assert_eq!(
        ask(&mut editor, json!({"ask": "problems"})).unwrap(),
        json!([])
    );
}

#[test]
fn other_programs_may_change_files() {
    let folder = project("other");
    let mut editor = folder.open();
    editor
        .set(id(SCENE), "/title", Some(&json!("Avlu")), false)
        .unwrap();
    let other = folder.scene().replace("Merhaba.", "Selam.").replace("\"objects\": [", "\"objects\": [\n    {\"id\": \"00000000-0000-7000-8000-0000000000f1\", \"name\": \"yeni\"},");
    folder.write(FILE, &other);
    // The change comes to what is there now, although it is at another place.
    editor
        .set(
            id(SAYS),
            "/data/lines/1/text",
            Some(&json!("Ya sen?")),
            false,
        )
        .unwrap();
    assert_eq!(folder.scene(), other.replace("\\u0130yi misin?", "Ya sen?"));
    undo(&mut editor).unwrap();
    assert_eq!(folder.scene(), other);
    // What the other program did is a step of its own.
    assert_eq!(editor.steps(), [2, 1]);
    undo(&mut editor).unwrap();
    assert_eq!(folder.scene(), TEXT.replace("Bahçe", "Avlu"));
    redo(&mut editor).unwrap();
    assert!(!editor.refresh().unwrap());
    // What nobody knows of yet is not taken back by accident.
    folder.write(FILE, &other.replace("Selam.", "Ho."));
    assert!(matches!(undo(&mut editor), Err(EditError::Changed(file)) if file == FILE));
    assert_eq!(folder.scene(), other.replace("Selam.", "Ho."));
    folder.write(FILE, &other.replace("Selam.", "Hey."));
    assert!(editor.refresh().unwrap());
    assert_eq!(
        ask(&mut editor, json!({"ask": "component", "id": SAYS})).unwrap()["data"]["lines"][0]["text"],
        "Hey."
    );
    fs::remove_file(folder.0.join(FILE)).unwrap();
    let gone = editor.set(id(SCENE), "/title", Some(&json!("x")), false);
    assert!(matches!(gone, Err(EditError::NotFound(_))), "{gone:?}");
}

#[test]
fn an_id_that_is_there_twice_is_not_guessed() {
    let folder = project("twice");
    folder.write("chapters/c/copy.scene.json", TEXT);
    let mut editor = folder.open();
    let done = editor.set(id(SAYS), "/data/speaker", Some(&json!("x")), false);
    assert!(matches!(done, Err(EditError::Unclear(_))), "{done:?}");
    assert_eq!(folder.scene(), TEXT);
    fs::remove_file(folder.0.join("chapters/c/copy.scene.json")).unwrap();
    editor.refresh().unwrap();
    editor
        .set(id(SAYS), "/data/speaker", Some(&json!("x")), false)
        .unwrap();
}

#[test]
fn a_picture_shows_the_last_change() {
    let folder = project("picture");
    let mut editor = folder.open();
    let size = [640, 360];
    let first = editor.picture(&View::of(id(SCENE)), size).unwrap();
    assert_eq!((first.size, first.rgba.len()), (size, 640 * 360 * 4));
    assert_eq!(first.problems, Vec::<String>::new());
    assert_eq!(editor.picture(&View::of(id(SCENE)), size).unwrap(), first);
    editor
        .set(
            id(SAYS),
            "/data/lines/0/text",
            Some(&json!("Güle güle.")),
            false,
        )
        .unwrap();
    let second = editor.picture(&View::of(id(SCENE)), size).unwrap();
    // Only in the box of the line.
    let apart = |row: usize| {
        let row = row * 640 * 4..(row + 1) * 640 * 4;
        first.rgba[row.clone()] != second.rgba[row]
    };
    assert!((0..240).all(|row| !apart(row)));
    assert!((250..340).any(apart));
    undo(&mut editor).unwrap();
    assert_eq!(editor.picture(&View::of(id(SCENE)), size).unwrap(), first);
    assert!(matches!(
        editor.picture(&View::of(id(OBJECT)), size),
        Err(EditError::NotFound(_) | EditError::Picture(_))
    ));
}

#[test]
fn a_picture_shows_the_line_that_is_asked_for() {
    let folder = project("line");
    let mut editor = folder.open();
    let size = [640, 360];
    let mut view = View::of(id(SCENE));
    let first = editor.picture(&view, size).unwrap();
    view.line = Some(id("00000000-0000-7000-8000-0000000000c1"));
    assert_eq!(editor.picture(&view, size).unwrap(), first);
    view.line = Some(id("00000000-0000-7000-8000-0000000000c2"));
    let second = editor.picture(&view, size).unwrap();
    assert_ne!(second.rgba, first.rgba);
    // One that is not in this scene: it stays where it can be.
    view.line = Some(id(OTHER));
    assert!(editor.picture(&view, size).is_ok());
}

/// Options that lead to other scenes are seen like those that lead nowhere yet.
#[test]
fn a_picture_shows_every_option_wherever_it_leads() {
    const ASKS: &str = "00000000-0000-7000-8000-0000000000d1";
    let folder = project("options");
    let shot = |to: [Option<&str>; 2]| {
        let option = |at: usize| {
            let mut option = json!({"id": format!("00000000-0000-7000-8000-0000000000f{at}"),
                "content_id": format!("00000000-0000-7000-8000-0000000001f{at}"),
                "text": format!("Seçenek {at}")});
            if let Some(to) = to[at] {
                option["to"] = json!(to);
            }
            option
        };
        let mut scene: Json = serde_json::from_str(TEXT).unwrap();
        scene["objects"].as_array_mut().unwrap().push(json!({
            "id": "00000000-0000-7000-8000-0000000000d0", "name": "Seçim",
            "components": [{"id": ASKS, "type": "rowl.choice",
                "data": {"options": [option(0), option(1)]}}]}));
        folder.write(FILE, &scene.to_string());
        let mut view = View::of(id(SCENE));
        view.line = Some(id(ASKS));
        folder.open().picture(&view, [640, 360]).unwrap()
    };
    let free = shot([None, None]);
    assert!(shot([Some(OTHER), None]).rgba == free.rgba);
    assert!(shot([None, Some(OTHER)]).rgba == free.rgba);
    assert!(shot([Some(OTHER), Some(OTHER)]).rgba == free.rgba);
    // A scene that is not there cannot be reached in the game either.
    let gone = "00000000-0000-7000-8000-00000000dead";
    assert!(shot([Some(gone), None]).rgba != free.rgba);
    // Through a redirect it is.
    let redirects = json!({"format": "rowl.redirects/1", "redirects": {gone: OTHER}});
    folder.write("redirects.json", &redirects.to_string());
    assert!(shot([Some(gone), None]).rgba == free.rgba);
}

#[test]
fn a_picture_tells_where_the_objects_are_and_tries_other_places() {
    let folder = project("place");
    let mut editor = folder.open();
    let size = [640, 360];
    let mut view = View::of(id(SCENE));
    let first = editor.picture(&view, size).unwrap();
    let [box_of] = &*first.objects else {
        panic!("{:?}", first.objects);
    };
    assert_eq!((box_of.object, box_of.sized), (id(OBJECT), true));
    let corners = |shot: &rowl_stage::Shot| {
        let one = shot.objects[0];
        let far = [one.area.x + one.area.w, one.area.y + one.area.h];
        [[one.area.x, one.area.y], far].map(|at| one.shown.apply(at))
    };
    assert_eq!(corners(&first), [[80.0, 500.0], [1180.0, 680.0]]);
    let trial = |path: &str, value| Trial {
        id: id(PLACE),
        path: path.to_owned(),
        value,
    };
    view.set = vec![trial("/data/position", json!([80, 100]))];
    let moved = editor.picture(&view, size).unwrap();
    assert_eq!(corners(&moved), [[80.0, 100.0], [1180.0, 280.0]]);
    assert_ne!(moved.rgba, first.rgba);
    // Nothing of it stays, not even when it is refused half way.
    assert_eq!(folder.scene(), TEXT);
    view.set.push(trial("/data/nowhere/3", json!(1)));
    assert!(editor.picture(&view, size).is_err());
    assert_eq!(editor.picture(&View::of(id(SCENE)), size).unwrap(), first);
    assert_eq!(folder.scene(), TEXT);
}

/// One red pixel.
const RED: &[u8] =
    b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\
    \x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc\xf8\xcf\xc0\x00\x00\x03\x01\x01\x00\xc9\xfe\
    \x92\xef\x00\x00\x00\x00IEND\xaeB`\x82";

#[test]
fn a_picture_shows_any_moment_of_a_scene() {
    let folder = project("moment");
    let part = |id: u32, kind: &str, data: Json| json!({"id": format!("00000000-0000-7000-8000-0000000001{id:02x}"), "type": kind, "data": data});
    let object = |id: u32, name: &str, parts: Vec<Json>| json!({"id": format!("00000000-0000-7000-8000-0000000002{id:02x}"), "name": name, "components": parts});
    let keys = json!([{"at": 0, "value": 0}, {"at": 2, "value": 600}]);
    let tracks = json!([{"channel": "x", "keys": keys}]);
    let ball = object(
        1,
        "Top",
        vec![
            part(
                1,
                "rowl.transform",
                json!({"position": [0, 0], "size": [200, 200]}),
            ),
            part(2, "rowl.sprite", json!({"image": "asset:images/red.png"})),
            part(3, "rowl.animation", json!({"tracks": tracks})),
        ],
    );
    let fade = json!({"effect": "dissolve", "duration": 1});
    let scene = |id: &str, objects: Vec<Json>| json!({"format": "rowl.scene/1", "id": id, "title": "x", "chapter": CHAPTER, "objects": objects});
    let change = object(2, "Geçiş", vec![part(4, "rowl.transition", fade)]);
    folder.write(FILE, &scene(SCENE, vec![ball, change]).to_string());
    let wall = object(
        3,
        "Duvar",
        vec![
            part(
                5,
                "rowl.transform",
                json!({"position": [640, 360], "size": [640, 360]}),
            ),
            part(6, "rowl.sprite", json!({"image": "asset:images/red.png"})),
        ],
    );
    folder.write(
        "chapters/c/b.scene.json",
        &scene(OTHER, vec![wall]).to_string(),
    );
    fs::create_dir_all(folder.0.join("assets/images")).unwrap();
    fs::write(folder.0.join("assets/images/red.png"), RED).unwrap();
    let mut editor = folder.open();
    let size = [640, 360];
    // How red it is at a place of the game.
    let mut red = |at: Option<f32>, before: Option<&str>, [x, y]: [usize; 2]| {
        let view = View {
            at,
            before: before.map(id),
            ..View::of(id(SCENE))
        };
        let shot = editor.picture(&view, size).unwrap();
        assert_eq!(shot.problems, Vec::<String>::new());
        shot.rgba[(y / 2 * 640 + x / 2) * 4]
    };
    // At rest the animation is over.
    assert_eq!(
        (red(None, None, [700, 100]), red(None, None, [100, 100])),
        (255, 0)
    );
    for _ in 0..2 {
        // Any moment, in any order.
        assert_eq!(
            (
                red(Some(9.0), None, [700, 100]),
                red(Some(9.0), None, [100, 100])
            ),
            (255, 0)
        );
        assert_eq!(
            (
                red(Some(1.0), None, [400, 100]),
                red(Some(1.0), None, [250, 100])
            ),
            (255, 0)
        );
    }
    // It comes out of nothing, or out of the scene before.
    let wall = [900, 500];
    assert_eq!(
        (
            red(Some(0.0), None, wall),
            red(Some(0.0), Some(OTHER), wall)
        ),
        (0, 255)
    );
    assert!((50..205).contains(&red(Some(0.5), Some(OTHER), wall)));
    assert!((50..205).contains(&red(Some(0.5), None, [250, 100])));
    assert_eq!(red(Some(1.0), Some(OTHER), wall), 0);
    assert_eq!(red(None, Some(OTHER), wall), 0);
    assert_eq!(red(Some(-5.0), Some(OTHER), wall), 255);
    let gone = View {
        at: Some(0.0),
        before: Some(id(GAME)),
        ..View::of(id(SCENE))
    };
    assert!(editor.picture(&gone, size).is_err());
}

/// What stands under this name, wherever it is.
fn names(at: &Json, name: &str, into: &mut Vec<String>) {
    match at {
        Json::Object(all) => {
            for (key, value) in all {
                match value {
                    Json::String(text) if key == name => into.push(text.clone()),
                    _ => names(value, name, into),
                }
            }
        }
        Json::Array(all) => all.iter().for_each(|one| names(one, name, into)),
        _ => {}
    }
}

#[test]
fn what_is_in_a_scene_stands_behind_a_style_and_every_line_is_found() {
    let folder = project("behind");
    fs::create_dir_all(folder.0.join("assets/images")).unwrap();
    fs::write(folder.0.join("assets/images/red.png"), RED).unwrap();
    let mut editor = folder.open();
    let mut run = |command: Json| {
        let done = editor.run(serde_json::from_value(command).unwrap());
        let made = done.unwrap()["made"][0].clone();
        made.as_str().unwrap_or_default().to_owned()
    };
    let style = run(json!({"do": "add_file", "kind": "style", "name": "Kutu"}));
    let scene = run(json!({"do": "add_scene", "title": "Duvar", "objects": [
        {"id": Id::new_v7().to_string(), "name": "Duvar", "components": [
            {"id": Id::new_v7().to_string(), "type": "rowl.transform",
                "data": {"position": [0, 0], "size": [1280, 720]}},
            {"id": Id::new_v7().to_string(), "type": "rowl.sprite",
                "data": {"image": "asset:images/red.png"}},
            {"id": Id::new_v7().to_string(), "type": "rowl.dialogue", "data": {"lines": [
                {"content_id": Id::new_v7().to_string(), "text": "Bir."},
                {"content_id": Id::new_v7().to_string(), "text": "Bambaşka bir satır."}]}},
            {"id": Id::new_v7().to_string(), "type": "rowl.choice",
                "data": {"options": [{"text": "Git"}]}}]}]}));
    let look = json!({"style": style, "scene": scene, "text": "Merhaba."});
    let shot = editor.style(&serde_json::from_value(look).unwrap(), [640, 360]);
    assert_eq!(shot.unwrap().rgba[..3], [255, 0, 0]);
    let all = ask(&mut editor, json!({"ask": "file", "target": scene})).unwrap();
    let mut lines = Vec::new();
    names(&all, "content_id", &mut lines);
    let mut at = |line: Id| {
        let view = View {
            line: Some(line),
            ..View::of(id(&scene))
        };
        editor.picture(&view, [640, 360]).unwrap().rgba
    };
    let [first, second] = [&lines[0], &lines[1]].map(|line| at(id(line)));
    assert!(first != second);
    // It ends where the player has to choose.
    assert!(second != at(Id::new_v7()));
}

#[test]
fn a_scene_is_seen_in_every_language() {
    let folder = project("tongues");
    let mut editor = folder.open();
    let run = |editor: &mut Editor, command: Json| {
        editor
            .run(serde_json::from_value(command).unwrap())
            .unwrap();
    };
    for language in ["tr", "de"] {
        run(
            &mut editor,
            json!({"do": "add_language", "language": language}),
        );
    }
    let size = [640, 360];
    let seen = |editor: &mut Editor, language: Option<&str>| {
        let language = language.map(str::to_owned);
        let view = View {
            language: language.clone(),
            ..View::of(id(SCENE))
        };
        let picture = editor.picture(&view, size).unwrap().rgba;
        let look = json!({"screen": "title", "language": language});
        let look = serde_json::from_value(look).unwrap();
        (picture, editor.screen(&look, size).unwrap().values)
    };
    let own = seen(&mut editor, None);
    assert!(
        own.0 == seen(&mut editor, Some("de")).0,
        "nothing is translated yet"
    );
    let rows = json!({"ask": "translations", "language": "de"});
    let rows = editor.ask(serde_json::from_value(rows).unwrap()).unwrap();
    let mut rows = rows.as_array().unwrap().iter();
    let line = rows.find(|row| row["kind"] == "line").unwrap()["id"].clone();
    run(
        &mut editor,
        json!({"do": "translate", "language": "de", "texts": [
            {"id": line, "text": "Etwas ganz anderes."}, {"id": "word:start", "text": "Los"}]}),
    );
    // Players cannot choose it yet.
    run(
        &mut editor,
        json!({"do": "set", "target": GAME, "path": "/languages", "value": ["tr"]}),
    );
    assert!(
        own.0 == seen(&mut editor, None).0,
        "the author still sees the own words"
    );
    let german = seen(&mut editor, Some("de"));
    assert!(own.0 != german.0);
    assert_eq!(german.1["word_start"], Value::Text("Los".to_owned()));
    assert_eq!(german.1["language"], Value::Text("de".to_owned()));
    assert_eq!(own.1["word_start"], Value::Text("Yeni oyun".to_owned()));

    // So is the scene behind a screen, and the one that a scene comes out of.
    let look = json!({"screen": "talk", "scene": SCENE, "language": "de"});
    let look = serde_json::from_value(look).unwrap();
    let values = editor.screen(&look, size).unwrap().values;
    assert_eq!(values["language"], Value::Text("de".to_owned()));
    let fade = json!([{"type": "rowl.transition", "data": {"effect": "dissolve", "duration": 1}}]);
    run(
        &mut editor,
        json!({"do": "add_object", "scene": SCENE, "name": "Geçiş", "components": fade}),
    );
    let mut first = |language: Option<&str>| {
        let view = View {
            at: Some(0.0),
            before: Some(id(SCENE)),
            language: language.map(str::to_owned),
            ..View::of(id(SCENE))
        };
        editor.picture(&view, size).unwrap().rgba
    };
    assert!(first(None) != first(Some("de")));
}

#[test]
fn a_folder_without_a_project_is_told() {
    let folder = project("none");
    fs::remove_file(folder.0.join("project.rowl.json")).unwrap();
    let told = Editor::open(&folder.0);
    assert!(matches!(told, Err(EditError::Project(_))), "{told:?}");
    assert!(Editor::open(&folder.0.join("nowhere")).is_err());
}

#[test]
fn every_file_with_an_id_can_be_changed() {
    let folder = project("kinds");
    let files = [
        ("project.rowl.json", GAME, None),
        ("chapters/c/chapter.json", CHAPTER, None),
        (
            "characters/a.character.json",
            OBJECT,
            Some("rowl.character/1"),
        ),
        ("styles/a.style.json", SAYS, Some("rowl.style/1")),
        ("ui/a.screen.json", PLACE, Some("rowl.screen/1")),
    ];
    // Nothing else has these ids then.
    fs::remove_file(folder.0.join(FILE)).unwrap();
    for (path, own, format) in files {
        if let Some(format) = format {
            let text = json!({"format": format, "id": own, "name": "Bir"});
            folder.write(path, &text.to_string());
        }
    }
    let mut editor = folder.open();
    for (path, own, _) in files {
        let name = match own == CHAPTER {
            true => "/title",
            false => "/name",
        };
        editor
            .set(id(own), name, Some(&json!("Yeni")), false)
            .unwrap();
        let text = fs::read_to_string(folder.0.join(path)).unwrap();
        assert!(text.contains("\"Yeni\""), "{path}: {text}");
    }
}

#[test]
fn a_component_may_have_a_value_that_is_called_id() {
    let folder = project("called-id");
    let mut editor = folder.open();
    let own = "00000000-0000-7000-8000-0000000000d9";
    let line = json!({"content_id": own, "text": "Yeni.", "id": 5});
    editor
        .set(id(SAYS), "/data/lines/2", Some(&line), false)
        .unwrap();
    let done = editor.set(id(SAYS), "/data/lines/2/id", Some(&json!(6)), false);
    assert!(done.is_ok(), "{done:?}");
}

#[test]
fn mistakes_have_words() {
    let folder = project("words");
    let mut editor = folder.open();
    let nothing = undo(&mut editor).unwrap_err();
    assert_eq!(nothing.to_string(), "there is nothing to undo or redo");
    assert_eq!(
        format!("{editor:?}"),
        "Editor { files: 4, history: History { entries: 0, undo: 0, redo: 0, .. }, .. }"
    );
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_not_taken_for_a_missing_one() {
    let folder = project("unreadable");
    let mut editor = folder.open();
    let path = folder.0.join(FILE);
    let forbidden = std::os::unix::fs::PermissionsExt::from_mode(0o0);
    fs::set_permissions(&path, forbidden).unwrap();
    let done = editor.set(id(SCENE), "/title", Some(&json!("Yeni")), false);
    assert!(matches!(done, Err(EditError::File(_))), "{done:?}");
}

#[test]
fn screens_are_seen_and_taken_over() {
    let folder = project("screens");
    let mut editor = folder.open();
    let all = ask(&mut editor, json!({"ask": "screens"})).unwrap();
    let all = all.as_array().unwrap().clone();
    let of = |all: &[Json], name: &str| {
        all.iter()
            .find(|one| one["name"] == name)
            .cloned()
            .unwrap_or_default()
    };
    assert!(
        all.iter()
            .all(|one| one["ready"] == true && one["id"].is_null())
    );
    let look = |json: Json| -> ScreenLook { serde_json::from_value(json).unwrap() };
    let size = [640, 360];
    // Every one can be seen before anybody takes it, with and without a scene behind it.
    for name in all.iter().map(|one| one["name"].as_str().unwrap()) {
        for scene in [None, Some(SCENE)] {
            let seen = editor.screen(&look(json!({"screen": name, "scene": scene})), size);
            let seen = seen.unwrap();
            assert_eq!(seen.shot.problems, Vec::<String>::new(), "{name}");
            assert!(!seen.parts.is_empty(), "{name}");
        }
    }
    assert!(
        editor
            .screen(&look(json!({"screen": "none"})), size)
            .is_err()
    );
    assert!(ask(&mut editor, json!({"ask": "ready_screen", "name": "none"})).is_err());

    // What is said is there once, in this screen and not in the usual box as well.
    let talk = |more: Json| {
        let mut own = json!({"screen": "talk", "scene": SCENE});
        own.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        look(own)
    };
    let said = editor.screen(&talk(json!({})), size).unwrap();
    let words = |value: &Value| match value {
        Value::Map(rich) => rich["markup"].clone(),
        other => other.clone(),
    };
    assert_eq!(
        words(&said.values["text"]),
        Value::Text("Merhaba.".to_owned())
    );
    assert_eq!(
        words(&said.values["speaker"]),
        Value::Text("Ayşe".to_owned())
    );
    let second = talk(json!({"line": "00000000-0000-7000-8000-0000000000c2"}));
    let second = editor.screen(&second, size).unwrap();
    assert_eq!(
        words(&second.values["text"]),
        Value::Text("İyi misin?".to_owned())
    );
    let nobody = json!({"screen": "talk", "usual": {"text": "Ne dersin?", "has_line": true}});
    let nobody = editor.screen(&look(nobody), size).unwrap();
    assert_eq!(
        words(&nobody.values["text"]),
        Value::Text("Ne dersin?".to_owned())
    );
    let hidden = talk(json!({"values": {"has_line": false}}));
    let hidden = editor.screen(&hidden, size).unwrap();
    let dark = hidden.shot.rgba.chunks(4);
    assert!(dark.clone().all(|pixel| pixel[..3] == [0, 0, 0]));
    let options = json!([{"text": "Git", "open": true, "option": 0}, {"text": "Kal"}]);
    let asks = json!({"has_options": true, "options": options, "text": "Ne dersin?"});
    let asks = editor.screen(&talk(json!({"usual": asks})), size).unwrap();
    assert_eq!(
        words(&asks.values["text"]),
        Value::Text("Merhaba.".to_owned())
    );
    let option = asks.parts.iter().find(|part| part.rows == [1]).unwrap();
    // In the pixels of the game, not in those of this picture.
    assert!((option.area[0] - 360.0 * 1280.0 / 1920.0 * 1.888_889).abs() < 2.0);
    let chosen = json!({"usual": {"has_options": true, "options": [{"open": true, "option": 0}]},
        "chosen": [option.part, [0]]});
    let chosen = editor.screen(&talk(chosen), size).unwrap();
    assert_ne!(chosen.shot.rgba, asks.shot.rgba);
    // However many there are, none lies over what is said, and those that do not fit are scrolled to.
    let many: Vec<Json> = (0..20).map(|at| json!({"option": at})).collect();
    let many = json!({"usual": {"has_options": true, "options": many}});
    let many = editor.screen(&talk(many), size).unwrap();
    let options = many.parts.iter().filter(|part| part.part == option.part);
    let options: Vec<_> = options.collect();
    assert_eq!(options.len(), 20);
    let steps = 720.0 / 1080.0;
    assert!((options[0].area[1] - 40.0 * steps).abs() < 1.0);
    assert!((options[1].area[1] - options[0].area[1] - 80.0 * steps).abs() < 1.0);
    let seen = options.iter().filter(|one| one.seen[3] > 0.0);
    let lowest = seen.map(|one| one.seen[1] + one.seen[3]);
    let lowest = lowest.fold(0.0, f32::max);
    assert!((lowest - 744.0 * steps).abs() < 1.0, "{lowest}");
    assert!(options[19].seen[3] <= 0.0);

    // Slots that nobody has written look as if somebody had.
    let slot = json!({"empty": false, "scene": "Liman", "time": "bugün"});
    let saves = json!({"screen": "saves", "usual": {"slots": [slot]}});
    let saves = editor.screen(&look(saves), size).unwrap();
    let Value::List(slots) = &saves.values["slots"] else {
        panic!("{:?}", saves.values["slots"]);
    };
    let empty = |at: usize| match &slots[at] {
        Value::Map(slot) => slot["empty"].clone(),
        other => other.clone(),
    };
    assert_eq!(
        (empty(0), empty(1)),
        (Value::Bool(false), Value::Bool(true))
    );

    // The author takes one, and it has ids of its own.
    let run = |editor: &mut Editor, command: Json| {
        editor
            .run(serde_json::from_value(command).unwrap())
            .unwrap()
    };
    let made = run(
        &mut editor,
        json!({"do": "add_screen", "name": "pause", "like": "pause"}),
    );
    let made = made["made"][0].as_str().unwrap().to_owned();
    let all = ask(&mut editor, json!({"ask": "screens"})).unwrap();
    let pause = of(all.as_array().unwrap(), "pause");
    assert_eq!(
        (&pause["id"], &pause["ready"]),
        (&json!(made), &json!(true))
    );
    let ready = ask(&mut editor, json!({"ask": "ready_screen", "name": "pause"})).unwrap();
    let own = ask(&mut editor, json!({"ask": "file", "target": made})).unwrap();
    assert_ne!(own["root"]["id"], ready["root"]["id"]);
    assert_eq!(own["root"]["look"], ready["root"]["look"]);
    let before = editor
        .screen(&look(json!({"screen": "pause"})), size)
        .unwrap();
    let same = editor.screen(&look(json!({"screen": made})), size).unwrap();
    assert_eq!(before.shot.rgba, same.shot.rgba);
    // A value that is only tried is seen and is gone again.
    let trial = json!({"id": own["root"]["id"], "path": "/look/background", "value": "#ff0000"});
    let red = look(json!({"screen": made, "set": [trial]}));
    assert_ne!(editor.screen(&red, size).unwrap().shot.rgba, same.shot.rgba);
    let again = editor.screen(&look(json!({"screen": made})), size).unwrap();
    assert_eq!(again.shot.rgba, same.shot.rgba);

    // One of the project can be the beginning of another one, and one may be empty.
    let copy = json!({"do": "add_screen", "name": "Harita", "like": made});
    let copy = run(&mut editor, copy)["made"][0].clone();
    run(&mut editor, json!({"do": "add_screen", "name": "Boş"}));
    let all = ask(&mut editor, json!({"ask": "screens"})).unwrap();
    let all = all.as_array().unwrap();
    assert_eq!(of(all, "Harita")["id"], copy);
    assert_eq!(of(all, "Harita")["ready"], false);
    assert_eq!(of(all, "Boş")["path"], "ui/bos.screen.json");
    let nothing = json!({"do": "set", "target": GAME, "path": "/screens/title", "value": null});
    run(&mut editor, nothing);
    let all = ask(&mut editor, json!({"ask": "screens"})).unwrap();
    assert_eq!(of(all.as_array().unwrap(), "title")["gone"], true);
    // Lines are shown by the one that is chosen for them, and by no other.
    let rgba = |editor: &mut Editor, screen: &Json| {
        let look = look(json!({"screen": screen, "scene": SCENE}));
        editor.screen(&look, size).unwrap().shot.rgba
    };
    let ready = rgba(&mut editor, &json!("talk"));
    let add = json!({"do": "add_screen", "name": "talk", "like": "talk"});
    let own = run(&mut editor, add)["made"][0].clone();
    let other = json!({"do": "add_screen", "name": "Mektup", "like": "talk"});
    let other = run(&mut editor, other)["made"][0].clone();
    assert_eq!(rgba(&mut editor, &own), ready);
    assert_ne!(rgba(&mut editor, &other), ready);
    let choose = json!({"do": "set", "target": GAME, "path": "/screens/talk", "value": other});
    run(&mut editor, choose);
    let all = ask(&mut editor, json!({"ask": "screens"})).unwrap();
    let all = all.as_array().unwrap();
    assert_eq!(of(all, "talk")["id"], other);
    assert!(
        all.iter()
            .any(|one| one["id"] == own && one["ready"] == false)
    );
    assert_eq!(rgba(&mut editor, &other), ready);
    assert_ne!(rgba(&mut editor, &own), ready);

    for wrong in [SCENE, "none"] {
        let wrong = json!({"do": "add_screen", "name": "x", "like": wrong});
        assert!(editor.run(serde_json::from_value(wrong).unwrap()).is_err());
    }
    let parts = ask(&mut editor, json!({"ask": "screen_parts"})).unwrap();
    assert!(parts["groups"].is_array() && parts["actions"].is_array());
}

#[test]
fn a_style_is_seen_over_a_scene() {
    let folder = project("style");
    let mut editor = folder.open();
    let mut run = |command: Json| {
        let done = editor.run(serde_json::from_value(command).unwrap());
        done.unwrap()["made"][0]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    let style = run(json!({"do": "add_file", "kind": "style", "name": "Kutu",
        "data": {"box_color": "#ff0000", "box_opacity": 1.0,
            "option": {"background_color": "#00ff00", "hover_color": "#0000ff"}}}));
    run(json!({"do": "add_variable", "name": "gold", "type": "int", "default": 7}));
    let mut shot = |more: Json| {
        let mut look = json!({"style": style, "text": "Merhaba.", "options": ["Git", "Kal"]});
        look.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let look: StyleLook = serde_json::from_value(look).unwrap();
        editor.style(&look, [640, 360])
    };
    let count = |shot: &Shot, color: [u8; 3]| {
        let pixels = shot.rgba.chunks(4);
        pixels.filter(|pixel| pixel[..3] == color).count()
    };
    let (red, green, blue) = ([255, 0, 0], [0, 255, 0], [0, 0, 255]);
    let both = shot(json!({})).unwrap();
    assert_eq!(both.problems, Vec::<String>::new());
    assert!(count(&both, red) > 20_000);
    let one = count(&both, green) / 2;
    assert!(one > 2_000);
    assert_eq!(count(&both, blue), 0);
    let touched = shot(json!({"touches": true})).unwrap();
    assert!(count(&touched, blue).abs_diff(one) < 100);
    // Nothing of that stays, and a scene behind it says nothing of its own.
    let again = shot(json!({"scene": SCENE})).unwrap();
    assert_eq!(again.rgba, both.rgba);
    let alone = shot(json!({"options": []})).unwrap();
    assert_eq!(count(&alone, green), 0);
    let trial = json!({"id": style, "path": "/box_color", "value": "#0000ff"});
    let tried = shot(json!({"set": [trial], "options": []})).unwrap();
    assert_eq!(
        (count(&tried, red), count(&tried, blue)),
        (0, count(&alone, red))
    );
    let named = shot(json!({"speaker": "Ayşe"})).unwrap();
    assert_ne!(named.rgba, both.rgba);
    for wrong in [SCENE, "00000000-0000-7000-8000-0000000000ff"] {
        assert!(matches!(
            shot(json!({"style": wrong})),
            Err(EditError::NotFound(_))
        ));
    }

    // A screen can show what the story counts.
    let look = json!({"screen": "talk", "scene": SCENE});
    let screen = editor.screen(&serde_json::from_value(look).unwrap(), [64, 36]);
    assert_eq!(screen.unwrap().values["var_gold"], Value::Int(7));
    let parts = ask(&mut editor, json!({"ask": "style_parts"})).unwrap();
    assert!(parts["groups"].is_array());
}
