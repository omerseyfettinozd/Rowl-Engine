//! A whole game without a window: story, live scene, saving, loading and going back.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rowl_module::{
    Access, EventRecord, EventSink, EventTypeDesc, Module, ModuleKind, ModuleManifest,
    RegisterErrorKind, Registrar, Stage, System, SystemCtx, SystemDesc, SystemError,
};
use rowl_platform::{AchievementSink, DirStorage, MemorySink};
use rowl_runtime::{Runtime, RuntimeBuilder};
use rowl_save::{NowPlaying, SaveFiles, SaveModule, SaveSetup, Unlocked};
use rowl_scene::QuerySpec;
use rowl_schema::{ComponentTypeId, Field, ProjectSet, Value};
use rowl_story::{Story, StoryModule};
use rowl_util::Id;
use serde_json::{Value as Json, json};

fn id(name: &str) -> Id {
    let space: Id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap();
    Id::v5(space, name)
}

fn text_id(name: &str) -> String {
    id(name).to_string()
}

/// A scene with some lines, a mood that is saved, and gold that is earned on entering.
fn scene(name: &str, lines: &[&str], next: &[&str]) -> (String, Json) {
    let line = |text: &&str| json!({"content_id": text_id(text), "text": text});
    let lines: Vec<Json> = lines.iter().map(line).collect();
    let next: Vec<Json> = next
        .iter()
        .map(|to| json!({"id": text_id(&format!("{name}>{to}")), "to": text_id(to)}))
        .collect();
    let of = |what: &str| text_id(&format!("{name}/{what}"));
    let earn = json!({"ops": [{"var": text_id("gold"), "op": "add", "value": 1}]});
    let scene = json!({
        "format": "rowl.scene/1", "id": text_id(name), "title": format!("Scene {name}"),
        "chapter": text_id("chapter"), "flow": {"next": next},
        "objects": [{"id": of("object"), "name": "o", "components": [
            {"id": of("dialogue"), "type": "rowl.dialogue", "data": {"lines": lines}},
            {"id": of("earn"), "type": "rowl.set_variables", "data": earn},
            {"id": of("mood"), "type": "rowl.test.mood", "data": {}},
        ]}],
    });
    (format!("chapters/c/{name}.scene.json"), scene)
}

fn variable(name: &str, scope: &str) -> Json {
    json!({"id": text_id(name), "name": name, "type": "int", "default": 0, "scope": scope})
}

fn project(scenes: Vec<(String, Json)>, more: &Json) -> Arc<ProjectSet> {
    let mut project = json!({
        "format": "rowl.project/1", "id": text_id("game"), "name": "g", "version": "1.2",
        "start_scene": text_id("a"), "resolution": [1920, 1080], "revision": 0,
    });
    for (name, value) in more.as_object().unwrap() {
        project[name] = value.clone();
    }
    let mut files: Vec<(String, Json)> = scenes;
    files.push(("project.rowl.json".into(), project));
    files.push((
        "variables.json".into(),
        json!({"format": "rowl.variables/1", "variables": [
            variable("gold", "game"), variable("seen", "persistent")]}),
    ));
    files.push((
        "chapters/c/chapter.json".into(),
        json!({"format": "rowl.chapter/1", "id": text_id("chapter"), "title": "First",
            "start_scene": text_id("a"), "order": 0}),
    ));
    let files: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .map(|(path, json)| (path, serde_json::to_vec(&json).unwrap()))
        .collect();
    let set = ProjectSet::load(files.iter().map(|(path, bytes)| (&**path, &**bytes)));
    assert!(set.problems().is_empty(), "{:?}", set.problems());
    Arc::new(set)
}

fn story() -> Vec<(String, Json)> {
    vec![
        scene("a", &["one", "two"], &["b"]),
        scene("b", &["three", "four"], &["c"]),
        scene("c", &["five"], &[]),
    ]
}

/// Stands in for a script: on every new line it changes the mood of the scene, a variable of
/// either scope and the music.
struct Script {
    mood: Option<(ComponentTypeId, Field<i64>)>,
}

