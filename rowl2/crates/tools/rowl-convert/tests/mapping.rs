//! Every row of the field table in docs/design/veri-modeli.md §11, and the old shapes.
#![deny(unsafe_code)]

mod common;

use common::{
    GRAPH, assert_warns, converted, data, json, node, project, scene, scene_id, uuid, warnings,
};
use rowl_util::Id;
use serde_json::{Value, json as j};

#[test]
fn manifest_nodes_objects_and_components() {
    let nodes = r#"{"id": 1, "title": "Start", "objects": [{"id": "bg1", "name": "Back",
        "is_active": false, "components": [{"type": "background", "id": "bg1c", "enabled": false,
        "data": {"texture": "a.png", "x": 1, "y": 2, "width": 3, "height": 4, "scale": 1,
        "rotation": 5, "parallax_x": 0.5, "parallax_y": 2, "opacity": 0.25}}]}]}"#;
    let mut files = project(nodes);
    files.insert("Assets/Images/a.png".to_owned(), b"png".to_vec());
    let out = converted(&files);
    assert_eq!(warnings(&out), Vec::<String>::new());

    let manifest = json(&out, "project.rowl.json");
    assert_eq!(manifest["format"], "rowl.project/1");
    assert_eq!(manifest["id"], common::UUID);
    assert_eq!(manifest["name"], "T");
    assert_eq!(manifest["version"], "2.0");
    assert_eq!(manifest["start_scene"], scene_id(1).as_str());
    assert_eq!(manifest["resolution"], j!([1280, 720]));
    assert_eq!(manifest["languages"], j!(["tr", "en"]));

    assert_eq!(out.files["assets/images/a.png"], b"png");
    let scene = scene(&out, 1);
    assert_eq!(scene["title"], "Start");
    let object = &scene["objects"][0];
    assert_eq!(
        object["id"],
        Id::legacy_object(uuid(), 1, "bg1").to_string().as_str()
    );
    assert_eq!(object["name"], "Back");
    assert_eq!(object["active"], false);
    assert_eq!(object["components"][0]["type"], "rowl.transform");
    assert_eq!(object["components"][0]["enabled"], false);
    assert_eq!(object["components"][1]["type"], "rowl.sprite");
    assert_eq!(
        data(&scene, "transform"),
        [j!({"position": [1, 2], "size": [3, 4], "scale": 1, "rotation": 5})]
    );
    assert_eq!(
        data(&scene, "sprite"),
        [
            j!({"image": "asset:images/a.png", "fit": "stretch", "opacity": 0.25,
             "parallax": [0.5, 2.0]})
        ]
    );
}

#[test]
fn character_and_dialogue_with_box_style() {
    let character = r##"{"sprite": "m.png", "x": 10, "y": 20, "width": 30, "height": 40,
        "scale": 2, "voice_blip_pitch": 1.5}"##;
    let dialogue = r##"{"speaker": "Evelyn", "dialogue": "Hello", "x": 80, "y": 800,
        "width": 1000, "height": 200, "typewriter_enabled": false, "text_speed": 40,
        "auto_advance": true, "auto_advance_delay": 3, "font_size": 24,
        "text_color": "#ffffff", "content_id": "e3421d4a-c61f-5f2b-8dd0-1984d5c4e911"}"##;
    let nodes = node(1, &[("character", character), ("dialogue", dialogue)], "");
    let mut files = project(&nodes);
    files.insert("Assets/images/m.png".to_owned(), Vec::new());
    let out = converted(&files);
    assert_eq!(warnings(&out), Vec::<String>::new());
    let scene = scene(&out, 1);

    let places = data(&scene, "transform");
    assert_eq!(
        places[0],
        j!({"position": [10, 20], "size": [30, 40], "scale": 2.0, "layer": 1})
    );
    assert_eq!(
        places[1],
        j!({"position": [80, 800], "size": [1000, 200], "layer": 2})
    );
    // Two things with a place cannot share an object.
    assert_eq!(scene["objects"].as_array().unwrap().len(), 2);
    assert_eq!(data(&scene, "sprite")[0]["image"], "asset:images/m.png");
    assert_eq!(data(&scene, "sprite")[0]["fit"], "contain");
    assert_eq!(data(&scene, "character"), [j!({"definition": null})]);

    let line = &data(&scene, "dialogue")[0];
    assert_eq!(line["speaker"], "Evelyn");
    assert_eq!(
        line["lines"],
        j!([{"content_id": "e3421d4a-c61f-5f2b-8dd0-1984d5c4e911", "text": "Hello"}])
    );
    assert_eq!(line["typewriter_enabled"], false);
    assert_eq!(line["text_speed"], 25.0);
    assert_eq!(line["auto_advance"], true);
    assert_eq!(line["auto_advance_delay"], 3);
    // The only character's voice was used for the line.
    assert_eq!(line["voice_blip"]["pitch"], 1.5);
    let style = json(&out, "styles/dialogue-1.style.json");
    assert_eq!(line["box_style"], style["id"]);
    assert_eq!(style["font_size"], 24);
    assert_eq!(style["text_color"], "#ffffff");
}

