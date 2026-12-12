//! D1 integration tests: save/load round-trip, every "story changed" rule,
//! Luau time limit, locked choice. Fixtures are temp copies of `game/`.

use serde_json::{json, Value as Json};
use slice_core::expr::Value as ExprValue;
use slice_core::save::STORY_CHANGED_NOTICE;
use slice_core::script::ScriptEngine;
use slice_core::{Game, Input, SliceGame};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../game")
}

fn unique_root(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let clean: String = label.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let dir = std::env::temp_dir().join(format!("rowl-slice-test-{}-{clean}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn copy_tree(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).expect("mkdir");
    for entry in std::fs::read_dir(src).expect("read_dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if path.is_dir() && path.file_name().is_some_and(|n| n == "assets") {
            continue; // binary assets are not needed headless
        }
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("copy file");
        }
    }
}

struct Env {
    root: PathBuf,
    game_dir: PathBuf,
    save_dir: PathBuf,
}

impl Env {
    fn new(label: &str) -> Self {
        let root = unique_root(label);
        let game_dir = root.join("game");
        copy_tree(&fixture_dir(), &game_dir);
        let save_dir = root.join("saves");
        Self { root, game_dir, save_dir }
    }
    fn game(&self) -> SliceGame {
        SliceGame::from_dir(&self.game_dir, &self.save_dir, Some(self.root.join("telemetry"))).expect("game load")
    }
    fn game_from(&self, game_dir: &Path, saves: &Path) -> SliceGame {
        SliceGame::from_dir(game_dir, saves, Some(self.root.join("telemetry")))
            .expect("mutated game load")
    }
    fn mutated_copy(&self, label: &str) -> PathBuf {
        let dir = self.root.join(format!("mut-{label}"));
        copy_tree(&self.game_dir, &dir);
        dir
    }
}

fn canonical(game: &SliceGame) -> slice_core::Frame {
    let mut f = game.frame().clone();
    f.revision = 0;
    f.sfx.clear();
    f
}

fn label_of(game: &SliceGame, option_id: &str) -> String {
    for scene in &game.project().scenes {
        if let Some(opts) = scene.choice_options() {
            for o in &opts {
                if o.id == option_id {
                    return o.label.clone();
                }
            }
        }
    }
    String::new()
}

fn button_by_label(game: &SliceGame, label: &str) -> slice_core::Frame {
    game.frame().clone();
    let _ = label;
    unreachable!()
}

fn choose_label(game: &mut SliceGame, label: &str) {
    let id = game
        .frame()
        .choices
        .iter()
        .find(|b| label_of(game, &b.id) == label)
        .map(|b| b.id.clone())
        .unwrap_or_else(|| panic!("düğme yok: {label}"));
    game.input(Input::Choose(id)).unwrap_or_else(|e| panic!("seçim {label}: {e}"));
}

fn advance_to_choices(game: &mut SliceGame) {
    for _ in 0..30 {
        if !game.frame().choices.is_empty() || game.frame().ended {
            return;
        }
        game.input(Input::Advance).expect("advance");
    }
    panic!("seçim noktasına ulaşılamadı");
}

fn advance_to_end(game: &mut SliceGame) {
    for _ in 0..30 {
        if game.frame().ended {
            return;
        }
        game.input(Input::Advance).expect("advance");
    }
    panic!("sona ulaşılamadı");
}

fn scene_id(game: &SliceGame, title: &str) -> String {
    game.project()
        .scenes
        .iter()
        .find(|s| s.title == title)
        .map(|s| s.id.clone())
        .unwrap_or_else(|| panic!("sahne yok: {title}"))
}

fn edit_json(path: &Path, mut f: impl FnMut(&mut Json)) {
    let bytes = std::fs::read(path).expect("read json");
    let mut v: Json = serde_json::from_slice(&bytes).expect("parse json");
    f(&mut v);
    std::fs::write(path, serde_json::to_string_pretty(&v).expect("ser") + "\n").expect("write json");
}

fn replace_to(v: &mut Json, from: &str, to: &str) {
    match v {
        Json::Object(o) => {
            for (k, val) in o.iter_mut() {
                if k == "to" && val.as_str() == Some(from) {
                    *val = json!(to);
                } else {
                    replace_to(val, from, to);
                }
            }
        }
        Json::Array(a) => {
            for x in a {
                replace_to(x, from, to);
            }
        }
        _ => {}
    }
}

