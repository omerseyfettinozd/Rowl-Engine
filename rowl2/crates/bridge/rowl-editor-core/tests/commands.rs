//! What an author can do to a project, each as one step.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rowl_editor_core::{EditError, Editor};
use rowl_util::Id;
use serde_json::{Value as Json, json};

struct Book {
    folder: PathBuf,
    editor: Editor,
}

impl Drop for Book {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn all_files(folder: &Path, files: &mut BTreeMap<String, String>, start: &Path) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.strip_prefix(start).unwrap().to_str().unwrap();
        if name == ".rowl" {
            continue;
        }
        match path.is_dir() {
            true => all_files(&path, files, start),
            false => {
                let bytes = fs::read(&path).unwrap();
                let text = String::from_utf8_lossy(&bytes).into_owned();
                files.insert(name.to_owned(), text);
            }
        }
    }
}

impl Book {
    /// A project without anything in it.
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("rowl-book-{}", Id::new_v7()));
        fs::create_dir_all(&folder).unwrap();
        let project = json!({"format": "rowl.project/1", "id": Id::new_v7().to_string(),
            "name": "Kitap", "version": "1", "start_scene": null,
            "resolution": [1280, 720], "revision": 0});
        fs::write(folder.join("project.rowl.json"), project.to_string()).unwrap();
        let editor = Editor::open(&folder).unwrap();
        Self { folder, editor }
    }

    fn try_run(&mut self, command: Json) -> Result<Json, EditError> {
        self.editor.run(serde_json::from_value(command).unwrap())
    }

    /// The id of the first thing that is new.
    #[track_caller]
    fn run(&mut self, command: Json) -> String {
        let done = self.try_run(command).unwrap();
        done["made"][0].as_str().unwrap_or_default().to_owned()
    }

    #[track_caller]
    fn ask(&mut self, question: Json) -> Json {
        let question = serde_json::from_value(question).unwrap();
        self.editor.ask(question).unwrap()
    }

    fn at(&mut self, target: &str) -> Json {
        self.ask(json!({"ask": "file", "target": target}))
    }

    fn files(&self) -> BTreeMap<String, String> {
        let mut files = BTreeMap::new();
        all_files(&self.folder, &mut files, &self.folder);
        files
    }

    fn write(&mut self, path: &str, value: &Json) {
        let path = self.folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value.to_string()).unwrap();
        self.editor.refresh().unwrap();
    }

    fn component(&mut self, scene: &str, object: usize, name: &str) -> String {
        let scene = self.ask(json!({"ask": "scene", "id": scene}));
        let own = scene["objects"][object]["components"].as_array().unwrap();
        let found = own.iter().find(|own| own["type"] == name).unwrap();
        found["id"].as_str().unwrap().to_owned()
    }

    /// Nothing is wrong, and every step leads back and forth.
    #[track_caller]
    fn check(&mut self) {
        let wrong = self.ask(json!({"ask": "problems"}));
        let wrong = wrong.as_array().unwrap().iter();
        // Scenes that are new have no way to them yet, and nobody has translated what is new.
        let open = ["editor.never_seen", "editor.untranslated"];
        let mut wrong = wrong.filter(|one| !open.contains(&one["code"].as_str().unwrap()));
        assert_eq!(wrong.next(), None);
        self.check_steps();
    }

    #[track_caller]
    fn check_steps(&mut self) {
        let now = self.files();
        let [steps, _] = self.editor.steps();
        for _ in 0..steps {
            self.try_run(json!({"do": "undo"})).unwrap();
        }
        let old = self.files();
        assert_eq!(old.keys().next_back().unwrap(), "project.rowl.json");
        for _ in 0..steps {
            self.try_run(json!({"do": "redo"})).unwrap();
        }
        assert_eq!(self.files(), now);
        // What is kept in memory is what is on the disk.
        assert!(!self.editor.refresh().unwrap());
    }
}

/// A chapter with two scenes; the first leads to the second and has a line and a choice.
fn story() -> (Book, String, String, String) {
    let mut book = Book::new();
    let chapter = book.run(json!({"do": "add_chapter", "title": "Bölüm 1"}));
    let one = book.run(json!({"do": "add_scene", "title": "Bahçe", "place": [10, 20.5]}));
    let two = book.run(json!({"do": "add_scene", "title": "Ev", "after": one}));
    book.run(
        json!({"do": "add_object", "scene": one, "name": "Kutu", "components": [
        {"type": "rowl.dialogue", "data": {"speaker": "Ayşe", "lines": [{"text": "Selam."}]}},
        {"type": "rowl.choice", "data": {"options": [{"text": "Eve", "to": two}]}}]}),
    );
    (book, chapter, one, two)
}

fn title(book: &mut Book, id: &str) -> Json {
    book.at(id)["title"].clone()
}

#[test]
fn a_story_begins_with_nothing() {
    let (mut book, chapter, one, two) = story();
    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(outline["project"]["start_scene"], one);
    assert_eq!(book.at(&chapter)["start_scene"], one);
    let names: Vec<String> = book.files().into_keys().collect();
    let expected = [
        ".rowl-editor/layout.json",
        "chapters/bolum-1/bahce.scene.json",
        "chapters/bolum-1/chapter.json",
        "chapters/bolum-1/ev.scene.json",
        "project.rowl.json",
    ];
    assert_eq!(names, expected);
    assert_eq!(book.at(&one)["flow"]["next"][0]["to"], two);
    let canvas = book.at("file:.rowl-editor/layout.json");
    assert_eq!(canvas["scenes"][&one], json!({"x": 10.0, "y": 20.5}));
    // Every line and every option can be translated from the beginning.
    let says = book.component(&one, 0, "rowl.dialogue");
    let line = book.at(&says)["data"]["lines"][0].clone();
    assert!(line["content_id"].as_str().unwrap().parse::<Id>().is_ok());
    let asks = book.component(&one, 0, "rowl.choice");
    let option = book.at(&asks)["data"]["options"][0].clone();
    assert!(option["content_id"].as_str().unwrap().parse::<Id>().is_ok());
    book.check();
}

#[test]
fn texts_that_players_would_not_see_as_they_are_meant_are_told() {
    let (mut book, _, one, _) = story();
    let says = book.component(&one, 0, "rowl.dialogue");
    let asks = book.component(&one, 0, "rowl.choice");
    let wrong = |book: &mut Book| book.ask(json!({"ask": "text_problems"}));
    assert_eq!(wrong(&mut book), json!([]));
    let line = "<wave>Deniz</wave> {altin} 漢";
    for (target, path, text) in [
        (&says, "/data/lines/0/text", line),
        (&asks, "/data/options/0/text", "<b>Eve"),
        (&one, "/title", "<b>"),
    ] {
        book.run(json!({"do": "set", "target": target, "path": path, "value": text}));
    }
    let all = wrong(&mut book);
    let all = all.as_array().unwrap();
    let told: Vec<_> = (all.iter())
        .map(|one| (one["code"].as_str().unwrap(), one["what"].as_str().unwrap()))
        .collect();
    let expected = [
        ("editor.tag_value", "<wave>"),
        ("editor.tag_stray", "</wave>"),
        ("editor.text_variable", "{altin}"),
        ("editor.tag_unclosed", "<b>"),
        ("editor.letters", "漢"),
    ];
    assert_eq!(told, expected);
    for one_of_them in all {
        assert_eq!(one_of_them["scene"], one, "{one_of_them}");
        assert_eq!(one_of_them["severity"], "warn");
        assert_eq!(one_of_them["language"], Json::Null);
    }
    // Every one is brought to its line or its option.
    let place = |at: usize| (&all[at]["about"], &all[at]["at"]);
    assert_eq!(place(0), (&json!(says), &json!("/data/lines/0")));
    assert_eq!(place(3), (&json!(asks), &json!("/data/options/0")));
    // The same mistake in another text is another one.
    book.run(
        json!({"do": "set", "target": asks, "path": "/data/options/0/text",
        "value": "Eve {altin}"}),
    );
    let again = wrong(&mut book);
    let again = again.as_array().unwrap().iter();
    let count = again.filter(|one| one["code"] == "editor.text_variable");
    assert_eq!(count.count(), 2);
    book.run(json!({"do": "undo"}));
    // Titles are for authors, and what is right again is not told any more.
    book.run(
        json!({"do": "set", "target": says, "path": "/data/lines/0/text",
        "value": "<wave speed=2 amplitude=6>Deniz</wave>"}),
    );
    assert_eq!(wrong(&mut book).as_array().unwrap().len(), 1);
}

#[test]
fn a_mistake_in_a_translation_is_told_with_its_language() {
    let (mut book, _, one, _) = story();
    book.run(
        json!({"do": "set", "target": "file:project.rowl.json", "path": "/languages",
        "value": ["tr"]}),
    );
    book.run(json!({"do": "add_language", "language": "de"}));
    let says = book.component(&one, 0, "rowl.dialogue");
    let line = book.at(&says)["data"]["lines"][0]["content_id"].clone();
    book.run(json!({"do": "translate", "language": "de",
        "texts": [{"id": line, "text": "<b>Hallo."}]}));
    let set = json!({"do": "set", "target": says, "path": "/data/lines/0/text",
        "value": "{altin}"});
    book.run(set);
    let all = book.ask(json!({"ask": "text_problems"}));
    let told: Vec<_> = (all.as_array().unwrap().iter())
        .map(|one| (one["code"].as_str().unwrap(), one["language"].as_str()))
        .collect();
    let expected = [
        ("editor.text_variable", None),
        ("editor.tag_unclosed", Some("de")),
    ];
    assert_eq!(told, expected, "{all:#}");
}

#[test]
fn templates_stay_and_are_not_the_story() {
    const LAYOUT: &str = ".rowl-editor/layout.json";
    let (mut book, _, one, two) = story();
    book.run(json!({"do": "add_variable", "type": "int", "name": "altin"}));
    let says = book.component(&one, 0, "rowl.dialogue");
    let line = json!({"do": "set", "target": says, "path": "/data/lines/0/text",
        "value": "Kedi {altin}"});
    book.run(line);
    let what = book.ask(json!({"ask": "copy", "ids": [one]}));
    let kept = json!([{"id": Id::new_v7().to_string(), "name": "Kedi", "what": what}]);
    book.run(
        json!({"do": "set", "target": format!("file:{LAYOUT}"), "path": "/templates",
        "value": kept}),
    );
    let layout = format!("file:{LAYOUT}");
    let found = book.ask(json!({"ask": "search", "text": "kedi", "count": 9}));
    assert_eq!(found["total"], 1);
    // What is written on the canvas itself is found.
    book.run(
        json!({"do": "set", "target": format!("file:{LAYOUT}"), "path": "/groups",
        "value": [{"title": "Liman"}]}),
    );
    let found = book.ask(json!({"ask": "search", "text": "liman", "count": 9}));
    assert_eq!(found["total"], 1);
    // What it was made of goes, and it stays whole.
    let before = book.at(&layout)["templates"].clone();
    book.run(json!({"do": "remove", "ids": [one]}));
    assert_eq!(book.at(&layout)["templates"], before);
    book.run(json!({"do": "undo"}));
    // A variable is called in it as it is everywhere.
    let variable = book.at("file:variables.json")["variables"][0]["id"].clone();
    book.run(json!({"do": "rename_variable", "id": variable, "to": "para"}));
    let now = book.at(&layout)["templates"].to_string();
    assert!(
        now.contains("Kedi {para}") && !now.contains("altin"),
        "{now}"
    );
    let what = book.at(&layout)["templates"][0]["what"].clone();
    let new = book.run(json!({"do": "paste", "what": what, "into": two}));
    let says = book.component(&new, 0, "rowl.dialogue");
    let line = &book.at(&says)["data"]["lines"][0];
    assert_eq!(line["text"], "Kedi {para}");
    book.check();
}

#[test]
fn a_story_without_a_chapter_has_no_scene() {
    let mut book = Book::new();
    let none = book.try_run(json!({"do": "add_scene", "title": "x"}));
    assert!(matches!(none, Err(EditError::Invalid(_))), "{none:?}");
    assert_eq!(book.files().len(), 1);
    assert_eq!(book.editor.steps(), [0, 0]);
}

#[test]
fn names_of_files_are_never_taken_twice() {
    let (mut book, chapter, ..) = story();
    book.run(json!({"do": "add_scene", "title": "Ev", "chapter": chapter}));
    book.run(json!({"do": "add_chapter", "title": "Bölüm 1"}));
    book.run(json!({"do": "add_scene", "title": "漢"}));
    let files = book.files();
    for name in [
        "chapters/bolum-1/ev-2.scene.json",
        "chapters/bolum-1-2/chapter.json",
        "chapters/bolum-1/untitled.scene.json",
    ] {
        assert!(files.contains_key(name), "{name}: {:?}", files.keys());
    }
    book.check();
}

#[test]
fn components_bring_those_that_they_need() {
    let (mut book, _, one, _) = story();
    let types = book.ask(json!({"ask": "types"}));
    let types = types.as_array().unwrap();
    let needs = |own: &&Json| !own["requires"].as_array().unwrap().is_empty();
    let needy = types.iter().find(needs).unwrap().clone();
    let need = needy["requires"][0].as_str().unwrap();
    let object = book.run(json!({"do": "add_object", "scene": one, "name": "Yeni"}));
    let kind = json!({"type": needy["type"]});
    let own = book.run(json!({"do": "add_component", "object": object, "component": kind}));
    assert_eq!(book.at(&own)["type"], needy["type"]);
    let there = book.at(&object)["components"].clone();
    let there: Vec<&str> = there
        .as_array()
        .unwrap()
        .iter()
        .map(|own| own["type"].as_str().unwrap())
        .collect();
    assert_eq!(*there.last().unwrap(), needy["type"]);
    assert!(there.contains(&need), "{there:?}");
    let twice = book.try_run(json!({"do": "add_component", "object": object, "component": kind}));
    assert!(matches!(twice, Err(EditError::Invalid(_))));
    let unknown = json!({"type": "rowl.nothing"});
    let unknown =
        book.try_run(json!({"do": "add_component", "object": object, "component": unknown}));
    assert!(matches!(unknown, Err(EditError::NotFound(_))));
    book.check();
}