#[test]
fn choices_edges_and_locales() {
    let choice = r#"{"title": "Pick", "options": [
        {"option_id": "left", "text": "Left", "x": 5},
        {"option_id": "right", "text": "Right", "condition": "gold >= 1"},
        {"option_id": "off", "text": "Off", "enabled": false}]}"#;
    let gold = r#"{"key": "gold", "value": "2", "operation": "set"}"#;
    let edges = r#", "next_nodes": [{"id": 2, "label": "Left", "option_id": "left"},
        {"id": 3, "label": "Right", "option_id": "right"}, {"id": 3, "option_id": "off"},
        {"id": 2}]"#;
    let nodes = format!(
        "{},{},{}",
        node(1, &[("variable", gold), ("choice", choice)], edges),
        node(2, &[], ""),
        node(3, &[], "")
    );
    let mut files = project(&nodes);
    let catalog = r#"{"schema_version": 1, "locale": "tr", "entries":
        {"e3421d4a-c61f-5f2b-8dd0-1984d5c4e911": {"speaker": "M", "text": "Merhaba",
         "alt_text": ""}, "nonsense": {"text": "kayip"}}}"#;
    files.insert("Assets/locales/tr.json".to_owned(), catalog.into());
    let out = converted(&files);
    assert_warns(&out, &["locales/tr.json", "kayip"]);

    let first = scene(&out, 1);
    let options = data(&first, "choice")[0]["options"].clone();
    assert_eq!(options[0]["label"], "left");
    assert_eq!(options[0]["text"], "Left");
    assert_eq!(options[0]["to"], scene_id(2).as_str());
    assert_eq!(options[0]["when"], "");
    assert_eq!(options[0]["if_false"], "default");
    assert!(
        options[0]["content_id"]
            .as_str()
            .unwrap()
            .parse::<Id>()
            .is_ok()
    );
    assert_ne!(options[0]["content_id"], options[1]["content_id"]);
    assert_eq!(options[1]["to"], scene_id(3).as_str());
    assert_eq!(options[1]["when"], "gold >= 1");
    assert_eq!(options[1]["if_false"], "locked");
    assert_eq!(options[2]["when"], "false");
    // The edge of no option stays an edge.
    let next = first["flow"]["next"].as_array().unwrap();
    assert_eq!(next.len(), 1);
    assert_eq!(next[0]["to"], scene_id(2).as_str());
    assert_eq!(next[0]["when"], Value::Null);
    let style = json(&out, "styles/choice-1.style.json");
    assert_eq!(style["buttons"][0]["x"], 5);

    let locale = json(&out, "locales/tr.json");
    assert_eq!(
        locale["entries"]["e3421d4a-c61f-5f2b-8dd0-1984d5c4e911"],
        j!({"speaker": "M", "text": "Merhaba"})
    );
}

