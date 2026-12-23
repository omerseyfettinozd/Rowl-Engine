//! Going back, also after loading, and telling edited saves apart.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_save::{Moment, Rollback, SaveKey};
use rowl_schema::{Document, HistoryEntry, Playing, Position, RollbackStep, Save, Value};
use rowl_util::Id;

fn id(n: i64) -> Id {
    Id::legacy_node("3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap(), n)
}

fn position(scene: i64) -> Position {
    let text = format!(r#"{{"scene":"{}"}}"#, id(scene));
    serde_json::from_str(&text).unwrap()
}

fn playing(asset: &str, position_s: f64) -> Playing {
    let text = format!(r#"{{"asset":"{asset}","position_s":{position_s}}}"#);
    serde_json::from_str(&text).unwrap()
}

fn save() -> Save {
    let text = format!(
        r#"{{"format":"rowl.save/1","save_id":"{}","device_id":"{}","game_id":"{}","saved_at":"2026-12-23T10:00:00Z","position":{{"scene":"{}"}},"from_a_mod":1.5}}"#,
        id(1),
        id(2),
        id(3),
        id(10)
    );
    Save::from_json(text.as_bytes()).unwrap()
}

fn any(_: &Position) -> bool {
    true
}

/// Moment `n` of a small story; each one differs from the last in several ways.
fn moment(n: i64) -> Moment {
    let mut moment = Moment::of(&save());
    moment.position = position(10 + n);
    moment.variables.insert(id(100), Value::Int(n));
    if n % 2 == 1 {
        moment.variables.insert(id(101), Value::Bool(true));
        moment
            .audio
            .insert("music".into(), playing("asset:a.ogg", 0.0));
        let fields = BTreeMap::from([("n".into(), Value::Null)]);
        moment.state.insert(id(200), fields);
    }
    if n >= 2 {
        let fields = BTreeMap::from([("n".into(), Value::Int(n))]);
        moment.state.insert(id(201), fields);
        moment
            .audio
            .insert("voice".into(), playing(&format!("asset:{n}.ogg"), 0.0));
    }
    // The lists keep only the latest 3 entries.
    let recent = (n - 2).max(0)..=n;
    moment.trail = recent.clone().map(|n| id(10 + n / 2)).collect();
    let entry = |n| HistoryEntry {
        scene: id(10),
        line: id(500 + n),
        extra: BTreeMap::new(),
    };
    moment.history = recent.map(entry).collect();
    moment
}

fn play(limit: u32, until: i64) -> Rollback {
    let mut rollback = Rollback::new(limit, Vec::new());
    for n in 0..until {
        rollback.record(&moment(n), &moment(n + 1));
    }
    rollback
}

/// What going back can restore of moment `n`: entries dropped from the lists stay gone.
fn assert_at(now: &Moment, n: i64) {
    let expected = moment(n);
    assert_eq!(now.position, expected.position, "{n}");
    assert_eq!(now.variables, expected.variables, "{n}");
    assert_eq!(now.state, expected.state, "{n}");
    assert_eq!(now.audio, expected.audio, "{n}");
    assert!(expected.history.ends_with(&now.history), "{n}");
}

#[test]
fn every_step_back_restores_the_moment_before() {
    let mut rollback = play(50, 6);
    let mut now = moment(6);
    assert!(!rollback.is_empty());
    assert_eq!(rollback.len(), 6);
    for n in (0..6).rev() {
        assert!(rollback.back(&mut now, any));
        assert_at(&now, n);
        if n == 5 {
            assert_eq!(now.history.len(), 2);
            assert_eq!(now.trail.len(), 2);
        }
    }
    assert!(rollback.is_empty());
    assert!(!rollback.back(&mut now, any));
    assert_at(&now, 0);
}

#[test]
fn going_back_works_after_loading() {
    let mut file = save();
    moment(4).store(&mut file);
    file.rollback = play(50, 4).to_steps();
    let loaded = Save::from_json(&file.to_json()).unwrap();
    assert_eq!(loaded, file);
    let mut now = Moment::of(&loaded);
    assert_eq!(now, moment(4));
    let mut rollback = Rollback::new(50, loaded.rollback);
    for n in (0..4).rev() {
        assert!(rollback.back(&mut now, any));
        assert_at(&now, n);
    }
}

#[test]
fn the_author_sets_how_far_back() {
    assert_eq!(play(3, 6).len(), 3);
    let mut rollback = Rollback::new(2, play(3, 6).to_steps());
    let mut now = moment(6);
    assert!(rollback.back(&mut now, any) && rollback.back(&mut now, any));
    assert_at(&now, 4);
    assert!(!rollback.back(&mut now, any));
    assert!(play(0, 6).is_empty());
}

#[test]
fn scenes_that_are_gone_are_skipped() {
    let mut rollback = play(50, 6);
    let mut now = moment(6);
    let live = |at: &Position| at.scene != id(15) && at.scene != id(14);
    assert!(rollback.back(&mut now, live));
    assert_at(&now, 3);
    assert_eq!(rollback.len(), 3);
    let before = now.clone();
    assert!(!rollback.back(&mut now, |_| false));
    assert_eq!((now, rollback.len()), (before, 3));
}

#[test]
fn a_step_holds_only_what_changed() {
    let before = moment(3);
    let mut after = before.clone();
    after
        .audio
        .insert("music".into(), playing("asset:a.ogg", 7.5));
    let mut rollback = Rollback::new(50, Vec::new());
    rollback.record(&before, &after);
    assert!(rollback.is_empty(), "music that goes on is no step");
    after.variables.insert(id(100), Value::Int(9));
    rollback.record(&before, &after);
    let steps = rollback.to_steps();
    let text = serde_json::to_string(&steps).unwrap();
    let expected: Vec<RollbackStep> = serde_json::from_str(&text).unwrap();
    assert_eq!(steps, expected);
    assert_eq!(
        steps[0].variables,
        BTreeMap::from([(id(100), Value::Int(3))])
    );
    for absent in ["state", "audio", "trail_added", "history_added"] {
        assert!(!text.contains(absent), "{text}");
    }
    // The same place again after a new line is a step as well.
    let mut again = before.clone();
    again.trail.push(id(10));
    rollback.record(&before, &again);
    assert_eq!(rollback.to_steps()[1].trail_added, 1);
}

#[test]
fn edited_saves_are_told_apart() {
    let key = SaveKey::new(id(3), b"secret");
    let mut file = save();
    assert!(!key.is_intact(&file), "unsigned");
    key.sign(&mut file);
    assert!(key.is_intact(&file));
    let text = String::from_utf8(file.to_json()).unwrap();
    let read = |text: &str| Save::from_json(text.as_bytes()).unwrap();
    assert!(key.is_intact(&read(&text)));
    assert!(
        key.is_intact(&read(&text.replace('\n', "\n  "))),
        "layout is no content"
    );
    // Signing again changes nothing.
    let mut twice = file.clone();
    key.sign(&mut twice);
    assert_eq!(twice, file);

    for (old, new) in [
        ("10:00", "10:01"),
        ("from_a_mod", "from_b_mod"),
        (&id(2).to_string(), &id(4).to_string()),
    ] {
        assert!(text.contains(old));
        assert!(!key.is_intact(&read(&text.replace(old, new))), "{old}");
    }
    let signature = file.signature.clone().unwrap();
    for bad in [
        "",
        "00",
        &signature[1..],
        &signature.replace(&signature[..1], "z"),
    ] {
        let mut file = file.clone();
        file.signature = Some(bad.to_owned());
        assert!(!key.is_intact(&file), "{bad}");
    }
    assert!(!SaveKey::new(id(4), b"secret").is_intact(&file));
    assert!(!SaveKey::new(id(3), b"other").is_intact(&file));
    assert_eq!(format!("{key:?}"), "SaveKey(..)");

    // Saving an edited game again does not wash it clean.
    file.modified = true;
    key.sign(&mut file);
    assert!(!key.is_intact(&file));
}