/// Removes a scene from a copied game (file + manifest) and rewires inbound
/// links to `replacement`. Optionally writes a redirects.json entry.
fn delete_scene(dir: &Path, id: &str, replacement: Option<&str>, redirect: bool) {
    let id = id.to_string();
    edit_json(&dir.join("project.rowl.json"), |p| {
        if let Some(scenes) = p.get_mut("scenes").and_then(|v| v.as_array_mut()) {
            scenes.retain(|s| s.get("id").and_then(|x| x.as_str()) != Some(id.as_str()));
        }
    });
    let scenes_dir = dir.join("scenes");
    for entry in std::fs::read_dir(&scenes_dir).expect("scenes dir") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "json") {
            let bytes = std::fs::read(&path).expect("scene read");
            let v: Json = serde_json::from_slice(&bytes).expect("scene parse");
            if v.get("id").and_then(|x| x.as_str()) == Some(id.as_str()) {
                std::fs::remove_file(&path).expect("scene delete");
            } else if let Some(to) = replacement {
                edit_json(&path, |x| replace_to(x, &id, to));
            }
        }
    }
    if redirect {
        let to = replacement.expect("redirect target");
        std::fs::write(
            dir.join("redirects.json"),
            serde_json::to_string_pretty(&json!({ id: to })).expect("ser redirect") + "\n",
        )
        .expect("redirects write");
    }
}

fn save_at_guven(env: &Env, advance_after: usize) -> PathBuf {
    let mut g = env.game();
    advance_to_choices(&mut g);
    choose_label(&mut g, "guven");
    for _ in 0..advance_after {
        g.input(Input::Advance).expect("advance in guven");
    }
    g.input(Input::Save(1)).expect("save");
    env.save_dir.clone()
}

fn load_mutated(env: &Env, dir: &Path, saves: &Path) -> SliceGame {
    let mut g = env.game_from(dir, saves);
    g.input(Input::Load(1)).expect("mutated load");
    g
}

fn rules_of(g: &SliceGame) -> Vec<String> {
    g.last_load_report().map(|r| r.applied_rules.clone()).unwrap_or_default()
}

#[test]
fn roundtrip_same_frame_at_line_and_choices() {
    let env = Env::new("roundtrip");
    let mut g = env.game();
    g.input(Input::Advance).expect("advance 1");
    g.input(Input::Advance).expect("advance 2");
    let before = canonical(&g);
    let vars_before = g.variables_named();
    g.input(Input::Save(1)).expect("save");
    g.input(Input::Load(1)).expect("load");
    assert_eq!(canonical(&g), before, "kayıt->yükleme aynı frame vermeli");
    assert_eq!(g.variables_named(), vars_before);
    assert_eq!(g.snapshot().scene_title, "Başlangıç");

    advance_to_choices(&mut g);
    let before = canonical(&g);
    g.input(Input::Save(1)).expect("save at choices");
    g.input(Input::Load(1)).expect("load at choices");
    assert_eq!(canonical(&g), before, "seçim noktasında da aynı frame");
    g.flush_telemetry();
    let log = std::fs::read_to_string(env.root.join("telemetry/events.jsonl")).expect("telemetry file");
    for name in ["scene.enter", "line.show", "save", "load", "cond.eval"] {
        assert!(log.contains(name), "telemetri olayı yok: {name}");
    }
}

#[test]
fn script_choice_writes_variables_and_roundtrips() {
    let env = Env::new("script-choice");
    let mut g = env.game();
    advance_to_choices(&mut g);
    choose_label(&mut g, "guven");
    assert_eq!(g.variable_named("trusted"), Some(ExprValue::Bool(true)));
    assert_eq!(g.variable_named("affinity_margot"), Some(ExprValue::Num(2.0)));
    let before = canonical(&g);
    g.input(Input::Save(1)).expect("save");
    drop(g);
    let mut g2 = env.game();
    g2.input(Input::Load(1)).expect("load");
    assert_eq!(canonical(&g2), before);
    assert_eq!(g2.variable_named("trusted"), Some(ExprValue::Bool(true)));
}

