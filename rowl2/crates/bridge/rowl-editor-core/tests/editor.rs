//! A project folder is opened and changed as the editor does it.
#![deny(unsafe_code)]

use std::fs;
use std::path::PathBuf;

use rowl_editor_core::{Command, EditError, Editor, Trial, View};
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
        "path": "chapters/c/chapter.json"}])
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
