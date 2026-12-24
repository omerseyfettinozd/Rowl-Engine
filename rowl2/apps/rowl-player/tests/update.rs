//! A player has version 1 and a save, and puts the update to version 2 beside it.
#![deny(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rowl_audio::Silence;
use rowl_game::Files;
use rowl_pack::{AuthorKey, ExportError, Target, UPDATE, export};
use rowl_platform::{DirStorage, Storage};
use rowl_player::{NoUpdate, is_update, renew, updates};
use rowl_stage::{Play, Setup};
use rowl_util::Id;
use rowl_vfs::{Package, PackageError, Trust};
use serde_json::json;

struct Desk(PathBuf);

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn id(name: &str) -> String {
    let space: Id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap();
    Id::v5(space, name).to_string()
}

const FIRST: [&str; 2] = ["One.", "Two."];

impl Desk {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("rowl-update-{name}-{}", Id::new_v7()));
        fs::create_dir_all(folder.join("players/linux-x86_64")).unwrap();
        fs::write(folder.join("players/linux-x86_64/rowl-player"), b"plays").unwrap();
        Self(folder)
    }

    fn write(&self, path: &str, content: &[u8]) {
        let path = self.0.join("project").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn project(&self, game: &str, version: &str, says: &[&str]) {
        let lines = says.iter().zip(["one", "two", "three"]);
        let lines = lines.map(|(text, name)| json!({"content_id": id(name), "text": text}));
        let lines = json!({"lines": lines.collect::<Vec<_>>()});
        let talk = json!({"id": id("talk"), "type": "rowl.dialogue", "data": lines});
        let project = json!({"format": "rowl.project/1", "id": id(game), "name": "Sea",
            "version": version, "start_scene": id("a"), "resolution": [1280, 720], "revision": 0});
        let chapter = json!({"format": "rowl.chapter/1", "id": id("chapter"), "title": "c",
            "start_scene": id("a"), "order": 0});
        let scene = json!({"format": "rowl.scene/1", "id": id("a"), "title": "a",
            "chapter": id("chapter"), "flow": {"next": []},
            "objects": [{"id": id("object"), "name": "d", "components": [talk]}]});
        self.write("project.rowl.json", project.to_string().as_bytes());
        self.write("chapters/c/chapter.json", chapter.to_string().as_bytes());
        self.write("chapters/c/a.scene.json", scene.to_string().as_bytes());
    }

    fn make(&self, key: u8, to: Target) -> Result<PathBuf, ExportError> {
        let project: Arc<dyn Storage> =
            Arc::new(DirStorage::open(&self.0.join("project")).unwrap());
        let (players, out) = (self.0.join("players"), self.0.join("out"));
        let key = AuthorKey::new([key; 32]);
        export(&project, to, &players, &key, &out, |_| {}, &|| true)
    }

    /// What a player has who got the game that lies in the project now.
    fn install(&self, key: u8) -> PathBuf {
        let mut game = Vec::new();
        let project: Arc<dyn Storage> =
            Arc::new(DirStorage::open(&self.0.join("project")).unwrap());
        let key = AuthorKey::new([key; 32]).package();
        rowl_pack::pack(&project, &key, &mut game, |_| {}, &|| true).unwrap();
        let folder = self.0.join("player");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("game.rowlpkg");
        fs::write(&file, game).unwrap();
        file
    }

    fn play(&self, game: &Path) -> Play {
        let saves = self.0.join("saves");
        fs::create_dir_all(&saves).unwrap();
        Play::start(Setup {
            languages: Vec::new(),
            files: Files::open_any(game).unwrap(),
            saves: Arc::new(DirStorage::open(&saves).unwrap()),
            store: None,
            mods: None,
            device: id("device").parse().unwrap(),
            scene: None,
            speaker: Box::new(|_| Box::new(Silence)),
        })
        .unwrap()
    }
}

fn version(game: &Path) -> String {
    Files::open_any(game).unwrap().project().unwrap().version
}

/// Nothing is left beside the game but what was there.
fn alone(game: &Path) {
    let files = fs::read_dir(game.parent().unwrap()).unwrap();
    let files: Vec<_> = files.map(|file| file.unwrap().file_name()).collect();
    assert_eq!(files, ["game.rowlpkg"]);
}