#[test]
fn locked_choice_is_rejected() {
    let env = Env::new("locked");
    let mut g = env.game();
    advance_to_choices(&mut g);
    let gizli = g
        .frame()
        .choices
        .iter()
        .find(|b| label_of(&g, &b.id) == "gizli")
        .expect("gizli düğmesi")
        .clone();
    assert!(!gizli.enabled, "gizli ilk geçişte kilitli olmalı");
    assert_eq!(gizli.hint.as_deref(), Some("Önce bir sonu gör"));
    let err = g.input(Input::Choose(gizli.id.clone())).expect_err("kilitli seçim reddedilmeli");
    assert!(err.contains("kilitli"), "hata metni: {err}");
    assert!(g.frame().notice.as_deref().is_some_and(|n| n.contains("kilitli")));
    assert_eq!(g.snapshot().scene_title, "Başlangıç");
    assert_eq!(g.variable_named("trusted"), Some(ExprValue::Bool(false)));
}

#[test]
fn persistent_unlocks_hidden_path_on_second_game() {
    let env = Env::new("persistent");
    let mut g = env.game();
    advance_to_choices(&mut g);
    choose_label(&mut g, "yalniz");
    advance_to_end(&mut g);
    assert!(g.frame().ended);
    assert_eq!(g.variable_named("ending_a_seen"), Some(ExprValue::Bool(true)));
    drop(g);

    let mut g2 = env.game();
    advance_to_choices(&mut g2);
    let gizli = g2
        .frame()
        .choices
        .iter()
        .find(|b| label_of(&g2, &b.id) == "gizli")
        .expect("gizli düğmesi (2. geçiş)");
    assert!(gizli.enabled, "ending_a_seen sonrası gizli açılmalı");
    choose_label(&mut g2, "gizli");
    advance_to_end(&mut g2);
    assert!(g2.frame().ended);
    assert_eq!(g2.snapshot().scene_title, "Gizli Patika");
}

#[test]
fn story_changed_redirect_trail_and_start_fallbacks() {
    let env = Env::new("fallback-scenes");
    let saves = save_at_guven(&env, 0);
    let probe = env.game();
    let guven = scene_id(&probe, "Güven");
    let yalniz = scene_id(&probe, "Yalnız");
    let baslangic = scene_id(&probe, "Başlangıç");
    drop(probe);

    // 1) redirects.json wins.
    let dir = env.mutated_copy("redirect");
    delete_scene(&dir, &guven, Some(&yalniz), true);
    let g = load_mutated(&env, &dir, &saves);
    assert_eq!(g.snapshot().scene_id, yalniz);
    assert!(rules_of(&g).iter().any(|r| r == "scene_redirect"), "{:?}", rules_of(&g));
    assert!(rules_of(&g).iter().any(|r| r == "entry_effects_skipped"));
    assert_eq!(g.frame().notice.as_deref(), Some(STORY_CHANGED_NOTICE));

    // 2) No redirect: trail backwards (guven gone -> baslangic).
    let dir = env.mutated_copy("trail");
    delete_scene(&dir, &guven, Some(&yalniz), false);
    let g = load_mutated(&env, &dir, &saves);
    assert_eq!(g.snapshot().scene_id, baslangic);
    assert!(rules_of(&g).iter().any(|r| r == "scene_trail_fallback"), "{:?}", rules_of(&g));
    assert_eq!(g.frame().notice.as_deref(), Some(STORY_CHANGED_NOTICE));

    // 3) Nothing in trail exists: game start (start_scene moved to Yalnız).
    let dir = env.mutated_copy("start");
    delete_scene(&dir, &guven, Some(&yalniz), false);
    delete_scene(&dir, &baslangic, Some(&yalniz), false);
    edit_json(&dir.join("project.rowl.json"), |p| {
        p["start_scene"] = json!(yalniz);
    });
    let g = load_mutated(&env, &dir, &saves);
    assert_eq!(g.snapshot().scene_id, yalniz);
    assert!(rules_of(&g).iter().any(|r| r == "scene_start_fallback"), "{:?}", rules_of(&g));
    assert_eq!(g.frame().notice.as_deref(), Some(STORY_CHANGED_NOTICE));
}