impl Module for Script {
    fn manifest(&self) -> &ModuleManifest {
        static MANIFEST: std::sync::OnceLock<ModuleManifest> = std::sync::OnceLock::new();
        MANIFEST.get_or_init(|| ModuleManifest {
            id: "rowl.test".parse().unwrap(),
            version: "1".into(),
            depends: ["rowl.story", "rowl.save"]
                .map(|id| id.parse().unwrap())
                .into(),
            kind: ModuleKind::Builtin,
        })
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        let schema = json!({"format": "rowl.component-schema/1", "type": "rowl.test.mood",
            "version": 1, "label": "L", "category": "logic",
            "fields": [{"name": "mood", "type": "int", "default": 0, "saved": true}]});
        let schema = serde_json::to_vec(&schema).unwrap();
        let kind = registrar.component(rowl_schema::Document::from_json(&schema).unwrap())?;
        self.mood = Some((kind, registrar.field("rowl.test.mood", "mood")?));
        let line = registrar.lookup_event("rowl.story.line_shown")?;
        let access = Access::new()
            .listens(line)
            .writes(kind)
            .writes_res::<Story>()
            .writes_res::<NowPlaying>();
        let system = Script { mood: self.mood };
        registrar.system(
            SystemDesc::new("rowl.test.script", Stage::Script, access),
            system,
        )
    }
}

impl System for Script {
    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        let (kind, field) = self.mood.unwrap();
        for event in cx.events.read() {
            if event.data["again"] == Value::Bool(true) {
                continue;
            }
            for object in cx.scene.objects().iter_ids().collect::<Vec<_>>() {
                if let Some(mut mood) = cx.scene.get_mut(object, kind)? {
                    let old = mood.as_ref().read(field).unwrap();
                    mood.set(field, &Value::Int(old + 1)).unwrap();
                }
            }
            let story = cx.res.get_mut::<Story>()?;
            let Some(Value::Int(seen)) = story.variable("seen").cloned() else {
                panic!("seen is an int");
            };
            story.set_variable("seen", &Value::Int(seen + 1));
            let line = story.line().unwrap().id.unwrap();
            let track = json!({"asset": format!("asset:{line}.ogg"), "position_s": 1.5});
            let playing = cx.res.get_mut::<NowPlaying>()?;
            let track = serde_json::from_value(track).unwrap();
            playing.0.insert("music".into(), track);
        }
        Ok(())
    }
}

/// Remembers the names of story and save events, with what matters of their data.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);

impl EventSink for Log {
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord) {
        let mut words = vec![desc.name.clone()];
        for name in ["slot", "code", "via", "modified", "again"] {
            match event.data.get(name) {
                Some(Value::Text(text)) => words.push(text.clone()),
                Some(Value::Bool(true)) => words.push(name.into()),
                _ => {}
            }
        }
        self.0.lock().unwrap().push(words.join(" "));
    }
}

/// Where the saves of a test lie, for as long as the test runs.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("rowl-game-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Game {
    runtime: Runtime,
    log: Log,
    folder: PathBuf,
    store: Arc<MemorySink>,
}

impl Game {
    fn new(folder: &Folder, project: &Arc<ProjectSet>) -> Self {
        let folder = folder.0.clone();
        let store = Arc::new(MemorySink::default());
        let setup = SaveSetup {
            storage: Arc::new(DirStorage::open(&folder).unwrap()),
            store: Some(Arc::clone(&store) as Arc<dyn AchievementSink>),
            device: id("device"),
            secret: b"secret".to_vec(),
            clock: Box::new(|| Duration::from_secs(1_796_061_851)),
        };
        let log = Log::default();
        let runtime = RuntimeBuilder::new()
            .module(Script { mood: None })
            .module(SaveModule::new(Arc::clone(project), setup).unwrap())
            .module(StoryModule::new(Arc::clone(project)).unwrap())
            .sink(log.clone())
            .build()
            .unwrap();
        Self {
            runtime,
            log,
            folder,
            store,
        }
    }

