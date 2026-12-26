//! The sample mod with content, a script and a plugin, from its author to a player of the game.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rowl_audio::Silence;
use rowl_editor_core::{Exporting, NewMod, begin_mod};
use rowl_game::{Files, Shelf, ShelfRules};
use rowl_pack::{AuthorKey, pack};
use rowl_platform::{DirStorage, MemoryStorage, Storage};
use rowl_schema::Value;
use rowl_stage::{Play, Setup};
use rowl_storybot::{Game, Limits, explore, play, report};
use rowl_util::Id;
use serde_json::{Value as Json, json};

const MOD: &str = "sample.signal";
const SIGNAL: &str = "..-. . -. . .-. / -... ..- .-. .- -.. .-";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("rowl-sample-{name}-{}", Id::new_v7()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../samples")
        .join(name)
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

/// What the author does: begins a mod of the game, changes it, and exports it with the checks of
/// the editor, the bot among them.
fn exported(folder: &Folder) -> PathBuf {
    let own = folder.at("own");
    let about: NewMod = serde_json::from_value(json!({"id": MOD, "name": "Fener İşareti",
        "language": "tr", "author": "Rowl"}))
    .unwrap();
    begin_mod(&sample("lighthouse"), &own, &about).unwrap();
    copy(&sample("signal/mod"), &own);
    let exporting = Exporting::new(&own);
    let told = |order: Json| {
        let order = serde_json::from_value(order).unwrap();
        exporting.order(order).unwrap()
    };
    let changes = told(json!({"export": "changes"}));
    assert_eq!(changes["problems"], json!([]));
    assert_eq!(
        (&changes["settings"], &changes["gone"]),
        (&json!(false), &json!([]))
    );
    told(
        json!({"export": "start", "for": "mod", "players": folder.at("players"),
        "key": folder.at("author.key"), "out": folder.at("out"), "checks": true}),
    );
    let begin = Instant::now();
    loop {
        let now = told(json!({"export": "now"}));
        if now["running"] == false {
            let file = now["file"].as_str();
            return file.unwrap_or_else(|| panic!("{now}")).into();
        }
        assert!(begin.elapsed() < Duration::from_secs(60), "{now}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The game as players get it, signed by the same author.
fn game(folder: &Folder) -> Files {
    let project: Arc<dyn Storage> = Arc::new(DirStorage::open(&sample("lighthouse")).unwrap());
    let key = AuthorKey::open(&folder.at("author.key")).unwrap();
    let mut file = Vec::new();
    pack(&project, &key.package(), &mut file, |_| {}, &|| true).unwrap();
    let path = folder.at("game.rowlpkg");
    fs::write(&path, file).unwrap();
    Files::open_any(&path).unwrap()
}

fn shelf(files: &Files, saves: &Arc<MemoryStorage>) -> Shelf {
    let saves = Arc::clone(saves) as Arc<dyn Storage>;
    Shelf::open(saves, files, ShelfRules::default()).unwrap()
}

fn start(files: &Files, saves: &Arc<MemoryStorage>, language: &str) -> Play {
    let play = Play::open(Setup {
        languages: vec![language.to_owned()],
        files: files.clone(),
        saves: Arc::clone(saves) as Arc<dyn Storage>,
        store: None,
        mods: Some(Arc::new(shelf(files, saves))),
        device: Id::new_v7(),
        scene: None,
        speaker: Box::new(|_| Box::new(Silence)),
    });
    let play = play.unwrap();
    // The player says so once there is a picture; otherwise the mods are off the next time.
    play.shelf().unwrap().settle();
    assert!(play.problems().is_empty(), "{:?}", play.problems());
    play
}

fn title(play: &Play) -> &str {
    &play.story().unwrap().scene().unwrap().doc().title
}

/// Goes on to the next question.
fn ask(play: &mut Play) -> usize {
    for _ in 0..10 {
        if let Some(menu) = play.story().unwrap().menu() {
            return menu.count();
        }
        play.advance();
        play.step(0.1);
    }
    panic!("no question comes in {}", title(play));
}

/// What the player reads in a translation, and who says it.
fn told(play: &Play) -> (String, Option<String>) {
    let line = play.story().unwrap().line().unwrap();
    let value = |name: &str| play.variable(name);
    let text = play.catalog().text(line.id, "", &value).into_owned();
    let speaker = play.catalog().speaker(line.id, &value);
    (text, speaker.map(|name| name.into_owned()))
}

fn choose(play: &mut Play, number: usize) {
    play.choose(number);
    play.step(0.1);
}

#[test]
fn a_save_from_before_goes_on_with_the_package_and_after_it() {
    let folder = Folder::new("player");
    let package = exported(&folder);
    let files = game(&folder);
    let saves: Arc<MemoryStorage> = Arc::default();

    let mut play = start(&files, &saves, "tr");
    play.begin(None);
    ask(&mut play);
    choose(&mut play, 1);
    assert_eq!(title(&play), "Fener");
    play.save("before");
    play.step(0.1);
    let plain = ask(&mut play);
    play.flush();
    drop(play);

    // Signed with the key of the game it is on without a question.
    let shelves = shelf(&files, &saves);
    let file = fs::read(&package).unwrap();
    assert_eq!(shelves.install(Box::new(file)).unwrap(), MOD);
    let list = shelves.list();
    assert!(list[0].on && list[0].by_author && !list[0].stranger);

    let mut play = start(&files, &saves, "tr");
    play.load("before");
    play.step(0.1);
    assert_eq!(title(&play), "Fener");
    assert_eq!(ask(&mut play), plain + 1);
    choose(&mut play, 1);
    assert_eq!(title(&play), "İşaret");
    let story = play.story().unwrap();
    assert_eq!(
        story.variable("signal"),
        Some(&Value::Text(SIGNAL.to_owned()))
    );
    play.save("within");
    play.step(0.1);
    for _ in 0..2 {
        play.advance();
        play.step(0.1);
    }
    assert_eq!(title(&play), "Son: Cevap");
    let story = play.story().unwrap();
    assert_eq!(story.variable("signal_answered"), Some(&Value::Bool(true)));
    assert!(play.problems().is_empty(), "{:?}", play.problems());
    play.flush();
    drop(play);

    // A new game in the other language still knows that the sea has answered.
    let mut play = start(&files, &saves, "en");
    play.begin(None);
    play.step(0.1);
    let answered = |play: &Play| play.story().unwrap().variable("signal_answered").cloned();
    assert_eq!(answered(&play), Some(Value::Bool(true)));
    assert_eq!(told(&play).1.as_deref(), Some("Keeper"));
    play.load("within");
    play.step(0.1);
    // The value is put in when the line is drawn.
    let text = "You covered the lamp and let it shine again: {signal}";
    assert_eq!(told(&play), (text.to_owned(), None));
    assert_eq!(play.variable("signal").as_deref(), Some(SIGNAL));
    drop(play);

    // Without it both saves can still be played: the one within it from the scene before.
    assert!(shelf(&files, &saves).remove(MOD).unwrap());
    let mut play = start(&files, &saves, "tr");
    for slot in ["before", "within"] {
        assert!(play.resume(slot), "{slot}: {:?}", play.problems());
        assert_eq!(title(&play), "Fener", "{slot}");
        assert_eq!(ask(&mut play), plain, "{slot}");
        choose(&mut play, 0);
        assert_ne!(title(&play), "Fener", "{slot}");
    }
    play.flush();
    drop(play);

    // What it remembers is there when it comes back.
    let file = fs::read(&package).unwrap();
    shelf(&files, &saves).install(Box::new(file)).unwrap();
    let mut play = start(&files, &saves, "tr");
    play.begin(None);
    play.step(0.1);
    assert_eq!(answered(&play), Some(Value::Bool(true)));
}

#[test]
fn the_bot_plays_the_sample_with_and_without_the_mod() {
    let folder = Folder::new("bot");
    let place = folder.at("game");
    copy(&sample("lighthouse"), &place);
    let seen = |place: &Path| {
        let game = Game::open(place).unwrap();
        let walk = explore(&game, Limits::default());
        let engine = play(&game, &walk, u64::MAX).unwrap();
        let report = report(&game, &walk, &engine, &[]);
        assert_eq!(report.problems, 0, "{}", report.text);
        report.json["seen"]["scenes"]["seen"].as_u64().unwrap()
    };
    let plain = seen(&place);
    copy(&sample("signal/mod"), &place.join("mods").join(MOD));
    let info = place.join("project.rowl.json");
    let mut project: Json = serde_json::from_slice(&fs::read(&info).unwrap()).unwrap();
    project["mods"] = json!([MOD]);
    fs::write(&info, project.to_string()).unwrap();
    assert_eq!(seen(&place), plain + 2);
}