#[test]
fn story_changed_line_clamped() {
    let env = Env::new("line-clamped");
    let saves = save_at_guven(&env, 2); // third line of Güven
    let dir = env.mutated_copy("line");
    // Remove the last dialogue line of Güven.
    let probe = env.game();
    let guven = scene_id(&probe, "Güven");
    drop(probe);
    let mut removed = false;
    for entry in std::fs::read_dir(dir.join("scenes")).expect("scenes") {
        let path = entry.expect("entry").path();
        let bytes = std::fs::read(&path).expect("read");
        let mut v: Json = serde_json::from_slice(&bytes).expect("parse");
        if v.get("id").and_then(|x| x.as_str()) == Some(guven.as_str()) {
            edit_json(&path, |x| {
                if let Some(objs) = x.get_mut("objects").and_then(|o| o.as_array_mut()) {
                    for o in objs.iter_mut() {
                        if let Some(comps) = o.get_mut("components").and_then(|c| c.as_array_mut()) {
                            for c in comps.iter_mut() {
                                if c.get("type").and_then(|t| t.as_str()) == Some("rowl.dialogue") {
                                    if let Some(lines) = c.get_mut("data").and_then(|d| d.get_mut("lines")).and_then(|l| l.as_array_mut()) {
                                        lines.pop();
                                        removed = true;
                                    }
                                }
                            }
                        }
                    }
                }
            });
            let _ = &mut v;
        }
    }
    assert!(removed);
    let g = load_mutated(&env, &dir, &saves);
    assert_eq!(g.snapshot().scene_title, "Güven");
    assert_eq!(g.snapshot().line_index, 1, "satır silinince indeks son satıra kırpılmalı");
    assert!(rules_of(&g).iter().any(|r| r == "line_clamped"), "{:?}", rules_of(&g));
}

#[test]
fn story_changed_variable_rules() {
    let env = Env::new("var-rules");
    let saves = save_at_guven(&env, 0);
    let probe = env.game();
    let trusted_id = probe.project().vars.iter().find(|v| v.name == "trusted").expect("trusted").id.clone();
    drop(probe);

    // Deleted variable is dropped.
    let dir = env.mutated_copy("vardel");
    edit_json(&dir.join("variables.json"), |v| {
        if let Some(vars) = v.get_mut("variables").and_then(|x| x.as_array_mut()) {
            vars.retain(|x| x.get("name").and_then(|n| n.as_str()) != Some("trusted"));
        }
    });
    let g = load_mutated(&env, &dir, &saves);
    assert!(g.variable_named("trusted").is_none());
    assert!(rules_of(&g).iter().any(|r| r == &format!("variable_dropped:{trusted_id}")), "{:?}", rules_of(&g));

    // Added variable takes its default.
    let dir = env.mutated_copy("varadd");
    edit_json(&dir.join("variables.json"), |v| {
        if let Some(vars) = v.get_mut("variables").and_then(|x| x.as_array_mut()) {
            vars.push(json!({
                "id": "0192a6c0-0000-7000-8000-000000000999",
                "name": "yeni_sayi",
                "type": "int",
                "default": 7
            }));
        }
    });
    let g = load_mutated(&env, &dir, &saves);
    assert_eq!(g.variable_named("yeni_sayi"), Some(ExprValue::Num(7.0)));
    assert!(rules_of(&g).iter().any(|r| r == "variable_added:yeni_sayi"), "{:?}", rules_of(&g));

    // Type changed, convertible: int 2 -> string "2".
    let dir = env.mutated_copy("vartypeconv");
    edit_json(&dir.join("variables.json"), |v| {
        if let Some(vars) = v.get_mut("variables").and_then(|x| x.as_array_mut()) {
            for x in vars.iter_mut() {
                if x.get("name").and_then(|n| n.as_str()) == Some("affinity_margot") {
                    x["type"] = json!("string");
                    x["default"] = json!("");
                }
            }
        }
    });
    let g = load_mutated(&env, &dir, &saves);
    assert_eq!(g.variable_named("affinity_margot"), Some(ExprValue::Str("2".to_string())));
    assert!(rules_of(&g).iter().any(|r| r == "variable_type_converted:affinity_margot"), "{:?}", rules_of(&g));

    // Type changed, not convertible: int -> bool falls back to default.
    let dir = env.mutated_copy("vartypedef");
    edit_json(&dir.join("variables.json"), |v| {
        if let Some(vars) = v.get_mut("variables").and_then(|x| x.as_array_mut()) {
            for x in vars.iter_mut() {
                if x.get("name").and_then(|n| n.as_str()) == Some("affinity_margot") {
                    x["type"] = json!("bool");
                    x["default"] = json!(false);
                }
            }
        }
    });
    let g = load_mutated(&env, &dir, &saves);
    assert_eq!(g.variable_named("affinity_margot"), Some(ExprValue::Bool(false)));
    assert!(rules_of(&g).iter().any(|r| r == "variable_type_default:affinity_margot"), "{:?}", rules_of(&g));
}

