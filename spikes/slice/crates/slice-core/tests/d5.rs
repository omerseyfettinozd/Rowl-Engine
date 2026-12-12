//! D5 control-round tests: Luau rollback/depth/unknown-set, save big-number
//! and future-format guards, redirect chains, telemetry rotation, and
//! unicode/missing/half-written save-dir regressions. Fixtures are temp
//! copies of `game/` (same pattern as tests/d1.rs).

use serde_json::{json, Value as Json};
use slice_core::expr::Value as ExprValue;
use slice_core::save::{expr_to_json, STORY_CHANGED_NOTICE};
use slice_core::script::ScriptEngine;
use slice_core::telemetry::{Telemetry, MAX_BYTES};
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
    let dir = std::env::temp_dir().join(format!("rowl-slice-d5-{}-{clean}-{n}", std::process::id()));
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
        SliceGame::from_dir(game_dir, saves, Some(self.root.join("telemetry"))).expect("mutated game load")
    }
    fn mutated_copy(&self, label: &str) -> PathBuf {
        let dir = self.root.join(format!("mut-{label}"));
        copy_tree(&self.game_dir, &dir);
        dir
    }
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

fn scene_id(game: &SliceGame, title: &str) -> String {
    game.project()
        .scenes
        .iter()
        .find(|s| s.title == title)
        .map(|s| s.id.clone())
        .unwrap_or_else(|| panic!("sahne yok: {title}"))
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

fn seeded_engine() -> ScriptEngine {
    let e = ScriptEngine::new().expect("script engine");
    let mut vars = BTreeMap::new();
    vars.insert("x".to_string(), ExprValue::Num(0.0));
    vars.insert("trusted".to_string(), ExprValue::Bool(false));
    e.set_vars(&vars);
    e
}

#[test]
fn script_failed_call_rolls_back_writes() {
    let e = seeded_engine();

    // Timeout after a write: nothing may be applied.
    let err = e
        .call_on_choice(
            "return function(id) set(\"trusted\", true) while true do end end",
            "rollback.luau",
            "x",
        )
        .expect_err("süre sınırı");
    assert!(err.contains("süre"), "{err}");
    assert_eq!(e.take_vars().get("trusted"), Some(&ExprValue::Bool(false)), "zaman aşımı geri alınmalı");

    // Runtime error after a write: also rolled back.
    e.set_vars(&BTreeMap::from([("trusted".to_string(), ExprValue::Bool(false))]));
    let err = e
        .call_on_choice(
            "return function(id) set(\"trusted\", true) local t = nil return t.field end",
            "rollback.luau",
            "x",
        )
        .expect_err("çalışma zamanı hatası");
    assert!(!err.is_empty());
    assert_eq!(e.take_vars().get("trusted"), Some(&ExprValue::Bool(false)), "hata geri alınmalı");

    // Memory limit after a write: also rolled back.
    e.set_vars(&BTreeMap::from([("trusted".to_string(), ExprValue::Bool(false))]));
    let err = e
        .call_on_choice(
            "return function(id) set(\"trusted\", true) local s = string.rep(\"x\", 200000000) return #s end",
            "rollback.luau",
            "x",
        )
        .expect_err("bellek sınırı");
    assert!(err.contains("memory") || err.contains("bellek"), "{err}");
    assert_eq!(e.take_vars().get("trusted"), Some(&ExprValue::Bool(false)), "bellek hatası geri alınmalı");

    // The engine stays usable and a successful call still applies.
    e.set_vars(&BTreeMap::from([("trusted".to_string(), ExprValue::Bool(false))]));
    e.call_on_choice("return function(id) set(\"trusted\", true) end", "ok.luau", "x")
        .expect("normal çağrı");
    assert_eq!(e.take_vars().get("trusted"), Some(&ExprValue::Bool(true)));
}

#[test]
fn script_set_unknown_variable_is_rejected() {
    let e = seeded_engine();
    let err = e
        .call_on_choice("return function(id) set(\"yok_boyle\", 42) end", "unknown.luau", "x")
        .expect_err("bilinmeyen değişken reddedilmeli");
    assert!(err.contains("bilinmeyen"), "{err}");
    assert!(!e.take_vars().contains_key("yok_boyle"), "bilinmeyen değişken yazılmamalı");

    // A script may pcall-guard its own set and continue with valid writes.
    e.call_on_choice(
        "return function(id) pcall(function() set(\"yok_boyle\", 1) end) set(\"trusted\", true) end",
        "unknown.luau",
        "x",
    )
    .expect("pcall ile korunan çağrı");
    assert_eq!(e.take_vars().get("trusted"), Some(&ExprValue::Bool(true)));
    assert!(!e.take_vars().contains_key("yok_boyle"));
}

#[test]
fn script_cyclic_and_deep_tables_do_not_crash() {
    let e = seeded_engine();

    let err = e
        .call_on_choice(
            "return function(id) local t = {} t.me = t set(\"x\", t) end",
            "cyclic.luau",
            "x",
        )
        .expect_err("döngüsel tablo reddedilmeli");
    assert!(err.contains("derin"), "{err}");

    let deep = "return function(id) local t = {} local u = t \
                for i = 1, 200 do u.next = {} u = u.next end set(\"x\", t) end";
    let err = e.call_on_choice(deep, "deep.luau", "x").expect_err("derin tablo reddedilmeli");
    assert!(err.contains("derin"), "{err}");

    // Engine survived both (no stack overflow) and still works.
    e.call_on_choice("return function(id) set(\"x\", 5) end", "ok.luau", "x")
        .expect("çökme sonrası normal çağrı");
    assert_eq!(e.take_vars().get("x"), Some(&ExprValue::Num(5.0)));
}

#[test]
fn save_big_number_future_format_and_sentinel_guards() {
    // 2^63 must survive a save round-trip instead of saturating to i64::MAX.
    let v = ExprValue::Num(9_223_372_036_854_776_808.0);
    let j = expr_to_json(&v);
    assert_eq!(j.as_f64(), Some(9_223_372_036_854_776_808.0));
    assert!(j.as_i64().is_none(), "2^63 i64'e kırpılmamalı: {j}");
    assert_eq!(ExprValue::from_json(&j), v);

    let env = Env::new("save-guards");
    let mut g = env.game();
    let first_line = g.frame().textbox.as_ref().expect("ilk satır").line_id.clone();
    g.input(Input::Save(1)).expect("save");

    // A huge edited line_index must not teleport past the named line.
    edit_json(&env.save_dir.join("save-1.json"), |d| {
        d["position"]["line_index"] = json!(999999);
    });
    g.input(Input::Load(1)).expect("load");
    assert_eq!(g.frame().textbox.as_ref().expect("satır").line_id, first_line);
    assert!(g.frame().choices.is_empty(), "dev indeks seçim noktasına ışınlamamalı");

    // A future format with an overflowing version number is still future:
    // rejected read-only, file bytes untouched, nothing quarantined.
    let future_path = env.save_dir.join("save-2.json");
    let future = json!({"format": "rowl.save/99999999999999999999999999", "game_id": "x"});
    std::fs::write(&future_path, future.to_string()).expect("write future");
    let bytes_before = std::fs::read(&future_path).expect("future bytes");
    let err = g.input(Input::Load(2)).expect_err("gelecek kayıt reddedilmeli");
    assert!(err.contains("gelecek") && err.contains("salt okunur"), "{err}");
    assert_eq!(std::fs::read(&future_path).expect("future bytes after"), bytes_before);
    assert!(!env.save_dir.join("save-2.json.corrupt").exists());
}

#[test]
fn redirect_chain_through_deleted_intermediate_scene() {
    let env = Env::new("redirect-chain");
    let mut g = env.game();
    advance_to_choices(&mut g);
    choose_label(&mut g, "guven");
    g.input(Input::Save(1)).expect("save at guven");
    let probe = env.game();
    let guven = scene_id(&probe, "Güven");
    let yalniz = scene_id(&probe, "Yalnız");
    drop(probe);
    drop(g);

    // Delete Güven; redirect it via a non-scene intermediate to Yalnız:
    // guven -> ara (yok) -> yalniz. §13.2: the chain is resolved.
    let dir = env.mutated_copy("chain");
    edit_json(&dir.join("project.rowl.json"), |p| {
        if let Some(scenes) = p.get_mut("scenes").and_then(|v| v.as_array_mut()) {
            scenes.retain(|s| s.get("id").and_then(|x| x.as_str()) != Some(guven.as_str()));
        }
    });
    for entry in std::fs::read_dir(dir.join("scenes")).expect("scenes dir") {
        let path = entry.expect("entry").path();
        let bytes = std::fs::read(&path).expect("scene read");
        let v: Json = serde_json::from_slice(&bytes).expect("scene parse");
        if v.get("id").and_then(|x| x.as_str()) == Some(guven.as_str()) {
            std::fs::remove_file(&path).expect("scene delete");
        } else {
            edit_json(&path, |x| replace_to(x, &guven, &yalniz));
        }
    }
    let ara = "0192a6c0-0000-7000-8000-000000000998";
    std::fs::write(
        dir.join("redirects.json"),
        serde_json::to_string_pretty(&json!({ guven: ara, ara: yalniz })).expect("ser") + "\n",
    )
    .expect("redirects write");

    let mut g = env.game_from(&dir, &env.save_dir);
    g.input(Input::Load(1)).expect("zincirli yükleme");
    assert_eq!(g.snapshot().scene_id, yalniz);
    let rules = g.last_load_report().map(|r| r.applied_rules.clone()).unwrap_or_default();
    assert!(rules.iter().any(|r| r == "scene_redirect"), "{rules:?}");
    assert_eq!(g.frame().notice.as_deref(), Some(STORY_CHANGED_NOTICE));
}

#[test]
fn telemetry_rotates_oversized_file_on_open() {
    let root = unique_root("telemetry-rotate");
    let dir = root.join("telemetry");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let main = dir.join("events.jsonl");
    let f = std::fs::File::create(&main).expect("create");
    f.set_len(MAX_BYTES + 7).expect("sparse oversized file");
    drop(f);

    let mut t = Telemetry::new(Some(&dir)).expect("telemetry");
    t.event("probe", json!({"v": 1}));
    t.flush();
    drop(t);

    let backup = dir.join("events.jsonl.1");
    assert_eq!(std::fs::metadata(&backup).expect("backup").len(), MAX_BYTES + 7);
    let fresh = std::fs::read_to_string(&main).expect("fresh log");
    assert!(fresh.contains("probe"), "yeni olay yeni dosyada olmalı: {fresh}");
    assert!(std::fs::metadata(&main).expect("main").len() < MAX_BYTES);
}

#[test]
fn save_load_unicode_missing_dir_and_half_tmp() {
    let root = unique_root("unicode");
    let game_dir = root.join("oyun ğşıöç İ");
    copy_tree(&fixture_dir(), &game_dir);
    let save_dir = root.join("kayıtlar ğüşöç İ").join("derin yuva");
    assert!(!save_dir.exists(), "kayıt dizini baştan yok olmalı");

    let mut g = SliceGame::from_dir(&game_dir, &save_dir, Some(root.join("telemetri ğ")))
        .expect("unicode yollardan yükleme");
    g.input(Input::Advance).expect("advance");
    let line_before = g.frame().textbox.as_ref().expect("satır").line_id.clone();
    let vars_before = g.variables_named();
    g.input(Input::Save(1)).expect("yok olan dizine kayıt");
    assert!(save_dir.join("save-1.json").exists());

    // A half-written .tmp leftover must not disturb loading the real save.
    std::fs::write(save_dir.join("save-1.json.tmp"), "yarım {").expect("write tmp");
    g.input(Input::Load(1)).expect("yarım tmp varken yükleme");
    assert_eq!(g.frame().textbox.as_ref().expect("satır").line_id, line_before);
    assert_eq!(g.variables_named(), vars_before);

    // Loading a missing slot fails cleanly and leaves the session intact.
    let scene_before = g.snapshot().scene_id;
    let err = g.input(Input::Load(2)).expect_err("olmayan yuva");
    assert!(err.contains("bulunamadı"), "{err}");
    assert_eq!(g.snapshot().scene_id, scene_before);
}