#[test]
fn an_update_makes_the_game_newer_and_saves_go_on() {
    let desk = Desk::new("newer");
    // Something large that stays the same.
    let film: Vec<u8> = (0..500_000_u32)
        .flat_map(|at| (at ^ (at << 7)).to_le_bytes())
        .collect();
    desk.write("assets/audio/sea.ogg", &film);
    desk.project("game", "1.0", &FIRST);
    assert!(matches!(
        desk.make(7, Target::Update),
        Err(ExportError::NoOlder)
    ));
    desk.make(7, Target::Linux).unwrap();
    let game = desk.install(7);
    let mut play = desk.play(&game);
    play.advance();
    play.step(0.0);
    let line = play.story().unwrap().line().map(|line| line.id);
    assert!(play.save_now("1", None));
    drop(play);

    desk.project("game", "1.1", &["One.", "Two!", "Three."]);
    desk.make(7, Target::Linux).unwrap();
    let update = desk.make(7, Target::Update).unwrap();
    assert!(is_update(&update) && update.ends_with(format!("Sea-1.1.{UPDATE}")));
    let size = fs::metadata(&update).unwrap().len();
    assert!(size < 10_000, "{size}");
    // The same again, now that there is one.
    let before = fs::read(&update).unwrap();
    assert_eq!(
        fs::read(desk.make(7, Target::Update).unwrap()).unwrap(),
        before
    );

    assert_eq!(updates(&game), Vec::<PathBuf>::new());
    let beside = game.with_file_name("Sea-1.1.rowlupdate");
    fs::copy(&update, &beside).unwrap();
    assert_eq!(updates(&game), std::slice::from_ref(&beside));
    fs::remove_file(beside).unwrap();

    assert_eq!(renew(&game, &update).unwrap().as_deref(), Some("1.1"));
    assert_eq!(version(&game), "1.1");
    Package::open(fs::read(&game).unwrap(), &Trust::AnySigner)
        .unwrap()
        .check(1 << 30)
        .unwrap();
    assert_eq!(renew(&game, &update).unwrap(), None);
    alone(&game);

    let mut play = desk.play(&game);
    assert!(play.resume("1"));
    let now = play.story().unwrap().line().map(|line| line.id);
    assert_eq!((line, now), (Some(id("two").parse().ok()), line));
    // Where the first version ended there is a new line.
    play.advance();
    play.step(0.0);
    let now = play.story().unwrap().line().map(|line| line.id);
    assert_eq!(now, Some(id("three").parse().ok()));
}

#[test]
fn a_game_stays_as_it_is_if_the_update_is_not_for_it() {
    let desk = Desk::new("same");
    desk.project("game", "1", &FIRST);
    desk.make(7, Target::Linux).unwrap();
    let game = desk.install(7);
    let first = fs::read(&game).unwrap();
    desk.project("game", "2", &["Else."]);
    let good = fs::read(desk.make(7, Target::Update).unwrap()).unwrap();
    let update = desk.0.join("bad.rowlupdate");
    let refused = |bytes: &[u8]| {
        fs::write(&update, bytes).unwrap();
        let error = renew(&game, &update).unwrap_err();
        assert_eq!(fs::read(&game).unwrap(), first);
        alone(&game);
        assert!(!error.may_work(), "{error}");
        error
    };
    for at in (0..good.len()).step_by(7) {
        let mut bad = good.clone();
        bad[at] ^= 0x55;
        refused(&bad);
        refused(&good[..at]);
    }

    // Of somebody else: neither found among the older ones nor taken.
    assert!(matches!(
        desk.make(8, Target::Update),
        Err(ExportError::NoOlder)
    ));
    let theirs = desk.install(8);
    fs::write(&update, &good).unwrap();
    let error = renew(&theirs, &update).unwrap_err();
    assert!(
        matches!(error, NoUpdate::Package(PackageError::Untrusted(_))),
        "{error}"
    );

    // Of another game by the same author, with everything that it needs.
    desk.project("other", "2", &FIRST);
    assert!(matches!(
        desk.make(7, Target::Update),
        Err(ExportError::NoOlder)
    ));
    let mut out = Vec::new();
    let new = Package::open(fs::read(desk.install(7)).unwrap(), &Trust::AnySigner).unwrap();
    fs::write(&game, &first).unwrap();
    rowl_vfs::write_update(&new, &[], &mut out).unwrap();
    assert!(matches!(refused(&out), NoUpdate::OtherGame));
}

#[test]
fn a_game_gets_no_older() {
    let desk = Desk::new("older");
    desk.project("game", "1.9", &FIRST);
    desk.make(7, Target::Linux).unwrap();
    desk.project("game", "1.10", &FIRST);
    desk.make(7, Target::Linux).unwrap();
    let game = desk.install(7);
    desk.project("game", "1.9", &FIRST);
    // The folder has a newer one, too, so this holds all that it needs.
    let update = desk.make(7, Target::Update).unwrap();
    assert!(matches!(renew(&game, &update), Err(NoUpdate::Older)));
    assert_eq!(version(&game), "1.10");

    desk.project("other", "3", &FIRST);
    desk.make(7, Target::Linux).unwrap();
    desk.project("other", "4", &FIRST);
    let update = desk.make(7, Target::Update).unwrap();
    assert!(matches!(renew(&game, &update), Err(NoUpdate::OtherGame)));
    alone(&game);
}