    /// Sends events, each in a frame of its own, and lets things settle.
    fn play(&mut self, events: &[&str]) {
        for event in events {
            self.send(event);
            self.frame();
        }
        self.frame();
    }

    /// `name` or `name slot`.
    fn send(&mut self, event: &str) {
        let (name, slot) = event.split_once(' ').unwrap_or((event, ""));
        let kind = self
            .runtime
            .assembly()
            .event(&format!("rowl.{name}"))
            .unwrap();
        let mut data = BTreeMap::new();
        if !slot.is_empty() {
            data.insert("slot".to_owned(), Value::Text(slot.into()));
        }
        self.runtime.emit(kind, data).unwrap();
    }

    fn frame(&mut self) {
        self.runtime.frame(0.5).unwrap();
    }

    fn story(&self) -> &Story {
        self.runtime.assembly().resources.get().unwrap()
    }

    /// Line on the screen, gold, mood of the live scene, music.
    fn now(&mut self) -> (Id, i64, i64, String) {
        let kind = self
            .runtime
            .assembly()
            .schemas
            .lookup("rowl.test.mood")
            .unwrap();
        let schemas = Arc::clone(&self.runtime.assembly().schemas);
        let field = schemas.field::<i64>("rowl.test.mood", "mood").unwrap();
        let mut query = self
            .runtime
            .scene_mut()
            .prepare(QuerySpec::default().with(kind));
        let objects = self.runtime.scene().query(&mut query);
        let moods: Vec<i64> = objects
            .map(|object| {
                let mood = self.runtime.scene().component(object.id(), kind);
                mood.unwrap().read(field).unwrap()
            })
            .collect();
        assert_eq!(moods.len(), 1, "exactly one scene is live");
        let story = self.story();
        let Some(Value::Int(gold)) = story.variable("gold").cloned() else {
            panic!("gold is an int");
        };
        let playing = self.runtime.assembly().resources.get::<NowPlaying>();
        let music = playing.unwrap().0["music"].asset.clone();
        (story.line().unwrap().id.unwrap(), gold, moods[0], music)
    }

    fn log(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.0.lock().unwrap())
    }

    fn files(&self) -> Arc<SaveFiles> {
        self.runtime.assembly().services.get().unwrap()
    }
}

fn state(line: &str, gold: i64, mood: i64) -> (Id, i64, i64, String) {
    (id(line), gold, mood, format!("asset:{}.ogg", id(line)))
}

#[test]
fn the_story_moves_the_live_scene() {
    let folder = Folder::new("moves");
    let mut game = Game::new(&folder, &project(story(), &json!({})));
    game.play(&["story.start"]);
    assert_eq!(game.now(), state("one", 1, 1));
    game.play(&["story.advance", "story.advance"]);
    assert_eq!(game.now(), state("three", 2, 1));
    let expected = [
        "rowl.story.start",
        "rowl.scene.enter",
        "rowl.story.line_shown",
        "rowl.story.advance",
        "rowl.story.line_shown",
        "rowl.story.advance",
        "rowl.scene.exit",
        "rowl.scene.enter",
        "rowl.story.line_shown",
    ];
    assert_eq!(game.log(), expected);

    // An editor starts where the author is.
    let start = game.runtime.assembly().event("rowl.story.start").unwrap();
    let scene = Value::Text(text_id("c"));
    let data = BTreeMap::from([("scene".to_owned(), scene)]);
    game.runtime.emit(start, data).unwrap();
    game.play(&[]);
    assert_eq!(game.now(), state("five", 1, 1));
}

