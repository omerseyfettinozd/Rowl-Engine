//! An author makes a game for players.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rowl_editor_core::{EditError, Exporting, NewMod, begin_mod};
use serde_json::{Value as Json, json};

struct Desk {
    folder: PathBuf,
    exporting: Exporting,
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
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

impl Desk {
    fn new(name: &str, template: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("rowl-out-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../templates");
        copy(&templates.join(template), &folder.join("game"));
        // The least that Windows takes for a program: a game writes its name into it.
        let program = include_bytes!("windows-program");
        for (system, ending, player) in [("linux", "", &b"linux"[..]), ("windows", ".exe", program)]
        {
            let place = folder.join(format!("players/{system}-x86_64"));
            fs::create_dir_all(&place).unwrap();
            fs::write(place.join(format!("rowl-player{ending}")), player).unwrap();
        }
        let exporting = Exporting::new(folder.join("game"));
        Self { folder, exporting }
    }

    fn told(&self, order: Json) -> Result<Json, EditError> {
        self.exporting.order(serde_json::from_value(order).unwrap())
    }

    fn start(&self, to: &str, checks: bool) -> Result<Json, EditError> {
        let at = |name: &str| self.folder.join(name);
        self.told(
            json!({"export": "start", "for": to, "players": at("players"),
            "key": at("keys/author.key"), "out": at("out"), "checks": checks}),
        )
    }