#[test]
fn variables_and_conditions() {
    let components = [
        (
            "variable",
            r#"{"key": "gold", "value": "10", "operation": "set"}"#,
        ),
        (
            "variable",
            r#"{"key": "gold", "value": "-1", "operation": "add"}"#,
        ),
        (
            "variable",
            r#"{"key": "awake", "value": "yes", "operation": "set"}"#,
        ),
        ("variable", r#"{"key": "my var", "value": "1.5"}"#),
        (
            "condition",
            r#"{"expression": "gold >= 1", "fail_target_node_id": "3"}"#,
        ),
    ];
    let edges = r#", "next_nodes": [{"id": 2}, {"id": 3}]"#;
    let nodes = format!(
        "{},{},{}",
        node(1, &components, edges),
        node(2, &[], ""),
        node(3, &[], "")
    );
    let out = converted(&project(&nodes));
    let variables = json(&out, "variables.json")["variables"].clone();
    let of = |name: &str| {
        let found = variables
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == name);
        found.unwrap().clone()
    };
    assert_eq!(
        (of("gold")["type"].clone(), of("gold")["default"].clone()),
        (j!("int"), j!(0))
    );
    assert_eq!(of("awake")["type"], "string");
    assert_eq!(of("my_var")["type"], "float");
    assert_warns(&out, &["`my var` renamed to `my_var`"]);

    let first = scene(&out, 1);
    let ops: Vec<Value> = data(&first, "set_variables")
        .iter()
        .map(|d| d["ops"][0].clone())
        .collect();
    assert_eq!(
        ops[0],
        j!({"var": of("gold")["id"], "op": "set", "value": 10})
    );
    assert_eq!(
        ops[1],
        j!({"var": of("gold")["id"], "op": "add", "value": -1})
    );
    // An object can have only one component of a type, and the order has to stay.
    for object in first["objects"].as_array().unwrap() {
        let of_type = |c: &&Value| c["type"] == "rowl.set_variables";
        let components = object["components"].as_array().unwrap();
        assert!(components.iter().filter(of_type).count() <= 1);
    }
    assert_eq!(ops[2]["value"], "yes");
    assert_eq!(ops[3]["value"], 1.5);

    let next = first["flow"]["next"].as_array().unwrap();
    assert_eq!(next[0]["to"], scene_id(2).as_str());
    assert_eq!(next[0]["when"], "gold >= 1");
    assert_eq!(next[1]["to"], scene_id(3).as_str());
    assert_eq!(next[1]["when"], Value::Null);
    assert_warns(&out, &["never ran this component"]);
}

#[test]
fn conditions_the_engine_cannot_read_are_kept_and_reported() {
    let choice = r#"{"options": [
        {"option_id": "a", "text": "A", "condition": "rowl.var_get('x') == '1'"},
        {"option_id": "b", "text": "B", "condition": "unset == 'a.b'"},
        {"option_id": "c", "text": "C", "condition": "0"}]}"#;
    let out = converted(&project(&node(1, &[("choice", choice)], "")));
    let options = data(&scene(&out, 1), "choice")[0]["options"].clone();
    assert_eq!(options[0]["when"], "rowl.var_get('x') == '1'");
    assert_eq!(options[1]["when"], "unset == 'a.b'");
    assert_eq!(options[2]["when"], "false");
    assert_warns(&out, &["options[0].condition", "needs checking"]);
    assert_warns(&out, &["options[1].condition", "`unset`"]);
    assert!(!warnings(&out).iter().any(|w| w.contains("uses `a`")));
}

