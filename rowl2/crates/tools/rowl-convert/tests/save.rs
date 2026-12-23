//! Old save slots.
#![deny(unsafe_code)]

mod common;

use common::{converted, node, project, scene_id, uuid};
use rowl_convert::{Severity, convert_save};
use rowl_schema::{Document, ProjectSet, Save, Value};

const LINE: &str = "e3421d4a-c61f-5f2b-8dd0-1984d5c4e911";

#[test]
fn slot_of_version_4() {
    let components = [
        (
            "dialogue",
            format!(r#"{{"speaker": "A", "dialogue": "x", "content_id": "{LINE}"}}"#),
        ),
        ("variable", r#"{"key": "gold", "value": "1"}"#.to_owned()),
        ("audio", r#"{"bgm_track": "audio/m.ogg"}"#.to_owned()),
    ];
    let components: Vec<(&str, &str)> = components.iter().map(|(k, d)| (*k, d.as_str())).collect();
    let mut files = project(&node(1, &components, ""));
    files.insert("Assets/audio/m.ogg".to_owned(), Vec::new());
    let out = converted(&files);
    let set = ProjectSet::load(out.files.iter().map(|(p, b)| (p.as_str(), b.as_slice())));

    let old = br#"{"version": 4, "step_id": 3, "active_node_id": 1, "active_bgm": "audio/m.ogg",
        "bgm_playing": true, "bgm_volume": 0.5, "playtime_seconds": 12.5, "timestamp": 1791000000,
        "variables": {"gold": "7.000000", "gone": "1"}, "chapter_title": "C", "summary": "x",
        "dialogue_history": [{"node_id": 1, "speaker": "A", "dialogue": "x", "read": true,
        "content_id": ""}], "history": [{}], "mystery": 1}"#;
    let (save, report) = convert_save(old, &set).unwrap();
    assert_eq!(save.game_id, uuid());
    assert_eq!(save.game_version, "2.0");
    assert_eq!(save.saved_at, "2026-10-03T04:00:00Z");
    assert_eq!(save.playtime_s, 12.5);
    assert_eq!(save.position.scene.to_string(), scene_id(1));
    assert_eq!(save.position.line.unwrap().to_string(), LINE);
    assert!(save.position.chapter.is_some());
    assert_eq!(
        save.variables.values().collect::<Vec<_>>(),
        [&Value::Int(7)]
    );
    assert_eq!(save.audio["music"].asset, "asset:audio/m.ogg");
    assert_eq!(save.trail, [save.position.scene]);
    assert_eq!(save.history.len(), 1);
    assert_eq!(save.label.chapter, "C");
    assert_eq!(set.resume(&save).unwrap().scene, save.position.scene);
    for key in ["variables.gone", "bgm_volume", "history", "mystery"] {
        assert!(
            report
                .iter()
                .any(|l| l.path == key && l.severity == Severity::Warn),
            "{key}: {report:#?}"
        );
    }
    assert_eq!(Save::from_json(&save.to_json()).unwrap(), save);
    assert_eq!(convert_save(old, &set).unwrap().0, save);
}

#[test]
fn unusable_slots() {
    let out = converted(&project(r#"{"id": 1}"#));
    let set = ProjectSet::load(out.files.iter().map(|(p, b)| (p.as_str(), b.as_slice())));
    for old in ["", "[]", "{}", r#"{"version": 5, "active_node_id": 1}"#] {
        assert!(convert_save(old.as_bytes(), &set).is_err(), "{old}");
    }
    let (_, report) = convert_save(br#"{"active_node_id": 8}"#, &set).unwrap();
    assert!(report.iter().any(|l| l.path == "active_node_id"));
}