#[test]
fn a_save_brings_everything_back() {
    let folder = Folder::new("save");
    let project = project(story(), &json!({}));
    let mut game = Game::new(&folder, &project);
    game.play(&["save.write 1"]);
    assert_eq!(
        game.log().last().unwrap(),
        "rowl.save.failed 1 save.no_scene"
    );
    game.play(&[
        "story.start",
        "story.advance",
        "story.advance",
        "story.advance",
    ]);
    assert_eq!(game.now(), state("four", 2, 2));
    game.play(&["save.write 1"]);
    let save = game.files().read("1").unwrap();
    assert_eq!(
        (save.label.chapter.as_str(), save.label.scene.as_str()),
        ("First", "Scene b")
    );
    assert_eq!(
        (save.label.line.as_str(), save.game_version.as_str()),
        ("four", "1.2")
    );
    assert_eq!(
        (save.saved_at.as_str(), save.device_id),
        ("2026-11-30T18:04:11Z", id("device"))
    );
    // The clock stands still until the start, and each `play` has a frame more than events.
    assert!((save.playtime_s - 2.5).abs() < 1e-9, "{}", save.playtime_s);
    assert_eq!(save.audio["music"].position_s, 1.5);
    assert_eq!(save.rollback.len(), 3);

    game.play(&["story.advance", "story.advance"]);
    assert!(game.story().is_over());
    // Nobody plays after the end.
    let played = |game: &mut Game| {
        game.play(&["save.write 3"]);
        game.files().read("3").unwrap().playtime_s
    };
    let at_end = played(&mut game);
    assert_eq!(played(&mut game), at_end);
    game.log();
    game.play(&["save.load 1"]);
    assert_eq!(game.now(), state("four", 2, 2));
    let expected = [
        "rowl.save.load 1",
        "rowl.save.loaded 1 exact",
        "rowl.scene.resume",
        "rowl.story.line_shown again",
    ];
    assert_eq!(game.log(), expected);

    // The same in a game that was started anew; the profile was kept as well.
    let mut other = Game::new(&folder, &project);
    other.play(&["save.load 1"]);
    assert_eq!(other.now(), state("four", 2, 2));
    assert_eq!(other.story().variable("seen"), Some(&Value::Int(5)));
    let again = {
        other.play(&["save.write 2"]);
        other.files().read("2").unwrap()
    };
    assert_ne!(again.save_id, save.save_id);
    assert_eq!(
        (again.rollback, again.trail, again.history),
        (save.rollback, save.trail, save.history)
    );
    other.play(&["story.advance"]);
    assert_eq!(other.now(), state("five", 3, 1));
}

#[test]
fn going_back_undoes_every_step_also_after_loading() {
    let folder = Folder::new("back");
    let project = project(story(), &json!({}));
    let mut game = Game::new(&folder, &project);
    let steps = [
        ("one", 1, 1),
        ("two", 1, 2),
        ("three", 2, 1),
        ("four", 2, 2),
        ("five", 3, 1),
    ];
    game.play(&["story.start"]);
    for _ in 1..steps.len() {
        game.play(&["story.advance"]);
    }
    game.play(&["save.write 1"]);
    for round in 0..2 {
        for (line, gold, mood) in steps.iter().rev() {
            assert_eq!(game.now(), state(line, *gold, *mood), "{round}");
            game.play(&["save.back"]);
        }
        assert_eq!(
            game.now(),
            state("one", 1, 1),
            "there is nothing before the start"
        );
        game = Game::new(&folder, &project);
        game.play(&["save.load 1"]);
    }
    // After going back the story goes on as if the steps had never been.
    game.play(&["save.back", "save.back", "story.advance"]);
    assert_eq!(game.now(), state("four", 2, 2));
    // A new game cannot go back into the old one.
    game.play(&["story.start", "save.back"]);
    assert_eq!(game.now(), state("one", 1, 1));
}

#[test]
fn what_changed_since_the_last_step_is_undone_too() {
    let folder = Folder::new("late");
    let project = project(story(), &json!({}));
    let mut game = Game::new(&folder, &project);
    game.play(&["story.start", "story.advance"]);
    // A script that waited changes gold long after the line appeared.
    set_gold(&mut game, 50);
    game.play(&["save.write 1", "save.back"]);
    assert_eq!(game.now(), state("one", 1, 1));
    game.play(&["save.load 1"]);
    assert_eq!(game.now(), state("two", 50, 2));
    game.play(&["save.back"]);
    assert_eq!(game.now(), state("one", 1, 1));
}

