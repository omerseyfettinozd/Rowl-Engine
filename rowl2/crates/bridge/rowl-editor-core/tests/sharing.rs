//! Two authors and one project.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rowl_editor_core::{Editor, Getting, Sharing};
use serde_json::{Value as Json, json};

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

struct Author {
    who: &'static str,
    editor: Arc<Mutex<Editor>>,
    sharing: Sharing,
}

fn end(now: impl Fn() -> Json) -> Json {
    let begin = Instant::now();
    loop {
        let now = now();
        if now["running"] != true {
            return now;
        }
        assert!(begin.elapsed() < Duration::from_secs(60), "{now}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

impl Author {
    fn new(who: &'static str, folder: &Path) -> Self {
        let editor = Arc::new(Mutex::new(Editor::open(folder).unwrap()));
        let sharing = Sharing::new(folder, Arc::clone(&editor));
        Self {
            who,
            editor,
            sharing,
        }
    }

    fn told(&self, order: Json) -> Json {
        let order = serde_json::from_value(order).unwrap();
        self.sharing.order(order).unwrap()
    }

    fn does(&self, what: &str, answers: Json) -> Json {
        let first = self.told(json!({"share": what, "who": self.who, "answers": answers}));
        assert_eq!(first["running"], true, "{first}");
        end(|| self.told(json!({"share": "now"})))
    }

    fn run(&self, command: Json) -> Json {
        let command = serde_json::from_value(command).unwrap();
        self.editor.lock().unwrap().run(command).unwrap()
    }

    fn ask(&self, question: Json) -> Json {
        let question = serde_json::from_value(question).unwrap();
        self.editor.lock().unwrap().ask(question).unwrap()
    }

    fn scenes(&self) -> Vec<(String, String)> {
        let outline = self.ask(json!({"ask": "outline"}));
        let scenes = outline["scenes"].as_array().unwrap().iter();
        let text = |scene: &Json, name: &str| scene[name].as_str().unwrap().to_owned();
        scenes
            .map(|scene| (text(scene, "id"), text(scene, "title")))
            .collect()
    }

    fn title(&self, id: &str) -> String {
        let scenes = self.scenes();
        scenes.into_iter().find(|scene| scene.0 == id).unwrap().1
    }

    fn rename(&self, id: &str, title: &str) {
        self.run(json!({"do": "set", "target": id, "path": "/title", "value": title}));
    }
}

fn two(name: &str) -> (Place, Author, Author) {
    let folder = std::env::temp_dir().join(format!("rowl-two-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let place = Place(folder);
    let at = |name: &str| place.0.join(name);
    let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../templates");
    copy(&templates.join("choice"), &at("ada"));
    fs::create_dir_all(at("common")).unwrap();
    let ada = Author::new("Ada", &at("ada"));
    assert_eq!(
        ada.told(json!({"share": "about"})),
        json!({"address": null})
    );
    let about = ada.told(json!({"share": "begin", "address": at("common")}));
    assert_eq!(about["address"], json!(at("common")));
    assert!(
        about["files"].as_u64().unwrap() > 5 && about["unsent"] == 0,
        "{about}"
    );
    let done = ada.does("send", json!({}));
    assert_eq!(
        done,
        json!({"running": false, "files": 0, "from": [], "sent": true})
    );

    let getting = Getting::default();
    let order = |order: Json| {
        getting
            .order(serde_json::from_value(order).unwrap())
            .unwrap()
    };
    assert_eq!(order(json!({"get": "now"})), json!({"running": false}));
    order(json!({"get": "start", "who": "Can", "address": at("common"), "folder": at("can")}));
    let done = end(|| order(json!({"get": "now"})));
    assert_eq!(done["folder"], json!(at("can")), "{done}");
    order(json!({"get": "start", "who": "Can", "address": at("common"), "folder": at("can")}));
    let done = end(|| order(json!({"get": "now"})));
    assert_eq!(done["error"]["code"], "full");
    let can = Author::new("Can", &at("can"));
    (place, ada, can)
}

#[test]
fn what_others_did_is_one_step_that_can_be_taken_back() {
    let (_place, ada, can) = two("step");
    let scenes = ada.scenes();
    let (first, second) = (&scenes[0], &scenes[1]);
    ada.rename(&first.0, "Of Ada");
    ada.run(json!({"do": "add_scene", "title": "New"}));
    ada.does("send", json!({}));
    can.rename(&second.0, "Of Can");
    let about = can.told(json!({"share": "about"}));
    assert_eq!(
        (&about["files"], &about["unsent"], &about["last"][0]["who"]),
        (&json!(1), &json!(0), &json!("Ada"))
    );
    // Who did what can be seen before it is taken.
    let done = can.does("look", json!({}));
    let coming = done["coming"].as_array().unwrap();
    assert_eq!(coming.len(), 1, "{done}");
    assert_eq!(
        (&coming[0]["who"], &coming[0]["is_sent"]),
        (&json!("Ada"), &json!(true))
    );
    assert!(coming[0]["files"].as_u64().unwrap() > 1);
    assert_eq!(can.title(&first.0), first.1);
    let done = can.does("send", json!({}));
    assert_eq!(
        (&done["from"], &done["sent"]),
        (&json!(["Ada"]), &json!(true)),
        "{done}"
    );
    assert_eq!(
        (can.title(&first.0), can.title(&second.0)),
        ("Of Ada".to_owned(), "Of Can".to_owned())
    );
    assert_eq!(can.scenes().len(), scenes.len() + 1);
    // One step back is all that came, the next is what was done here.
    let back = can.run(json!({"do": "undo"}));
    assert_eq!(back["command"], "bring");
    assert_eq!(can.does("look", json!({}))["coming"], json!([]));
    assert_eq!(
        (can.title(&first.0), can.scenes().len()),
        (first.1.clone(), scenes.len())
    );
    assert_eq!(can.title(&second.0), "Of Can");
    can.run(json!({"do": "redo"}));

    let done = ada.does("take", json!({}));
    assert_eq!(
        (&done["from"], &done["sent"]),
        (&json!(["Can"]), &json!(false))
    );
    assert_eq!(ada.title(&second.0), "Of Can");
    let about = ada.told(json!({"share": "about"}));
    assert_eq!((&about["files"], &about["unsent"]), (&json!(0), &json!(0)));
}

#[test]
fn the_author_decides_what_both_changed() {
    let (place, ada, can) = two("asks");
    let scene = ada.scenes().remove(0);
    let picture = fs::read_dir(place.0.join("ada/assets/images"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name();
    let picture = format!("assets/images/{}", picture.to_str().unwrap());
    ada.rename(&scene.0, "Of Ada");
    fs::write(place.0.join("ada").join(&picture), [0xff, 1]).unwrap();
    ada.does("send", json!({}));
    can.rename(&scene.0, "Of Can");
    fs::write(place.0.join("can").join(&picture), [0xff, 2, 2]).unwrap();
    let done = can.does("send", json!({}));
    let asked = done["conflicts"].as_array().unwrap();
    assert_eq!(asked.len(), 2, "{done}");
    assert_eq!(done["from"], json!(["Ada"]));
    assert_eq!(can.title(&scene.0), "Of Can");
    let key = format!("{picture}#");
    let other = done["others"][&key].as_str().unwrap();
    assert_eq!(fs::read(other).unwrap(), [0xff, 1]);
    assert!(other.ends_with(picture.rsplit('/').next().unwrap()));
    let title = asked.iter().find(|one| one["path"] == "/title").unwrap();
    assert_eq!(
        (&title["mine"], &title["theirs"]),
        (&json!("Of Can"), &json!("Of Ada"))
    );

    let answers = json!({title["key"].as_str().unwrap(): "theirs", key: "mine"});
    let done = can.does("send", answers);
    assert_eq!(
        (&done["files"], &done["sent"]),
        (&json!(1), &json!(true)),
        "{done}"
    );
    assert_eq!(can.title(&scene.0), "Of Ada");
    ada.does("take", json!({}));
    assert_eq!(
        fs::read(place.0.join("ada").join(&picture)).unwrap(),
        [0xff, 2, 2]
    );
}

#[test]
fn what_was_said_after_taking_is_heard() {
    let (_place, ada, can) = two("said");
    let scenes = ada.scenes();
    let notes = |author: &Author| {
        let about = author.told(json!({"share": "about"}));
        let last = about["last"].as_array().unwrap().iter();
        last.map(|one| {
            (
                one["who"].clone(),
                one["note"].clone(),
                one["files"].clone(),
            )
        })
        .collect::<Vec<_>>()
    };
    let says = |author: &Author, note: &str| {
        author.told(json!({"share": "send", "who": author.who, "note": note}));
        let done = end(|| author.told(json!({"share": "now"})));
        assert_eq!(done["sent"], true, "{done}");
    };
    // Nobody else did anything.
    ada.rename(&scenes[0].0, "Of Ada");
    ada.does("take", json!({}));
    says(&ada, "the first");
    assert_eq!(notes(&ada)[0], (json!("Ada"), json!("the first"), json!(1)));
    // Somebody else did.
    can.rename(&scenes[1].0, "Of Can");
    can.does("take", json!({}));
    says(&can, "the second");
    let now = notes(&can);
    assert_eq!(now[0], (json!("Can"), json!("the second"), json!(1)));
    assert_eq!(now.len(), 3, "{now:?}");
    // What the others have stays as it is.
    says(&can, "again");
    assert_eq!(notes(&can), now);
    ada.does("take", json!({}));
    assert_eq!(notes(&ada), now);
    // Taking twice before saying it is no other thing.
    can.rename(&scenes[1].0, "Of Can again");
    for turn in ["one", "two"] {
        ada.rename(&scenes[0].0, turn);
        says(&ada, turn);
        can.does("take", json!({}));
    }
    says(&can, "the third");
    let all = notes(&can);
    assert!(
        all.contains(&(json!("Can"), json!("the third"), json!(1))),
        "{all:?}"
    );
    assert_eq!(all.len(), now.len() + 3, "{all:?}");
    ada.does("take", json!({}));
    assert_eq!(ada.title(&scenes[1].0), "Of Can again");
}

#[test]
fn a_decision_is_about_what_was_seen() {
    let (_place, ada, can) = two("late");
    let scene = ada.scenes().remove(0).0;
    ada.rename(&scene, "First");
    ada.does("send", json!({}));
    can.rename(&scene, "Of Can");
    let done = can.does("send", json!({}));
    let key = done["conflicts"][0]["key"].as_str().unwrap().to_owned();
    // While Can thinks about it, Ada goes on.
    ada.rename(&scene, "Second");
    ada.does("send", json!({}));
    let done = can.does("send", json!({ key.as_str(): "mine" }));
    let asked = &done["conflicts"][0];
    assert_eq!(
        (&asked["base"], &asked["mine"], &asked["theirs"]),
        (&json!("First"), &json!("Of Can"), &json!("Second")),
        "{done}"
    );
    let done = can.does("send", json!({ key.as_str(): "mine" }));
    assert_eq!(done["sent"], true, "{done}");
    ada.does("take", json!({}));
    assert_eq!(ada.title(&scene), "Of Can");
}

#[test]
fn why_it_does_not_work() {
    let (place, ada, _can) = two("why");
    let code = |now: &Json| now["error"]["code"].as_str().unwrap().to_owned();
    assert_eq!(
        code(&ada.told(json!({"share": "begin", "address": "fener"}))),
        "address"
    );
    ada.told(json!({"share": "begin", "address": "http://127.0.0.1:1/fener.git"}));
    assert_eq!(code(&ada.does("take", json!({}))), "offline");
    assert_eq!(ada.told(json!({"share": "end"})), json!({"address": null}));
    assert_eq!(code(&ada.does("send", json!({}))), "no_place");
    // Nothing that was sent is lost there.
    ada.told(json!({"share": "begin", "address": place.0.join("common")}));
    assert_eq!(ada.does("send", json!({}))["sent"], true);
}
