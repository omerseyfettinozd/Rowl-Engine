//! Slots and the profile on disk: whole files only, and none is ever lost.
#![deny(unsafe_code)]

use std::io;
use std::sync::Arc;

use rowl_platform::{DirStorage, FileErrorKind, MemoryStorage, RelPath, Storage};
use rowl_save::{SaveError, SaveFiles, SaveKey};
use rowl_schema::{Document, Profile, Save};
use rowl_util::{Coded, Id};

const GAME: &str = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b";

fn game() -> Id {
    GAME.parse().unwrap()
}

/// A folder in memory.
struct Memory(Arc<MemoryStorage>);

fn rel(name: &str) -> RelPath {
    RelPath::new(name).unwrap()
}

impl Memory {
    fn put(&self, name: &str, data: &[u8]) {
        self.0.write(&rel(name), data).unwrap();
    }

    fn names(&self) -> Vec<String> {
        let entries = self.0.list(None).unwrap();
        entries.into_iter().map(|entry| entry.name).collect()
    }

    fn get(&self, name: &str) -> Vec<u8> {
        self.0.read(&rel(name), 1 << 20).unwrap()
    }
}

fn save(game: Id, playtime: f64) -> Save {
    let any = Id::legacy_node(game, 1);
    let text = format!(
        r#"{{"format":"rowl.save/1","save_id":"{any}","device_id":"{any}","game_id":"{game}","saved_at":"2026-12-23T10:00:00Z","playtime_s":{playtime},"label":{{"scene":"Dawn"}},"position":{{"scene":"{any}"}}}}"#
    );
    Save::from_json(text.as_bytes()).unwrap()
}

fn files_in(memory: MemoryStorage, key: Option<SaveKey>) -> (Memory, SaveFiles) {
    let memory = Arc::new(memory);
    let files = SaveFiles::new(memory.clone(), game(), key);
    (Memory(memory), files)
}

fn files(key: Option<SaveKey>) -> (Memory, SaveFiles) {
    files_in(MemoryStorage::default(), key)
}

#[test]
fn slots_are_written_listed_and_emptied() {
    let (memory, files) = files(None);
    assert!(files.list().unwrap().is_empty());
    assert!(matches!(files.read("1"), Err(SaveError::Empty)));
    files.write("2", save(game(), 7.0)).unwrap();
    files.write("auto", save(game(), 1.0)).unwrap();
    files.write("2", save(game(), 8.0)).unwrap();
    assert_eq!(files.read("2").unwrap(), save(game(), 8.0));
    memory.put("save-no_slot.json", b"");
    memory.put("save-3.png", b"");
    let slots = files.list().unwrap();
    let names: Vec<&str> = slots.iter().map(|slot| slot.name.as_str()).collect();
    assert_eq!(names, ["2", "auto"]);
    let content = slots[0].content.as_ref().unwrap();
    assert_eq!(
        (content.label.scene.as_str(), content.playtime_s),
        ("Dawn", 8.0)
    );
    assert_eq!(content.saved_at, "2026-12-23T10:00:00Z");
    files.remove("2").unwrap();
    assert!(matches!(files.read("2"), Err(SaveError::Empty)));
    assert!(files.remove("2").is_err());
    let long = "a".repeat(33);
    for bad in ["", "A", "a/b", "..", "a.b", "ş", &long] {
        assert!(matches!(
            files.write(bad, save(game(), 0.0)),
            Err(SaveError::BadSlot(_))
        ));
        assert!(matches!(files.read(bad), Err(SaveError::BadSlot(_))));
    }
    files.write(&long[1..], save(game(), 0.0)).unwrap();
}

#[test]
fn damaged_files_are_moved_aside() {
    let (memory, files) = files(None);
    for (round, bytes) in [&b"{\"format\":"[..], b"", b"{\"format\":\"rowl.save/1\"}"]
        .iter()
        .enumerate()
    {
        memory.put("save-1.json", bytes);
        let error = files.read("1").unwrap_err();
        assert_eq!(error.code().as_str(), "save.broken");
        let kept = format!("save-1.json.broken-{}", round + 1);
        assert!(error.to_string().contains(&kept), "{error}");
        assert_eq!(memory.get(&kept), *bytes);
        assert!(matches!(files.read("1"), Err(SaveError::Empty)));
    }
    // Saving over a damaged file keeps it too.
    memory.put("save-1.json", b"half");
    files.write("1", save(game(), 1.0)).unwrap();
    assert_eq!(memory.get("save-1.json.broken-4"), b"half");
    assert!(files.read("1").is_ok());
    // It stays where it is when it cannot be kept elsewhere.
    let (memory, files) = files_in(MemoryStorage::with_limit(6), None);
    memory.put("save-1.json", b"half");
    assert!(matches!(files.read("1"), Err(SaveError::File(_))));
    assert_eq!(memory.get("save-1.json"), b"half");
}