/// Changes the variable the way a script would, through the story.
fn set_gold(game: &mut Game, gold: i64) {
    let story = game.runtime.resource_mut::<Story>().unwrap();
    assert!(story.set_variable("gold", &Value::Int(gold)));
}

#[test]
fn several_requests_fit_into_one_frame() {
    let folder = Folder::new("frame");
    let mut game = Game::new(&folder, &project(story(), &json!({})));
    game.play(&[
        "story.start",
        "save.write 1",
        "story.advance",
        "story.advance",
    ]);
    assert_eq!(game.now(), state("three", 2, 1));
    // The second save sees what was loaded, although its scene is not live yet.
    for event in ["save.load 1", "save.write 2", "story.advance"] {
        game.send(event);
    }
    game.frame();
    game.frame();
    assert_eq!(game.now(), state("two", 1, 2));
    let (one, two) = (
        game.files().read("1").unwrap(),
        game.files().read("2").unwrap(),
    );
    assert_eq!((one.position, one.state), (two.position, two.state));
    assert_eq!((one.variables, one.audio), (two.variables, two.audio));
}

#[test]
fn a_new_game_in_the_frame_of_other_requests() {
    let folder = Folder::new("start");
    let mut game = Game::new(&folder, &project(story(), &json!({})));
    game.play(&["story.start", "story.advance", "story.advance"]);
    let played = |game: &Game, slot: &str| {
        let save = game.files().read(slot).unwrap();
        (save.position.scene, save.playtime_s, save.rollback.len())
    };
    // One that starts nothing changes nothing.
    let start = game.runtime.assembly().event("rowl.story.start").unwrap();
    let gone = Value::Text(text_id("gone"));
    let data = BTreeMap::from([("scene".to_owned(), gone)]);
    game.runtime.emit(start, data).unwrap();
    game.play(&["save.write 1"]);
    let (scene, time, steps) = played(&game, "1");
    assert_eq!((scene, steps), (id("b"), 2));
    assert!(time >= 2.0, "{time}");
    // What is asked for after a start is about the new game.
    game.send("story.start");
    game.play(&["save.write 1"]);
    assert_eq!(played(&game, "1"), (id("a"), 0.5, 0));
}

#[test]
fn a_failed_load_changes_nothing() {
    let folder = Folder::new("broken");
    let mut game = Game::new(&folder, &project(story(), &json!({})));
    game.play(&["story.start", "story.advance"]);
    std::fs::write(game.folder.join("save-1.json"), b"{\"format\"").unwrap();
    game.log();
    let before = game.now();
    game.play(&["save.load 1", "save.load 9", "save.load ../x"]);
    assert_eq!(game.now(), before);
    let failed: Vec<String> = game
        .log()
        .into_iter()
        .filter(|line| line.contains("failed"))
        .collect();
    let expected = [
        "rowl.save.failed 1 save.broken",
        "rowl.save.failed 9 save.empty_slot",
        "rowl.save.failed ../x save.bad_slot",
    ];
    assert_eq!(failed, expected);
    assert!(game.folder.join("save-1.json.broken-1").exists());
    game.play(&["save.back"]);
    assert_eq!(game.now(), state("one", 1, 1));
}