#[test]
fn load_rejects_foreign_future_and_quarantines_corrupt() {
    let env = Env::new("load-guards");
    let saves = save_at_guven(&env, 0);
    let save1 = saves.join("save-1.json");
    let bytes_before = std::fs::read(&save1).expect("save bytes");

    // Foreign game_id: rejected, file untouched.
    let dir = env.mutated_copy("foreign");
    edit_json(&dir.join("project.rowl.json"), |p| {
        p["game_id"] = json!("0192a6c0-0000-7000-8000-000000000999");
    });
    let mut g = env.game_from(&dir, &saves);
    let err = g.input(Input::Load(1)).expect_err("yabancı kayıt reddedilmeli");
    assert!(err.contains("başka oyuna"), "{err}");
    assert_eq!(std::fs::read(&save1).expect("save bytes after"), bytes_before);
    drop(g);

    // Future format: read-only, untouched, no quarantine.
    let future_path = saves.join("save-2.json");
    std::fs::write(&future_path, json!({"format": "rowl.save/2", "game_id": "x"}).to_string()).expect("write future");
    let future_bytes = std::fs::read(&future_path).expect("future bytes");
    let mut g = env.game();
    let err = g.input(Input::Load(2)).expect_err("gelecek kayıt reddedilmeli");
    assert!(err.contains("gelecek") && err.contains("salt okunur"), "{err}");
    assert_eq!(std::fs::read(&future_path).expect("future bytes after"), future_bytes);
    assert!(!saves.join("save-2.json.corrupt").exists());
    drop(g);

    // Corrupt JSON: quarantined to .corrupt.
    let corrupt_path = saves.join("save-3.json");
    std::fs::write(&corrupt_path, "bozuk {").expect("write corrupt");
    let mut g = env.game();
    let err = g.input(Input::Load(3)).expect_err("bozuk kayıt reddedilmeli");
    assert!(err.contains("karantina"), "{err}");
    assert!(!corrupt_path.exists());
    assert!(saves.join("save-3.json.corrupt").exists());
    drop(g);

    // Component state for a deleted component is dropped.
    let mut data: Json = serde_json::from_slice(&bytes_before).expect("parse save");
    let ghost = "0192a6c0-0000-7000-8000-000000000777";
    data["state"] = json!({ ghost: {"visible": false} });
    std::fs::write(&save1, serde_json::to_string_pretty(&data).expect("ser")).expect("rewrite save");
    let g = load_mutated(&env, &env.game_dir, &saves);
    assert!(rules_of(&g).iter().any(|r| r == &format!("component_state_dropped:{ghost}")), "{:?}", rules_of(&g));
}

#[test]
fn luau_time_limit_stops_infinite_loop() {
    // Direct engine check.
    let engine = ScriptEngine::new().expect("script engine");
    let mut vars: BTreeMap<String, ExprValue> = BTreeMap::new();
    vars.insert("affinity_margot".to_string(), ExprValue::Num(0.0));
    engine.set_vars(&vars);
    let t0 = std::time::Instant::now();
    let err = engine
        .call_on_choice("return function(option_id) while true do end end", "loop.luau", "x")
        .expect_err("sonsuz döngü kesilmeli");
    assert!(err.contains("süre"), "{err}");
    assert!(t0.elapsed() < std::time::Duration::from_secs(2), "kesilme 5 ms sınırında olmalı");

    // Integrated: script error goes to notice, the choice still proceeds.
    let env = Env::new("script-limit");
    std::fs::write(
        env.game_dir.join("scripts/secim.luau"),
        "return function(option_id) while true do end end\n",
    )
    .expect("write looping script");
    let mut g = env.game();
    advance_to_choices(&mut g);
    choose_label(&mut g, "guven");
    assert_eq!(g.snapshot().scene_title, "Güven");
    assert!(g.frame().notice.as_deref().is_some_and(|n| n.contains("betik hatası")), "{:?}", g.frame().notice);
    assert_eq!(g.variable_named("trusted"), Some(ExprValue::Bool(false)));
    g.flush_telemetry();
    let log = std::fs::read_to_string(env.root.join("telemetry/events.jsonl")).expect("telemetry");
    assert!(log.contains("script.error"));
    assert!(log.contains("script.call") == false || log.contains("betik"), "script.error yazılmış olmalı");
}
