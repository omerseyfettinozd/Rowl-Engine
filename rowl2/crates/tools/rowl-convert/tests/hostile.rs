//! Broken and hostile input gives errors or warnings.
#![deny(unsafe_code)]

mod common;

use common::{GRAPH, assert_warns, converted, data, node, project, scene, scene_id};
use rowl_convert::{ConvertError, convert};
use serde_json::json as j;

#[test]
fn unusable_projects_are_refused() {
    assert!(matches!(
        convert(&Default::default()),
        Err(ConvertError::Missing(_))
    ));
    for nodes in [
        "",
        r#"{"id": 0}"#,
        r#"{"id": -1}"#,
        r#"{"id": "1"}"#,
        r#"{"title": "no id"}"#,
        r#"{"id": 1}, {"id": 1}"#,
        r#"{"id": 1, "id": 2}"#,
        "3",
        "{",
    ] {
        assert!(convert(&project(nodes)).is_err(), "{nodes}");
    }
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(convert(&project(&deep)).is_err());
    let mut files = project(r#"{"id": 1}"#);
    files.insert("Assets/images/a".to_owned(), Vec::new());
    files.insert("Assets/Images/a".to_owned(), Vec::new());
    assert!(matches!(convert(&files), Err(ConvertError::PathClash(_))));
    files.insert(
        GRAPH.to_owned(),
        br#"{"format_version": 6, "nodes": [{"id": 1}]}"#.to_vec(),
    );
    assert!(convert(&files).is_err());
}

#[test]
fn hostile_paths_never_reach_the_new_project() {
    let components = [
        ("background", r#"{"texture": "../../etc/passwd"}"#),
        (
            "audio",
            r#"{"bgm_track": "/etc/passwd", "sfx_track": "C:\\x.wav"}"#,
        ),
    ];
    let mut files = project(&node(1, &components, ""));
    for name in [
        "../out",
        "/root",
        "Assets/../../x",
        "a\\b",
        "chapters/x/chapter.json",
    ] {
        files.insert(name.to_owned(), b"bad".to_vec());
    }
    let out = converted(&files);
    assert!(out.files.values().all(|bytes| bytes != b"bad"));
    assert!(
        out.files
            .keys()
            .all(|p| !p.starts_with('/') && !p.contains("..") && !p.contains('\\'))
    );
    let scene = scene(&out, 1);
    assert_eq!(data(&scene, "sprite")[0]["image"], serde_json::Value::Null);
    assert_eq!(data(&scene, "music")[0]["track"], serde_json::Value::Null);
    assert_eq!(data(&scene, "sound")[0]["track"], serde_json::Value::Null);
    assert_warns(&out, &["texture", "leaves the project"]);
    assert_warns(&out, &["../out", "unsafe"]);
}

#[test]
fn missing_and_cyclic_targets_and_wrong_types() {
    let choice = r#"{"options": [{"option_id": "a", "text": "A", "x": "wide"},
        {"option_id": "b", "text": 3}, 5, {"text": "no id"}]}"#;
    let components = [
        ("choice", choice),
        (
            "dialogue",
            r#"{"text_speed": "fast", "content_id": "nope", "dialogue": 4}"#,
        ),
        (
            "variable",
            r#"{"key": "n", "value": [1], "operation": "add"}"#,
        ),
        ("background", r#""text""#),
    ];
    let edges = r#", "next_nodes": [{"id": 9, "option_id": "a"}, {"id": 1, "option_id": "b"}, 4]"#;
    let out = converted(&project(&node(1, &components, edges)));
    let options = data(&scene(&out, 1), "choice")[0]["options"].clone();
    assert_eq!(options.as_array().unwrap().len(), 2);
    assert_eq!(options[0]["to"], serde_json::Value::Null);
    assert_eq!(options[1]["to"], scene_id(1).as_str());
    assert_eq!(
        data(&scene(&out, 1), "dialogue")[0]["text_speed"],
        j!(1000.0 / 30.0)
    );
    for parts in [
        ["next_nodes[0]", "missing"],
        ["next_nodes[2]", "object"],
        ["options[1].text", "3"],
        ["options[2]", "5"],
        ["options[3]", "no id"],
        ["text_speed", "fast"],
        ["content_id", "nope"],
        ["data.value", "[1]"],
        ["components[3].data", "text"],
    ] {
        assert_warns(&out, &parts);
    }
}

#[test]
fn repeated_ids_stay_unique() {
    let nodes = r#"{"id": 1, "objects": [
        {"id": "o", "components": [{"type": "camera", "id": "c", "data": {}},
                                    {"type": "camera", "id": "c", "data": {}}]},
        {"id": "o", "components": []}]}, {"id": 18446744073709551615}"#;
    // `converted` fails on a duplicate id.
    let out = converted(&project(nodes));
    assert_eq!(data(&scene(&out, 1), "camera").len(), 2);
}

#[test]
fn report_lines_cannot_be_forged() {
    let out = converted(&project(r#"{"id": 1, "a\nwarn: x": 1}"#));
    assert!(
        out.report
            .iter()
            .all(|line| !line.to_string().contains('\n'))
    );
}