#[test]
fn a_save_survives_changes_of_the_story() {
    let folder = Folder::new("changed");
    let mut game = Game::new(&folder, &project(story(), &json!({})));
    game.play(&[
        "story.start",
        "story.advance",
        "story.advance",
        "story.advance",
        "save.write 1",
    ]);
    let load = |scenes| {
        let mut game = Game::new(&folder, &project(scenes, &json!({})));
        game.play(&["save.load 1"]);
        let log = game.log();
        (game, log[1].clone())
    };
    // The line is gone: the nearest one.
    let (mut game, via) = load(vec![
        scene("a", &["one"], &["b"]),
        scene("b", &["three"], &[]),
    ]);
    assert_eq!(via, "rowl.save.loaded 1 exact");
    assert_eq!((game.now().0, game.now().1), (id("three"), 2));
    // The scene is gone: the last one of the trail, from its first line, without its effects.
    let (mut game, via) = load(vec![scene("a", &["one", "two"], &[])]);
    assert_eq!(via, "rowl.save.loaded 1 trail");
    let (line, gold, mood, _) = game.now();
    assert_eq!((line, gold, mood), (id("one"), 2, 0));
    assert_eq!(game.story().trail(), [id("a")]);
    // Steps into the lost scene are skipped.
    game.play(&["save.back"]);
    assert_eq!(
        (game.now().0, game.now().1, game.now().2),
        (id("two"), 1, 2)
    );
}

#[test]
fn edited_saves_load_but_stay_marked() {
    let folder = Folder::new("signed");
    let project = project(story(), &json!({"save_signing": true}));
    let mut game = Game::new(&folder, &project);
    game.play(&["story.start", "save.write 1", "save.load 1"]);
    assert_eq!(
        game.log()
            .iter()
            .filter(|line| line.contains("modified"))
            .count(),
        0
    );
    let path = game.folder.join("save-1.json");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("Scene a", "Scene z")).unwrap();
    game.play(&["save.load 1", "save.write 2", "save.load 2"]);
    let log = game.log();
    assert!(
        log.contains(&"rowl.save.loaded 1 exact modified".to_owned()),
        "{log:?}"
    );
    assert!(
        log.contains(&"rowl.save.loaded 2 exact modified".to_owned()),
        "{log:?}"
    );
    // A new game is a clean one again.
    game.play(&["story.start", "save.write 2", "save.load 2"]);
    assert!(game.log().contains(&"rowl.save.loaded 2 exact".to_owned()));
}

#[test]
fn the_profile_outlives_games_and_saves() {
    let folder = Folder::new("profile");
    let project = project(story(), &json!({}));
    let mut game = Game::new(&folder, &project);
    game.play(&["story.start", "story.advance"]);
    let profile = game.folder.join("player-profile.json");
    assert!(!profile.exists(), "nothing is written while playing");
    game.play(&["save.flush"]);
    let first = game.files().read_profile().unwrap();
    assert_eq!(first.read_lines, ["one", "two"].map(id));
    assert_eq!(
        first.persistent_vars,
        BTreeMap::from([(id("seen"), Value::Int(2))])
    );
    // Loading an older save does not take it back.
    game.play(&[
        "save.write 1",
        "story.advance",
        "save.load 1",
        "story.advance",
        "story.advance",
    ]);
    assert_eq!(game.story().variable("seen"), Some(&Value::Int(5)));
    game.play(&["story.advance", "story.advance"]);
    assert!(game.story().is_over());
    let last = game.files().read_profile().unwrap();
    assert_eq!(last.profile_id, first.profile_id);
    assert_eq!(
        last.read_lines,
        ["one", "two", "three", "four", "five"].map(id)
    );

    // One of a newer version is left alone and the game runs without it.
    let newer = std::fs::read_to_string(&profile).unwrap();
    let newer = newer.replace("rowl.player-profile/1", "rowl.player-profile/2");
    std::fs::write(&profile, &newer).unwrap();
    let mut game = Game::new(&folder, &project);
    game.play(&["story.start", "save.flush"]);
    assert_eq!(game.log()[1], "rowl.save.failed  save.newer_version");
    assert_eq!(std::fs::read_to_string(&profile).unwrap(), newer);
}

/// Two achievements: one for gold, and one for a number of lines seen in all games.
fn with_achievements(more: &Json) -> Arc<ProjectSet> {
    let mut scenes = story();
    scenes.push((
        "extras/achievements.json".into(),
        json!({"format": "rowl.achievements/1", "achievements": [
            {"id": text_id("rich"), "name": "Rich", "when": "gold >= 5",
                "platform_ids": {"memory": "RICH"}},
            {"id": text_id("reader"), "name": "Reader", "progress": "seen", "target": 3,
                "platform_ids": {"memory": "READER"}},
            {"id": text_id("lost"), "name": "Lost", "when": "gold < 0"},
        ]}),
    ));
    project(scenes, more)
}