#[test]
fn values_and_items_of_lists() {
    let (mut book, _, one, _) = story();
    let says = book.component(&one, 0, "rowl.dialogue");
    let insert = |at: Json, text: &str| {
        json!({"do": "insert", "target": says, "path": "/data/lines",
            "value": {"text": text}, "at": at})
    };
    book.run(insert(Json::Null, "Son."));
    book.run(insert(json!(1), "Orta."));
    let reorder = json!({"do": "reorder", "target": says, "path": "/data/lines",
        "from": 2, "to": 0});
    book.run(reorder);
    book.run(json!({"do": "unset", "target": says, "path": "/data/lines/2"}));
    let lines = book.at(&says)["data"]["lines"].clone();
    let lines = lines.as_array().unwrap();
    let texts: Vec<&str> = lines
        .iter()
        .map(|line| line["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["Son.", "Selam."]);
    assert!(lines.iter().all(|line| line["content_id"].is_string()));
    // A whole list gets ids too, but nothing that was not touched.
    let value = json!([{"text": "a"}, {"text": "b"}]);
    book.run(json!({"do": "set", "target": says, "path": "/data/lines", "value": value}));
    let lines = book.at(&says)["data"]["lines"].clone();
    assert!(lines[1]["content_id"].is_string());
    book.check();
}

#[test]
fn files_that_are_not_there_yet_are_made() {
    let (mut book, _, one, _) = story();
    assert_eq!(book.at("file:variables.json"), Json::Null);
    let coin = json!({"id": Id::new_v7().to_string(), "name": "coin", "type": "int", "default": 3});
    book.run(
        json!({"do": "insert", "target": "file:variables.json", "path": "/variables",
        "value": coin}),
    );
    assert_eq!(
        book.at("file:variables.json")["variables"][0]["name"],
        "coin"
    );
    let own = coin["id"].as_str().unwrap();
    book.run(json!({"do": "set", "target": own, "path": "/default", "value": 4}));
    assert_eq!(book.at(own)["default"], 4);
    let says = book.component(&one, 0, "rowl.dialogue");
    let line = book.at(&says)["data"]["lines"][0]["content_id"].clone();
    let path = format!("/entries/{}", line.as_str().unwrap());
    book.run(
        json!({"do": "set", "target": "file:locales/en.json", "path": path,
        "value": {"text": "Hi."}}),
    );
    assert_eq!(book.at("file:locales/en.json")["locale"], "en");
    for (target, path) in [
        ("file:notes.txt", "/a"),
        ("file:locales/en.json", "/format"),
    ] {
        let done = book.try_run(json!({"do": "set", "target": target, "path": path, "value": 1}));
        assert!(done.is_err(), "{target}");
    }
    book.check();
}

#[test]
fn what_goes_away_leaves_nothing_behind() {
    let (mut book, chapter, one, two) = story();
    book.run(
        json!({"do": "set", "target": "file:.rowl-editor/layout.json", "path": "/groups",
        "value": [{"title": "x", "scenes": [one, two], "entry_scene": two}]}),
    );
    let place = json!({"x": 1, "y": 2});
    book.run(
        json!({"do": "set", "target": "file:.rowl-editor/layout.json",
        "path": format!("/scenes/{two}"), "value": place}),
    );
    let object = book.run(
        json!({"do": "add_object", "scene": two, "name": "Kutu", "components":
        [{"type": "rowl.dialogue", "data": {"lines": [{"text": "Son."}]}}]}),
    );
    let says = book.component(&two, 0, "rowl.dialogue");
    let line = book.at(&says)["data"]["lines"][0]["content_id"].clone();
    let entries = json!({line.as_str().unwrap(): {"text": "End."}, two.clone(): {"text": "House"}});
    book.run(
        json!({"do": "set", "target": "file:locales/en.json", "path": "/entries",
        "value": entries}),
    );

    book.run(json!({"do": "remove", "ids": [two]}));
    assert!(!book.files().contains_key("chapters/bolum-1/ev.scene.json"));
    assert_eq!(book.at(&one)["flow"]["next"], json!([]));
    let asks = book.component(&one, 0, "rowl.choice");
    let option = book.at(&asks)["data"]["options"][0].clone();
    assert_eq!(
        (&option["text"], &option["to"]),
        (&json!("Eve"), &Json::Null)
    );
    let canvas = book.at("file:.rowl-editor/layout.json");
    assert_eq!(canvas["scenes"].as_object().unwrap().len(), 1);
    assert_eq!(canvas["groups"][0]["scenes"], json!([one]));
    assert_eq!(canvas["groups"][0]["entry_scene"], Json::Null);
    assert_eq!(book.at("file:locales/en.json")["entries"], json!({}));
    let gone = json!({"ask": "scene", "id": two});
    let gone = book.editor.ask(serde_json::from_value(gone).unwrap());
    assert!(matches!(gone, Err(EditError::NotFound(_))));
    let _ = object;

    // The first scene of all goes with its chapter.
    book.run(json!({"do": "remove", "ids": [chapter]}));
    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(outline["scenes"], json!([]));
    assert_eq!(outline["project"]["start_scene"], Json::Null);
    book.check_steps();
}

#[test]
fn a_way_to_what_goes_away_can_lead_elsewhere() {
    let (mut book, _, one, two) = story();
    let three = book.run(json!({"do": "add_scene", "title": "Son", "after": two}));
    let first = book.run(json!({"do": "add_scene", "title": "Yol", "after": three}));
    book.run(json!({"do": "remove", "ids": [first], "to": three}));
    book.run(json!({"do": "remove", "ids": [two], "to": three}));
    assert_eq!(book.at(&one)["flow"]["next"][0]["to"], three);
    // It does not lead to itself.
    assert_eq!(book.at(&three)["flow"]["next"], json!([]));
    let asks = book.component(&one, 0, "rowl.choice");
    assert_eq!(book.at(&asks)["data"]["options"][0]["to"], three);
    // A player who had saved there goes on there.
    assert_eq!(
        book.at("file:redirects.json")["redirects"],
        json!({&two: three, first: three})
    );
    book.check();
    book.run(json!({"do": "remove", "ids": [three], "to": one}));
    assert_eq!(book.at("file:redirects.json")["redirects"][&two], one);
    book.check();
    let itself = book.try_run(json!({"do": "remove", "ids": [one], "to": one}));
    assert!(matches!(itself, Err(EditError::Invalid(_))));
    let project = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    let project = book.try_run(json!({"do": "remove", "ids": [project]}));
    assert!(matches!(project, Err(EditError::Invalid(_))));
}

#[test]
fn objects_go_and_come_with_what_hangs_on_them() {
    let (mut book, _, one, two) = story();
    let arm = book.run(json!({"do": "add_object", "scene": one, "name": "Kol"}));
    let add = |parent: &str, name: &str| {
        json!({"do": "add_object", "scene": one, "name": name, "parent": parent,
            "components": [{"type": "rowl.transform"}]})
    };
    let hand = book.run(add(&arm, "El"));
    let finger = book.run(add(&hand, "Parmak"));
    let names = |book: &mut Book, scene: &str| {
        let scene = book.ask(json!({"ask": "scene", "id": scene}));
        let objects = scene["objects"].as_array().unwrap().iter();
        let names = objects.map(|own| own["name"].as_str().unwrap().to_owned());
        names.collect::<Vec<String>>()
    };

    let copy = book.run(json!({"do": "duplicate", "ids": [hand]}));
    assert_eq!(
        names(&mut book, &one),
        ["Kutu", "Kol", "El", "Parmak", "El 2", "Parmak"]
    );
    assert_eq!(book.at(&copy)["parent"], arm);
    let last = book.at(&one)["objects"][5].clone();
    assert_eq!(last["parent"], copy);
    assert_ne!(last["id"], finger);
    book.check();

    for (into, wrong) in [(&finger, "itself"), (&two, "")] {
        let moved = book.try_run(json!({"do": "move", "id": arm, "into": into}));
        assert_eq!(moved.is_err(), !wrong.is_empty(), "{into}");
    }
    assert_eq!(names(&mut book, &one), ["Kutu"]);
    assert_eq!(
        names(&mut book, &two),
        ["Kol", "El", "Parmak", "El 2", "Parmak"]
    );
    book.run(json!({"do": "move", "id": finger, "into": two, "at": 0}));
    assert_eq!(names(&mut book, &two)[0], "Parmak");
    assert_eq!(book.at(&finger)["parent"], Json::Null);
    book.run(json!({"do": "move", "id": finger, "into": arm}));
    assert_eq!(book.at(&finger)["parent"], arm);
    book.run(json!({"do": "move", "id": finger, "at": 99}));
    assert_eq!(names(&mut book, &two)[4], "Parmak");
    book.check();

    book.run(json!({"do": "remove", "ids": [arm]}));
    assert_eq!(names(&mut book, &two), Vec::<String>::new());
    book.check();
}

#[test]
fn components_move_between_objects() {
    let (mut book, _, one, _) = story();
    let other = book.run(json!({"do": "add_object", "scene": one, "name": "Öteki"}));
    let says = book.component(&one, 0, "rowl.dialogue");
    let asks = book.component(&one, 0, "rowl.choice");
    let box_id = book.at(&one)["objects"][0]["id"].clone();
    book.run(json!({"do": "move", "id": asks, "at": 0}));
    assert_eq!(book.at(&one)["objects"][0]["components"][0]["id"], asks);
    book.run(json!({"do": "move", "id": says, "into": other}));
    assert_eq!(book.at(&other)["components"][0]["id"], says);
    let clip = book.ask(json!({"ask": "copy", "ids": [says]}));
    let copy = book.run(json!({"do": "paste", "what": clip, "into": box_id}));
    assert_ne!(copy, says);
    assert_eq!(book.at(&copy)["data"]["speaker"], "Ayşe");
    let twin = book.try_run(json!({"do": "paste", "what": clip, "into": other}));
    assert!(matches!(twin, Err(EditError::Invalid(_))));
    let twin = book.try_run(json!({"do": "move", "id": copy, "into": other}));
    assert!(matches!(twin, Err(EditError::Invalid(_))));
    let twin = book.try_run(json!({"do": "duplicate", "ids": [copy]}));
    assert!(twin.is_err());
    book.check();
}

#[test]
fn copies_of_scenes_have_their_own_ids_and_words() {
    let (mut book, chapter, one, two) = story();
    let says = book.component(&one, 0, "rowl.dialogue");
    let line = book.at(&says)["data"]["lines"][0]["content_id"].clone();
    book.run(json!({"do": "set", "target": "file:locales/en.json",
        "path": format!("/entries/{}", line.as_str().unwrap()), "value": {"text": "Hi."}}));

    let done = book
        .try_run(json!({"do": "duplicate", "ids": [one, two]}))
        .unwrap();
    let made: Vec<&str> = done["made"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap())
        .collect();
    let [new_one, new_two] = made[..] else {
        panic!("{made:?}")
    };
    assert_eq!(title(&mut book, new_one), "Bahçe 2");
    assert_eq!(title(&mut book, new_two), "Ev 2");
    // The copy leads to the copy.
    assert_eq!(book.at(new_one)["flow"]["next"][0]["to"], new_two);
    let new_says = book.component(new_one, 0, "rowl.dialogue");
    let new_line = book.at(&new_says)["data"]["lines"][0]["content_id"].clone();
    assert_ne!(new_line, line);
    let words = book.at("file:locales/en.json")["entries"].clone();
    assert_eq!(words[new_line.as_str().unwrap()]["text"], "Hi.");
    assert_eq!(words.as_object().unwrap().len(), 2);
    let alone = book.run(json!({"do": "duplicate", "ids": [one]}));
    assert_eq!(title(&mut book, &alone), "Bahçe 3");
    // Alone it still leads to where the first one did.
    assert_eq!(book.at(&alone)["flow"]["next"][0]["to"], two);
    book.check();

    // Into another project only what it has everything for.
    let clip = book.ask(json!({"ask": "copy", "ids": [one]}));
    let mut other = Book::new();
    let none = other.try_run(json!({"do": "paste", "what": clip}));
    assert!(matches!(none, Err(EditError::Invalid(_))));
    other.run(json!({"do": "add_chapter", "title": "x"}));
    let scene = other.run(json!({"do": "paste", "what": clip}));
    assert_eq!(other.at(&scene)["flow"]["next"], json!([]));
    assert_eq!(
        other.ask(json!({"ask": "outline"}))["project"]["start_scene"],
        scene
    );
    let _ = chapter;
    let empty = other.try_run(json!({"do": "paste", "what": {}}));
    assert!(matches!(empty, Err(EditError::Invalid(_))));
}

#[test]
fn scenes_and_chapters_change_places() {
    let (mut book, first, one, _) = story();
    let second = book.run(json!({"do": "add_chapter", "title": "İki"}));
    let third = book.run(json!({"do": "add_chapter", "title": "Üç"}));
    book.run(json!({"do": "move", "id": one, "into": second}));
    assert!(book.files().contains_key("chapters/iki/bahce.scene.json"));
    assert!(
        !book
            .files()
            .contains_key("chapters/bolum-1/bahce.scene.json")
    );
    assert_eq!(book.at(&one)["chapter"], second);
    book.run(json!({"do": "move", "id": third, "at": 0}));
    let chapters = book.ask(json!({"ask": "outline"}))["chapters"].clone();
    let chapters: Vec<&Json> = chapters
        .as_array()
        .unwrap()
        .iter()
        .map(|own| &own["id"])
        .collect();
    assert_eq!(chapters, [&json!(third), &json!(first), &json!(second)]);
    for command in [
        json!({"do": "move", "id": one, "into": one}),
        json!({"do": "move", "id": first, "into": second}),
    ] {
        assert!(book.try_run(command).is_err());
    }
    book.check();
}

#[test]
fn files_of_their_own() {
    let mut book = Book::new();
    let part = json!({"id": Id::new_v7().to_string(), "type": "box", "children":
        [{"id": Id::new_v7().to_string(), "type": "text", "text": "Selam"}]});
    let screen = book.run(json!({"do": "add_file", "kind": "screen", "name": "Harita",
        "data": {"root": part}}));
    let child = part["children"][0]["id"].as_str().unwrap();
    book.run(json!({"do": "set", "target": child, "path": "/text", "value": "Merhaba"}));
    let copy = book.run(json!({"do": "duplicate", "ids": [screen]}));
    assert!(book.files().contains_key("ui/harita-2.screen.json"));
    let copy = book.at(&copy);
    assert_eq!(
        (&copy["name"], &copy["root"]["children"][0]["text"]),
        (&json!("Harita 2"), &json!("Merhaba"))
    );
    assert_ne!(copy["root"]["children"][0]["id"], child);
    for (kind, file) in [
        ("character", "characters/a.character.json"),
        ("style", "styles/a.style.json"),
    ] {
        book.run(json!({"do": "add_file", "kind": kind, "name": "A"}));
        assert!(book.files().contains_key(file));
    }
    let project = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    let copied = json!({"ask": "copy", "ids": [project]});
    assert!(
        book.editor
            .ask(serde_json::from_value(copied).unwrap())
            .is_err()
    );
    book.run(json!({"do": "set", "target": project, "path": "/screens/title", "value": screen}));
    book.run(json!({"do": "remove", "ids": [screen]}));
    assert_eq!(
        book.at(project.as_str().unwrap()).get("screens"),
        Some(&json!({}))
    );
    book.check();
}

#[test]
fn many_commands_are_one_step_or_none() {
    let (mut book, _, one, _) = story();
    let before = (book.files(), book.editor.steps());
    let good = json!({"do": "set", "target": one, "path": "/title", "value": "Yeni"});
    let bad = json!({"do": "set", "target": one, "path": "/title", "value": 5});
    let many =
        |second: &Json| json!({"do": "many", "label": "her şey", "commands": [good, second]});
    assert!(book.try_run(many(&bad)).is_err());
    assert!(book.try_run(many(&json!({"do": "undo"}))).is_err());
    assert_eq!((book.files(), book.editor.steps()), before);
    assert_eq!(title(&mut book, &one), "Bahçe");
    let more = json!({"do": "add_object", "scene": one, "name": "Ev"});
    book.run(many(&more));
    assert_eq!(book.editor.steps()[0], before.1[0] + 1);
    let newest = book.ask(json!({"ask": "history", "count": 1}))[0].clone();
    assert_eq!(
        (&newest["command"], &newest["name"]),
        (&json!("her şey"), &json!("Bahçe"))
    );
    book.check();
}

#[test]
fn what_is_moved_together_bit_by_bit_is_one_step() {
    let (mut book, _, one, other) = story();
    let both = |name: &str, join: bool| {
        let set = |id: &Json| json!({"do": "set", "target": id, "path": "/title", "value": name});
        json!({"do": "many", "label": "move", "join": join,
            "commands": [set(&json!(one)), set(&json!(other))]})
    };
    let before = title(&mut book, &one);
    book.run(both("A", false));
    book.run(both("B", true));
    book.run(both("C", true));
    assert_eq!(title(&mut book, &other), "C");
    // Somebody let go and began again.
    book.run(both("D", false));
    book.run(json!({"do": "undo"}));
    assert_eq!(title(&mut book, &one), "C");
    book.run(json!({"do": "undo"}));
    assert_eq!(title(&mut book, &one), before);
}

#[test]
fn the_history_can_be_read_and_gone_back_to() {
    let (mut book, _, one, _) = story();
    let point = book.try_run(json!({"do": "point", "name": "ilk"})).unwrap()["moment"].clone();
    let rename = |name: &str| {
        json!({"do": "set", "target": one, "path": "/title",
        "value": name, "join": true})
    };
    book.run(rename("B"));
    book.run(rename("Ba"));
    book.run(json!({"do": "add_scene", "title": "Yeni"}));
    let moments = book.ask(json!({"ask": "history", "count": 4}));
    let kinds: Vec<&Json> = moments
        .as_array()
        .unwrap()
        .iter()
        .map(|own| &own["command"])
        .collect();
    assert_eq!(kinds, ["add_scene", "set", "point", "add_object"]);
    assert_eq!(moments[2]["name"], "ilk");
    assert_eq!(moments[1]["name"], "Bahçe");
    let older = book.ask(json!({"ask": "history", "before": point, "count": 1}));
    assert_eq!(older[0]["command"], "add_object");

    let then = book.ask(json!({"ask": "moment", "moment": point}));
    assert_eq!(then.as_object().unwrap().len(), 2);
    assert_eq!(then["chapters/bolum-1/yeni.scene.json"], Json::Null);
    let file = "chapters/bolum-1/bahce.scene.json";
    assert!(then[file].as_str().unwrap().contains("\"Bahçe\""));
    let only = book.ask(json!({"ask": "moment", "moment": point, "file": file}));
    assert_eq!(only, json!({ file: then[file] }));
    book.try_run(json!({"do": "back_to", "moment": point, "file": file}))
        .unwrap();
    assert_eq!(title(&mut book, &one), "Bahçe");
    assert_eq!(
        book.ask(json!({"ask": "outline"}))["scenes"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    book.try_run(json!({"do": "back_to", "moment": point}))
        .unwrap();
    assert_eq!(
        book.ask(json!({"ask": "moment", "moment": point})),
        json!({})
    );
    let nowhere = book.try_run(json!({"do": "back_to", "moment": 999}));
    assert!(matches!(nowhere, Err(EditError::History(_))));
    book.check();
    // It goes on when the project is opened again.
    let steps = book.editor.steps();
    // Only one can have it, so the first one has to be over before.
    let other = Book::new();
    book.editor = Editor::open(&other.folder).unwrap();
    book.editor = Editor::open(&book.folder).unwrap();
    assert_eq!(book.editor.steps(), steps);
    book.check();
}

#[test]
fn the_history_of_a_scene_is_its_own() {
    let (mut book, _, one, two) = story();
    let moments = |book: &mut Book, ask: Json| -> Vec<(String, String)> {
        let all = book.ask(ask);
        let all = all.as_array().unwrap().iter();
        let text = |value: &Json| value.as_str().unwrap().to_owned();
        all.map(|own| (text(&own["command"]), text(&own["name"])))
            .collect()
    };
    let pair = |command: &str, name: &str| (command.to_owned(), name.to_owned());
    let rename = |id: &str, name: &str| {
        json!({"do": "set", "target": id, "path": "/title",
        "value": name, "join": true})
    };
    for name in ["K", "Kö", "Köy"] {
        book.run(rename(&one, name));
    }
    book.try_run(json!({"do": "point", "name": "ilk hâli"}))
        .unwrap();
    book.run(rename(&two, "Sokak"));
    let own = moments(
        &mut book,
        json!({"ask": "history", "scene": one, "count": 2}),
    );
    assert_eq!(own, [pair("set", "Bahçe"), pair("add_object", "Kutu")]);
    let named = moments(&mut book, json!({"ask": "history", "named": true}));
    assert_eq!(named, [pair("point", "ilk hâli")]);

    // The letters are one moment, and the next answer goes on before the first of them.
    let all = book.ask(json!({"ask": "history", "count": 3}));
    assert_eq!(all[2]["command"], "set");
    let numbers = [&all[2]["moment"], &all[2]["first"]].map(|own| own.as_u64().unwrap());
    assert_eq!(numbers[0] - numbers[1], 2);
    let older = book.ask(json!({"ask": "history", "count": 1, "before": numbers[1]}));
    assert_eq!(older[0]["moment"], numbers[1] - 1);

    // Its file goes to another folder, and what happened before is still known.
    let far = book.run(json!({"do": "add_chapter", "title": "Uzak"}));
    let before = moments(&mut book, json!({"ask": "history", "scene": one}));
    book.run(json!({"do": "move", "id": one, "into": far}));
    let after = moments(&mut book, json!({"ask": "history", "scene": one}));
    assert_eq!(after[0].0, "move");
    assert_eq!(after[1..], before);
    let nobody = Id::new_v7().to_string();
    let wrong: rowl_editor_core::Ask =
        serde_json::from_value(json!({"ask": "history", "scene": nobody})).unwrap();
    assert!(book.editor.ask(wrong).is_err());
}

/// What a comparison says about the things with these names.
fn differing(book: &mut Book, moment: &Json) -> Vec<[String; 3]> {
    let all = book.ask(json!({"ask": "compare", "moment": moment}));
    let all = all.as_array().unwrap().iter();
    let mut all: Vec<[String; 3]> = all
        .map(|own| ["kind", "name", "state"].map(|name| own[name].as_str().unwrap().to_owned()))
        .collect();
    all.sort();
    all
}

#[test]
fn a_moment_is_compared_with_now() {
    let (mut book, chapter, one, two) = story();
    book.put_asset("images/a.png", &[0, 255, 1]);
    let point = book.try_run(json!({"do": "point", "name": "a"})).unwrap()["moment"].clone();
    assert_eq!(differing(&mut book, &point), Vec::<[String; 3]>::new());

    let says = book.component(&one, 0, "rowl.dialogue");
    let long = "ş".repeat(400);
    book.run(json!({"do": "set", "target": says, "path": "/data/lines/0/text", "value": long}));
    book.run(
        json!({"do": "insert", "target": says, "path": "/data/lines", "at": 0,
        "value": {"text": "Önce"}}),
    );
    let changes = |book: &mut Book| -> Vec<Json> {
        let all = book.ask(json!({"ask": "compare", "moment": point}));
        let all = all.as_array().unwrap();
        let own = all.iter().find(|own| own["id"] == *one).unwrap();
        assert_eq!(own["count"], own["changes"].as_array().unwrap().len());
        own["changes"].as_array().unwrap().clone()
    };
    let part = |at: &str, state: &str, then: Json, now: Json| {
        json!({"object": "Kutu", "type": "rowl.dialogue", "at": at, "state": state,
            "then": then, "now": now})
    };
    let parts = book.at(&one)["objects"][0]["components"].clone();
    let at = parts.as_array().unwrap().iter();
    let at = at.clone().position(|own| own["id"] == *says).unwrap();
    let lines = format!("/objects/0/components/{at}/data/lines");
    let short = format!("{}…", "ş".repeat(300));
    let new = part(&format!("{lines}/0"), "new", Json::Null, json!("Önce"));
    let other = part(
        &format!("{lines}/1/text"),
        "changed",
        json!("Selam."),
        json!(short),
    );
    assert_eq!(changes(&mut book), [new, other]);

    // The order of things, what is gone, and a value that is a list.
    let line = book.at(&says)["data"]["lines"][1]["content_id"].clone();
    book.run(json!({"do": "reorder", "target": says, "path": "/data/lines", "from": 0, "to": 1}));
    let found = changes(&mut book);
    assert!(
        found.iter().all(|own| own["state"] != "order"),
        "only one was there"
    );
    assert_eq!(book.at(&says)["data"]["lines"][0]["content_id"], line);
    let second = book.try_run(json!({"do": "point", "name": "b"})).unwrap()["moment"].clone();
    book.run(json!({"do": "reorder", "target": says, "path": "/data/lines", "from": 0, "to": 1}));
    let all = book.ask(json!({"ask": "compare", "moment": second}));
    assert_eq!(
        all[0]["changes"],
        json!([part(&lines, "order", Json::Null, Json::Null)])
    );
    book.run(json!({"do": "remove", "ids": [says]}));
    let found = changes(&mut book);
    assert_eq!(
        (&found[0]["state"], &found[0]["then"]),
        (&json!("gone"), &json!("rowl.dialogue"))
    );

    // Files that came, went, and are somewhere else.
    let far = book.run(json!({"do": "add_chapter", "title": "Uzak"}));
    book.run(json!({"do": "move", "id": two, "into": far}));
    book.run(json!({"do": "remove", "ids": [one]}));
    book.try_run(json!({"do": "remove_assets", "assets": ["asset:images/a.png"]}))
        .unwrap();
    let street = title(&mut book, &two);
    let found = differing(&mut book, &point);
    let is = |kind: &str, name: &str, state: &str| {
        assert!(
            found.contains(&[kind, name, state].map(str::to_owned)),
            "{kind} {name}: {found:?}"
        );
    };
    is("asset", "a.png", "gone");
    is("chapter", "Uzak", "new");
    is("scene", "Bahçe", "gone");
    is("scene", street.as_str().unwrap(), "moved");
    assert!(book.at(&chapter).is_object());
}

#[test]
fn everything_with_an_id_goes_back_by_it() {
    let (mut book, chapter, one, _) = story();
    let mut all = vec![(chapter, "/title"), (one, "/title")];
    for kind in ["character", "style", "screen"] {
        let new = book.run(json!({"do": "add_file", "kind": kind, "name": "A"}));
        all.push((new, "/name"));
    }
    let project = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    all.push((project.as_str().unwrap().to_owned(), "/name"));
    let kinds = [
        "chapter",
        "scene",
        "character",
        "style",
        "screen",
        "project",
    ];
    let point = book.try_run(json!({"do": "point", "name": "a"})).unwrap()["moment"].clone();
    for ((id, path), kind) in all.into_iter().zip(kinds) {
        let before = book.at(&id);
        book.run(json!({"do": "set", "target": id, "path": path, "value": "Başka"}));
        let since = book.ask(json!({"ask": "compare", "moment": point}));
        assert_eq!(
            (&since[0]["id"], &since[0]["name"]),
            (&json!(id), &json!("Başka"))
        );
        assert_eq!(since[0]["kind"], kind);
        book.run(json!({"do": "back_to", "moment": point, "id": id}));
        assert_eq!(book.at(&id), before);
    }
    // These have none.
    book.run(json!({"do": "add_variable", "name": "altin", "type": "int"}));
    book.run(json!({"do": "add_language", "language": "de"}));
    let any = told(&mut book, "de").values().next().unwrap()["id"].clone();
    let texts = json!([{"id": any, "text": "Hallo."}]);
    book.run(json!({"do": "translate", "language": "de", "texts": texts}));
    let since = book.ask(json!({"ask": "compare", "moment": point}));
    let since = since.as_array().unwrap().iter();
    let found: Vec<_> = since.map(|own| [&own["kind"], &own["name"]]).collect();
    assert!(
        found.contains(&[&json!("variables"), &json!("")]),
        "{found:?}"
    );
    assert!(
        found.contains(&[&json!("locale"), &json!("de")]),
        "{found:?}"
    );
}

#[test]
fn what_is_there_now_keeps_its_place() {
    let (mut book, chapter, one, _) = story();
    let before = book.at(&one);
    let point = book.try_run(json!({"do": "point", "name": "a"})).unwrap()["moment"].clone();
    let places = |book: &Book| {
        let files = book.files();
        let mut all: Vec<_> = files
            .keys()
            .filter(|path| path.ends_with(".scene.json"))
            .cloned()
            .collect();
        all.sort();
        all
    };
    let old = places(&book);
    book.run(json!({"do": "remove", "ids": [one]}));
    let new = book.run(json!({"do": "add_scene", "title": "Bahçe", "chapter": chapter}));
    assert_eq!(places(&book), old);
    let there = book.at(&new);
    book.run(json!({"do": "back_to", "moment": point, "id": one}));
    assert_eq!((book.at(&one), book.at(&new)), (before, there));
    let now = places(&book);
    assert_eq!(now.len(), old.len() + 1);
    let own = now.iter().find(|path| !old.contains(path)).unwrap();
    let taken = old.iter().find(|path| path.contains("bahce")).unwrap();
    assert_eq!(*own, taken.replace(".scene.json", "-2.scene.json"));
}

#[test]
fn only_one_scene_goes_back() {
    let (mut book, chapter, one, two) = story();
    let before = book.at(&one);
    let point = book.try_run(json!({"do": "point", "name": "a"})).unwrap()["moment"].clone();
    let back = |id: &str| json!({"do": "back_to", "moment": point, "id": id});
    let rename = |id: &str, name: &str| {
        json!({"do": "set", "target": id, "path": "/title",
        "value": name})
    };
    // There is nothing to do yet.
    let steps = book.editor.steps();
    book.run(back(&one));
    assert_eq!(book.editor.steps(), steps);

    book.run(rename(&one, "Köy"));
    book.run(rename(&two, "Sokak"));
    let answer = book.try_run(back(&one)).unwrap();
    assert_eq!(answer["about"], one);
    assert_eq!(title(&mut book, &one), "Bahçe");
    assert_eq!(title(&mut book, &two), "Sokak");
    let last = book.ask(json!({"ask": "history", "count": 1}));
    assert_eq!(
        [&last[0]["command"], &last[0]["name"]],
        ["back_to", "Bahçe"]
    );
    book.try_run(json!({"do": "undo"})).unwrap();
    assert_eq!(title(&mut book, &one), "Köy");

    // Its file went to another folder.
    let far = book.run(json!({"do": "add_chapter", "title": "Uzak"}));
    book.run(json!({"do": "move", "id": one, "into": far}));
    book.run(back(&one));
    assert_eq!(book.at(&one), before);
    assert_eq!(
        book.files()
            .values()
            .filter(|text| text.contains("\"Bahçe\""))
            .count(),
        1
    );
    book.check();

    // It is gone with its chapter, and another scene has its place.
    book.run(json!({"do": "remove", "ids": [chapter]}));
    assert!(book.files().keys().all(|path| !path.contains("bahce")));
    let same = book.run(json!({"do": "add_chapter", "title": "Bölüm 1"}));
    let other = book.run(json!({"do": "add_scene", "title": "Bahçe", "chapter": same}));
    book.run(back(&one));
    assert_eq!(book.at(&one), before);
    assert_eq!(title(&mut book, &other), "Bahçe");
    assert_eq!(book.at(&chapter)["id"], *chapter);
    // The next one comes to it.
    book.run(back(&two));
    let files = book.files();
    let ends = ["/chapter.json", "/ev.scene.json"];
    let own = files
        .keys()
        .filter(|path| ends.iter().any(|end| path.ends_with(end)));
    let own: Vec<&String> = own.collect();
    assert_eq!(
        own,
        [
            "chapters/bolum-1-2/chapter.json",
            "chapters/bolum-1-2/ev.scene.json",
            "chapters/bolum-1/chapter.json",
            "chapters/uzak/chapter.json",
        ]
    );
    book.check();

    // What was not there then cannot go back to it.
    let new = book.try_run(back(&other));
    assert!(matches!(new, Err(EditError::NotFound(_))));
    let nobody = Id::new_v7().to_string();
    assert!(matches!(
        book.try_run(back(&nobody)),
        Err(EditError::NotFound(_))
    ));
}

#[test]
fn a_new_kind_of_component_can_be_used_at_once() {
    let (mut book, _, one, _) = story();
    let schema = json!({"format": "rowl.component-schema/1", "type": "game.bag", "version": 1,
        "label": "bag", "fields": [{"name": "size", "type": "int", "default": 3}]});
    book.write("schemas/bag.json", &schema);
    let kind = json!({"type": "game.bag", "data": {"size": 5}});
    let box_id = book.at(&one)["objects"][0]["id"].clone();
    let own = book.run(json!({"do": "add_component", "object": box_id, "component": kind}));
    let wrong = json!({"do": "set", "target": own, "path": "/data/size", "value": "x"});
    assert!(book.try_run(wrong).is_err());
    book.check();
}

#[test]
fn something_can_be_tried_out() {
    let (mut book, _, one, _) = story();
    let before = book.files();
    let rename = json!({"do": "set", "target": one, "path": "/title", "value": "Deneme"});
    for wrong in ["keep_trial", "drop_trial"] {
        let wrong = book.try_run(json!({"do": wrong}));
        assert!(matches!(wrong, Err(EditError::Nothing)));
    }
    let since = book.try_run(json!({"do": "trial"})).unwrap()["moment"].clone();
    assert_eq!(book.ask(json!({"ask": "steps"}))["trial"], since);
    assert!(book.try_run(json!({"do": "trial"})).is_err());
    book.run(rename.clone());
    book.run(json!({"do": "add_scene", "title": "Başka"}));
    let tried = book.files();
    book.try_run(json!({"do": "drop_trial"})).unwrap();
    assert_eq!(book.files(), before);
    assert_eq!(book.ask(json!({"ask": "steps"}))["trial"], Json::Null);
    // Nothing is lost.
    book.try_run(json!({"do": "undo"})).unwrap();
    assert_eq!(book.files(), tried);
    book.try_run(json!({"do": "redo"})).unwrap();

    book.try_run(json!({"do": "trial"})).unwrap();
    book.run(rename);
    book.try_run(json!({"do": "keep_trial"})).unwrap();
    assert_eq!(title(&mut book, &one), "Deneme");
    assert_eq!(book.ask(json!({"ask": "steps"}))["trial"], Json::Null);
    book.check();
}

/// Of every answer the thing and the path from there.
fn places(answer: &Json) -> Vec<[&str; 2]> {
    let places = answer.as_array().unwrap().iter();
    places
        .map(|place| {
            [
                place["about"].as_str().unwrap(),
                place["at"].as_str().unwrap(),
            ]
        })
        .collect()
}

#[test]
fn texts_are_found_wherever_they_are_written() {
    let (mut book, chapter, one, _) = story();
    let says = book.component(&one, 0, "rowl.dialogue");
    let line = book.at(&says)["data"]["lines"][0]["content_id"].clone();
    let line = line.as_str().unwrap();
    book.run(json!({"do": "set", "target": "file:locales/en.json",
        "path": format!("/entries/{line}"), "value": {"text": "Say \"SELAM\"."}}));
    fs::create_dir_all(book.folder.join("assets/scripts")).unwrap();
    fs::write(
        book.folder.join("assets/scripts/a.luau"),
        "-- x\n  selam()\n",
    )
    .unwrap();
    book.editor.refresh().unwrap();
    let mut search = |text: &str, field: Json, count: usize| {
        book.ask(json!({"ask": "search", "text": text, "field": field, "count": count}))
    };

    let found = search("selam", Json::Null, 9);
    assert_eq!(found["total"], 3);
    let first = &found["found"][0];
    assert_eq!(places(&found["found"])[0], [&*says, "/data/lines/0/text"]);
    assert_eq!(
        (&first["scene"], &first["text"]),
        (&json!(one), &json!("Selam."))
    );
    assert_eq!(found["found"][1]["at"], format!("/entries/{line}/text"));
    assert_eq!(found["found"][1]["scene"], Json::Null);
    let script = &found["found"][2];
    assert_eq!(
        (&script["line"], &script["text"]),
        (&json!(2), &json!("selam()"))
    );
    let few = search("selam", Json::Null, 1);
    assert_eq!(
        (few["total"].clone(), few["found"].as_array().unwrap().len()),
        (json!(3), 1)
    );

    // Titles come first, and an id is nothing that one looks for.
    assert_eq!(
        places(&search("bölüm", Json::Null, 9)["found"]),
        [[&*chapter, "/title"]]
    );
    assert_eq!(search(&one, Json::Null, 9)["total"], 0);
    assert_eq!(search("  ", Json::Null, 9)["total"], 0);
    assert_eq!(search("ayşe", json!("speaker"), 9)["total"], 1);
    assert_eq!(search("ayşe", json!("text"), 9)["total"], 0);
    assert_eq!(search("selam", json!("text"), 9)["total"], 2);
}

#[test]
fn every_use_of_something_is_known() {
    let (mut book, chapter, one, two) = story();
    let asks = book.component(&one, 0, "rowl.choice");
    let project = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    let uses = |book: &mut Book, what: &str| book.ask(json!({"ask": "uses", "what": what}));
    let edge = book.at(&one)["flow"]["next"][0]["id"].clone();
    let expected = [
        [&*asks, "/data/options/0/to"],
        [edge.as_str().unwrap(), "/to"],
    ];
    assert_eq!(places(&uses(&mut book, &two)), expected);
    let first = uses(&mut book, &one);
    let expected = [
        [&*chapter, "/start_scene"],
        [project.as_str().unwrap(), "/start_scene"],
    ];
    assert_eq!(places(&first), expected);
    assert_eq!(uses(&mut book, &chapter).as_array().unwrap().len(), 2);

    let coin = Id::new_v7().to_string();
    let own = json!({"id": coin, "name": "coin", "type": "int", "default": 3});
    book.run(
        json!({"do": "insert", "target": "file:variables.json", "path": "/variables",
        "value": own}),
    );
    let says = book.component(&one, 0, "rowl.dialogue");
    for (target, path, value) in [
        (&says, "/data/lines/0/text", "{coin} coins, a coin"),
        (&asks, "/data/options/0/when", "coin >= 2 and coins"),
        (&asks, "/data/prompt", "one coin"),
    ] {
        book.run(json!({"do": "set", "target": target, "path": path, "value": value}));
    }
    let change = json!({"type": "rowl.set_variables",
        "data": {"ops": [{"var": coin, "op": "add", "value": 1}]}});
    let object = book.at(&one)["objects"][0]["id"].clone();
    let change = book.run(json!({"do": "add_component", "object": object, "component": change}));
    let expected = [
        [&*change, "/data/ops/0/var"],
        [&says, "/data/lines/0/text"],
        [&asks, "/data/options/0/when"],
    ];
    assert_eq!(places(&uses(&mut book, &coin)), expected);

    let picture = json!({"type": "rowl.sprite", "data": {"image": "asset:images/a.png"}});
    let picture = book.run(json!({"do": "add_component", "object": object, "component": picture}));
    let found = uses(&mut book, "asset:images/a.png");
    assert_eq!(places(&found), [[&*picture, "/data/image"]]);
    assert_eq!(uses(&mut book, "asset:images/a.pn"), json!([]));
    let nothing = json!({"ask": "uses", "what": "x"});
    let nothing = book.editor.ask(serde_json::from_value(nothing).unwrap());
    assert!(matches!(nothing, Err(EditError::NotFound(_))));
}

#[test]
fn a_place_that_ends_the_story_is_told() {
    let (mut book, _, _, two) = story();
    let object = book.run(json!({"do": "add_object", "scene": two, "name": "Çekmece"}));
    let spot = book.run(json!({"do": "add_component", "object": object,
        "component": {"type": "rowl.hotspot", "data": {"text": "Çekmece"}}}));
    let ends = |book: &mut Book| -> Vec<Json> {
        let all = book.ask(json!({"ask": "problems"}));
        let all = all.as_array().unwrap().iter();
        let ours = all.filter(|one| one["code"] == "editor.ends_by_a_click");
        ours.map(|one| one["about"].clone()).collect()
    };
    assert_eq!(ends(&mut book), [json!(spot)]);
    for (path, value) in [("/data/stays", json!(true)), ("/data/to", json!(two))] {
        book.run(json!({"do": "set", "target": spot, "path": path, "value": value}));
        assert!(ends(&mut book).is_empty(), "{path}");
        book.run(json!({"do": "undo"}));
        assert_eq!(ends(&mut book).len(), 1);
    }
}

#[test]
fn what_is_wrong_is_told_with_its_place() {
    let (mut book, _, one, two) = story();
    let asks = book.component(&one, 0, "rowl.choice");
    let codes = |book: &mut Book| -> Vec<[String; 3]> {
        let wrong = book.ask(json!({"ask": "problems"}));
        let wrong = wrong.as_array().unwrap().iter();
        let text = |one: &Json, name: &str| one[name].as_str().unwrap().to_owned();
        wrong
            .map(|one| [text(one, "code"), text(one, "about"), text(one, "at")])
            .collect()
    };
    let lonely = book.run(json!({"do": "add_scene", "title": "Yalnız"}));
    // A broken way does not hide the others.
    let nowhere = json!({"id": Id::new_v7().to_string(), "to": Id::new_v7().to_string()});
    book.run(json!({"do": "insert", "target": one, "path": "/flow/next", "value": nowhere}));
    assert_eq!(codes(&mut book).len(), 2);
    book.try_run(json!({"do": "undo"})).unwrap();
    let never = |id: &str| ["editor.never_seen", id, ""].map(str::to_owned);
    assert_eq!(codes(&mut book), [never(&lonely)]);
    book.run(json!({"do": "link", "from": two, "to": lonely, "when": "coin >"}));
    let edge = book.at(&two)["flow"]["next"][0]["id"].clone();
    let edge = edge.as_str().unwrap();
    assert_eq!(
        codes(&mut book),
        [["story.bad_condition", edge, ""].map(str::to_owned)]
    );
    book.run(json!({"do": "set", "target": edge, "path": "/when", "value": ""}));
    book.run(
        json!({"do": "set", "target": asks, "path": "/data/options/0/when",
        "value": "coin > 1"}),
    );
    let wrong = ["story.condition_failed", &asks, "/data/options/0"].map(str::to_owned);
    assert_eq!(codes(&mut book), [wrong]);
    assert_eq!(found(&mut book, "story.condition_failed")[0].2, "coin");
    book.run(json!({"do": "unset", "target": asks, "path": "/data/options/0/when"}));

    let gone = Id::new_v7().to_string();
    book.run(json!({"do": "set", "target": asks, "path": "/data/options/0/to", "value": gone}));
    let object = book.at(&one)["objects"][0]["id"].clone();
    let picture = json!({"type": "rowl.sprite", "data": {"image": "asset:images/a.png"}});
    let picture = book.run(json!({"do": "add_component", "object": object, "component": picture}));
    let expected = [
        ["editor.missing_target", &asks, "/data/options/0/to"].map(str::to_owned),
        ["editor.missing_asset", &picture, "/data/image"].map(str::to_owned),
    ];
    assert_eq!(codes(&mut book), expected);
    // However it is written.
    let file = book.folder.join("chapters/bolum-1/bahce.scene.json");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("asset:images", "\\u0061sset:images")).unwrap();
    book.editor.refresh().unwrap();
    assert_eq!(codes(&mut book), expected);
    // It is enough that one language has it.
    let folder = book.folder.join("assets/locales/tr/images");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.png"), "x").unwrap();
    assert_eq!(codes(&mut book).len(), 1);
}

#[test]
fn an_id_is_never_there_twice() {
    let (mut book, _, one, two) = story();
    let scene = book.at(&one);
    let object = scene["objects"][0].clone();
    let id = object["id"].as_str().unwrap();
    let says = book.component(&one, 0, "rowl.dialogue");
    let line = book.at(&says)["data"]["lines"][0].clone();
    let file = "file:chapters/bolum-1/ev.scene.json";
    let part = json!({"id": id, "type": "box"});
    let wrong = [
        json!({"do": "insert", "target": two, "path": "/objects", "value": object}),
        json!({"do": "insert", "target": file, "path": "/objects", "value": object}),
        json!({"do": "set", "target": file, "path": "/id", "value": one}),
        json!({"do": "set", "target": one, "path": "/objects/0/id", "value": two}),
        json!({"do": "set", "target": "file:chapters/bolum-1/bahce.scene.json",
            "path": "/objects/0/id", "value": two}),
        json!({"do": "insert", "target": says, "path": "/data/lines", "value": line}),
        json!({"do": "add_file", "kind": "screen", "name": "x", "data": {"root": part}}),
    ];
    let before = book.files();
    for wrong in wrong {
        let done = book.try_run(wrong.clone());
        assert!(
            matches!(done, Err(EditError::Invalid(_))),
            "{wrong}: {done:?}"
        );
    }
    assert_eq!(book.files(), before);

    // What lies in something else that is copied comes along once.
    let clip = book.ask(json!({"ask": "copy", "ids": [says, id, one, id]}));
    assert_eq!(clip["scenes"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&clip["objects"], &clip["components"]),
        (&Json::Null, &Json::Null)
    );
    book.run(json!({"do": "paste", "what": clip}));
    let clip = book.ask(json!({"ask": "copy", "ids": [says, id]}));
    book.run(json!({"do": "paste", "what": clip, "into": two}));
    let count = |scene: &Json| scene["objects"][0]["components"].as_array().unwrap().len();
    assert_eq!(count(&book.at(&two)), count(&scene));
    book.check();
}

#[test]
fn components_belong_to_objects_and_nothing_else() {
    let (mut book, chapter, one, _) = story();
    let says = book.component(&one, 0, "rowl.dialogue");
    let kind = json!({"type": "rowl.transform"});
    let clip = book.ask(json!({"ask": "copy", "ids": [says]}));
    for wrong in [&chapter, &one, &says] {
        for command in [
            json!({"do": "add_component", "object": wrong, "component": kind}),
            json!({"do": "paste", "what": clip, "into": wrong}),
            json!({"do": "move", "id": says, "into": wrong}),
        ] {
            let done = book.try_run(command.clone());
            assert!(matches!(done, Err(EditError::NotFound(_))), "{command}");
        }
    }
}

#[test]
fn a_file_that_is_not_there_is_not_made_for_taking_something_away() {
    let mut book = Book::new();
    for command in [
        json!({"do": "unset", "target": "file:variables.json", "path": "/variables/0"}),
        json!({"do": "reorder", "target": "file:variables.json", "path": "/variables",
            "from": 0, "to": 0}),
    ] {
        assert!(matches!(book.try_run(command), Err(EditError::NotFound(_))));
    }
    assert_eq!(book.files().len(), 1);
}

#[test]
fn an_object_that_moves_away_leaves_no_loose_ends() {
    let (mut book, _, one, two) = story();
    book.write(
        "schemas/arrow.json",
        &json!({"format": "rowl.component-schema/1",
        "type": "game.arrow", "version": 1, "label": "arrow", "fields": [
            {"name": "to", "type": "ref:object", "label": "to"},
            {"name": "all", "type": "list<list<ref:object>>", "label": "all"}]}),
    );
    let arrow =
        |to: &Json, all: Json| json!([{"type": "game.arrow", "data": {"to": to, "all": all}}]);
    let stays = book.at(&one)["objects"][0]["id"].clone();
    let goes = book.run(json!({"do": "add_object", "scene": one, "name": "Giden",
        "components": arrow(&stays, json!([[stays]]))}));
    let child = book.run(json!({"do": "add_object", "scene": one, "name": "Parça",
        "parent": goes, "components": arrow(&json!(goes), json!([]))}));
    let target = json!({"type": "game.arrow", "data": {"to": child, "all": [[child, stays], []]}});
    book.run(json!({"do": "add_component", "object": stays, "component": target}));
    book.run(json!({"do": "add_object", "scene": two, "name": "Son"}));

    book.run(json!({"do": "move", "id": goes, "into": two, "at": 0}));
    let there = book.at(&two)["objects"].clone();
    let names: Vec<&Json> = there
        .as_array()
        .unwrap()
        .iter()
        .map(|own| &own["name"])
        .collect();
    assert_eq!(names, ["Giden", "Parça", "Son"]);
    assert_eq!(
        there[0]["components"][0]["data"],
        json!({"to": null, "all": [[]]})
    );
    assert_eq!(there[1]["components"][0]["data"]["to"], goes);
    let left = book.component(&one, 0, "game.arrow");
    assert_eq!(
        book.at(&left)["data"],
        json!({"to": null, "all": [[stays], []]})
    );
    book.check();
}

#[test]
fn a_chapter_always_begins_with_a_scene_of_its_own() {
    let (mut book, first, one, two) = story();
    let second = book.run(json!({"do": "add_chapter", "title": "İki"}));
    let start = |book: &mut Book, chapter: &str| book.at(chapter)["start_scene"].clone();
    book.run(json!({"do": "move", "id": one, "into": second}));
    assert_eq!(start(&mut book, &first), two);
    assert_eq!(start(&mut book, &second), one);
    book.run(json!({"do": "move", "id": two, "into": second}));
    assert_eq!(start(&mut book, &first), Json::Null);
    assert_eq!(start(&mut book, &second), one);
    book.check();
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn picture(more: &str) -> Vec<u8> {
    [PNG, more.as_bytes()].concat()
}

/// A file somewhere on the device.
fn outside(book: &Book, name: &str, bytes: &[u8]) -> String {
    let folder = book.folder.with_extension("outside");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(name);
    fs::write(&file, bytes).unwrap();
    file.to_str().unwrap().to_owned()
}

impl Book {
    #[track_caller]
    fn import(&mut self, from: &str) -> String {
        let done = self.try_run(json!({"do": "import", "from": from})).unwrap();
        assert_eq!(done["about"], done["assets"][0]);
        done["assets"][0].as_str().unwrap().to_owned()
    }

    fn put_asset(&mut self, name: &str, bytes: &[u8]) {
        let file = self.folder.join("assets").join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
        self.editor.refresh().unwrap();
    }
}

#[test]
fn files_come_into_the_project() {
    let (mut book, ..) = story();
    let garden = outside(&book, "Bahçe Resmi.JPG", &picture("1"));
    let first = book.import(&garden);
    // The ending says what it really is.
    assert_eq!(first, "asset:images/bahce-resmi.png");
    assert_eq!(book.import(&garden), first, "it is there already");
    let steps = book.editor.steps();
    fs::write(&garden, picture("2")).unwrap();
    assert_eq!(book.import(&garden), "asset:images/bahce-resmi-2.png");
    assert_eq!(book.editor.steps()[0], steps[0] + 1);
    let voice = outside(&book, "a.ogg", b"OggS");
    let into = json!({"do": "import", "from": voice, "folder": "sesler/ayşe", "name": "Selam!"});
    let done = book.try_run(into).unwrap();
    assert_eq!(done["assets"], json!(["asset:sesler/ayşe/selam.ogg"]));
    let list = book.ask(json!({"ask": "assets"}));
    let expected = json!({"asset": first, "kind": "image", "size": 9, "uses": 0});
    let list = list.as_array().unwrap();
    assert!(list.len() == 3 && list.contains(&expected), "{list:?}");
    let movie = outside(&book, "a.png", b"GIF89a");
    let missing = format!("{movie}x");
    for (from, folder, not_found) in [
        (&movie, "x", false),
        (&missing, "x", true),
        (&garden, "../x", true),
    ] {
        let done = book.try_run(json!({"do": "import", "from": from, "folder": folder}));
        assert_eq!(
            matches!(done, Err(EditError::NotFound(_))),
            not_found,
            "{from}: {done:?}"
        );
        assert!(done.is_err());
    }
    book.check();
    fs::remove_dir_all(book.folder.with_extension("outside")).unwrap();
}

/// A scene with a picture, and scripts that show it too.
fn painted() -> (Book, String, String) {
    let (mut book, _, one, _) = story();
    book.put_asset("images/a.png", &picture("a"));
    book.put_asset("images/b.png", &picture("b"));
    book.put_asset("locales/en/images/a.png", &picture("en"));
    book.put_asset(
        "scripts/s.luau",
        b"show('images/a.png', \"asset:images/b.png\")",
    );
    let object = book.at(&one)["objects"][0]["id"].clone();
    let sprite = json!({"type": "rowl.sprite", "data": {"image": "asset:images/a.png"}});
    let sprite = book.run(json!({"do": "add_component", "object": object, "component": sprite}));
    let script = json!({"type": "rowl.script", "data": {"code": "show(\"images/a.png\")"}});
    let script = book.run(json!({"do": "add_component", "object": object, "component": script}));
    (book, sprite, script)
}

#[test]
fn a_new_name_is_known_wherever_the_old_one_was() {
    let (mut book, sprite, script) = painted();
    let moved = json!({"do": "move_asset", "from": "asset:images/a.png", "to": "asset:köy/ev.png"});
    book.try_run(moved).unwrap();
    assert_eq!(book.at(&sprite)["data"]["image"], "asset:köy/ev.png");
    assert_eq!(book.at(&script)["data"]["code"], "show(\"köy/ev.png\")");
    let files = book.files();
    assert_eq!(
        files["assets/scripts/s.luau"],
        "show('köy/ev.png', \"asset:images/b.png\")"
    );
    assert!(files.contains_key("assets/locales/en/köy/ev.png"));
    assert!(!files.contains_key("assets/images/a.png"));
    book.check();
    // All of a folder.
    let moved = json!({"do": "move_asset", "from": "asset:köy/", "to": "asset:images/köy/"});
    book.try_run(moved).unwrap();
    assert_eq!(book.at(&sprite)["data"]["image"], "asset:images/köy/ev.png");
    book.check();
    for (from, to) in [
        ("asset:images/b.png", "asset:images/köy/ev.png"),
        ("asset:images/b.png", "asset:images/b.ogg"),
        ("asset:images/b.png", "asset:images/"),
        ("asset:images/none.png", "asset:images/c.png"),
        ("images/b.png", "asset:images/c.png"),
    ] {
        let done = book.try_run(json!({"do": "move_asset", "from": from, "to": to}));
        assert!(done.is_err(), "{from} {to}");
    }
    let itself = json!({"do": "move_asset", "from": "asset:images/", "to": "asset:images/"});
    let steps = book.editor.steps();
    book.try_run(itself).unwrap();
    assert_eq!(book.editor.steps(), steps);
}

#[test]
fn an_asset_goes_away_with_its_uses() {
    let (mut book, sprite, _) = painted();
    let instead = json!({"do": "remove_assets", "assets": ["asset:images/a.png"],
        "to": "asset:images/b.png"});
    book.try_run(instead).unwrap();
    assert_eq!(book.at(&sprite)["data"]["image"], "asset:images/b.png");
    assert!(!book.files().contains_key("assets/locales/en/images/a.png"));
    let itself = json!({"do": "remove_assets", "assets": ["asset:images/b.png"],
        "to": "asset:images/b.png"});
    assert!(book.try_run(itself).is_err());
    book.try_run(json!({"do": "remove_assets", "assets": ["asset:images/"]}))
        .unwrap();
    assert_eq!(book.at(&sprite)["data"]["image"], Json::Null);
    book.check();
}

#[test]
fn another_file_takes_the_place_of_an_asset() {
    let (mut book, _, _) = painted();
    let new = outside(&book, "new.png", &picture("new"));
    let replace = json!({"do": "replace_asset", "asset": "asset:images/a.png", "from": new});
    book.try_run(replace.clone()).unwrap();
    assert_eq!(
        fs::read(book.folder.join("assets/images/a.png")).unwrap(),
        picture("new")
    );
    // Another program painted it over. That is a step like any other.
    book.put_asset("images/a.png", &picture("outside"));
    book.try_run(replace).unwrap();
    book.check();
    for expected in ["outside", "new", "a"] {
        book.try_run(json!({"do": "undo"})).unwrap();
        let now = fs::read(book.folder.join("assets/images/a.png")).unwrap();
        assert_eq!(now, picture(expected));
    }
    let voice = outside(&book, "a.ogg", b"OggS");
    let wrong = json!({"do": "replace_asset", "asset": "asset:images/a.png", "from": voice});
    assert!(matches!(book.try_run(wrong), Err(EditError::Invalid(_))));
    fs::remove_dir_all(book.folder.with_extension("outside")).unwrap();
}

#[test]
fn scripts_are_written_like_everything_else() {
    let mut book = Book::new();
    let write = |asset: &str, text: &str| json!({"do": "write_script", "asset": asset, "text": text, "join": true});
    for text in ["s", "sh", "show()"] {
        book.try_run(write("asset:scripts/a.luau", text)).unwrap();
    }
    assert_eq!(book.editor.steps(), [1, 0]);
    assert_eq!(book.files()["assets/scripts/a.luau"], "show()");
    assert!(book.try_run(write("asset:scripts/a.png", "x")).is_err());
    book.check();
}

#[test]
fn a_name_that_only_works_on_windows_is_told() {
    let (mut book, sprite, _) = painted();
    book.run(json!({"do": "set", "target": sprite, "path": "/data/image",
        "value": "asset:Images/A.png"}));
    let wrong = book.ask(json!({"ask": "problems"}));
    assert_eq!(
        (&wrong[0]["code"], &wrong[1]),
        (&json!("editor.asset_case"), &Json::Null)
    );
}

#[test]
fn what_is_new_can_have_an_id_that_is_known_before() {
    let mut book = Book::new();
    book.run(json!({"do": "add_chapter", "title": "Bir"}));
    let start = book.run(json!({"do": "add_scene", "title": "Bahçe"}));
    let [scene, object, person] =
        [Id::new_v7(), Id::new_v7(), Id::new_v7()].map(|id| id.to_string());
    book.try_run(json!({"do": "many", "label": "story", "commands": [
        {"do": "add_file", "id": person, "kind": "character", "name": "Nuri",
            "data": {"color": "#f6d98e", "expressions": {"calm": {}, "angry": {}}}},
        {"do": "add_scene", "id": scene, "title": "Ev"},
        {"do": "add_object", "id": object, "scene": scene, "name": "talk", "components": [
            {"type": "rowl.dialogue", "data": {"lines": [{"text": "Hi", "speaker_character": person}]}}]},
        {"do": "link", "from": start, "to": scene},
    ]}))
    .unwrap();
    let outline = book.ask(json!({"ask": "outline"}));
    let known = &outline["characters"][0];
    assert_eq!(known["id"], json!(person));
    assert_eq!(known["name"], "Nuri");
    assert_eq!(known["color"], "#f6d98e");
    assert_eq!(known["expressions"], json!(["angry", "calm"]));
    let made = book.ask(json!({"ask": "scene", "id": scene}));
    assert_eq!(made["objects"][0]["id"], json!(object));
    // One step, and nothing gets an id twice.
    for taken in [&scene, &object, &person] {
        let again = json!({"do": "add_scene", "id": taken, "title": "x"});
        assert!(matches!(book.try_run(again), Err(EditError::Invalid(_))));
    }
    book.try_run(json!({"do": "undo"})).unwrap();
    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(outline["scenes"].as_array().unwrap().len(), 1);
    assert_eq!(outline["characters"], json!([]));
}

#[test]
fn scenes_stand_as_players_come_to_them() {
    let (mut book, chapter, one, two) = story();
    // Nobody comes to this one, though its file is the first.
    let alone = book.run(json!({"do": "add_scene", "title": "Ada"}));
    let last = book.run(json!({"do": "add_scene", "title": "Akşam", "after": two}));
    let other = book.run(json!({"do": "add_scene", "title": "Bağ"}));
    book.run(json!({"do": "link", "from": one, "to": other}));
    // Neither to this one, but it leads to one whose file is before its own.
    let far = book.run(json!({"do": "add_scene", "title": "Zirve"}));
    let near = book.run(json!({"do": "add_scene", "title": "Koy", "after": far}));
    // Round and round.
    book.run(json!({"do": "link", "from": last, "to": one}));
    let order = |book: &mut Book| -> Vec<Json> {
        let outline = book.ask(json!({"ask": "outline"}));
        let scenes = outline["scenes"].as_array().unwrap();
        scenes.iter().map(|scene| scene["id"].clone()).collect()
    };
    assert_eq!(
        order(&mut book),
        [&one, &two, &last, &other, &alone, &far, &near].map(|id| json!(id))
    );
    let next = book.run(json!({"do": "add_chapter", "title": "Sonra"}));
    assert_ne!(next, chapter);
    let project = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    let id = project.as_str().unwrap();
    book.run(json!({"do": "set", "target": id, "path": "/start_scene", "value": last}));
    assert_eq!(
        order(&mut book),
        [&last, &one, &two, &other, &alone, &far, &near].map(|id| json!(id))
    );
    book.check();
}

#[test]
fn the_whole_story_is_seen_at_once() {
    let (mut book, chapter, one, two) = story();
    let flow = book.ask(json!({"ask": "flow"}));
    assert_eq!(flow["start"], one);
    let first = &flow["scenes"][0];
    assert_eq!(
        (&first["title"], &first["begins"], &first["lines"]),
        (&json!("Bahçe"), &json!("Selam."), &json!(1))
    );
    assert_eq!(first["chapter"], chapter);
    assert_eq!(first["options"][0]["text"], "Eve");
    assert_eq!(first["options"][0]["to"], two);
    assert_eq!(first["next"][0]["to"], two);
    assert_eq!(flow["scenes"][1]["begins"], Json::Null);
    assert_eq!(flow["canvas"]["scenes"][&one]["y"], 20.5);

    let color = json!({"do": "set", "target": "file:.rowl-editor/layout.json",
        "path": format!("/scenes/{one}/color"), "value": "blue"});
    book.run(color);
    book.run(json!({"do": "place", "scenes": {&one: [1, 2], &two: [301, 52]}}));
    let place =
        |book: &mut Book, id: &str| book.at("file:.rowl-editor/layout.json")["scenes"][id].clone();
    assert_eq!(
        place(&mut book, &one),
        json!({"color": "blue", "x": 1.0, "y": 2.0})
    );
    let nobody = json!({"do": "place", "scenes": {&chapter: [0, 0]}});
    assert!(book.try_run(nobody).is_err());

    // Copies come beside what they are made of, or where somebody wants them.
    let made = book
        .try_run(json!({"do": "duplicate", "ids": [one, two]}))
        .unwrap()["made"]
        .clone();
    assert_eq!(
        place(&mut book, made[0].as_str().unwrap()),
        json!({"color": "blue", "x": 41.0, "y": 42.0})
    );
    assert_eq!(place(&mut book, made[1].as_str().unwrap())["x"], 341.0);
    let clip = book.ask(json!({"ask": "copy", "ids": [one, two]}));
    let paste = json!({"do": "paste", "what": clip, "at": [1000, 500]});
    let made = book.try_run(paste).unwrap()["made"].clone();
    assert_eq!(place(&mut book, made[1].as_str().unwrap())["x"], 1300.0);
    assert_eq!(place(&mut book, made[1].as_str().unwrap())["y"], 550.0);
    book.run(json!({"do": "undo"}));
    assert_eq!(place(&mut book, made[1].as_str().unwrap()), Json::Null);

    // One of which nobody knows the place comes under the others, and its color stays.
    let three = book.run(json!({"do": "add_scene", "title": "Koy"}));
    book.run(
        json!({"do": "set", "target": "file:.rowl-editor/layout.json",
        "path": format!("/scenes/{three}/color"), "value": "red"}),
    );
    let clip = book.ask(json!({"ask": "copy", "ids": [one, three]}));
    let paste = json!({"do": "paste", "what": clip, "at": [1000, 500]});
    let made = book.try_run(paste).unwrap()["made"].clone();
    assert_eq!(
        [0, 1].map(|at| place(&mut book, made[at].as_str().unwrap())),
        [
            json!({"color": "blue", "x": 1000.0, "y": 500.0}),
            json!({"color": "red", "x": 1000.0, "y": 700.0})
        ]
    );
    // What cannot be understood is not written over.
    let odd = json!({"do": "set", "target": "file:.rowl-editor/layout.json",
        "path": "/scenes", "value": ["?"]});
    if book.try_run(odd).is_ok() {
        assert!(
            book.try_run(json!({"do": "place", "scenes": {&one: [1, 2]}}))
                .is_err()
        );
        book.run(json!({"do": "undo"}));
    }
    book.check();
}

#[test]
fn what_can_be_chosen_is_in_the_outline() {
    let (mut book, _, scene, _) = story();
    let style = book.run(json!({"do": "add_file", "kind": "style", "name": "Kutu"}));
    let money = json!({"id": "00000000-0000-7000-8000-0000000000f1", "name": "para",
        "type": "list<int>", "default": []});
    book.run(json!({"do": "set", "target": "file:variables.json", "path": "/variables", "value": [money]}));
    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(outline["styles"][0]["id"], style.as_str());
    assert_eq!(outline["styles"][0]["name"], "Kutu");
    assert_eq!(
        outline["variables"],
        json!([{"id": "00000000-0000-7000-8000-0000000000f1", "name": "para", "type": "list<int>"}])
    );

    let object = book.run(json!({"do": "add_object", "scene": scene, "name": "Kedi",
        "components": [{"type": "rowl.transform", "data": {"layer": 3}}]}));
    let own = |book: &mut Book| {
        let scene = book.ask(json!({"ask": "scene", "id": scene}));
        let objects = scene["objects"].as_array().unwrap().clone();
        (objects.into_iter().find(|one| one["id"] == object.as_str())).unwrap()
    };
    let cat = own(&mut book);
    assert_eq!((&cat["layer"], &cat["locked"]), (&json!(3), &json!(false)));
    book.run(json!({"do": "set", "target": object, "path": "/locked", "value": true}));
    assert_eq!(own(&mut book)["locked"], true);
    // The game does not mind, and a copy is locked too.
    assert_eq!(book.ask(json!({"ask": "problems"})), json!([]));
    book.check();
}

/// A character with two layers and two expressions, who stands in a scene and speaks there.
fn actress() -> (Book, String, String) {
    let (mut book, _, one, _) = story();
    let who = book.run(json!({"do": "add_file", "kind": "character", "name": "Lale", "data": {
        "layers": [{"name": "gövde", "image": "asset:images/a.png"}, {"name": "yüz/ağız"}],
        "expressions": {"mutlu": {"yüz/ağız": "asset:images/b.png"}, "kışlık": {"gövde": {"opacity": 0.5}, "yüz/ağız": null}}}}));
    book.run(
        json!({"do": "add_object", "scene": one, "name": "Lale", "components": [
        {"type": "rowl.character", "data": {"definition": who, "expression": "kışlık,mutlu"}}]}),
    );
    let lines = |own: Json| {
        let mut data = json!({"lines": [{"text": "A", "expression": "mutlu"}, {"text": "B"}, {"text": "C", "expression": "mutluluk"}]});
        data.as_object_mut()
            .unwrap()
            .extend(own.as_object().unwrap().clone());
        json!({"do": "add_object", "scene": one, "name": "Konuşma", "components": [{"type": "rowl.dialogue", "data": data}]})
    };
    book.run(lines(json!({"speaker_character": who})));
    book.run(lines(json!({"speaker": "Lale"})));
    book.run(lines(json!({"speaker": "Başkası"})));
    (book, who, one)
}

fn asked(book: &mut Book, scene: &str) -> Vec<Json> {
    let scene = book.at(scene);
    let objects = scene["objects"].as_array().unwrap()[1..].iter();
    let of = |object: &Json| {
        let mut own = object["components"].as_array().unwrap().iter();
        let own = own.find(|own| own["type"] == "rowl.character" || own["type"] == "rowl.dialogue");
        let data = &own.unwrap()["data"];
        match data.get("lines") {
            Some(lines) => lines[0]["expression"].clone(),
            None => data["expression"].clone(),
        }
    };
    objects.map(of).collect()
}

#[test]
fn an_expression_has_the_same_name_everywhere() {
    let (mut book, who, one) = actress();
    let uses = |book: &mut Book, name: &str| {
        book.ask(json!({"ask": "uses", "what": who, "expression": name}))
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(
        (
            uses(&mut book, "mutlu"),
            uses(&mut book, "kışlık"),
            uses(&mut book, "yok")
        ),
        (3, 1, 0)
    );
    let command = |from: &str, to: Json| json!({"do": "rename_expression", "character": who, "from": from, "to": to});
    for (from, to) in [
        ("yok", "a"),
        ("mutlu", "kışlık"),
        ("mutlu", " "),
        ("mutlu", "a, b"),
    ] {
        assert!(
            book.try_run(command(from, to.into())).is_err(),
            "{from} {to}"
        );
    }
    book.run(command("mutlu", " 1 ".into()));
    assert_eq!(asked(&mut book, &one), ["kışlık, 1", "1", "1", "mutlu"]);
    let all = book.at(&who)["expressions"].clone();
    assert_eq!(all["1"], json!({"yüz/ağız": "asset:images/b.png"}));
    assert_eq!(all.as_object().unwrap().len(), 2);
    // Another one that only begins like it is not the same.
    assert_eq!(uses(&mut book, "1"), 3);

    book.run(command("1", Json::Null));
    assert_eq!(asked(&mut book, &one), ["kışlık", "", "", "mutlu"]);
    assert_eq!(book.at(&who)["expressions"].as_object().unwrap().len(), 1);
    assert!(
        book.try_run(json!({"do": "rename_expression", "character": one, "from": "a"}))
            .is_err()
    );
    book.check_steps();
}

#[test]
fn a_layer_has_the_same_name_in_every_expression() {
    let (mut book, who, _) = actress();
    let command =
        |at: usize, to: Json| json!({"do": "rename_layer", "character": who, "at": at, "to": to});
    assert!(book.try_run(command(1, "gövde".into())).is_err());
    assert!(book.try_run(command(1, "".into())).is_err());
    assert!(book.try_run(command(2, "x".into())).is_err());
    book.run(command(1, "yüz".into()));
    let now = book.at(&who);
    assert_eq!(now["layers"][1], json!({"name": "yüz"}));
    assert_eq!(
        now["expressions"],
        json!({"mutlu": {"yüz": "asset:images/b.png"}, "kışlık": {"gövde": {"opacity": 0.5}, "yüz": null}})
    );
    book.run(command(1, Json::Null));
    let now = book.at(&who);
    assert_eq!(now["layers"].as_array().unwrap().len(), 1);
    assert_eq!(
        now["expressions"],
        json!({"mutlu": {}, "kışlık": {"gövde": {"opacity": 0.5}}})
    );
    // Two of the same name are told apart only by their place.
    book.run(json!({"do": "insert", "target": who, "path": "/layers", "value": {"name": "gövde"}}));
    book.run(command(0, "alt".into()));
    assert_eq!(
        book.at(&who)["expressions"]["kışlık"],
        json!({"gövde": {"opacity": 0.5}})
    );
    book.check_steps();
}

#[test]
fn values_of_a_character_that_are_not_there_yet_are_made() {
    let (mut book, who, _) = actress();
    for (path, value) in [
        ("/speaking/scale", json!(1.1)),
        ("/layers/0/flipbook/fps", json!(8)),
        ("/expressions/yeni/yüz~1ağız", json!("asset:images/a.png")),
        ("/expressions/7", json!({})),
    ] {
        book.run(json!({"do": "set", "target": who, "path": path, "value": value}));
    }
    let now = book.at(&who);
    assert_eq!(now["speaking"]["scale"], 1.1);
    assert_eq!(now["layers"][0]["flipbook"]["fps"], 8);
    assert_eq!(now["expressions"]["yeni"]["yüz/ağız"], "asset:images/a.png");
    assert_eq!(now["expressions"]["7"], json!({}));
    book.check_steps();
}

#[test]
fn a_layer_of_an_expression_can_have_every_value() {
    let (mut book, who, _) = actress();
    let mut set = |path: &str, value: Json| {
        book.run(json!({"do": "set", "target": who, "path": path, "value": value}));
        book.at(&who)["expressions"].clone()
    };
    // It was only an image.
    let now = set("/expressions/mutlu/yüz~1ağız/opacity", json!(0.5));
    assert_eq!(
        now["mutlu"]["yüz/ağız"],
        json!({"image": "asset:images/b.png", "opacity": 0.5})
    );
    // It was as always.
    let now = set("/expressions/mutlu/gövde/shift", json!([1, 2]));
    assert_eq!(
        now["mutlu"]["gövde"],
        json!({"image": "asset:images/a.png", "shift": [1, 2]})
    );
    // It was not seen at all.
    let now = set(
        "/expressions/kışlık/yüz~1ağız/image",
        json!("asset:images/a.png"),
    );
    assert_eq!(
        now["kışlık"]["yüz/ağız"],
        json!({"image": "asset:images/a.png"})
    );
    let now = set("/expressions/kışlık/gövde/flipbook/fps", json!(3));
    assert_eq!(
        now["kışlık"]["gövde"],
        json!({"opacity": 0.5, "flipbook": {"fps": 3}})
    );
    // All of it at once is only what it is.
    let now = set("/expressions/mutlu/gövde", json!("asset:images/b.png"));
    assert_eq!(now["mutlu"]["gövde"], "asset:images/b.png");
    book.run(json!({"do": "insert", "target": who, "path": "/expressions/mutlu/gövde/talk", "value": "asset:images/a.png"}));
    assert_eq!(
        book.at(&who)["expressions"]["mutlu"]["gövde"],
        json!({"image": "asset:images/b.png", "talk": ["asset:images/a.png"]})
    );
    book.check_steps();
}

#[test]
fn others_keep_their_expressions_and_layers_their_own_values() {
    let (mut book, who, one) = actress();
    let other = book.run(json!({"do": "add_file", "kind": "character", "name": "Ada"}));
    book.run(
        json!({"do": "add_object", "scene": one, "name": "Ada", "components": [
        {"type": "rowl.character", "data": {"definition": other, "expression": "mutlu"}}]}),
    );
    book.run(json!({"do": "rename_expression", "character": who, "from": "mutlu", "to": "neşeli"}));
    assert_eq!(
        asked(&mut book, &one),
        ["kışlık, neşeli", "neşeli", "neşeli", "mutlu", "mutlu"]
    );
    // Only what an expression changes about a layer has to be opened first.
    book.run(json!({"do": "set", "target": who, "path": "/layers/0/flipbook", "value": {}}));
    book.run(json!({"do": "set", "target": who, "path": "/layers/0/flipbook/columns", "value": 2}));
    let layer = &book.at(&who)["layers"][0];
    assert_eq!(
        layer,
        &json!({"name": "gövde", "image": "asset:images/a.png", "flipbook": {"columns": 2}})
    );
}

#[test]
fn a_variable_has_another_name_everywhere() {
    let (mut book, _, one, _) = story();
    let coin = book.run(json!({"do": "add_variable", "name": "coin", "type": "int"}));
    let goal = json!({"do": "add_variable", "name": "goal", "type": "list<int>", "default": [3]});
    let goal = book.run(goal);
    let written = book.at("file:variables.json");
    assert_eq!(
        written["variables"],
        json!([{"id": coin, "name": "coin", "type": "int", "default": 0},
            {"id": goal, "name": "goal", "type": "list<int>", "default": [3]}])
    );
    for (name, kind) in [
        ("coin", "int"),
        ("", "int"),
        ("para birimi", "int"),
        ("end", "int"),
        ("x", "money"),
    ] {
        let wrong = json!({"do": "add_variable", "name": name, "type": kind});
        assert!(matches!(book.try_run(wrong), Err(EditError::Invalid(_))));
    }

    let says = book.component(&one, 0, "rowl.dialogue");
    let asks = book.component(&one, 0, "rowl.choice");
    let screen = book.run(json!({"do": "add_screen", "name": "HUD"}));
    let part = json!({"id": Id::new_v7().to_string(), "type": "text", "text": "{var_coin} {coin}",
        "when": "var_coin > 0 and coin"});
    let root = json!({"id": Id::new_v7().to_string(), "type": "box", "children": [part]});
    book.run(json!({"do": "set", "target": screen, "path": "/root", "value": root}));
    let line = book.at(&says)["data"]["lines"][0]["content_id"].clone();
    let line = line.as_str().unwrap();
    for (target, path, value) in [
        (&*says, "/data/lines/0/text", json!("{coin} coins, a coin")),
        (&asks, "/data/options/0/when", json!("coin >= 2 and coins")),
        (
            "file:locales/tr.json",
            "/entries",
            json!({line: {"text": "{coin} para"}}),
        ),
    ] {
        book.run(json!({"do": "set", "target": target, "path": path, "value": value}));
    }
    let script = json!({"do": "write_script", "asset": "asset:scripts/shop.luau",
        "text": "coin = coin - 1 -- coin\nrowl.var_set(\"coin\", 2)"});
    book.run(script);
    let uses = |book: &mut Book| {
        let uses = book.ask(json!({"ask": "uses", "what": coin}));
        uses.as_array().unwrap().len()
    };
    // Two in the scene, one in a translation, two in the screen, two lines of the script.
    assert_eq!(uses(&mut book), 7);
    let before = book.files();

    for wrong in ["goal", "", "2x", "not"] {
        let wrong = json!({"do": "rename_variable", "id": coin, "to": wrong});
        assert!(matches!(book.try_run(wrong), Err(EditError::Invalid(_))));
    }
    let wrong = json!({"do": "rename_variable", "id": one, "to": "x"});
    assert!(matches!(book.try_run(wrong), Err(EditError::NotFound(_))));
    assert_eq!(book.files(), before);

    let done = book
        .try_run(json!({"do": "rename_variable", "id": coin, "to": " gold "}))
        .unwrap();
    assert_eq!(done["about"], coin);
    let last = book.ask(json!({"ask": "history", "count": 1}));
    assert_eq!(
        (&last[0]["command"], &last[0]["name"]),
        (&json!("rename_variable"), &json!(" gold "))
    );
    assert_eq!(uses(&mut book), 7);
    assert_eq!(
        book.at("file:variables.json")["variables"][0]["name"],
        "gold"
    );
    assert_eq!(
        book.at(&says)["data"]["lines"][0]["text"],
        "{gold} coins, a coin"
    );
    assert_eq!(
        book.at(&asks)["data"]["options"][0]["when"],
        "gold >= 2 and coins"
    );
    let part = book.at(&screen)["root"]["children"][0].clone();
    assert_eq!(
        (&part["text"], &part["when"]),
        (&json!("{var_gold} {coin}"), &json!("var_gold > 0 and coin"))
    );
    // A screen that asks for what nobody has made stays empty, so somebody has to say it.
    let empty = |book: &mut Book| -> Vec<Json> {
        let all = book.ask(json!({"ask": "problems"}));
        let all = all.as_array().unwrap().iter();
        let ours = all.filter(|one| one["code"] == "editor.nothing_to_show");
        ours.map(|one| json!([one["what"], one["at"]])).collect()
    };
    assert!(empty(&mut book).is_empty());
    for (path, value) in [
        ("/root/children/0/text", "{var_gol} {coin}"),
        ("/root/children/0/when", "var_silver > 0 and var_gold > 1"),
    ] {
        book.run(json!({"do": "set", "target": screen, "path": path, "value": value}));
    }
    let found = empty(&mut book);
    assert_eq!(found.len(), 2);
    assert!(found.contains(&json!(["gol", "/text"])));
    assert!(found.contains(&json!(["silver", "/when"])));
    for _ in 0..2 {
        book.run(json!({"do": "undo"}));
    }
    // The name that the story has for it means nothing there, unless screens know it themselves.
    let plain = |book: &mut Book| -> Vec<Json> {
        let all = book.ask(json!({"ask": "problems"}));
        let all = all.as_array().unwrap().iter();
        let ours = all.filter(|one| one["code"] == "editor.story_name");
        ours.map(|one| json!([one["what"], one["at"]])).collect()
    };
    assert!(plain(&mut book).is_empty());
    for (path, value) in [
        ("/root/children/0/text", "{gold} {title} {var_gold}"),
        ("/root/children/0/when", "playing and gold > 1"),
    ] {
        book.run(json!({"do": "set", "target": screen, "path": path, "value": value}));
    }
    let found = plain(&mut book);
    assert_eq!(found.len(), 2);
    assert!(found.contains(&json!(["gold", "/text"])));
    assert!(found.contains(&json!(["gold", "/when"])));
    for _ in 0..2 {
        book.run(json!({"do": "undo"}));
    }
    assert_eq!(
        book.at("file:locales/tr.json")["entries"][line]["text"],
        "{gold} para"
    );
    let script = &book.files()["assets/scripts/shop.luau"];
    assert_eq!(
        *script,
        "gold = gold - 1 -- coin\nrowl.var_set(\"gold\", 2)"
    );
    // It is one step.
    book.run(json!({"do": "undo"}));
    assert_eq!(book.files(), before);

    // What it begins with fits its type.
    let mut turn = |kind: &str| {
        let set = json!({"do": "set", "target": coin, "path": "/type", "value": kind});
        book.run(set);
        book.at("file:variables.json")["variables"][0]["default"].clone()
    };
    for (kind, expected) in [
        ("string", json!("0")),
        ("bool", json!(false)),
        ("float", json!(0)),
        ("list<string>", json!([])),
        ("map<string,int>", json!({})),
        ("string", json!("")),
        ("int", json!(0)),
    ] {
        assert_eq!(turn(kind), expected, "{kind}");
    }
    // Only another type makes it fit; what somebody writes stays.
    let wrong = json!({"do": "set", "target": coin, "path": "/default", "value": "12"});
    if book.try_run(wrong).is_ok() {
        assert_eq!(
            book.at("file:variables.json")["variables"][0]["default"],
            "12"
        );
    }
}

#[test]
fn a_font_is_known_by_its_name() {
    let (mut book, _, one, _) = story();
    book.put_asset("fonts/hand/Ink.ttf", b"\0\x01\0\0 1");
    book.put_asset("fonts/Plain.otf", b"OTTO");
    let project = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    let project = project.as_str().unwrap();
    let style = json!({"do": "add_file", "kind": "style", "name": "Box",
        "data": {"font_family": "hand/Ink", "option": {"font_family": "Plain"}}});
    let style = book.run(style);
    let says = book.component(&one, 0, "rowl.dialogue");
    for (target, path, value) in [
        (project, "/font", "hand/Ink"),
        (&*style, "/speaker_font_family", "hand/Ink"),
        (
            &*says,
            "/data/lines/0/text",
            "font hand/Ink <font=hand/Ink>a</font> <font= \"hand/Ink\" >b</font>",
        ),
    ] {
        book.run(json!({"do": "set", "target": target, "path": path, "value": value}));
    }
    let count = |book: &mut Book, font: &str| {
        let list = book.ask(json!({"ask": "assets"}));
        let mut list = list.as_array().unwrap().iter();
        let own = list.find(|one| one["asset"] == font).unwrap();
        let uses = book.ask(json!({"ask": "uses", "what": font}));
        (
            own["uses"].as_u64().unwrap(),
            uses.as_array().unwrap().len(),
        )
    };
    // Twice in one line, which is one place.
    assert_eq!(count(&mut book, "asset:fonts/hand/Ink.ttf"), (5, 4));
    assert_eq!(count(&mut book, "asset:fonts/Plain.otf"), (1, 1));
    let moved = json!({"do": "move_asset", "from": "asset:fonts/hand/", "to": "asset:fonts/pen/"});
    book.try_run(moved).unwrap();
    assert_eq!(count(&mut book, "asset:fonts/pen/Ink.ttf"), (5, 4));
    assert_eq!(book.at(project)["font"], "pen/Ink");
    assert_eq!(
        book.at(&says)["data"]["lines"][0]["text"],
        "font hand/Ink <font=pen/Ink>a</font> <font= \"pen/Ink\" >b</font>"
    );
    let instead = json!({"do": "remove_assets", "assets": ["asset:fonts/Plain.otf"],
        "to": "asset:fonts/pen/Ink.ttf"});
    book.try_run(instead).unwrap();
    assert_eq!(book.at(&style)["option"]["font_family"], "pen/Ink");
    // Another file has the same name, so nothing is lost.
    book.put_asset("fonts/pen/Ink.otf", b"OTTO");
    let gone = json!({"do": "remove_assets", "assets": ["asset:fonts/pen/Ink.otf"]});
    book.try_run(gone).unwrap();
    assert_eq!(book.at(project)["font"], "pen/Ink");
    // A folder in itself.
    for (from, to, name) in [
        ("asset:fonts/pen/", "asset:fonts/pen/pen/", "pen/pen/Ink"),
        ("asset:fonts/pen/pen/", "asset:fonts/pen/", "pen/Ink"),
    ] {
        book.try_run(json!({"do": "move_asset", "from": from, "to": to}))
            .unwrap();
        assert_eq!(book.at(project)["font"], name);
    }
    let gone = json!({"do": "remove_assets", "assets": ["asset:fonts/pen/Ink.ttf"]});
    book.try_run(gone).unwrap();
    let look = book.at(&style);
    assert!(look.get("font_family").is_none() && look.get("speaker_font_family").is_none());
    assert_eq!(look["option"], json!({}));
    assert!(book.at(project).get("font").is_none());
}

/// Everything that can be translated, by what the author wrote or the name of the word.
fn told(book: &mut Book, language: &str) -> BTreeMap<String, Json> {
    let rows = book.ask(json!({"ask": "translations", "language": language}));
    let rows = rows.as_array().unwrap().iter().map(|row| {
        let own = match &row["kind"] {
            kind if kind == "word" => &row["id"],
            _ if row["own"] == "" => &row["own_alt"],
            _ => &row["own"],
        };
        (own.as_str().unwrap().to_owned(), row.clone())
    });
    rows.collect()
}

fn states(book: &mut Book) -> Vec<(String, bool, bool, Vec<i64>)> {
    let all = book.ask(json!({"ask": "languages"}));
    let all = all["languages"].as_array().unwrap().iter().map(|one| {
        let count = |name: &str| one[name].as_i64().unwrap();
        let is = |name: &str| one[name].as_bool().unwrap();
        (
            one["language"].as_str().unwrap().to_owned(),
            is("is_first"),
            is("is_shown"),
            ["old", "missing"].map(count).to_vec(),
        )
    });
    all.collect()
}

#[test]
fn a_game_gets_languages() {
    let (mut book, _, one, _) = story();
    assert_eq!(states(&mut book), []);
    let all = book.ask(json!({"ask": "languages"}));
    assert!(
        all["known"]
            .as_array()
            .unwrap()
            .contains(&json!({"language": "de", "name": "Deutsch"}))
    );
    // Texts that somebody wrote before there was a language for them.
    let entries = json!({one.clone(): {"text": "Garden"}});
    book.run(
        json!({"do": "set", "target": "file:locales/en.json", "path": "/entries",
        "value": entries}),
    );
    assert_eq!(states(&mut book)[0].0, "en");

    let before = book.files();
    book.run(json!({"do": "add_language", "language": "tr_TR.UTF-8"}));
    let project = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    let project = project.as_str().unwrap().to_owned();
    assert_eq!(
        book.at(&project)["languages"],
        json!(["tr-TR", "en"]),
        "what players could choose stays"
    );
    assert!(!book.files().contains_key("locales/tr-TR.json"));
    let done = book.try_run(json!({"do": "add_language", "language": "de"}));
    assert_eq!(done.unwrap()["about"], "file:locales/de.json");
    let last = book.ask(json!({"ask": "history", "count": 1}));
    assert_eq!(last[0]["name"], "de");
    assert_eq!(book.at("file:locales/de.json")["locale"], "de");
    // Any language, also one that somebody made up.
    book.run(json!({"do": "add_language", "language": "qya", "name": " Quenya "}));
    assert_eq!(book.at("file:locales/qya.json")["name"], "Quenya");
    let names = book.ask(json!({"ask": "languages"}));
    let names = names["languages"].as_array().unwrap().iter();
    let names: Vec<&str> = names.map(|one| one["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["tr-TR", "English", "Deutsch", "Quenya"]);

    for wrong in [
        json!({"do": "add_language", "language": "de"}),
        json!({"do": "add_language", "language": "not a language"}),
        json!({"do": "remove_language", "language": "tr-TR"}),
        json!({"do": "translate", "language": "", "texts": []}),
    ] {
        let told = book.try_run(wrong.clone());
        assert!(matches!(told, Err(EditError::Invalid(_))), "{wrong}");
    }
    for wrong in [
        json!({"do": "remove_language", "language": "fr"}),
        json!({"do": "translate", "language": "fr", "texts": []}),
        json!({"do": "translate", "language": "de", "texts": [{"id": "word", "text": "x"}]}),
        json!({"do": "translate", "language": "de",
            "texts": [{"id": Id::new_v7().to_string(), "text": "x"}]}),
    ] {
        let told = book.try_run(wrong.clone());
        assert!(matches!(told, Err(EditError::NotFound(_))), "{wrong}");
    }

    // A language that players cannot choose yet is still there.
    book.run(json!({"do": "set", "target": project, "path": "/languages",
        "value": ["tr-TR", "en", "qya"]}));
    let shown = states(&mut book).into_iter();
    let shown: Vec<_> = shown
        .map(|(tag, first, shown, _)| (tag, first, shown))
        .collect();
    let expected = [
        ("tr-TR", true, true),
        ("en", false, true),
        ("qya", false, true),
        ("de", false, false),
    ];
    assert_eq!(
        shown,
        expected.map(|(tag, first, shown)| (tag.to_owned(), first, shown))
    );
    // It gets its place back with all that it has.
    book.run(json!({"do": "add_language", "language": "de"}));
    book.run(json!({"do": "write_in", "language": "en"}));
    assert_eq!(book.at(&project)["languages"], json!(["en", "qya", "de"]));
    // What is written in the one before is not hidden.
    book.run(json!({"do": "write_in", "language": "de"}));
    assert_eq!(book.at(&project)["languages"], json!(["de", "en", "qya"]));
    book.run(json!({"do": "write_in", "language": "qya"}));
    assert_eq!(book.at(&project)["languages"], json!(["qya", "de", "en"]));
    book.run(json!({"do": "write_in", "language": "en"}));
    assert_eq!(book.at(&project)["languages"], json!(["en", "qya", "de"]));
    for language in ["qya", "de"] {
        book.run(json!({"do": "remove_language", "language": language}));
    }
    assert_eq!(book.at(&project)["languages"], json!(["en"]));
    assert!(!book.files().contains_key("locales/qya.json"));
    for _ in 0..11 {
        book.run(json!({"do": "undo"}));
    }
    assert_eq!(book.files(), before);
    // The languages that are there already do not go away with the first word about it.
    fs::create_dir_all(book.folder.join("locales")).unwrap();
    let old = json!({"format": "rowl.locale/1", "locale": "fr", "name": "", "entries": {}});
    fs::write(book.folder.join("locales/fr.json"), old.to_string()).unwrap();
    book.editor.refresh().unwrap();
    book.run(json!({"do": "write_in", "language": "en"}));
    assert_eq!(book.at(&project)["languages"], json!(["en", "fr"]));
}

#[test]
fn everything_that_a_player_reads_can_be_translated() {
    let (mut book, _, one, _) = story();
    let anna = book.run(json!({"do": "add_file", "kind": "character", "name": "Anna"}));
    let says = book.component(&one, 0, "rowl.dialogue");
    let asks = book.component(&one, 0, "rowl.choice");
    let lines = json!([{"text": "Selam."}, {"text": "{coin} para.", "speaker_character": anna},
        {"text": "Ben de.", "speaker": "Anna"}, {"text": ""}]);
    for (target, path, value) in [
        (&says, "/data/lines", lines),
        (&asks, "/data/prompt", json!("Nereye?")),
        (&asks, "/data/options/0/locked_hint", json!("Kilitli")),
    ] {
        book.run(json!({"do": "set", "target": target, "path": path, "value": value}));
    }
    book.run(json!({"do": "add_variable", "name": "coin", "type": "int"}));
    let screen = book.run(json!({"do": "add_screen", "name": "HUD"}));
    let part = |text: &str, label: &str| json!({"id": Id::new_v7().to_string(), "type": "text", "text": text, "label": label});
    let parts = [
        part("Para {var_coin}", ""),
        part("{word_start}", ""),
        part("%", "Yüzde"),
    ];
    let root = json!({"id": Id::new_v7().to_string(), "type": "box", "children": parts});
    book.run(json!({"do": "set", "target": screen, "path": "/root", "value": root}));
    for language in ["tr", "de"] {
        book.run(json!({"do": "add_language", "language": language}));
    }

    let rows = book.ask(json!({"ask": "translations", "language": "de"}));
    let rows = rows.as_array().unwrap().clone();
    let known = |name: &str| {
        let rows = rows.iter().filter(|row| row["kind"] != "word");
        let texts = rows.map(|row| row[name].as_str().unwrap().to_owned());
        texts.collect::<Vec<_>>()
    };
    assert_eq!(
        known("own"),
        [
            "Kitap",
            "Anna",
            "Bahçe",
            "Selam.",
            "{coin} para.",
            "Ben de.",
            "Nereye?",
            "Eve",
            "Kilitli",
            "Ev",
            "Para {var_coin}",
            ""
        ]
    );
    assert_eq!(
        known("kind"),
        [
            "game", "name", "title", "line", "line", "line", "prompt", "option", "hint", "title",
            "screen", "screen"
        ]
    );
    assert_eq!(known("own_alt").last().unwrap(), "Yüzde");
    assert_eq!(known("place")[3], "Bahçe");
    assert_eq!(rows[3]["about"], says);
    assert_eq!(rows[3]["at"], "/data/lines/0/text");
    assert_eq!(rows[3]["scene"], one);
    let spot = |at: usize| {
        let of = |name: &str| rows[at][name].as_str().unwrap_or_default().to_owned();
        (of("about"), of("at"), of("scene"), of("place"))
    };
    let whole = |about: &Json, at: &str| (text_of(about), at.to_owned(), String::new());
    let game = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    for (row, (about, at, scene)) in [
        (0, whole(&game, "/name")),
        (1, whole(&json!(anna), "/name")),
    ] {
        assert_eq!((spot(row).0, spot(row).1, spot(row).2), (about, at, scene));
    }
    let title = (
        one.clone(),
        "/title".to_owned(),
        one.clone(),
        "Bahçe".to_owned(),
    );
    assert_eq!(spot(2), title);
    let part = &rows[rows.iter().position(|row| row["kind"] == "screen").unwrap()];
    assert_eq!(part["about"], parts[0]["id"]);
    assert_eq!(
        (&part["at"], &part["place"]),
        (&json!("/text"), &json!("HUD"))
    );
    let speakers = rows[3..7].iter();
    let speakers = speakers.map(|row| (row["own_speaker"].clone(), row["is_known"].clone()));
    assert_eq!(
        speakers.collect::<Vec<_>>(),
        [("Ayşe", false), ("Anna", true), ("Anna", true), ("", false)]
            .map(|(name, known)| (json!(name), json!(known)))
    );
    assert!(rows.iter().all(|row| row["id"].is_string()));

    // Whoever writes in German has to say what the engine cannot.
    let german = told(&mut book, "de");
    assert_eq!(german["word:start"]["state"], "missing");
    assert_eq!(german["word:start"]["own"], "Yeni oyun");
    let english = told(&mut book, "en");
    assert_eq!(english["word:start"]["state"], "done");
    assert_ne!(english["word:start"]["usual"], "");
    // In the own language there are only those.
    let own = told(&mut book, "tr");
    assert!(own.values().all(|row| row["kind"] == "word"));
    assert_eq!(own["word:start"]["usual"], "Yeni oyun");
    assert_ne!(own["word:start"]["own"], "Yeni oyun");
    book.check();
}

#[test]
fn a_translation_knows_what_it_was_made_of() {
    let (mut book, _, one, _) = story();
    for language in ["tr", "de"] {
        book.run(json!({"do": "add_language", "language": language}));
    }
    let says = book.component(&one, 0, "rowl.dialogue");
    let line = told(&mut book, "de")["Selam."]["id"].clone();
    let title = one.clone();
    let say = |texts: Json| json!({"do": "translate", "language": "de", "texts": texts});
    let file = "file:locales/de.json";

    let done = book
        .try_run(say(json!([{"id": line, "text": "Hallo."}])))
        .unwrap();
    assert_eq!(done["about"], format!("{says}/data/lines/0/text"));
    let id = line.as_str().unwrap();
    let left = |book: &mut Book| {
        let all = book.ask(json!({"ask": "problems"}));
        let mut all = all.as_array().unwrap().iter();
        let own = all.find(|one| one["code"] == "editor.untranslated");
        own.map(|own| own["count"].as_u64().unwrap())
    };
    let missing = left(&mut book).unwrap();
    assert_eq!(
        book.at(file)["entries"],
        json!({id: {"text": "Hallo.", "source": "Selam."}})
    );
    let set = |text: &str| {
        json!({"do": "set", "target": says, "path": "/data/lines/0/text",
            "value": text})
    };
    book.run(set("Merhaba."));
    let row = told(&mut book, "de")["Merhaba."].clone();
    assert_eq!(
        (&row["state"], &row["source"], &row["text"]),
        (&json!("old"), &json!("Selam."), &json!("Hallo."))
    );
    assert_eq!(states(&mut book)[1].3[0], 1);
    assert_eq!(left(&mut book), Some(missing + 1), "an old one is told too");
    // Only a look at it was needed.
    book.run(say(json!([{"id": line, "text": "Hallo."}])));
    assert_eq!(told(&mut book, "de")["Merhaba."]["state"], "done");
    // Nobody looks for what it was.
    let found = book.ask(json!({"ask": "search", "text": "Merhaba"}));
    assert_eq!(found["total"], 1);

    // Many at once, with what they were made of elsewhere.
    book.run(say(json!([
        {"id": line, "speaker": "Aische", "alt_text": "Gruß"},
        {"id": title, "text": "Garten", "source": "Bahce"},
        {"id": "word:start", "text": "Los"},
    ])));
    let rows = told(&mut book, "de");
    assert_eq!(rows["Merhaba."]["speaker"], "Aische");
    assert_eq!(rows["Merhaba."]["alt_text"], "Gruß");
    assert_eq!(rows["Merhaba."]["text"], "Hallo.");
    assert_eq!(rows["Bahçe"]["state"], "old");
    assert_eq!(rows["word:start"]["text"], "Los");
    assert_eq!(book.at(file)["words"], json!({"start": "Los"}));
    // What is empty is gone.
    book.run(say(json!([{"id": line, "speaker": "", "alt_text": ""}])));
    book.run(say(json!([{"id": line, "text": ""}])));
    book.run(say(json!([{"id": line, "text": ""}])));
    book.run(say(
        json!([{"id": title, "text": " "}, {"id": "word:start", "text": ""}]),
    ));
    assert_eq!(book.at(file)["entries"], json!({}));
    assert_eq!(book.at(file)["words"], json!({}));
    assert_eq!(told(&mut book, "de")["Merhaba."]["state"], "missing");

    // The history knows which text it was, unless there were several.
    let done = book.try_run(say(json!([{"id": line, "text": "Hallo"}])));
    let done = done.unwrap()["about"].clone();
    assert!(done.as_str().unwrap().ends_with("/text"), "{done}");
    let last = book.ask(json!({"ask": "history", "count": 1}));
    assert_eq!(last[0]["name"], "de");
    // Nothing is there to take away of the other one.
    book.run(say(json!([{"id": title, "text": ""}])));
    let both = json!([{"id": line, "text": ""}, {"id": title, "text": ""}]);
    let done = book.try_run(say(both));
    assert_eq!(done.unwrap()["about"], file);
    let done = book.try_run(say(json!([{"id": "word:start", "text": ""}])));
    assert_eq!(done.unwrap()["about"], file);

    // The letters of a word are one step.
    let [before, _] = book.editor.steps();
    for text in ["H", "Ha", "Hallo"] {
        book.run(
            json!({"do": "translate", "language": "de", "texts": [{"id": line, "text": text}],
            "join": true}),
        );
    }
    assert_eq!(book.editor.steps()[0], before + 1);
    book.check();
}

fn text_of(value: &Json) -> String {
    value.as_str().unwrap().to_owned()
}

#[test]
fn a_language_can_be_only_a_file_or_only_a_name() {
    let (mut book, _, one, _) = story();
    for language in ["tr", "de", "fr"] {
        book.run(json!({"do": "add_language", "language": language}));
    }
    let project = text_of(&book.ask(json!({"ask": "outline"}))["project"]["id"]);
    let list = |book: &mut Book, all: Json| {
        book.run(json!({"do": "set", "target": project, "path": "/languages", "value": all}));
    };
    // Players cannot choose German yet, but it can be written.
    list(&mut book, json!(["tr", "fr"]));
    let texts = json!([{"id": one, "text": "Garten"}]);
    book.run(json!({"do": "translate", "language": "de", "texts": texts}));
    let before = book.at(&project);
    book.run(json!({"do": "remove_language", "language": "de"}));
    assert!(!book.files().contains_key("locales/de.json"));
    assert_eq!(book.at(&project), before);
    // French is only a name.
    list(&mut book, json!(["tr", "fr", "es"]));
    let texts = json!([{"id": one, "text": "Jardín"}]);
    book.run(json!({"do": "translate", "language": "es", "texts": texts}));
    book.run(json!({"do": "remove_language", "language": "fr"}));
    assert_eq!(book.at(&project)["languages"], json!(["tr", "es"]));
    for command in [
        json!({"do": "remove_language", "language": "it"}),
        json!({"do": "translate", "language": "it", "texts": []}),
    ] {
        assert!(book.try_run(command).is_err());
    }
}

#[test]
fn wrong_translations_are_told() {
    let (mut book, _, one, _) = story();
    let says = book.component(&one, 0, "rowl.dialogue");
    book.run(
        json!({"do": "set", "target": says, "path": "/data/lines/0/text",
        "value": "{coin} para."}),
    );
    for name in ["coin", "hope"] {
        book.run(json!({"do": "add_variable", "name": name, "type": "int"}));
    }
    for language in ["tr", "de"] {
        book.run(json!({"do": "add_language", "language": language}));
    }
    let line = told(&mut book, "de")["{coin} para."]["id"].clone();
    for (text, wrong) in [
        ("{coin} Münzen.", Json::Null),
        ("{coin} Münzen, {hope}.", Json::Null),
        (
            "{ $coin -> [one] Eine Münze *[other] {$coin} Münzen }.",
            Json::Null,
        ),
        ("Münzen.", json!({"why": "missing", "what": "{coin}"})),
        ("{coin} {cion}", json!({"why": "unknown", "what": "{cion}"})),
        ("", Json::Null),
    ] {
        book.run(
            json!({"do": "translate", "language": "de", "texts": [{"id": line, "text": text}]}),
        );
        assert_eq!(
            told(&mut book, "de")["{coin} para."]["wrong"],
            wrong,
            "{text}"
        );
    }
    book.run(json!({"do": "translate", "language": "de",
        "texts": [{"id": line, "text": "{ $coin -> [one] a"}]}));
    let row = &told(&mut book, "de")["{coin} para."];
    assert_eq!(row["wrong"]["why"], "format");
}

#[test]
fn texts_without_an_id_get_one() {
    let (mut book, _, one, _) = story();
    let asks = book.component(&one, 0, "rowl.choice");
    book.run(json!({"do": "set", "target": asks, "path": "/data/prompt", "value": "Nereye?"}));
    for field in ["prompt_content_id", "options/0/locked_hint_content_id"] {
        let path = format!("/data/{field}");
        book.run(json!({"do": "unset", "target": asks, "path": path}));
    }
    book.run(
        json!({"do": "set", "target": asks, "path": "/data/options/0/locked_hint",
        "value": "Kilitli"}),
    );
    for language in ["tr", "de"] {
        book.run(json!({"do": "add_language", "language": language}));
    }
    let rows = told(&mut book, "de");
    assert_eq!(
        (&rows["Nereye?"]["id"], &rows["Kilitli"]["id"]),
        (&Json::Null, &Json::Null)
    );
    assert_ne!(rows["Eve"]["id"], Json::Null);
    book.run(json!({"do": "name_texts"}));
    let rows = told(&mut book, "de");
    for text in ["Nereye?", "Kilitli"] {
        let id = rows[text]["id"].clone();
        book.run(json!({"do": "translate", "language": "de", "texts": [{"id": id, "text": "x"}]}));
        assert_eq!(told(&mut book, "de")[text]["text"], "x");
    }
    book.check();
}

/// Blocks are a script seen in another way, so writing them is writing the script.
#[test]
fn a_script_can_be_changed_as_blocks() {
    let (mut book, _, one, _) = story();
    let gold = book.run(json!({"do": "add_variable", "name": "gold", "type": "int"}));
    let love = book.run(json!({"do": "add_variable", "name": "love", "type": "map<string,int>"}));
    let before = "function on_enter()\n    rowl.var_change( 'gold', 'add', 5 )\nend\n";
    let object = json!({"do": "add_object", "scene": one, "name": "Kod", "components": [
        {"type": "rowl.script", "data": {"code": before}}]});
    book.run(object);
    let part = book.component(&one, 1, "rowl.script");
    let ask = |text: &str| json!({"ask": "blocks", "text": text});
    let mut read = book.ask(ask(before));
    assert_eq!(read["ops"], json!([{"var": gold, "op": "add", "value": 5}]));
    let text = |value: &str| json!({"kind": "text", "value": value});
    let call = &read["blocks"][0]["do"][0];
    let five = json!({"kind": "number", "value": "5"});
    let expected =
        json!({"kind": "call", "name": "rowl.var_change", "of": [text("gold"), text("add"), five]});
    assert_eq!(*call, expected);

    let more = json!({"kind": "call", "name": "rowl.var_change",
        "of": [text("love"), text("remove"), text("ada")]});
    read["blocks"][0]["do"].as_array_mut().unwrap().push(more);
    let from = json!({"ask": "from_blocks", "blocks": read["blocks"], "before": before});
    let after = book.ask(from);
    let new = "function on_enter()\n    rowl.var_change( 'gold', 'add', 5 )\n    \
        rowl.var_change(\"love\", \"remove\", \"ada\")\nend\n";
    let removed = json!({"var": love, "op": "remove", "key": "ada"});
    let ops = json!([{"var": gold, "op": "add", "value": 5}, removed]);
    assert_eq!(after, json!({"text": new, "wrong": [], "ops": ops}));
    let set = json!({"do": "set", "target": part, "path": "/data/code", "value": new});
    book.try_run(set).unwrap();
    // A variable that gets another name has it in the blocks too.
    book.try_run(json!({"do": "rename_variable", "id": gold, "to": "coins"}))
        .unwrap();
    let script = json!({"ask": "script", "about": part});
    let now = book.ask(script.clone())["text"].clone();
    let read = book.ask(ask(now.as_str().unwrap()));
    assert_eq!(read["blocks"][0]["do"][0]["of"][0], text("coins"));
    book.try_run(json!({"do": "undo"})).unwrap();
    book.try_run(json!({"do": "undo"})).unwrap();
    assert_eq!(book.ask(script)["text"], before);

    // Only what is always the same and always happens can be done without a script.
    for code in [
        "rowl.var_set('gold', 1)",
        "function on_line() rowl.var_set('gold', 1) end",
        "function on_enter() rowl.var_set('gold', rowl.var_get('gold')) end",
        "function on_enter() if a then rowl.var_set('gold', 1) end end",
        "function on_enter() rowl.var_set('nobody', 1) end",
        "function on_enter() rowl.var_set('gold', '1') end",
        "function on_enter() rowl.var_change('gold', 'push', 1) end",
        "function on_enter() -- why\nend",
        "function on_enter() end",
    ] {
        assert_eq!(book.ask(ask(code))["ops"], json!(null), "{code}");
    }
    let empty = book.ask(ask("function on_enter() rowl.var_set('love', {}) end"));
    assert_eq!(empty["ops"][0]["value"], json!({}));
    let wrong = book.ask(ask("f()\nif a then"));
    assert_eq!(wrong["mistake"]["line"], 2);
    let blocks = json!([{"kind": "leave"}, {"kind": "note", "text": "a\nb"}, {"kind": "leave"}]);
    let left = book.ask(json!({"ask": "from_blocks", "blocks": blocks}));
    assert_eq!(left["text"], "do return end\n-- a\n-- b\nreturn\n");
    let blocks = json!([{"kind": "code", "text": "x ="}]);
    let wrong = book.ask(json!({"ask": "from_blocks", "blocks": blocks}));
    assert_eq!(wrong["wrong"][0]["code"], "editor.script_syntax");
    let refused = json!({"ask": "from_blocks", "blocks": [{"kind": "jump"}]});
    let refused = book.editor.ask(serde_json::from_value(refused).unwrap());
    assert!(matches!(refused, Err(EditError::Invalid(_))));
}

#[test]
fn a_condition_can_be_changed_as_blocks() {
    let (mut book, ..) = story();
    for (text, is_data) in [
        ("gold >= 5 and not met", true),
        ("has(bag, \"key\") or love.ada > 3", true),
        ("math.max(gold, 1) > 2", false),
        ("gold ^ 2 > 2", false),
    ] {
        let read = book.ask(json!({"ask": "blocks", "text": text, "condition": true}));
        assert_eq!(read["is_data"], is_data, "{text}");
        let written = book.ask(json!({"ask": "from_condition", "value": read["value"]}));
        assert_eq!(written, json!({"text": text, "is_data": is_data}));
    }
    let empty = book.ask(json!({"ask": "blocks", "text": " ", "condition": true}));
    assert_eq!(empty, json!({"value": null, "is_data": true}));
    let empty = book.ask(json!({"ask": "from_condition", "value": null}));
    assert_eq!(empty, json!({"text": "", "is_data": true}));
    let wrong = book.ask(json!({"ask": "blocks", "text": "gold >", "condition": true}));
    assert_eq!(wrong["mistake"]["line"], 1);
    let code = json!({"kind": "code", "text": "gold >"});
    let wrong = book.ask(json!({"ask": "from_condition", "value": code}));
    assert!(wrong["mistake"].is_object());
}

#[test]
fn scripts_are_looked_at_before_they_run() {
    let (mut book, _, one, _) = story();
    book.run(json!({"do": "add_variable", "name": "gold", "type": "int", "default": 7}));
    let shop = "asset:scripts/shop.luau";
    let write = |text: &str| json!({"do": "write_script", "asset": shop, "text": text});
    book.try_run(write("rowl.var_set('gold', 1)\n")).unwrap();
    let object = json!({"do": "add_object", "scene": one, "name": "Kod", "components": [
        {"type": "rowl.script", "data": {"code": "\nrowl.var_get('gol')"}}]});
    book.run(object);
    book.run(
        json!({"do": "add_object", "scene": one, "name": "Dosya", "components": [
        {"type": "rowl.script", "data": {"file": shop}}]}),
    );
    let part = book.component(&one, 1, "rowl.script");
    let project = book.ask(json!({"ask": "outline"}))["project"]["id"].clone();
    let everywhere = json!({"do": "set", "target": project, "path": "/script", "value": shop});
    book.try_run(everywhere).unwrap();
    assert_eq!(
        book.ask(json!({"ask": "scripts"})),
        json!([
            {"asset": shop, "id": null, "name": "shop.luau", "scene": null, "place": "",
                "is_everywhere": true, "uses": 2},
            {"asset": null, "id": part, "name": "Kod", "scene": one, "place": "Bahçe",
                "is_everywhere": false, "uses": 1},
        ])
    );
    // One that is still empty can be written too.
    let empty = json!([{"type": "rowl.script", "data": {}}]);
    let empty = json!({"do": "add_object", "scene": one, "name": "Boş", "components": empty});
    let empty = book.run(empty);
    let scripts = book.ask(json!({"ask": "scripts"}));
    assert_eq!(scripts[2]["name"], "Boş");
    book.run(json!({"do": "remove", "ids": [empty]}));
    for (about, text) in [
        (shop, "rowl.var_set('gold', 1)\n"),
        (&part, "\nrowl.var_get('gol')"),
    ] {
        let answer = book.ask(json!({"ask": "script", "about": about}));
        assert_eq!(answer, json!({"text": text}));
    }
    for wrong in ["asset:scripts/gone.luau", "asset:images/a.png", "x", ""] {
        let question = serde_json::from_value(json!({"ask": "script", "about": wrong}));
        let answer = book.editor.ask(question.unwrap());
        assert!(matches!(answer, Err(EditError::NotFound(_))), "{wrong}");
    }

    let told = |book: &mut Book| -> Vec<Json> {
        let all = book.ask(json!({"ask": "problems"}));
        let ours = all
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| !one["line"].is_null());
        let ours = ours.map(|one| {
            json!([
                one["code"],
                one["about"],
                one["at"],
                one["line"],
                one["what"]
            ])
        });
        ours.collect()
    };
    let gol = json!(["editor.unknown_variable", part, "/data/code", 2, "gol"]);
    assert_eq!(told(&mut book), std::slice::from_ref(&gol));
    book.try_run(write("rowl.play('a.ogg')\n\nif then"))
        .unwrap();
    let text = book.component(&one, 0, "rowl.choice");
    let when = json!({"do": "set", "target": text, "path": "/data/options/0/when", "value": "math.max(gold, > 1"});
    book.try_run(when).unwrap();
    let all = told(&mut book);
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(all[0][0], "editor.script_syntax");
    assert_eq!(all[0][1], "file:assets/scripts/shop.luau");
    assert_eq!((&all[0][2], &all[0][3]), (&json!(""), &json!(3)));
    let when = all
        .iter()
        .find(|one| one[0] == "editor.condition_syntax")
        .unwrap();
    assert_eq!(
        (&when[2], &when[3]),
        (&json!("/data/options/0/when"), &json!(1))
    );
    assert!(all.contains(&gol));

    let checked = book.ask(json!({"ask": "check_script", "text": "x = 1\nx = rowl.gold"}));
    assert_eq!(
        checked,
        json!([{"line": 2, "code": "editor.unknown_function", "message": "there is no rowl.gold",
            "what": "rowl.gold", "severity": "recoverable"}])
    );
    let names = book.ask(json!({"ask": "script_names"}));
    assert_eq!(names["moments"], json!(["enter", "line", "choice", "exit"]));
    assert_eq!(names["rowl"][0], "var_get");
    assert_eq!(names["signatures"][0], "(name: string) -> any");
}

/// What is told of the problems with a code: about, at, what and line.
#[track_caller]
fn found(book: &mut Book, code: &str) -> Vec<(String, String, Json, Json)> {
    let all = book.ask(json!({"ask": "problems"}));
    let own = all.as_array().unwrap().iter();
    let own = own.filter(|one| one["code"] == code).map(|one| {
        let text = |name: &str| one[name].as_str().unwrap().to_owned();
        (
            text("about"),
            text("at"),
            one["what"].clone(),
            one["line"].clone(),
        )
    });
    own.collect()
}

#[test]
fn a_problem_leads_to_its_place() {
    let mut book = Book::new();
    book.run(json!({"do": "add_chapter", "title": "Bir"}));
    let scene = book.run(json!({"do": "add_scene", "title": "Bahçe"}));
    let nowhere = Id::new_v7().to_string();
    let path = |book: &mut Book, scene: &str| {
        let outline = book.ask(json!({"ask": "outline"}));
        let scenes = outline["scenes"].as_array().unwrap();
        let own = scenes.iter().find(|one| one["id"] == *scene).unwrap();
        own["path"].as_str().unwrap().to_owned()
    };
    let file = path(&mut book, &scene);

    // A way on that leads nowhere is where it is written.
    let mut text = book.at(&scene);
    let edge = Id::new_v7().to_string();
    text["flow"]["next"] = json!([{"id": edge, "to": nowhere}]);
    let object = Id::new_v7().to_string();
    let part = Id::new_v7().to_string();
    text["objects"] = json!([{"id": object, "name": "Kapı", "components": [
        {"id": part, "type": "rowl.transform", "data": {"position": [1, "x"]}},
        {"id": Id::new_v7().to_string(), "type": "rowl.transform", "data": {}}]}]);
    book.write(&file, &text);
    let (none, empty) = (Json::Null, String::new());
    let place = (edge, "/to".to_owned(), none.clone(), none.clone());
    assert_eq!(found(&mut book, "schema.missing_target"), [place]);
    let place = (object, empty.clone(), none.clone(), none.clone());
    assert_eq!(found(&mut book, "schema.duplicate_component"), [place]);
    let wrong = found(&mut book, "schema.wrong_type");
    assert_eq!(wrong[0].0, part);
    assert_eq!(wrong[0].1, "/data/position");
    assert_eq!(wrong[0].2, "position");

    // A scene that nothing leads to is called by its name.
    let alone = book.run(json!({"do": "add_scene", "title": "Ada"}));
    let seen = found(&mut book, "editor.never_seen");
    assert_eq!(seen, [(alone, empty.clone(), json!("Ada"), none.clone())]);

    // Of two variables with one name it is the second.
    let ids = [Id::new_v7().to_string(), Id::new_v7().to_string()];
    let one = |id: &str| json!({"id": id, "name": "altin", "type": "int", "default": 0});
    book.run(json!({"do": "add_variable", "name": "altin", "type": "int"}));
    let mut all = book.at("file:variables.json");
    all["variables"] = json!([one(&ids[0]), one(&ids[1])]);
    book.write("variables.json", &all);
    let place = (ids[1].clone(), empty.clone(), json!("altin"), none.clone());
    assert_eq!(found(&mut book, "schema.duplicate_name"), [place]);

    // The screen of the game that is not there.
    let mut game = book.files()["project.rowl.json"].parse::<Json>().unwrap();
    game["screens"] = json!({"title": nowhere});
    let id = game["id"].as_str().unwrap().to_owned();
    book.write("project.rowl.json", &game);
    let place = (id, "/screens/title".to_owned(), none.clone(), none);
    assert_eq!(found(&mut book, "editor.missing_target"), [place]);

    // A file that cannot be read is told with its line.
    fs::write(book.folder.join(&file), "{\n  \"format\": }").unwrap();
    book.editor.refresh().unwrap();
    let place = (format!("file:{file}"), empty, Json::Null, json!(2));
    assert_eq!(found(&mut book, "schema.syntax"), [place]);
}

#[test]
fn a_language_that_is_not_done_is_told() {
    let mut book = Book::new();
    book.run(json!({"do": "add_chapter", "title": "Bir"}));
    let scene = book.run(json!({"do": "add_scene", "title": "Bahçe"}));
    book.run(
        json!({"do": "add_object", "scene": scene, "name": "talk", "components": [
        {"type": "rowl.dialogue", "data": {"lines": [{"text": "Selam"}]}}]}),
    );
    book.run(json!({"do": "add_language", "language": "tr"}));
    assert_eq!(found(&mut book, "editor.untranslated"), []);
    book.try_run(json!({"do": "add_language", "language": "de"}))
        .unwrap();
    let all = book.ask(json!({"ask": "problems"}));
    let own = all.as_array().unwrap().iter();
    let own: Vec<_> = own.filter(|one| one["language"] == "de").collect();
    let languages = book.ask(json!({"ask": "languages"}));
    let known = languages["languages"].as_array().unwrap().iter();
    let known = known.clone().find(|one| one["language"] == "de").unwrap();
    let open = known["missing"].as_u64().unwrap() + known["old"].as_u64().unwrap();
    assert!(open > 0);
    assert_eq!(own.len(), 1);
    assert_eq!(own[0]["count"], open);
    assert_eq!(own[0]["severity"], "warn");
    assert_eq!(own[0]["what"], known["name"]);

    // Nobody waits for a language that players cannot choose, or that is done.
    let shown = json!({"do": "set", "target": "file:project.rowl.json", "path": "/languages",
        "value": ["tr"]});
    book.try_run(shown).unwrap();
    assert_eq!(found(&mut book, "editor.untranslated"), []);
    book.try_run(json!({"do": "undo"})).unwrap();
    assert_eq!(found(&mut book, "editor.untranslated").len(), 1);
    let rows = book.ask(json!({"ask": "translations", "language": "de"}));
    let rows = rows.as_array().unwrap().iter();
    let texts: Vec<Json> = rows
        .map(|row| json!({"id": row["id"], "text": "x"}))
        .collect();
    book.try_run(json!({"do": "translate", "language": "de", "texts": texts}))
        .unwrap();
    assert_eq!(found(&mut book, "editor.untranslated"), []);
}

#[test]
fn achievements_are_made_copied_translated_and_looked_over() {
    let (mut book, ..) = story();
    let coin = book.run(json!({"do": "add_variable", "name": "coin", "type": "int"}));
    let first = book.run(json!({"do": "add_achievement", "name": " Kumbara "}));
    let found = |book: &mut Book| -> Vec<[String; 3]> {
        let all = book.ask(json!({"ask": "problems"}));
        let all = all.as_array().unwrap().iter();
        let ours = all.filter(|one| one["file"] == "extras/achievements.json");
        ours.map(|one| ["code", "about", "at"].map(|name| one[name].as_str().unwrap().to_owned()))
            .collect()
    };
    let wrong = |code: &str, id: &str, at: &str| [code, id, at].map(str::to_owned);
    // Nothing leads to it yet.
    assert_eq!(
        found(&mut book),
        [wrong("editor.never_achieved", &first, "/when")]
    );
    for (path, value) in [
        ("/text", json!("On altın topla.")),
        ("/progress", json!("coin")),
        ("/target", json!(10)),
        ("/platform_ids", json!({"steam": "PIGGY"})),
    ] {
        book.run(json!({"do": "set", "target": first, "path": path, "value": value}));
    }
    assert!(found(&mut book).is_empty());

    let second = json!({"do": "add_achievement", "name": "İki", "like": first});
    let second = book.run(second);
    let (one, two) = (book.at(&first), book.at(&second));
    assert_eq!(
        (&one["name"], &two["name"]),
        (&json!("Kumbara"), &json!("İki"))
    );
    assert_eq!(
        (&two["progress"], &two["target"]),
        (&json!("coin"), &json!(10))
    );
    assert_ne!(one["text_content_id"], two["text_content_id"]);
    assert!(two.get("platform_ids").is_none(), "a store knows it once");
    let not_one = json!({"do": "add_achievement", "name": "x", "like": coin});
    assert!(matches!(book.try_run(not_one), Err(EditError::NotFound(_))));

    // The variable is the same one under another name.
    book.run(json!({"do": "rename_variable", "id": coin, "to": "gold"}));
    assert_eq!(book.at(&first)["progress"], "gold");
    book.run(json!({"do": "set", "target": second, "path": "/when", "value": "gold >"}));
    book.run(json!({"do": "set", "target": first, "path": "/progress", "value": "silver"}));
    assert_eq!(
        found(&mut book),
        [
            wrong("story.condition_failed", &first, "/progress"),
            wrong("story.bad_condition", &second, "/when")
        ]
    );

    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(
        outline["achievements"],
        json!([{"id": first, "name": "Kumbara", "secret": false},
            {"id": second, "name": "İki", "secret": false}])
    );
    let languages = json!({"do": "set", "target": "file:project.rowl.json", "path": "/languages",
        "value": ["tr", "en"]});
    book.run(languages);
    let told = book.ask(json!({"ask": "translations", "language": "en"}));
    let told = told.as_array().unwrap().iter();
    let ours = told.filter(|one| one["kind"] == "achievement");
    let ours: Vec<_> = ours.map(|one| (&one["id"], &one["own"])).collect();
    assert_eq!(
        ours,
        [
            (&json!(first), &json!("Kumbara")),
            (&one["text_content_id"], &json!("On altın topla.")),
            (&json!(second), &json!("İki")),
            (&two["text_content_id"], &json!("On altın topla.")),
        ]
    );
}

#[test]
fn a_mod_says_what_it_is_step_by_step() {
    let mut book = Book::new();
    let manifest = json!({"id": "ada.night", "version": "1.0.0", "rowl_api": "^0",
        "name": {"tr": "Gece"}, "author": "Ada"});
    book.write("mod.rowl.json", &manifest);
    let at = |path: &str| json!({"target": "file:mod.rowl.json", "path": path});
    let with = |do_: &str, path: &str, value: Json| {
        let mut command = at(path);
        command["do"] = do_.into();
        command["value"] = value;
        command
    };
    book.run(with("set", "/about/tr", json!("Karanlık")));
    let wrong = |book: &mut Book| {
        let all = book.ask(json!({"ask": "problems"}));
        let all = all.as_array().unwrap().clone().into_iter();
        let mine = all.filter(|one| one["file"] == "mod.rowl.json");
        mine.map(|one| (one["code"].clone(), one["what"].clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(wrong(&mut book), []);
    assert_eq!(book.at("file:mod.rowl.json")["about"]["tr"], "Karanlık");

    book.run(with("set", "/version", json!("bir")));
    book.run(with("set", "/permissions", json!(["fly"])));
    let known = [("mod.field", "version"), ("mod.permission", "fly")];
    let known = known.map(|(code, what)| (json!(code), json!(what)));
    assert_eq!(wrong(&mut book), known);
    book.try_run(json!({"do": "undo"})).unwrap();
    assert_eq!(wrong(&mut book), known[..1]);
    book.check_steps();
}

#[test]
fn items_are_made_copied_translated_and_looked_over() {
    let (mut book, ..) = story();
    let first = book.run(json!({"do": "add_item", "name": " Paslı Anahtar "}));
    // The bag came with it, and one step takes both away.
    let bag = |book: &mut Book| {
        let outline = book.ask(json!({"ask": "outline"}));
        let all = outline["variables"].as_array().unwrap().clone();
        let bag = all.into_iter().find(|own| own["name"] == "inventory");
        bag.map(|own| own["type"].as_str().unwrap().to_owned())
    };
    assert_eq!(bag(&mut book).as_deref(), Some("list<string>"));
    book.run(json!({"do": "undo"}));
    assert_eq!(bag(&mut book), None);
    book.run(json!({"do": "redo"}));
    let text = json!({"do": "set", "target": first, "path": "/text", "value": "Eski."});
    book.run(text);
    let second = book.run(json!({"do": "add_item", "name": "Paslı anahtar", "like": first}));
    let (one, two) = (book.at(&first), book.at(&second));
    assert_eq!(
        (&one["key"], &two["key"], &two["text"]),
        (
            &json!("pasli_anahtar"),
            &json!("pasli_anahtar_2"),
            &json!("Eski.")
        )
    );
    assert_ne!(one["text_content_id"], two["text_content_id"]);
    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(outline["items"].as_array().unwrap().len(), 2);
    let found = |book: &mut Book| -> Vec<Json> {
        let all = book.ask(json!({"ask": "problems"}));
        let all = all.as_array().unwrap().iter();
        let ours = all.filter(|one| one["file"] == "extras/items.json");
        ours.map(|one| json!([one["code"], one["about"], one["at"]]))
            .collect()
    };
    assert!(found(&mut book).is_empty());
    let same = json!({"do": "set", "target": second, "path": "/key", "value": "pasli_anahtar"});
    book.run(same);
    assert_eq!(
        found(&mut book),
        [json!(["editor.same_item", second, "/key"])]
    );
    let languages = json!({"do": "set", "target": "file:project.rowl.json", "path": "/languages",
        "value": ["tr", "en"]});
    book.run(languages);
    let told = book.ask(json!({"ask": "translations", "language": "en"}));
    let told = told.as_array().unwrap().iter();
    let ours: Vec<_> = told
        .filter(|one| one["kind"] == "item")
        .map(|one| one["own"].clone())
        .collect();
    assert_eq!(ours, ["Paslı Anahtar", "Eski.", "Paslı anahtar", "Eski."]);
}

#[test]
fn chats_are_made_copied_and_translated() {
    let (mut book, ..) = story();
    let first = book.run(json!({"do": "add_chat", "name": " Ada "}));
    let me =
        json!({"do": "set", "target": first, "path": "/icon", "value": "assets/images/yok.png"});
    book.run(me);
    let second = book.run(json!({"do": "add_chat", "name": "Aile", "like": first}));
    assert_eq!(book.at(&second)["icon"], "assets/images/yok.png");
    let item = book.run(json!({"do": "add_item", "name": "Anahtar"}));
    let wrong = json!({"do": "add_chat", "name": "Olmaz", "like": item});
    assert!(book.try_run(wrong).is_err());
    let outline = book.ask(json!({"ask": "outline"}));
    let names = outline["chats"].as_array().unwrap().iter();
    let names: Vec<_> = names.map(|own| own["name"].clone()).collect();
    assert_eq!(names, ["Ada", "Aile"]);
    let languages = json!({"do": "set", "target": "file:project.rowl.json", "path": "/languages",
        "value": ["tr", "en"]});
    book.run(languages);
    let told = book.ask(json!({"ask": "translations", "language": "en"}));
    let told = told.as_array().unwrap().iter();
    let ours = told.filter(|one| one["kind"] == "chat");
    let ours: Vec<_> = ours.map(|one| one["own"].clone()).collect();
    assert_eq!(ours, ["Ada", "Aile"]);
    book.run(json!({"do": "remove", "ids": [first]}));
    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(outline["chats"][0]["id"], json!(second));
    book.check_steps();
}

#[test]
fn pictures_and_tracks_are_made_copied_checked_and_translated() {
    let (mut book, ..) = story();
    let beach = book.run(json!({"do": "add_picture", "name": " Sahil ",
        "images": ["asset:images/a.png", "asset:images/b.png"]}));
    let like = book.run(json!({"do": "add_picture", "name": "Gece", "like": beach}));
    let song = book.run(json!({"do": "add_track", "name": "Tema", "track": "asset:audio/a.ogg"}));
    assert_eq!(book.at(&like)["images"], book.at(&beach)["images"]);
    assert_ne!(
        book.at(&like)["text_content_id"],
        book.at(&beach)["text_content_id"]
    );
    assert_eq!(book.at(&song)["track"], "asset:audio/a.ogg");
    let wrong = json!({"do": "add_track", "name": "Olmaz", "like": beach});
    assert!(book.try_run(wrong).is_err());
    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(outline["pictures"][0]["name"], "Sahil");
    assert_eq!(outline["tracks"][0]["id"], json!(song));

    let empty = book.run(json!({"do": "add_picture", "name": "Boş"}));
    let bad = json!({"do": "set", "target": song, "path": "/when", "value": "kimse == 1"});
    book.run(bad);
    let problems = book.ask(json!({"ask": "problems"}));
    let codes = |about: &Json| {
        let all = problems.as_array().unwrap().iter();
        let ours = all.filter(|one| one["spot"]["about"] == *about || one["about"] == *about);
        let codes: Vec<_> = ours.map(|one| one["code"].clone()).collect();
        codes
    };
    assert!(
        codes(&json!(empty)).contains(&json!("editor.no_picture")),
        "{problems}"
    );
    assert!(
        codes(&json!(song)).contains(&json!("story.condition_failed")),
        "{problems}"
    );

    let languages = json!({"do": "set", "target": "file:project.rowl.json", "path": "/languages",
        "value": ["tr", "en"]});
    book.run(languages);
    let hint = json!({"do": "set", "target": beach, "path": "/hint", "value": "Denize in."});
    book.run(hint);
    let told = book.ask(json!({"ask": "translations", "language": "en"}));
    let told = told.as_array().unwrap().iter();
    let ours = told.filter(|one| one["kind"] == "picture" || one["kind"] == "track");
    let ours: Vec<_> = ours.map(|one| one["own"].clone()).collect();
    assert_eq!(ours, ["Sahil", "Denize in.", "Gece", "Boş", "Tema"]);
    book.check_steps();
}

#[test]
fn ends_and_chapters_lose_what_is_gone() {
    let (mut book, ..) = story();
    let outline = book.ask(json!({"ask": "outline"}));
    let chapter = outline["chapters"][0]["id"].as_str().unwrap().to_owned();
    let scene = book.run(json!({"do": "add_scene", "title": "Liman", "chapter": chapter}));
    let home = book.run(json!({"do": "add_ending", "name": "Ev", "scene": scene}));
    let like = book.run(json!({"do": "add_ending", "name": "Yol", "like": home}));
    assert_eq!(book.at(&like)["scene"], json!(scene));
    let coins = json!({"do": "add_variable", "name": "akce", "type": "int"});
    let coins = book.run(coins);
    for (path, value) in [
        ("/selectable", json!(true)),
        ("/text", json!("Başlangıç.")),
        ("/values", json!([{"var": coins, "value": 3}])),
    ] {
        book.run(json!({"do": "set", "target": chapter, "path": path, "value": value}));
    }
    let outline = book.ask(json!({"ask": "outline"}));
    assert_eq!(outline["chapters"][0]["selectable"], true);
    assert_eq!(outline["endings"][1]["name"], "Yol");

    book.run(
        json!({"do": "set", "target": "file:project.rowl.json", "path": "/languages",
        "value": ["tr", "en"]}),
    );
    let told = book.ask(json!({"ask": "translations", "language": "en"}));
    let told = told.as_array().unwrap().iter();
    let ours = told.filter(|one| one["kind"] == "chapter" || one["kind"] == "ending");
    let ours: Vec<_> = ours.map(|one| one["own"].clone()).collect();
    assert_eq!(ours[1..], ["Başlangıç.", "Ev", "Yol"]);

    book.run(json!({"do": "remove", "ids": [coins, scene]}));
    let gone = book.at(&chapter);
    assert!(
        gone["values"].as_array().is_none_or(Vec::is_empty),
        "{gone}"
    );
    assert!(book.at(&home)["scene"].is_null());
    let problems = book.ask(json!({"ask": "problems"})).to_string();
    assert!(problems.contains("editor.no_ending"), "{problems}");
    book.check_steps();
}