#[test]
fn audio_camera_transition_and_script() {
    let audio = r#"{"bgm_track": "audio/m.ogg", "sfx_track": "s.wav", "volume": 0.5,
        "bgm_transition": "instant", "bgm_transition_duration_seconds": 2, "dsp_filter": "Telephone"}"#;
    let camera = r#"{"x": 1000, "y": 500, "zoom": 2, "easing": "linear",
        "shake_preset": "subtle", "shake_intensity_multiplier": 2, "shake_duration_override": 0.2}"#;
    let transition = r##"{"kind": "wipe_right", "duration": 0.5, "flash_enabled": true,
        "tint_enabled": true, "tint_color": "#112233", "tint_opacity": 0.5,
        "vignette_enabled": true, "vignette_intensity": 0.4}"##;
    let script = r#"{"path": "scripts/a.lua", "code": "x = 1"}"#;
    let components = [
        ("audio", audio),
        ("camera", camera),
        ("transition", transition),
        ("script", script),
    ];
    let mut files = project(&node(1, &components, ""));
    for path in [
        "Assets/audio/m.ogg",
        "Assets/audio/s.wav",
        "Assets/scripts/a.lua",
    ] {
        files.insert(path.to_owned(), Vec::new());
    }
    let out = converted(&files);
    let scene = scene(&out, 1);
    assert_eq!(
        data(&scene, "music"),
        [
            j!({"track": "asset:audio/m.ogg", "transition": "none", "duration": 2.0, "gain": 0.5,
             "dsp_filter": "Telephone"})
        ]
    );
    // Found in the folder of its kind, as the old engine did.
    assert_eq!(data(&scene, "sound"), [j!({"track": "asset:audio/s.wav"})]);
    let camera = &data(&scene, "camera")[0];
    assert_eq!(camera["position"], j!([40.0, -40.0]));
    assert_eq!(camera["zoom"], 2);
    assert_eq!(camera["easing"], "linear");
    assert_eq!(
        camera["shake"],
        j!({"intensity": 10.0, "duration": 0.2, "frequency": 16.0, "damping": 1.0,
            "direction": [0.7, 0.7]})
    );
    let transition = &data(&scene, "transition")[0];
    assert_eq!(transition["effect"], "wipe");
    assert_eq!(transition["direction"], "right");
    assert_eq!(transition["duration"], 0.5);
    assert_eq!(
        transition["flash"],
        j!({"color": "#FFFFFF", "duration": 0.5, "intensity": 1.0})
    );
    assert_eq!(transition["tint"], j!({"color": "#112233", "opacity": 0.5}));
    assert_eq!(
        transition["vignette"],
        j!({"color": "#000000", "intensity": 0.4, "radius": 0.75})
    );
    assert_eq!(
        data(&scene, "script"),
        [j!({"file": "asset:scripts/a.lua", "code": "x = 1"})]
    );
}

/// Some effects had the names that others have now.
#[test]
fn effects_look_as_in_the_old_engine() {
    for (kind, effect, direction) in [
        ("crossfade", "dissolve", None),
        ("fade", "dissolve", None),
        ("dissolve", "blocks", None),
        ("fade_black", "fade", None),
        ("wipe_left", "wipe", Some("left")),
        ("push", "uncover", Some("left")),
        ("push_right", "uncover", Some("right")),
        ("push_up", "uncover", Some("up")),
        ("push_down", "uncover", Some("down")),
        ("iris_in", "iris", None),
        ("iris_out", "shrink", None),
    ] {
        let old = j!({"kind": kind, "duration": 1}).to_string();
        let out = converted(&project(&node(1, &[("transition", &old)], "")));
        assert_eq!(warnings(&out), Vec::<String>::new(), "{kind}");
        let new = &data(&scene(&out, 1), "transition")[0];
        assert_eq!(new["effect"], effect, "{kind}");
        assert_eq!(new.get("direction").and_then(Value::as_str), direction);
    }
    for (preset, beats) in [
        ("heartbeat", Some(true)),
        ("Pulse", Some(true)),
        ("explosion", None),
    ] {
        let old = j!({"shake_preset": preset}).to_string();
        let out = converted(&project(&node(1, &[("camera", &old)], "")));
        let new = &data(&scene(&out, 1), "camera")[0]["shake"];
        assert_eq!(new.get("beats").and_then(Value::as_bool), beats, "{preset}");
    }
}