fn told(game: &Game) -> usize {
    let log = game.log();
    let told = log
        .iter()
        .filter(|line| line.contains("rowl.extra.unlocked"));
    told.count()
}

#[test]
fn an_achievement_is_kept_for_good_and_told_once() {
    let folder = Folder::new("achievements");
    let project = with_achievements(&json!({}));
    let mut game = Game::new(&folder, &project);
    game.frame();
    // Nobody plays yet.
    set_gold(&mut game, 9);
    game.frame();
    assert_eq!(told(&game), 0);

    game.play(&["story.start"]);
    set_gold(&mut game, 4);
    game.frame();
    assert_eq!(told(&game), 0);
    set_gold(&mut game, 5);
    game.play(&[]);
    set_gold(&mut game, 0);
    game.play(&[]);
    set_gold(&mut game, 7);
    game.play(&[]);
    assert_eq!(told(&game), 1);
    assert_eq!(game.store.unlocked(), ["RICH"]);
    // It is on the disk at once.
    let profile = game.files().read_profile().unwrap();
    let time = &profile.unlocked_extras[&id("rich")].unlocked_at;
    assert_eq!(time, "2026-11-30T18:04:11Z");
    assert!(profile.pending_platform_sync.is_empty());

    let mut game = Game::new(&folder, &project);
    game.play(&["story.start"]);
    set_gold(&mut game, 7);
    game.play(&[]);
    assert_eq!(told(&game), 0);
    let unlocked = game.runtime.assembly().resources.get::<Unlocked>().unwrap();
    assert_eq!(unlocked.0.len(), 1);
    // What is counted goes on over all games.
    game.play(&["story.advance", "story.advance", "story.advance"]);
    assert_eq!(told(&game), 1);
    assert_eq!(game.store.unlocked(), ["READER"]);
}

#[test]
fn a_store_that_cannot_be_reached_is_told_later() {
    let folder = Folder::new("store");
    let project = with_achievements(&json!({}));
    let mut game = Game::new(&folder, &project);
    game.store.set_offline(true);
    game.play(&["story.start"]);
    set_gold(&mut game, 5);
    game.play(&[]);
    assert_eq!(told(&game), 1);
    let pending = |game: &Game| game.files().read_profile().unwrap().pending_platform_sync;
    assert_eq!(pending(&game), [id("rich")]);
    game.store.set_offline(false);
    for _ in 0..58 {
        game.frame();
    }
    assert!(game.store.unlocked().is_empty(), "too soon");
    for _ in 0..4 {
        game.frame();
    }
    assert_eq!(game.store.unlocked(), ["RICH"]);
    game.play(&["save.flush"]);
    assert!(pending(&game).is_empty());

    // Also when the game is opened again.
    let folder = Folder::new("store-again");
    let mut game = Game::new(&folder, &project);
    game.store.set_offline(true);
    game.play(&["story.start"]);
    set_gold(&mut game, 5);
    game.play(&[]);
    let mut game = Game::new(&folder, &project);
    game.frame();
    assert_eq!(game.store.unlocked(), ["RICH"]);
    assert_eq!(told(&game), 0);
}

#[test]
fn a_save_that_somebody_changed_gives_no_achievements() {
    let folder = Folder::new("cheat");
    let project = with_achievements(&json!({"save_signing": true}));
    let mut game = Game::new(&folder, &project);
    game.play(&["story.start", "save.write 1"]);
    let path = game.folder.join("save-1.json");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("Scene a", "Scene z")).unwrap();
    game.play(&["save.load 1"]);
    set_gold(&mut game, 5);
    game.play(&[]);
    assert_eq!(told(&game), 0);
    game.play(&["story.start"]);
    set_gold(&mut game, 5);
    game.play(&[]);
    assert_eq!(told(&game), 1);
}