    fn end(&self) -> Json {
        let begin = Instant::now();
        loop {
            let now = self.told(json!({"export": "now"})).unwrap();
            if now["running"] == false {
                return now;
            }
            assert!(begin.elapsed() < Duration::from_secs(60), "{now}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn change(&self, file: &str, change: impl FnOnce(&mut Json)) {
        let path = self.folder.join("game").join(file);
        let mut content = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        change(&mut content);
        fs::write(path, content.to_string()).unwrap();
    }
}

#[test]
fn a_game_is_made_while_the_author_goes_on() {
    let desk = Desk::new("made", "choice");
    desk.change("project.rowl.json", |project| {
        project["version"] = json!("2.1");
        project["name"] = json!("Fener");
    });
    let players = desk.folder.join("players");
    let about = desk.told(json!({"export": "about", "players": players}));
    let about = about.unwrap();
    assert_eq!(about["targets"], json!(["linux", "windows", "update"]));
    assert_eq!(about["number"], 2_001_000);
    assert!(about["app_id"].as_str().unwrap().starts_with("rowl.game.g"));
    let now = json!({"running": false});
    assert_eq!(desk.told(json!({"export": "now"})).unwrap(), now);
    assert_eq!(desk.told(json!({"export": "stop"})).unwrap(), now);

    let first = desk.start("linux", true).unwrap();
    assert_eq!(first, json!({"running": true, "step": "check"}));
    let end = desk.end();
    let file = desk.folder.join("out/Fener-2.1-linux.zip");
    assert_eq!(end["file"], json!(file));
    assert_eq!(end["size"], fs::metadata(&file).unwrap().len());
    assert!(desk.folder.join("keys/author.key").is_file());

    let first = desk.start("windows", false).unwrap();
    assert_eq!(first["step"], "pack");
    assert!(
        desk.end()["file"]
            .as_str()
            .unwrap()
            .ends_with("-windows.zip")
    );
    let none = desk.start("android", false).unwrap();
    assert_eq!(none["running"], true);
    assert_eq!(desk.end()["error"]["code"], "player");
    let unknown = desk.start("toaster", false);
    assert!(matches!(unknown, Err(EditError::Invalid(_))), "{unknown:?}");
}

#[test]
fn a_story_that_breaks_is_not_given_to_players() {
    let desk = Desk::new("breaks", "choice");
    let scenes = fs::read_dir(desk.folder.join("game/chapters")).unwrap();
    let chapter = scenes
        .map(|one| one.unwrap().path())
        .find(|one| one.is_dir())
        .unwrap();
    let names = fs::read_dir(&chapter)
        .unwrap()
        .map(|one| one.unwrap().path());
    let asks = names
        .filter(|path| path.to_string_lossy().ends_with(".scene.json"))
        .find(|path| fs::read_to_string(path).unwrap().contains("rowl.choice"))
        .unwrap();
    let asks = asks.strip_prefix(desk.folder.join("game")).unwrap();
    let asks = asks.to_str().unwrap();
    // An option leads to a scene that is not there.
    desk.change(asks, |scene| {
        let objects = scene["objects"].as_array_mut().unwrap().iter_mut();
        let parts = objects.flat_map(|one| one["components"].as_array_mut().unwrap());
        for part in parts.filter(|part| part["type"] == "rowl.choice") {
            part["data"]["options"][0]["when"] = json!("nothing_like_this > 1");
        }
    });
    desk.start("linux", true).unwrap();
    let end = desk.end();
    let found = end["mistakes"].as_array().unwrap();
    assert_eq!(found[0]["code"], "story.condition_failed", "{end}");
    assert!(found[0]["scene"].is_string());
    assert!(!desk.folder.join("out").exists());
    // The author may want it all the same.
    desk.start("linux", false).unwrap();
    assert!(desk.end()["file"].is_string());

    fs::write(desk.folder.join("game/project.rowl.json"), "{").unwrap();
    for checks in [true, false] {
        desk.start("linux", checks).unwrap();
        assert_eq!(desk.end()["error"]["code"], "project");
    }
}

#[test]
fn what_only_nobody_sees_keeps_no_game_back() {
    let desk = Desk::new("unseen", "empty");
    let chapter = walk(&desk.folder.join("game"));
    let scene = chapter
        .iter()
        .find(|path| path.to_string_lossy().ends_with(".scene.json"))
        .unwrap();
    // A scene that no way leads to.
    let mut other: Json = serde_json::from_slice(&fs::read(scene).unwrap()).unwrap();
    other["id"] = json!("01890000-0000-7000-8000-00000000abcd");
    other["objects"] = json!([]);
    fs::write(scene.with_file_name("other.scene.json"), other.to_string()).unwrap();
    let at = |name: &str| desk.folder.join(name);
    // The story is played unless somebody says otherwise.
    let order = json!({"export": "start", "for": "linux", "players": at("players"),
        "key": at("keys/author.key"), "out": at("out")});
    assert_eq!(desk.told(order).unwrap()["step"], "check");
    let end = desk.end();
    assert!(end["file"].is_string(), "{end}");
}

#[test]
fn nobody_goes_on_when_the_project_is_closed() {
    let mut desk = Desk::new("closed", "novel");
    desk.start("linux", false).unwrap();
    let other = desk.folder.join("game");
    desk.exporting = Exporting::new(other);
    let made = |folder: &str| fs::read_dir(desk.folder.join(folder)).map_or(0, Iterator::count);
    assert_eq!(made("out"), 0);
}

fn walk(folder: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all.extend(walk(&path));
        } else {
            all.push(path);
        }
    }
    all
}

#[test]
fn somebody_does_not_want_it_any_more() {
    let desk = Desk::new("stopped", "novel");
    desk.start("linux", false).unwrap();
    let begin = Instant::now();
    loop {
        let now = desk.told(json!({"export": "now"})).unwrap();
        if now["step"] == "pictures" {
            assert!(now["what"].as_str().unwrap().starts_with("assets/images/"));
            assert!(now["all"].as_u64().unwrap() > now["done"].as_u64().unwrap());
            break;
        }
        assert!(begin.elapsed() < Duration::from_secs(60), "{now}");
        std::thread::yield_now();
    }
    desk.told(json!({"export": "stop"})).unwrap();
    assert_eq!(desk.end()["error"]["code"], "stopped");
    let made: Vec<_> = fs::read_dir(desk.folder.join("out")).unwrap().collect();
    assert!(made.is_empty(), "{made:?}");

    // The bot does not keep anybody waiting either.
    let begin = Instant::now();
    desk.start("linux", true).unwrap();
    desk.told(json!({"export": "stop"})).unwrap();
    assert_eq!(desk.end()["error"]["code"], "stopped");
    assert!(begin.elapsed() < Duration::from_secs(5));

    fs::write(desk.folder.join("keys/author.key"), "no key").unwrap();
    desk.start("linux", false).unwrap();
    assert_eq!(desk.end()["error"]["code"], "key");
}

#[test]
fn a_mod_is_made_of_what_the_author_changed() {
    let desk = Desk::new("mod", "choice");
    let own = desk.folder.join("own");
    let about: NewMod = serde_json::from_value(json!({"id": "ada.night", "name": "Gece",
        "language": "tr", "author": "Ada"}))
    .unwrap();
    assert!(matches!(
        desk.told(json!({"export": "changes"})),
        Err(EditError::NotFound(_))
    ));
    assert_eq!(desk.start("mod", false).unwrap()["running"], true);
    assert_eq!(desk.end()["error"]["code"], "no_such");
    begin_mod(&desk.folder.join("game"), &own, &about).unwrap();
    let mut desk = desk;
    fs::rename(&own, desk.folder.join("mine")).unwrap();
    desk.exporting = Exporting::new(desk.folder.join("mine"));

    let players = desk.folder.join("players");
    let about = desk.told(json!({"export": "about", "players": players}));
    assert_eq!(about.unwrap()["targets"], json!(["mod"]));
    let changes = |desk: &Desk| desk.told(json!({"export": "changes"})).unwrap();
    assert_eq!(changes(&desk)["changed"], json!([]));
    desk.start("mod", false).unwrap();
    assert_eq!(desk.end()["error"]["code"], "nothing_new");

    let write = |name: &str, bytes: &[u8]| {
        let file = desk.folder.join("mine").join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    };
    write("assets/scripts/night.luau", b"rowl.log('night')");
    let now = changes(&desk);
    assert_eq!(now["changed"], json!(["assets/scripts/night.luau"]));
    assert_eq!(
        (&now["settings"], &now["gone"]),
        (&json!(false), &json!([]))
    );
    assert_eq!(now["problems"], json!([]));
    desk.start("mod", true).unwrap();
    let end = desk.end();
    let file = desk.folder.join("out/Gece-1.0.0.rowlmod");
    assert_eq!(end["file"], json!(file), "{end}");
    desk.start("linux", false).unwrap();
    assert_eq!(desk.end()["error"]["code"], "no_such");

    // It may do less than the game: a component of the game does not become its own.
    write("variables.json", b"{");
    let now = changes(&desk);
    assert_ne!(now["problems"], json!([]));
    desk.start("mod", true).unwrap();
    assert!(!desk.end()["mistakes"].as_array().unwrap().is_empty());
}