#[test]
fn sheets_become_flipbooks() {
    let new = |more: Value| {
        let mut old = j!({"sprite": "m.png"});
        old.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let old = old.to_string();
        let mut files = project(&node(1, &[("character", &old)], ""));
        files.insert("Assets/Images/m.png".to_owned(), b"png".to_vec());
        let out = converted(&files);
        (
            data(&scene(&out, 1), "sprite")[0].clone(),
            warnings(&out).len(),
        )
    };
    let (sprite, warned) = new(
        j!({"sheet_cols": 4, "sheet_rows": 2, "sheet_fps": 8, "sheet_loop": 0, "sheet_start": -1}),
    );
    let book = j!({"columns": 4, "rows": 2, "fps": 8.0, "repeat": "once", "start": 7});
    assert_eq!((&sprite["flipbook"], warned), (&book, 0));
    let (sprite, _) = new(j!({"sheet_cols": 2, "sheet_rows": 1, "sheet_fps": 1}));
    assert_eq!(sprite["flipbook"]["repeat"], "again");
    for bad in [
        j!({"sheet_cols": 1, "sheet_rows": 1, "sheet_fps": 8}),
        j!({"sheet_cols": 4, "sheet_rows": 2}),
    ] {
        let (sprite, warned) = new(bad);
        assert_eq!((sprite.get("flipbook"), warned), (None, 1));
    }
    assert_eq!(new(j!({})).1, 0);
}

/// The old engine made a variable when a script set it; now it has to be declared.
#[test]
fn variables_of_scripts_are_declared() {
    let code = r#"rowl.var_set('from_code', 1) rowl.var_get 'plain' rowl.var_get(name)
        rowl.var_get('') rowl.var_get('no\x') rowl.var_set("known", 2) print("var_get", "x")
        rowl.var_get('open"#;
    let code = j!({"code": code}).to_string();
    let known = r#"{"key": "known", "operation": "set", "value": 1}"#;
    let components = [("script", &*code), ("variable", known)];
    let mut files = project(&node(1, &components, ""));
    let file = "function on_enter() rowl.var_set( \"from_file\" , 'yes') end";
    files.insert("Assets/scripts/a.lua".into(), file.into());
    files.insert("Assets/notes.txt".into(), "var_get('note')".into());
    let out = converted(&files);
    assert!(!warnings(&out).iter().any(|w| w.contains("on_update")));
    let file = "function on_update(seconds) end";
    files.insert("Assets/scripts/b.lua".into(), file.into());
    assert_warns(&converted(&files), &["`on_update`", "not called"]);
    let variables = json(&out, "variables.json");
    let variables = variables["variables"].as_array().unwrap();
    let mut found: Vec<_> = variables
        .iter()
        .map(|v| (v["name"].as_str().unwrap(), v["type"].as_str().unwrap()))
        .collect();
    found.sort_unstable();
    let expected = [
        ("from_code", "string"),
        ("from_file", "string"),
        ("known", "int"),
        ("plain", "string"),
    ];
    assert_eq!(found, expected);
}

#[test]
fn chapters_groups_and_canvas_positions() {
    let graph = r##"{"format_version": 5, "start_node_id": 1,
        "chapters": [{"id": "two", "title": "İkinci Bölüm", "order": 2},
                     {"id": "one", "title": "One", "order": 1, "start_node_id": 1,
                      "summary": "s"}],
        "groups": [{"id": "g", "title": "G", "color": "#fff", "x": 1, "y": 2, "width": 3,
                    "height": 4, "node_ids": [2, 99]}],
        "subgraphs": [{"id": "s", "title": "S", "entry_node_id": 1, "exit_node_ids": [2],
                       "node_ids": [1, 2]}],
        "nodes": [
          {"id": 1, "chapter_id": "one", "editor_x": 7, "editor_y": 8,
           "metadata": {"color_tag": "red"}},
          {"id": 2, "chapter_id": "two"}]}"##;
    let mut files = project("");
    files.insert(GRAPH.to_owned(), graph.into());
    let out = converted(&files);
    let one = json(&out, "chapters/01-one/chapter.json");
    let two = json(&out, "chapters/02-ikinci-bolum/chapter.json");
    assert_eq!(one["title"], "One");
    assert_eq!(one["summary"], "s");
    assert_eq!(one["start_scene"], scene_id(1).as_str());
    assert_eq!(two["start_scene"], scene_id(2).as_str());
    assert_eq!(scene(&out, 1)["chapter"], one["id"]);
    assert_eq!(scene(&out, 2)["chapter"], two["id"]);

    let layout = json(&out, ".rowl-editor/layout.json");
    assert_eq!(
        layout["scenes"][scene_id(1)],
        j!({"x": 7, "y": 8, "metadata": {"color_tag": "red"}})
    );
    assert_eq!(layout["groups"][0]["scenes"], j!([scene_id(2)]));
    assert_eq!(layout["subgraphs"][0]["entry_scene"], scene_id(1).as_str());
    assert_eq!(layout["subgraphs"][0]["exit_scenes"], j!([scene_id(2)]));
    assert_warns(&out, &["groups[0]", "99"]);
}

