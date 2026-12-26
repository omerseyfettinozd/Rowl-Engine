//! Cases that `cargo mutants` found untested.
#![deny(unsafe_code)]

mod common;

use std::collections::BTreeMap;

use common::{
    GRAPH, UUID, assert_warns, converted, data, json, node, project, scene, scene_id, warnings,
};
use rowl_convert::{Conversion, ReportLine, Severity, convert, convert_save};
use rowl_schema::ProjectSet;
use serde_json::{Value as Json, json as j};

fn any_line(lines: &[String], parts: &[&str]) -> bool {
    lines
        .iter()
        .any(|line| parts.iter().all(|part| line.contains(part)))
}

fn severity_lines(lines: &[ReportLine], severity: Severity) -> Vec<String> {
    lines
        .iter()
        .filter(|line| line.severity == severity)
        .map(ToString::to_string)
        .collect()
}

fn info_lines(conversion: &Conversion) -> Vec<String> {
    severity_lines(&conversion.report, Severity::Info)
}

fn with_graph(graph: &str) -> BTreeMap<String, Vec<u8>> {
    let mut files = project(r#"{"id":1}"#);
    files.insert(GRAPH.to_owned(), graph.as_bytes().to_vec());
    files
}

fn manifest_files(manifest: Json) -> BTreeMap<String, Vec<u8>> {
    let mut files = project(r#"{"id":1}"#);
    files.insert(
        "project.rowlproj".to_owned(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    files
}

fn set_manifest_value(files: &mut BTreeMap<String, Vec<u8>>, key: &str, value: Json) {
    let mut manifest: Json = serde_json::from_slice(&files["project.rowlproj"]).unwrap();
    manifest[key] = value;
    files.insert(
        "project.rowlproj".to_owned(),
        serde_json::to_vec(&manifest).unwrap(),
    );
}

#[test]
fn a_format_version_beyond_every_signed_number_is_newer() {
    let graph = |version: &str| format!(r#"{{"format_version":{version},"nodes":[{{"id":1}}]}}"#);
    let error = convert(&with_graph(&graph("9223372036854775808"))).unwrap_err();
    assert!(error.to_string().contains("is newer than 5"), "{error}");
}

#[test]
fn project_settings_use_defaults_and_locale_names_from_file_names() {
    let missing = manifest_files(j!({
        "project_uuid": UUID,
        "name": "T",
        "version": "2.0",
        "defaultLocale": "tr",
        "supportedLocales": ["tr"]
    }));
    let out = converted(&missing);
    assert_eq!(
        json(&out, "project.rowl.json")["resolution"],
        j!([1920, 1080])
    );
    assert!(any_line(
        &info_lines(&out),
        &["virtualResolution", "missing, 1920x1080 used"]
    ));

    let invalid = manifest_files(j!({
        "project_uuid": UUID,
        "name": "T",
        "version": "2.0",
        "defaultLocale": "tr",
        "supportedLocales": ["tr"],
        "virtualResolution": {"width": 0, "height": -3}
    }));
    let out = converted(&invalid);
    assert_eq!(
        json(&out, "project.rowl.json")["resolution"],
        j!([1920, 1080])
    );
    assert_warns(
        &out,
        &["virtualResolution.width", "not a positive size, 1920 used"],
    );
    assert_warns(
        &out,
        &["virtualResolution.height", "not a positive size, 1080 used"],
    );

    let mut files = project(r#"{"id":1}"#);
    files.insert(
        "Assets/locales/tr.json".to_owned(),
        br#"{"locale":"en","entries":{"e3421d4a-c61f-5f2b-8dd0-1984d5c4e911":{"text":"Merhaba"}}}"#
            .to_vec(),
    );
    let out = converted(&files);
    assert_warns(
        &out,
        &[
            "locales/tr.json",
            "`en` does not match the file name, `tr` used",
        ],
    );
    assert_eq!(json(&out, "locales/tr.json")["locale"], "tr");

    let mut files = project(r#"{"id":1}"#);
    files.insert(
        "Assets/locales/tr.json".to_owned(),
        br#"{"locale":"tr","entries":{"e3421d4a-c61f-5f2b-8dd0-1984d5c4e911":{"text":"Merhaba"}}}"#
            .to_vec(),
    );
    let out = converted(&files);
    assert!(
        !warnings(&out)
            .iter()
            .any(|warning| warning.contains("does not match the file name"))
    );
}

#[test]
fn plural_tables_become_messages() {
    let mut files = project(r#"{"id":1}"#);
    let entries = r#"{"locale":"en","entries":{
        "e3421d4a-c61f-5f2b-8dd0-1984d5c4e911":{"text":{"one":"a coin","other":"{count} coins"}},
        "e3421d4a-c61f-5f2b-8dd0-1984d5c4e912":{"text":{"one":"a coin"}, "speaker":5}}}"#;
    files.insert("Assets/locales/en.json".to_owned(), entries.into());
    let out = converted(&files);
    assert_eq!(
        json(&out, "locales/en.json")["entries"]["e3421d4a-c61f-5f2b-8dd0-1984d5c4e911"]["text"],
        "{ $count ->\n[one] a coin\n*[other] {count} coins\n}"
    );
    assert_warns(&out, &["text", "depends on the variable `count` now"]);
    assert_warns(&out, &["text", "no text for `other`, dropped"]);
    assert_warns(&out, &["speaker", "not a text, dropped"]);
}

#[test]
fn start_node_fallbacks_are_reported_where_they_happen() {
    let out = converted(&with_graph(
        r#"{"start_node_id":999,"nodes":[{"id":1},{"id":101},{"id":2}]}"#,
    ));
    assert_eq!(
        json(&out, "project.rowl.json")["start_scene"],
        scene_id(1).as_str()
    );
    assert_warns(&out, &["start_node_id", "no such start node, node 1 used"]);

    let out = converted(&with_graph(r#"{"nodes":[{"id":1},{"id":101}]}"#));
    assert_eq!(
        json(&out, "project.rowl.json")["start_scene"],
        scene_id(101).as_str()
    );
    assert_warns(
        &out,
        &["start_node_id", "no such start node, node 101 used"],
    );

    let mut files = project(r#"{"id":1}"#);
    set_manifest_value(&mut files, "startNodeId", j!(2));
    let out = converted(&files);
    assert_warns(
        &out,
        &[
            "startNodeId",
            "2 differs from the story's start node 1, which is used",
        ],
    );

    let mut files = project(r#"{"id":1}"#);
    set_manifest_value(&mut files, "startNodeId", j!(1));
    let out = converted(&files);
    assert!(
        !warnings(&out)
            .iter()
            .any(|warning| warning.contains("differs from the story's start node"))
    );
}

#[test]
fn paths_outside_the_new_format_are_copied_unchanged() {
    let mut files = project(r#"{"id":1}"#);
    files.insert("README.txt".to_owned(), b"read me".to_vec());
    files.insert("variables.json".to_owned(), b"{}".to_vec());
    files.insert("assets/notes.txt".to_owned(), b"notes".to_vec());
    files.insert("Assets/json/extra.json".to_owned(), b"{}".to_vec());
    files.insert("Assets/full_story_graph.json".to_owned(), b"{}".to_vec());
    let out = converted(&files);

    assert_eq!(out.files["README.txt"], b"read me");
    assert!(any_line(
        &info_lines(&out),
        &["README.txt", "not part of the game data, copied unchanged"]
    ));
    assert!(!out.files.contains_key("variables.json"));
    assert_warns(
        &out,
        &[
            "variables.json",
            "path is used by the new format, not copied",
        ],
    );
    assert!(!out.files.contains_key("assets/notes.txt"));
    assert_warns(
        &out,
        &[
            "assets/notes.txt",
            "path is used by the new format, not copied",
        ],
    );
    assert_eq!(out.files["assets/json/extra.json"], b"{}");
    assert_warns(
        &out,
        &[
            "Assets/json/extra.json",
            "not read as story data, copied unchanged",
        ],
    );
    assert_eq!(out.files["assets/full_story_graph.json"], b"{}");
    assert_warns(
        &out,
        &[
            "Assets/full_story_graph.json",
            "not read as story data, copied unchanged",
        ],
    );
}

#[test]
fn oversized_files_and_too_many_nodes_are_refused_only_above_their_limits() {
    const LIMIT: usize = 64 << 20;
    let padded = |extra: usize| {
        let mut files = project("");
        let mut manifest = files["project.rowlproj"].clone();
        manifest.resize(LIMIT + extra, b' ');
        files.insert("project.rowlproj".to_owned(), manifest);
        files
    };
    let exact_error = convert(&padded(0)).unwrap_err();
    assert!(exact_error.to_string().contains("0 nodes"), "{exact_error}");
    assert!(
        !exact_error.to_string().contains("too large"),
        "{exact_error}"
    );
    let over_error = convert(&padded(1)).unwrap_err();
    assert!(
        over_error.to_string().contains("the file is too large"),
        "{over_error}"
    );

    let graph_with_count = |total: usize| {
        let rest: Vec<String> = (2..=total).map(|id| format!(r#"{{"id":{id}}}"#)).collect();
        format!(r#"{{"nodes":[{{}},{}]}}"#, rest.join(","))
    };
    let exact_error = convert(&with_graph(&graph_with_count(100_000))).unwrap_err();
    assert!(
        exact_error.to_string().contains("has no positive id"),
        "{exact_error}"
    );
    assert!(
        !exact_error.to_string().contains("100000 nodes"),
        "{exact_error}"
    );
    let over_error = convert(&with_graph(&graph_with_count(100_001))).unwrap_err();
    assert!(
        over_error.to_string().contains("100001 nodes"),
        "{over_error}"
    );
}

#[test]
fn flat_nodes_keep_only_groups_with_content() {
    let nodes = r#"{"id":1,"speaker":"A","dialogue":"Hi","background":"b.png","character":"","character_x":5,"next_id":2},{"id":2}"#;
    let mut files = project(nodes);
    files.insert("Assets/images/b.png".to_owned(), Vec::new());
    let out = converted(&files);
    let first = scene(&out, 1);
    assert_eq!(data(&first, "dialogue")[0]["speaker"], "A");
    assert_eq!(data(&first, "sprite").len(), 1);
    assert_eq!(data(&first, "sprite")[0]["image"], "asset:images/b.png");

    let infos = info_lines(&out);
    assert!(any_line(
        &infos,
        &[
            "nodes[0].character",
            "flat fields of an empty element, dropped"
        ]
    ));
    assert!(!any_line(
        &infos,
        &["nodes[0].audio", "flat fields of an empty element, dropped"]
    ));
}

#[test]
fn copies_of_component_fields_are_dropped_only_when_they_match() {
    let nodes = r#"{"id":1,"background":"b.png","background_x":3,"objects":[{"id":"o","name":"O","is_active":true,"components":[{"type":"background","id":"c","enabled":true,"data":{"texture":"b.png","x":3.0}}]}]}"#;
    let mut files = project(nodes);
    files.insert("Assets/images/b.png".to_owned(), Vec::new());
    let out = converted(&files);
    assert!(any_line(
        &info_lines(&out),
        &["not needed in the new format, dropped: background, background_x"]
    ));
    assert!(
        !warnings(&out)
            .iter()
            .any(|warning| warning.contains("copy differs from the components"))
    );

    let nodes = r#"{"id":1,"background":"","background_x":9,"character":"c.png","objects":[{"id":"o","name":"O","is_active":true,"components":[{"type":"dialogue","id":"c","enabled":true,"data":{"speaker":"A","dialogue":"Hi"}}]}]}"#;
    let out = converted(&project(nodes));
    assert!(any_line(
        &info_lines(&out),
        &["not needed in the new format, dropped: background, background_x"]
    ));
    assert_warns(
        &out,
        &[
            "nodes[0].character",
            "copy differs from the components and was never used by them, dropped: \"c.png\"",
        ],
    );
    let warns = warnings(&out);
    assert!(!any_line(
        &warns,
        &["nodes[0].background", "copy differs from the components"]
    ));
    assert!(!any_line(
        &warns,
        &["nodes[0].background_x", "copy differs from the components"]
    ));
}

#[test]
fn plain_edges_report_labels_options_and_multiple_edges() {
    let nodes = r#"{"id":1,"next_nodes":[{"id":2,"label":"go","option_id":"left"},{"id":3}]},{"id":2,"next_nodes":[{"id":3}]},{"id":3,"next_id":0}"#;
    let out = converted(&project(nodes));
    let infos = info_lines(&out);
    let warns = warnings(&out);
    assert!(any_line(
        &infos,
        &[
            "nodes[0].next_nodes[0]",
            "edge label has no place without a choice, dropped: go"
        ]
    ));
    assert!(any_line(
        &warns,
        &[
            "nodes[0].next_nodes[0]",
            "no option `left`, kept as a plain edge"
        ]
    ));
    assert!(!infos.iter().any(|line| line.ends_with("dropped: ")));
    assert!(!warns.iter().any(|line| line.contains("no option ``")));

    let several: Vec<&String> = infos
        .iter()
        .filter(|line| line.contains("several edges without a choice"))
        .collect();
    assert_eq!(several.len(), 1);
    assert!(several[0].contains("nodes[0].next_nodes[0]"));

    let first = scene(&out, 1);
    let next = first["flow"]["next"].as_array().unwrap();
    assert_eq!(next.len(), 2);
    assert_eq!(next[0]["to"], scene_id(2).as_str());
    assert_eq!(next[1]["to"], scene_id(3).as_str());
    assert!(!any_line(
        &warns,
        &["nodes[2].next_id", "target node is missing"]
    ));
    let third = scene(&out, 3);
    assert_eq!(third["flow"]["next"].as_array().unwrap().len(), 0);

    let choice = r#"{"options":[{"option_id":"a","text":"A"},{"option_id":"b","text":"B"}]}"#;
    let rest =
        r#", "next_nodes":[{"id":2,"option_id":"a"},{"id":3,"option_id":"b"},{"id":2},{"id":3}]"#;
    let nodes = format!(
        "{},{},{}",
        node(1, &[("choice", choice)], rest),
        node(2, &[], ""),
        node(3, &[], "")
    );
    let out = converted(&project(&nodes));
    assert!(
        !info_lines(&out)
            .iter()
            .any(|line| line.contains("several edges without a choice"))
    );
}

#[test]
fn chapters_are_slugged_started_and_created_as_declared() {
    let graph = r#"{"format_version":4,"start_node_id":1,"chapters":[{"id":"one","title":"--Hello  World--","order":1,"start_node_id":1},{"id":"two","title":"Two","order":2,"start_node_id":1}],"nodes":[{"id":1,"chapter_id":"one"},{"id":2,"chapter_id":"two"},{"id":3}]}"#;
    let out = converted(&with_graph(graph));
    assert!(
        out.files
            .contains_key("chapters/01-hello-world/chapter.json")
    );
    let one = json(&out, "chapters/01-hello-world/chapter.json");
    assert_eq!(one["title"], "--Hello  World--");
    assert_eq!(one["start_scene"], scene_id(1).as_str());
    let two_bytes = out
        .files
        .iter()
        .find(|entry| entry.0.ends_with("-two/chapter.json"))
        .unwrap()
        .1;
    let two: Json = serde_json::from_slice(two_bytes).unwrap();
    assert_eq!(two["start_scene"], scene_id(2).as_str());

    let warns = warnings(&out);
    assert!(!any_line(&warns, &["start node of chapter `one`"]));
    assert_warns(
        &out,
        &["start node of chapter `two` is not in it, replaced"],
    );
    assert_warns(
        &out,
        &[
            "nodes[2].chapter_id",
            "chapter `default` is not declared, created",
        ],
    );

    let out = converted(&with_graph(
        r#"{"start_node_id":1,"nodes":[{"id":1,"chapter_id":"extra"}]}"#,
    ));
    assert_warns(
        &out,
        &[
            "nodes[0].chapter_id",
            "chapter `extra` is not declared, created",
        ],
    );
}

#[test]
fn variable_kinds_merge_and_names_are_made_valid_and_unique() {
    let components = [
        (
            "variable",
            r#"{"key":"1gold","value":"1","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"_hidden","value":"yes","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"big","value":"9000000000000000","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"mixed_num_text","value":"1","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"mixed_num_text","value":"yes","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"mixed_text_num","value":"yes","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"mixed_text_num","value":"2","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"num_float","value":"1","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"num_float","value":"1.5","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"my var","value":"1","operation":"set"}"#,
        ),
        (
            "variable",
            r#"{"key":"my_var","value":"1","operation":"set"}"#,
        ),
    ];
    let out = converted(&project(&node(1, &components, "")));
    let variables = json(&out, "variables.json")["variables"].clone();
    let by_name = |name: &str| {
        variables
            .as_array()
            .unwrap()
            .iter()
            .find(|variable| variable["name"] == name)
            .cloned()
    };
    assert_eq!(by_name("v_1gold").unwrap()["type"], j!("int"));
    assert_eq!(by_name("_hidden").unwrap()["type"], j!("string"));
    assert_eq!(by_name("big").unwrap()["type"], j!("float"));
    assert_eq!(by_name("mixed_num_text").unwrap()["type"], j!("string"));
    assert_eq!(by_name("mixed_text_num").unwrap()["type"], j!("string"));
    assert_eq!(by_name("num_float").unwrap()["type"], j!("float"));
    assert_eq!(by_name("my_var").unwrap()["type"], j!("int"));
    assert_eq!(by_name("my_var_2").unwrap()["type"], j!("int"));
    assert!(by_name("my_var_1").is_none());
    assert!(by_name("my_var_0").is_none());

    let warns = warnings(&out);
    assert!(any_line(
        &warns,
        &["variable `mixed_num_text` holds numbers and text, declared as string"]
    ));
    assert!(!any_line(&warns, &["variable `mixed_text_num` holds"]));
    assert!(!any_line(&warns, &["variable `num_float` holds"]));
    assert!(any_line(&warns, &["variable `1gold` renamed to `v_1gold`"]));
    assert!(!any_line(&warns, &["variable `_hidden` renamed"]));
}

#[test]
fn save_music_comes_from_a_music_component_only_while_playing() {
    let audio = r#"{"bgm_track":"audio/m.ogg","sfx_track":"s.wav"}"#;
    let mut files = project(&node(1, &[("audio", audio)], ""));
    files.insert("Assets/audio/m.ogg".to_owned(), Vec::new());
    files.insert("Assets/audio/s.wav".to_owned(), Vec::new());
    let out = converted(&files);
    let set = ProjectSet::load(
        out.files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
    );
    let run = |old: &str| convert_save(old.as_bytes(), &set).unwrap();

    let (save, report) =
        run(r#"{"active_node_id":1,"active_bgm":"audio/m.ogg","bgm_playing":true}"#);
    assert_eq!(save.audio["music"].asset, "asset:audio/m.ogg");
    assert!(!any_line(
        &severity_lines(&report, Severity::Warn),
        &["no scene plays this music"]
    ));

    let (save, report) = run(r#"{"active_node_id":1,"active_bgm":"m.ogg","bgm_playing":true}"#);
    assert_eq!(save.audio["music"].asset, "asset:audio/m.ogg");
    assert!(!any_line(
        &severity_lines(&report, Severity::Warn),
        &["no scene plays this music"]
    ));

    let (save, report) = run(r#"{"active_node_id":1,"active_bgm":"s.wav","bgm_playing":true}"#);
    assert_eq!(save.audio["music"].asset, "asset:s.wav");
    assert!(any_line(
        &severity_lines(&report, Severity::Warn),
        &[
            "active_bgm",
            "no scene plays this music, path guessed: s.wav"
        ]
    ));

    let (save, report) = run(r#"{"active_node_id":1,"active_bgm":"other.ogg","bgm_playing":true}"#);
    assert_eq!(save.audio["music"].asset, "asset:other.ogg");
    assert!(any_line(
        &severity_lines(&report, Severity::Warn),
        &[
            "active_bgm",
            "no scene plays this music, path guessed: other.ogg"
        ]
    ));

    let (save, report) =
        run(r#"{"active_node_id":1,"active_bgm":"audio/m.ogg","bgm_playing":false}"#);
    assert!(!save.audio.contains_key("music"));
    assert!(!any_line(
        &severity_lines(&report, Severity::Warn),
        &["no scene plays this music"]
    ));

    let (save, report) = run(r#"{"active_node_id":1,"active_bgm":"","bgm_playing":true}"#);
    assert!(!save.audio.contains_key("music"));
    assert!(!any_line(
        &severity_lines(&report, Severity::Warn),
        &["no scene plays this music"]
    ));
}

#[test]
fn save_times_are_converted_across_the_calendar() {
    let out = converted(&project(r#"{"id":1}"#));
    let set = ProjectSet::load(
        out.files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
    );
    let cases: [(i64, &str); 9] = [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (951_868_800, "2000-03-01T00:00:00Z"),
        (1_109_548_800, "2005-02-28T00:00:00Z"),
        (1_704_067_200, "2024-01-01T00:00:00Z"),
        (1_709_164_800, "2024-02-29T00:00:00Z"),
        (1_719_792_000, "2024-07-01T00:00:00Z"),
        (1_733_011_200, "2024-12-01T00:00:00Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
    ];
    for (timestamp, expected) in cases {
        let old = format!(r#"{{"active_node_id":1,"timestamp":{timestamp}}}"#);
        let (save, _) = convert_save(old.as_bytes(), &set).unwrap();
        assert_eq!(save.saved_at, expected, "{timestamp}");
    }

    let (save, _) = convert_save(
        br#"{"active_node_id":1,"saved_at":"2020-01-02T03:04:05Z","timestamp":0}"#,
        &set,
    )
    .unwrap();
    assert_eq!(save.saved_at, "2020-01-02T03:04:05Z");

    let (save, _) =
        convert_save(br#"{"active_node_id":1,"saved_at":"","timestamp":0}"#, &set).unwrap();
    assert_eq!(save.saved_at, "1970-01-01T00:00:00Z");

    let (save, report) = convert_save(br#"{"active_node_id":1,"saved_at":""}"#, &set).unwrap();
    assert_eq!(save.saved_at, "1970-01-01T00:00:00Z");
    assert!(any_line(
        &severity_lines(&report, Severity::Warn),
        &["saved_at", "no time of saving, 1970 used"]
    ));
}

#[test]
fn save_filters_and_thumbnails_are_reported_as_dropped() {
    let out = converted(&project(r#"{"id":1}"#));
    let set = ProjectSet::load(
        out.files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
    );

    let (_, report) = convert_save(br#"{"active_node_id":1,"dsp_filter":"Normal"}"#, &set).unwrap();
    assert!(!any_line(
        &severity_lines(&report, Severity::Warn),
        &["sound filter is not part of a save"]
    ));
    let (_, report) =
        convert_save(br#"{"active_node_id":1,"dsp_filter":"Telephone"}"#, &set).unwrap();
    assert!(any_line(
        &severity_lines(&report, Severity::Warn),
        &[
            "dsp_filter",
            "sound filter is not part of a save, dropped: Telephone"
        ]
    ));

    let (_, report) =
        convert_save(br#"{"active_node_id":1,"thumbnail_png_base64":""}"#, &set).unwrap();
    assert!(!any_line(
        &severity_lines(&report, Severity::Warn),
        &["thumbnail is not converted"]
    ));
    let (_, report) = convert_save(
        br#"{"active_node_id":1,"thumbnail_png_base64":"abc"}"#,
        &set,
    )
    .unwrap();
    assert!(any_line(
        &severity_lines(&report, Severity::Warn),
        &["thumbnail_png_base64", "thumbnail is not converted"]
    ));
}

#[test]
fn music_changes_as_the_project_said() {
    let audio = |fields: &str| {
        format!(
            r#"{{"id":1,"objects":[{{"id":"o","components":[{{"type":"audio","data":{{"bgm_track":"audio/m.ogg"{fields}}}}}]}}]}}"#
        )
    };
    let music = |manifest: &[(&str, Json)], fields: &str| {
        let mut files = project(&audio(fields));
        files.insert("Assets/audio/m.ogg".to_owned(), Vec::new());
        for (key, value) in manifest {
            set_manifest_value(&mut files, key, value.clone());
        }
        let out = converted(&files);
        let found = data(&scene(&out, 1), "music").remove(0);
        (found["transition"].clone(), found["duration"].clone(), out)
    };
    // The old player switched at once where nobody said anything.
    let (way, _, _) = music(&[], "");
    assert_eq!(way, "none");

    let fade = [
        ("default_bgm_transition", j!("crossfade")),
        ("default_bgm_transition_duration_seconds", j!(2.5)),
        ("save_slot_count", j!(10)),
        ("createdAt", j!("2026-10-22")),
        ("savedAt", j!("2026-10-22")),
    ];
    let (way, seconds, out) = music(&fade, r#","bgm_transition":"project_default""#);
    assert_eq!((way, seconds), (j!("crossfade"), j!(2.5)));
    assert!(!any_line(&warnings(&out), &["project.rowlproj"]));
    assert!(any_line(&info_lines(&out), &["save_slot_count", "10"]));

    let own = r#","bgm_transition":"fade","bgm_transition_duration_seconds":4"#;
    let (way, seconds, _) = music(&fade, own);
    assert_eq!((way, seconds), (j!("fade"), j!(4.0)));
}