#[test]
fn files_of_others_are_left_alone() {
    let (memory, files) = files(None);
    let newer = String::from_utf8(save(game(), 1.0).to_json()).unwrap();
    let newer = newer.replace("rowl.save/1", "rowl.save/2");
    let other = save(Id::legacy_node(game(), 9), 1.0).to_json();
    for (bytes, code) in [
        (newer.as_bytes(), "save.newer_version"),
        (&other, "save.other_game"),
    ] {
        memory.put("save-1.json", bytes);
        assert_eq!(files.read("1").unwrap_err().code().as_str(), code);
        let refused = files.write("1", save(game(), 2.0)).unwrap_err();
        assert_eq!(refused.code().as_str(), code);
        assert_eq!(memory.get("save-1.json"), bytes);
        let slots = files.list().unwrap();
        assert_eq!(slots[0].content.as_ref().unwrap_err().code().as_str(), code);
    }
    assert_eq!(memory.names(), ["save-1.json"]);
    // The player may still throw it away.
    files.remove("1").unwrap();
    files.write("1", save(game(), 2.0)).unwrap();
}

#[test]
fn a_signing_game_notices_edited_saves() {
    let (memory, files) = files(Some(SaveKey::new(game(), b"secret")));
    files.write("1", save(game(), 1.0)).unwrap();
    let intact = files.read("1").unwrap();
    assert!(intact.signature.is_some() && !files.is_modified(&intact));
    let text = String::from_utf8(memory.get("save-1.json")).unwrap();
    memory.put("save-1.json", text.replace("Dawn", "Dusk").as_bytes());
    let edited = files.read("1").unwrap();
    assert!(files.is_modified(&edited));
    let plain = SaveFiles::new(memory.0, game(), None);
    assert!(!plain.is_modified(&edited));
}

#[test]
fn the_profile_is_kept_like_a_save() {
    let (memory, files) = files(None);
    assert!(matches!(files.read_profile(), Err(SaveError::Empty)));
    let text = |game: Id| {
        format!(r#"{{"format":"rowl.player-profile/1","profile_id":"{GAME}","game_id":"{game}"}}"#)
    };
    let profile = Profile::from_json(text(game()).as_bytes()).unwrap();
    files.write_profile(&profile).unwrap();
    assert_eq!(files.read_profile().unwrap(), profile);
    memory.put(
        "player-profile.json",
        text(Id::legacy_node(game(), 9)).as_bytes(),
    );
    assert!(matches!(files.read_profile(), Err(SaveError::OtherGame)));
    memory.put("player-profile.json", b"[]");
    assert!(matches!(files.read_profile(), Err(SaveError::Broken(..))));
    assert_eq!(memory.names(), ["player-profile.json.broken-1"]);
}

#[test]
fn it_works_on_a_real_folder() -> io::Result<()> {
    let folder = std::env::temp_dir().join(format!("rowl-save-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let files = SaveFiles::new(Arc::new(DirStorage::open(&folder).unwrap()), game(), None);
    files.write("1", save(game(), 3.0)).unwrap();
    std::fs::write(folder.join("save-2.json"), b"{")?;
    let codes: Vec<_> = files
        .list()
        .unwrap()
        .into_iter()
        .map(|slot| slot.content.is_ok())
        .collect();
    assert_eq!(codes, [true, false]);
    // Only looking at it does not move it.
    assert!(folder.join("save-2.json").exists());
    assert!(matches!(files.read("2"), Err(SaveError::Broken(..))));
    assert_eq!(std::fs::read(folder.join("save-2.json.broken-1"))?, b"{");
    // A folder in the place of a save is an error of the storage, nothing to move aside.
    std::fs::create_dir(folder.join("save-3.json"))?;
    match files.read("3") {
        Err(SaveError::File(error)) => assert_eq!(error.kind(), FileErrorKind::NotAFile),
        other => panic!("{other:?}"),
    }
    std::fs::remove_dir_all(&folder)
}

#[test]
fn a_picture_lives_as_long_as_its_save() {
    let (memory, files) = files(None);
    let pictures = |memory: &Memory| {
        let names = memory.names().into_iter();
        names.filter(|name| name.starts_with("picture-")).count()
    };
    let new = || Save {
        save_id: Id::new_v7(),
        ..save(game(), 1.0)
    };
    assert!(matches!(
        files.add_picture("1", b"png"),
        Err(SaveError::Empty)
    ));
    let first = new();
    files.write("1", first.clone()).unwrap();
    let seen = |files: &SaveFiles| files.list().unwrap()[0].content.as_ref().unwrap().picture;
    assert!(!seen(&files));
    files.add_picture("1", b"png").unwrap();
    assert!(seen(&files));
    assert_eq!(files.picture(first.save_id).unwrap(), b"png");
    // The same save once more keeps it, another one does not.
    files.write("1", first.clone()).unwrap();
    assert!(seen(&files));
    files.write("1", new()).unwrap();
    assert!(!seen(&files) && files.picture(first.save_id).is_err());
    assert_eq!(pictures(&memory), 0);
    files.add_picture("1", b"new").unwrap();
    files.remove("1").unwrap();
    assert_eq!(memory.names().len(), 0);
}