#[test]
fn oldest_shapes_of_a_node() {
    let flat = r#"{"id": 1, "speaker": "A", "dialogue": "Hi", "background": "b.png",
        "background_x": 3, "character": "", "dialogue_box_y": 700, "next_id": 2}"#;
    let listed = r#"{"id": 2, "components": [{"type": "dialogue", "id": "d",
        "data": {"speaker": "B", "dialogue": "Yo"}}]}"#;
    let out = converted(&project(&format!("{flat},{listed}")));
    let first = scene(&out, 1);
    assert_eq!(data(&first, "dialogue")[0]["speaker"], "A");
    assert_eq!(data(&first, "dialogue")[0]["lines"][0]["text"], "Hi");
    assert_eq!(data(&first, "transform")[0]["position"], j!([3, 0]));
    assert_eq!(data(&first, "transform")[1]["position"], j!([80, 700]));
    assert_eq!(data(&first, "sprite").len(), 1);
    assert_eq!(data(&first, "sprite")[0]["image"], "asset:images/b.png");
    assert_warns(&out, &["b.png", "not found"]);
    assert_eq!(first["flow"]["next"][0]["to"], scene_id(2).as_str());
    assert_eq!(data(&scene(&out, 2), "dialogue")[0]["speaker"], "B");
}

#[test]
fn character_layers_become_objects() {
    let character = r#"{"sprite": "a.png", "layers": {"body": "a.png",
        "face": {"asset": "f.png", "opacity": 0.5}, "outfit": "", "hat": "h.png"}}"#;
    let out = converted(&project(&node(1, &[("character", character)], "")));
    let sprites = data(&scene(&out, 1), "sprite");
    assert_eq!(sprites.len(), 2);
    assert_eq!(sprites[1]["image"], "asset:images/f.png");
    assert_eq!(sprites[1]["opacity"], 0.5);
    assert_warns(&out, &["layers.hat", "h.png"]);
}

#[test]
fn nothing_is_lost_silently() {
    let nodes = r#"{"id": 1, "mood": "dark", "objects": [{"id": "o", "name": "O", "tag": 7,
        "components": [{"type": "dialogue", "id": "d", "note": "n", "data": {"speaker": "A",
        "dialogue": "x", "whisper": true, "font_size": 1}},
        {"type": "weather", "id": "w", "data": {"rain": 3}},
        {"type": "camera", "id": "c", "data": {"zoom": "big"}}]}],
        "speaker": "Somebody else", "next_nodes": [{"id": 1, "weight": 2}]}"#;
    let mut files = project(nodes);
    let manifest = String::from_utf8(files["project.rowlproj"].clone()).unwrap();
    let manifest = manifest.replacen('{', r#"{"author": "me", "#, 1);
    files.insert("project.rowlproj".to_owned(), manifest.into_bytes());
    let out = converted(&files);
    for parts in [
        ["project.rowlproj: author", "me"],
        ["nodes[0].mood", "dark"],
        ["objects[0].tag", "7"],
        ["components[0].note", "n"],
        ["data.whisper", "true"],
        ["`weather`", "unknown"],
        ["data.rain", "3"],
        ["data.zoom", "big"],
        ["nodes[0].speaker", "Somebody else"],
        ["next_nodes[0].weight", "2"],
    ] {
        assert_warns(&out, &parts);
    }
}
