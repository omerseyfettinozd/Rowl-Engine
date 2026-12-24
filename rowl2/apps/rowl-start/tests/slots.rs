//! Versions of an editor come and go. The editors here are only shell scripts.
#![cfg(unix)]
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rowl_platform::RelPath;
use rowl_start::{Home, NoUpdate, Slot, State, install, renew, start};
use rowl_vfs::{Content, Package, SigningKey, Trust, write_package, write_update};

type Files = BTreeMap<String, Vec<u8>>;

struct Desk {
    folder: PathBuf,
    home: Home,
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Says its name and that it works.
const GOOD: &str = "#!/bin/sh
cd \"$(dirname \"$0\")\"
echo \"$(cat name) $* failed=${ROWL_START_FAILED-none} trial=${ROWL_START_GOOD+yes}\" >> ../../said
[ -n \"$ROWL_START\" ] || exit 9
[ -z \"$ROWL_START_GOOD\" ] || touch \"$ROWL_START_GOOD\"
exit 3
";

fn editor(version: &str, program: &str) -> Files {
    let release = format!(r#"{{"version": "{version}", "program": "bin/editor"}}"#);
    Files::from([
        ("bin/editor".to_owned(), program.as_bytes().to_vec()),
        ("bin/name".to_owned(), version.as_bytes().to_vec()),
        ("large.dll".to_owned(), vec![7; 300_000]),
        ("release.json".to_owned(), release.into_bytes()),
    ])
}

fn package(files: &Files, key: u8) -> Package {
    let key = SigningKey::from_bytes(&[key; 32]);
    let mut out = Vec::new();
    let paths = files.keys().map(|path| RelPath::new(path).unwrap());
    write_package(&mut out, &key, paths.collect(), |path| {
        Ok(Content {
            data: files[path.as_str()].clone(),
            zstd: None,
        })
    })
    .unwrap();
    Package::open(out, &Trust::AnySigner).unwrap()
}

impl Desk {
    fn empty() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rowl-start-{}-{count}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        let home = Home::new(&folder);
        Self { folder, home }
    }

    fn with(files: &Files) -> Self {
        let desk = Self::empty();
        let file = desk.update(files, None);
        assert_eq!(install(&desk.home, &file).unwrap().version, "1");
        desk
    }

    fn update(&self, new: &Files, old: Option<&Files>) -> PathBuf {
        let old = old.map(|old| package(old, 7));
        let old: Vec<_> = old.iter().map(Package::entries).collect();
        let mut out = Vec::new();
        write_update(&package(new, 7), &old, &mut out).unwrap();
        self.file(&out)
    }

    fn file(&self, bytes: &[u8]) -> PathBuf {
        let file = self.folder.join("new.rowlupdate");
        fs::write(&file, bytes).unwrap();
        file
    }

    /// Starts the editor and tells everything that editors said.
    fn start(&self) -> String {
        let _ = fs::remove_file(self.folder.join("said"));
        let args = [OsString::from("a project")];
        let outcome = start(&self.home, Path::new("/rowl"), &args).unwrap();
        assert_eq!(outcome.status.code(), Some(3));
        fs::read_to_string(self.folder.join("said")).unwrap()
    }
}

#[test]
fn a_new_version_is_kept_once_it_works() {
    let (one, two) = (editor("1", GOOD), editor("2", GOOD));
    let desk = Desk::with(&one);
    assert_eq!(desk.start(), "1 a project failed=none trial=\n");

    let update = desk.update(&two, Some(&one));
    assert!(fs::metadata(&update).unwrap().len() < 2000);
    let new = renew(&desk.home, &update).unwrap().unwrap();
    assert_eq!(new.version, "2");
    assert_eq!(desk.start(), "2 a project failed=none trial=yes\n");
    assert_eq!(desk.start(), "2 a project failed=none trial=\n");
    assert!(renew(&desk.home, &update).unwrap().is_none());
    let now = |slot| State {
        now: slot,
        ..State::default()
    };
    assert_eq!(desk.home.state(), now(Slot::B));
    assert!(!desk.folder.join("good").exists());

    // The next one goes into the first slot, and leaves out what is gone.
    let mut three = editor("3", GOOD);
    three.remove("large.dll");
    three.insert("small.dll".to_owned(), vec![1]);
    let update = desk.update(&three, Some(&two));
    renew(&desk.home, &update).unwrap().unwrap();
    assert_eq!(desk.start(), "3 a project failed=none trial=yes\n");
    assert_eq!(desk.home.state(), now(Slot::A));
    let first = desk.home.folder(Slot::A);
    assert!(first.join("small.dll").exists() && !first.join("large.dll").exists());

    let older = renew(&desk.home, &desk.update(&two, None)).unwrap_err();
    assert!(matches!(older, NoUpdate::Older), "{older}");
}

#[test]
fn an_editor_that_does_not_work_makes_room_for_the_one_before() {
    let one = editor("1", GOOD);
    // One ends, one is no program at all.
    for bad in ["#!/bin/sh\nexit 0\n", "\x7fELF nothing"] {
        let desk = Desk::with(&one);
        let update = desk.update(&editor("2", bad), Some(&one));
        renew(&desk.home, &update).unwrap().unwrap();
        assert_eq!(desk.start(), "1 a project failed=2 trial=\n");
        assert_eq!(desk.start(), "1 a project failed=none trial=\n");
        // A good one can still come.
        let update = desk.update(&editor("3", GOOD), Some(&one));
        renew(&desk.home, &update).unwrap().unwrap();
        assert_eq!(desk.start(), "3 a project failed=none trial=yes\n");
    }

    // The computer was switched off while the new one was tried.
    let desk = Desk::with(&one);
    let update = desk.update(&editor("2", GOOD), Some(&one));
    renew(&desk.home, &update).unwrap().unwrap();
    let tried = r#"{"now": "a", "waits": true, "tried": true}"#;
    fs::write(desk.folder.join("slots.json"), tried).unwrap();
    assert_eq!(desk.start(), "1 a project failed=2 trial=\n");
}

/// What says that a version works must come from that version.
#[test]
fn a_word_that_cannot_be_taken_back_counts_for_nobody() {
    let (one, two) = (editor("1", GOOD), editor("2", "#!/bin/sh\nexit 1\n"));
    let desk = Desk::with(&one);
    let file = desk.update(&two, Some(&one));
    renew(&desk.home, &file).unwrap();
    // A folder is no file that can be removed.
    fs::create_dir(desk.folder.join("good")).unwrap();
    assert_eq!(desk.start(), "1 a project failed=2 trial=\n");
    assert_eq!(desk.home.state().now, Slot::A);
}

#[test]
fn whatever_is_missing_the_other_one_is_started() {
    let one = editor("1", GOOD);
    let desk = Desk::with(&one);
    fs::write(desk.folder.join("slots.json"), "half of").unwrap();
    assert_eq!(desk.start(), "1 a project failed=none trial=\n");
    fs::write(desk.folder.join("slots.json"), r#"{"now": "b"}"#).unwrap();
    assert_eq!(desk.start(), "1 a project failed=none trial=\n");
    let nothing = Desk::empty();
    assert!(start(&nothing.home, Path::new("/rowl"), &[]).is_err());
}

#[test]
fn a_bad_update_changes_nothing() {
    let (one, two) = (editor("1", GOOD), editor("2", GOOD));
    let desk = Desk::with(&one);
    let good = fs::read(desk.update(&two, Some(&one))).unwrap();
    let same = |code: &str, file: &Path| {
        let error = renew(&desk.home, file).unwrap_err();
        assert_eq!(error.code(), code, "{error}");
        assert_eq!(desk.start(), "1 a project failed=none trial=\n");
        assert!(!desk.home.folder(Slot::B).exists());
    };
    for at in (0..good.len()).step_by(97) {
        let mut bad = good.clone();
        bad[at] ^= 1;
        assert!(renew(&desk.home, &desk.file(&bad)).is_err(), "{at}");
        assert!(renew(&desk.home, &desk.file(&good[..at])).is_err(), "{at}");
        assert!(!desk.home.state().waits && !desk.home.folder(Slot::B).exists());
    }
    let mut theirs = Vec::new();
    write_update(&package(&two, 8), &[], &mut theirs).unwrap();
    same("stranger", &desk.file(&theirs));
    let mut other = one.clone();
    other.insert("else".to_owned(), b"else".to_vec());
    let mut two_else = two.clone();
    two_else.insert("else".to_owned(), b"else".to_vec());
    same("other_base", &desk.update(&two_else, Some(&other)));
    for change in [
        ("release.json", None),
        (
            "release.json",
            Some(r#"{"version": "2", "program": "../editor"}"#),
        ),
        ("bin/editor", None),
    ] {
        let mut bad = two.clone();
        bad.remove(change.0);
        if let Some(text) = change.1 {
            bad.insert(change.0.to_owned(), text.as_bytes().to_vec());
        }
        same("no_editor", &desk.update(&bad, None));
    }
    same("write", &desk.folder.join("nowhere"));

    // Somebody changed a file of the editor, so it cannot go into the next one.
    fs::write(desk.home.folder(Slot::A).join("large.dll"), "mine").unwrap();
    same("changed", &desk.file(&good));
    // The whole version does not need it.
    renew(&desk.home, &desk.update(&two, None))
        .unwrap()
        .unwrap();
    assert_eq!(desk.start(), "2 a project failed=none trial=yes\n");
}

#[test]
fn nobody_takes_a_slot_away_from_an_editor_that_runs() {
    let (one, two) = (editor("1", GOOD), editor("2", GOOD));
    let slow = GOOD.replace(
        "exit 3",
        "while [ ! -e ../../end ]; do sleep 0.02; done; exit 3",
    );
    let first = editor("1", &slow);
    let desk = Desk::with(&first);
    let end = desk.folder.join("end");
    std::thread::scope(|scope| {
        let old = scope.spawn(|| desk.start());
        while !desk.folder.join("said").exists() {
            std::thread::yield_now();
        }
        // Its own next version does not disturb it.
        renew(&desk.home, &desk.update(&two, None))
            .unwrap()
            .unwrap();
        let args = [OsString::from("x")];
        let outcome = start(&desk.home, Path::new("/rowl"), &args).unwrap();
        assert_eq!(outcome.slot, Slot::B);
        // But the one after that has to wait.
        let three = desk.update(&editor("3", GOOD), None);
        let error = renew(&desk.home, &three).unwrap_err();
        assert_eq!(error.code(), "busy");
        fs::write(&end, "").unwrap();
        old.join().unwrap();
        renew(&desk.home, &three).unwrap().unwrap();
    });
    drop(one);
}
