//! Headless story bot for the vertical slice (M1).
//!
//! (a) explores every branch (persistent unlock on the second pass),
//! (b) save->load frame equality at every line of every path,
//! (c) "story changed" load scenarios,
//! (d) measurements vs docs/design/butceler.md §2 budgets (warm-up discarded).
//! Writes machine-readable JSON to --out; exit code 0 = PASS, 1 = FAIL.

use serde_json::{json, Value as Json};
use slice_core::expr::Value as ExprValue;
use slice_core::script::ScriptEngine;
use slice_core::{Game, Input, SliceGame};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const BOT_SLOT: u32 = 3;

// Budgets: docs/design/butceler.md §2, "Orta Android" column (Honor column shares these).
const BUDGET_SCENE_CHANGE_MS: f64 = 200.0;
const BUDGET_LINE_ADVANCE_MS: f64 = 33.0;
const BUDGET_COND_EVAL_MS: f64 = 0.1;
const BUDGET_SCRIPT_TYPICAL_MS: f64 = 1.0;
const BUDGET_SCRIPT_HARD_MS: f64 = 5.0;
const BUDGET_SAVE_WRITE_MS: f64 = 50.0;
const BUDGET_SAVE_LOAD_MS: f64 = 250.0;
const BUDGET_TELEMETRY_MS: f64 = 0.002; // 2 µs

fn main() -> ExitCode {
    match run() {
        Ok(pass) => {
            if pass {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("HATA: {e}");
            ExitCode::from(2)
        }
    }
}

fn parse_args() -> Result<(PathBuf, PathBuf), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut game: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--game" => {
                i += 1;
                game = args.get(i).map(PathBuf::from);
            }
            "--out" => {
                i += 1;
                out = args.get(i).map(PathBuf::from);
            }
            other => return Err(format!("bilinmeyen argüman: {other} (kullanım: slice-bot --game <dir> --out <json>)")),
        }
        i += 1;
    }
    match (game, out) {
        (Some(g), Some(o)) => Ok((g, o)),
        _ => Err("kullanım: slice-bot --game <dir> --out <json>".into()),
    }
}

fn run() -> Result<bool, String> {
    let (game_dir, out_path) = parse_args()?;
    let out_dir = out_path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let scratch = out_dir.join(format!("bot-work-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;

    let probe_root = scratch.join("probe");
    let probe = make_game(&game_dir, &probe_root.join("saves"), &probe_root.join("telemetry"))?;
    let game_id = probe.project().game_id.clone();
    let game_name = probe.project().name.clone();
    let scene_count = probe.project().scenes.len();
    let by_title = |t: &str| {
        probe
            .project()
            .scenes
            .iter()
            .find(|s| s.title == t)
            .map(|s| s.id.clone())
            .unwrap_or_default()
    };
    let id_güven = by_title("Güven");
    let id_yalnız = by_title("Yalnız");
    let id_gizli = by_title("Gizli Patika");
    let id_baslangic = by_title("Başlangıç");
    let gizli_option = find_option_by_label(&probe, "gizli");
    let guven_option = find_option_by_label(&probe, "guven");
    let all_lines: HashSet<String> = probe.project().scenes.iter().flat_map(|s| s.lines()).map(|l| l.content_id).collect();
    drop(probe);

    let mut checks: Vec<Json> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    // ---------- (a) explore all branches ----------
    let branch_root = scratch.join("branches");
    let mut ctx = WalkCtx::default();
    let mut game = make_game(&game_dir, &branch_root.join("saves"), &branch_root.join("telemetry"))?;
    walk(&mut ctx, &mut game, &game_dir, 0);
    let first_endings = ctx.endings.clone();
    let first_locked_gizli = gizli_option.as_ref().is_some_and(|id| ctx.locked_seen.contains(id));
    let first_gizli_taken = gizli_option.as_ref().is_some_and(|id| ctx.choices_taken.contains(id));
    if !ctx.endings.is_empty() {
        let _ = game.input(Input::Restart);
        walk(&mut ctx, &mut game, &game_dir, 0);
    }
    game.flush_telemetry();
    let branch_telemetry = branch_root.join("telemetry/events.jsonl");
    let telemetry_copied = std::fs::copy(&branch_telemetry, out_dir.join("telemetry.jsonl")).is_ok();
    drop(game);
    let endings_titles: Vec<String> = ctx.endings.iter().cloned().collect();
    let branches_pass = ctx.errors.is_empty()
        && ctx.endings.contains(&id_güven)
        && ctx.endings.contains(&id_yalnız)
        && ctx.endings.contains(&id_gizli);
    if !branches_pass {
        errors.push(format!("dal gezme tamamlanmadı: endings={endings_titles:?} errors={:?}", ctx.errors));
    }
    checks.push(json!({
        "name": "branches_all_endings", "pass": branches_pass, "budget_ms": Json::Null,
        "detail": format!("endings={endings_titles:?} choices_taken={} errors={:?}", ctx.choices_taken.len(), ctx.errors)
    }));
    checks.push(json!({
        "name": "hidden_path_locked_first_pass", "pass": first_locked_gizli && !first_gizli_taken, "budget_ms": Json::Null,
        "detail": format!("locked_seen={first_locked_gizli} taken_first={first_gizli_taken}")
    }));
    let gizli_taken_second = gizli_option.as_ref().is_some_and(|id| ctx.choices_taken.contains(id));
    checks.push(json!({
        "name": "hidden_path_unlocked_second_pass", "pass": gizli_taken_second, "budget_ms": Json::Null,
        "detail": format!("gizli_taken={gizli_taken_second} endings={endings_titles:?}")
    }));
    let _ = id_baslangic;

    // ---------- (b) save/load at every line of every path ----------
    let (covered_lines, line_errors) = lines_roundtrip(&game_dir, &scratch, &["guven", "yalniz", "gizli"]);
    let lines_pass = line_errors.is_empty() && all_lines.iter().all(|l| covered_lines.contains(l));
    if !lines_pass {
        errors.push(format!("save/load satır turu hatası: {line_errors:?}"));
    }
    checks.push(json!({
        "name": "save_load_every_line", "pass": lines_pass, "budget_ms": Json::Null,
        "detail": format!("covered={}/{} errors={line_errors:?}", covered_lines.len(), all_lines.len())
    }));

    // ---------- (c) story-changed scenarios ----------
    let (scenarios, scenarios_pass) = story_changed_scenarios(&game_dir, &scratch);
    checks.push(json!({
        "name": "story_changed_load_rules", "pass": scenarios_pass, "budget_ms": Json::Null,
        "detail": format!("{} senaryo", scenarios.len())
    }));

    // ---------- (d) measurements ----------
    let measurements = measure_all(&game_dir, &scratch, &guven_option);
    let mut measurements_with_pass = measurements.clone();
    let budget_table: Vec<(&str, f64, bool)> = vec![
        ("scene_change", BUDGET_SCENE_CHANGE_MS, false),
        ("line_advance", BUDGET_LINE_ADVANCE_MS, false),
        ("cond_eval", BUDGET_COND_EVAL_MS, false),
        ("save_write", BUDGET_SAVE_WRITE_MS, false),
        ("save_load", BUDGET_SAVE_LOAD_MS, false),
        ("telemetry_event", BUDGET_TELEMETRY_MS, false),
    ];
    for (name, budget, _) in &budget_table {
        let m = &measurements[*name];
        let p99 = m.get("p99_ms").and_then(|v| v.as_f64()).unwrap_or(f64::INFINITY);
        let pass = p99 <= *budget;
        if let Some(obj) = measurements_with_pass.get_mut(*name).and_then(|v| v.as_object_mut()) {
            obj.insert("budget_ms".to_string(), json!(budget));
            obj.insert("pass".to_string(), json!(pass));
        }
        checks.push(json!({
            "name": format!("budget_{name}"), "pass": pass, "budget_ms": budget,
            "median_ms": m.get("median_ms").cloned().unwrap_or(Json::Null),
            "p99_ms": m.get("p99_ms").cloned().unwrap_or(Json::Null),
        }));
    }
    // Script: typical (median) AND hard limit (p99).
    {
        let m = &measurements["script_call"];
        let median = m.get("median_ms").and_then(|v| v.as_f64()).unwrap_or(f64::INFINITY);
        let p99 = m.get("p99_ms").and_then(|v| v.as_f64()).unwrap_or(f64::INFINITY);
        let pass = median <= BUDGET_SCRIPT_TYPICAL_MS && p99 <= BUDGET_SCRIPT_HARD_MS;
        if let Some(obj) = measurements_with_pass.get_mut("script_call").and_then(|v| v.as_object_mut()) {
            obj.insert("budget_typical_ms".to_string(), json!(BUDGET_SCRIPT_TYPICAL_MS));
            obj.insert("budget_hard_ms".to_string(), json!(BUDGET_SCRIPT_HARD_MS));
            obj.insert("pass".to_string(), json!(pass));
        }
        checks.push(json!({
            "name": "budget_script_call", "pass": pass,
            "budget_ms": BUDGET_SCRIPT_HARD_MS, "budget_typical_ms": BUDGET_SCRIPT_TYPICAL_MS,
            "median_ms": m.get("median_ms").cloned().unwrap_or(Json::Null),
            "p99_ms": m.get("p99_ms").cloned().unwrap_or(Json::Null),
        }));
    }
    checks.push(json!({"name": "telemetry_file_written", "pass": telemetry_copied, "budget_ms": Json::Null}));

    let all_pass = checks.iter().all(|c| c.get("pass").and_then(|v| v.as_bool()).unwrap_or(false)) && errors.is_empty();

    let report = json!({
        "format": "rowl.slice-bot/1",
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "game": {"id": game_id, "name": game_name, "scenes": scene_count},
        "branches": {
            "endings": endings_titles,
            "choices_taken": ctx.choices_taken.len(),
            "locked_seen": ctx.locked_seen.len(),
            "first_pass_endings": first_endings.len(),
            "errors": ctx.errors,
        },
        "save_load_lines": {"covered": covered_lines.len(), "total": all_lines.len(), "errors": line_errors},
        "story_changed": {"pass": scenarios_pass, "scenarios": scenarios},
        "measurements_ms": measurements_with_pass,
        "checks": checks,
        "errors": errors,
        "pass": all_pass,
    });

    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    std::fs::write(&out_path, text + "\n").map_err(|e| format!("{}: {e}", out_path.display()))?;
    let _ = std::fs::remove_dir_all(&scratch);

    println!("{}", if all_pass { "PASS" } else { "FAIL" });
    println!("sonlar: {:?}", report["branches"]["endings"]);
    println!("satır kapsamı: {}/{}", covered_lines.len(), all_lines.len());
    for c in report["checks"].as_array().expect("checks") {
        println!(
            "{} {} median_ms={} p99_ms={}",
            if c["pass"].as_bool().unwrap_or(false) { "PASS" } else { "FAIL" },
            c["name"],
            c.get("median_ms").cloned().unwrap_or(Json::Null),
            c.get("p99_ms").cloned().unwrap_or(Json::Null)
        );
    }
    println!("sonuç: {}", out_path.display());
    Ok(all_pass)
}

fn make_game(game_dir: &Path, saves: &Path, telemetry: &Path) -> Result<SliceGame, String> {
    SliceGame::from_dir(game_dir, saves, Some(telemetry.to_path_buf()))
}

fn canonical(g: &SliceGame) -> slice_core::Frame {
    let mut f = g.frame().clone();
    f.revision = 0;
    f.sfx.clear();
    f
}

fn label_of(g: &SliceGame, option_id: &str) -> String {
    for scene in &g.project().scenes {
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

fn find_option_by_label(g: &SliceGame, label: &str) -> Option<String> {
    for scene in &g.project().scenes {
        if let Some(opts) = scene.choice_options() {
            for o in &opts {
                if o.label == label {
                    return Some(o.id.clone());
                }
            }
        }
    }
    None
}

fn advance_to_choices(g: &mut SliceGame) {
    for _ in 0..30 {
        if !g.frame().choices.is_empty() || g.frame().ended {
            return;
        }
        let _ = g.input(Input::Advance);
    }
}

#[derive(Default)]
struct WalkCtx {
    endings: HashSet<String>,
    choices_taken: HashSet<String>,
    locked_seen: HashSet<String>,
    errors: Vec<String>,
    steps: usize,
}

fn walk(ctx: &mut WalkCtx, g: &mut SliceGame, _game_dir: &Path, depth: usize) {
    if depth > 12 {
        ctx.errors.push("dal derinliği aşıldı".into());
        return;
    }
    loop {
        if g.frame().ended {
            ctx.endings.insert(g.snapshot().scene_id);
            return;
        }
        if !g.frame().choices.is_empty() {
            break;
        }
        let before = g.frame().revision;
        match g.input(Input::Advance) {
            Ok(()) => {}
            Err(e) => {
                ctx.errors.push(format!("Advance: {e}"));
                return;
            }
        }
        ctx.steps += 1;
        if ctx.steps > 500 {
            ctx.errors.push("adım sınırı aşıldı".into());
            return;
        }
        if g.frame().revision == before && !g.frame().ended && g.frame().choices.is_empty() {
            ctx.errors.push("Advance ilerlemedi".into());
            return;
        }
    }
    let buttons = g.frame().choices.clone();
    if let Err(e) = g.input(Input::Save(BOT_SLOT)) {
        ctx.errors.push(format!("Save(ara nokta): {e}"));
        return;
    }
    for b in &buttons {
        if !b.enabled {
            ctx.locked_seen.insert(b.id.clone());
            continue;
        }
        if let Err(e) = g.input(Input::Load(BOT_SLOT)) {
            ctx.errors.push(format!("Load(ara nokta): {e}"));
            continue;
        }
        let label = label_of(g, &b.id);
        ctx.choices_taken.insert(b.id.clone());
        match g.input(Input::Choose(b.id.clone())) {
            Ok(()) => walk(ctx, g, _game_dir, depth + 1),
            Err(e) => ctx.errors.push(format!("Choose {label}: {e}")),
        }
    }
    let _ = g.input(Input::Load(BOT_SLOT));
}

/// (b) For each ending path, save->load at every line and compare frames.
/// All paths share one save dir so the persistent unlock carries over.
fn lines_roundtrip(game_dir: &Path, scratch: &Path, paths: &[&str]) -> (HashSet<String>, Vec<String>) {
    let mut covered: HashSet<String> = HashSet::new();
    let mut errors: Vec<String> = Vec::new();
    let shared_saves = scratch.join("lines-shared/saves");
    for (idx, label) in paths.iter().enumerate() {
        let root = scratch.join(format!("lines-{idx}"));
        let mut g = match make_game(game_dir, &shared_saves, &root.join("telemetry")) {
            Ok(g) => g,
            Err(e) => {
                errors.push(format!("oyun açılamadı ({label}): {e}"));
                continue;
            }
        };
        let mut steps = 0;
        loop {
            steps += 1;
            if steps > 100 {
                errors.push(format!("{label}: adım sınırı"));
                break;
            }
            if let Some(tb) = &g.frame().textbox {
                covered.insert(tb.line_id.clone());
            }
            let before = canonical(&g);
            let vars_before = g.variables_named();
            if let Err(e) = g.input(Input::Save(1)) {
                errors.push(format!("{label}: Save: {e}"));
                break;
            }
            if let Err(e) = g.input(Input::Load(1)) {
                errors.push(format!("{label}: Load: {e}"));
                break;
            }
            if canonical(&g) != before {
                errors.push(format!("{label}: yükleme sonrası frame farklı (adım {steps})"));
                break;
            }
            if g.variables_named() != vars_before {
                errors.push(format!("{label}: yükleme sonrası değişkenler farklı (adım {steps})"));
                break;
            }
            if g.frame().ended {
                break;
            }
            if !g.frame().choices.is_empty() {
                let id = g
                    .frame()
                    .choices
                    .iter()
                    .find(|b| label_of(&g, &b.id) == *label && b.enabled)
                    .map(|b| b.id.clone());
                match id {
                    Some(id) => {
                        if let Err(e) = g.input(Input::Choose(id)) {
                            errors.push(format!("{label}: Choose: {e}"));
                            break;
                        }
                    }
                    None => {
                        errors.push(format!("{label}: istenen seçim etkin değil"));
                        break;
                    }
                }
            } else if let Err(e) = g.input(Input::Advance) {
                errors.push(format!("{label}: Advance: {e}"));
                break;
            }
        }
        g.flush_telemetry();
    }
    (covered, errors)
}

// ---------------- (c) story-changed ----------------

fn copy_tree(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).expect("mkdir");
    for entry in std::fs::read_dir(src).expect("read_dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if path.is_dir() && path.file_name().is_some_and(|n| n == "assets") {
            continue;
        }
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("copy file");
        }
    }
}

fn edit_json(path: &Path, f: impl Fn(&mut Json)) {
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

fn delete_scene(dir: &Path, id: &str, replacement: Option<&str>, redirect: bool) {
    let id = id.to_string();
    edit_json(&dir.join("project.rowl.json"), |p| {
        if let Some(scenes) = p.get_mut("scenes").and_then(|v| v.as_array_mut()) {
            scenes.retain(|s| s.get("id").and_then(|x| x.as_str()) != Some(id.as_str()));
        }
    });
    for entry in std::fs::read_dir(dir.join("scenes")).expect("scenes") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "json") {
            let v: Json = serde_json::from_slice(&std::fs::read(&path).expect("read")).expect("parse");
            if v.get("id").and_then(|x| x.as_str()) == Some(id.as_str()) {
                std::fs::remove_file(&path).expect("delete scene");
            } else if let Some(to) = replacement {
                edit_json(&path, |x| replace_to(x, &id, to));
            }
        }
    }
    if redirect {
        let to = replacement.expect("redirect target");
        std::fs::write(dir.join("redirects.json"), serde_json::to_string_pretty(&json!({ id: to })).expect("ser") + "\n")
            .expect("write redirects");
    }
}

fn scenario(name: &str, pass: bool, detail: String, rules: Vec<String>) -> Json {
    json!({"name": name, "pass": pass, "detail": detail, "rules": rules})
}

fn story_changed_scenarios(game_dir: &Path, scratch: &Path) -> (Vec<Json>, bool) {
    let mut out: Vec<Json> = Vec::new();
    // Pristine source copy + a save made at Güven's first line.
    let source = scratch.join("sc-source");
    copy_tree(game_dir, &source);
    let setup_root = scratch.join("sc-setup");
    let saves = setup_root.join("saves");
    {
        let mut g = match make_game(&source, &saves, &setup_root.join("telemetry")) {
            Ok(g) => g,
            Err(e) => {
                out.push(scenario("setup", false, format!("oyun açılamadı: {e}"), vec![]));
                return (out, false);
            }
        };
        advance_to_choices(&mut g);
        let guven_id = find_option_by_label(&g, "guven").unwrap_or_default();
        let _ = g.input(Input::Choose(guven_id));
        let _ = g.input(Input::Save(1));
        g.flush_telemetry();
    }
    // A second save at Güven's third line for the line-clamp scenario.
    let setup2_root = scratch.join("sc-setup2");
    let saves2 = setup2_root.join("saves");
    {
        let mut g = match make_game(&source, &saves2, &setup2_root.join("telemetry")) {
            Ok(g) => g,
            Err(e) => {
                out.push(scenario("setup_line", false, e, vec![]));
                return (out, false);
            }
        };
        advance_to_choices(&mut g);
        let guven_id = find_option_by_label(&g, "guven").unwrap_or_default();
        let _ = g.input(Input::Choose(guven_id));
        let _ = g.input(Input::Advance);
        let _ = g.input(Input::Advance);
        let _ = g.input(Input::Save(1));
        g.flush_telemetry();
    }

    let probe = match make_game(&source, &scratch.join("sc-probe/saves"), &scratch.join("sc-probe/telemetry")) {
        Ok(p) => p,
        Err(e) => {
            out.push(scenario("probe", false, e, vec![]));
            return (out, false);
        }
    };
    let by_title = |t: &str| probe.project().scenes.iter().find(|s| s.title == t).map(|s| s.id.clone()).unwrap_or_default();
    let id_güven = by_title("Güven");
    let id_yalnız = by_title("Yalnız");
    let id_baslangic = by_title("Başlangıç");
    let trusted_id = probe.project().vars.iter().find(|v| v.name == "trusted").map(|v| v.id.clone()).unwrap_or_default();
    drop(probe);

    let load_ok = |dir: &Path, sv: &Path, tag: &str| -> Result<(SliceGame, Vec<String>, String), String> {
        let mut g = make_game(dir, sv, &scratch.join(format!("sc-run-{tag}/telemetry")))?;
        g.input(Input::Load(1)).map_err(|e| e)?;
        let rules = g.last_load_report().map(|r| r.applied_rules.clone()).unwrap_or_default();
        let scene = g.snapshot().scene_id;
        Ok((g, rules, scene))
    };

    // redirect
    {
        let dir = scratch.join("sc-game-redirect");
        copy_tree(&source, &dir);
        delete_scene(&dir, &id_güven, Some(&id_yalnız), true);
        match load_ok(&dir, &saves, "redirect") {
            Ok((g, rules, scene)) => {
                let pass = scene == id_yalniz(&id_yalnız) && rules.iter().any(|r| r == "scene_redirect");
                out.push(scenario("scene_redirect", pass, format!("landed={scene} notice={:?}", g.frame().notice), rules));
            }
            Err(e) => out.push(scenario("scene_redirect", false, e, vec![])),
        }
    }
    // trail fallback
    {
        let dir = scratch.join("sc-game-trail");
        copy_tree(&source, &dir);
        delete_scene(&dir, &id_güven, Some(&id_yalnız), false);
        match load_ok(&dir, &saves, "trail") {
            Ok((_, rules, scene)) => {
                let pass = scene == id_baslangic && rules.iter().any(|r| r == "scene_trail_fallback");
                out.push(scenario("scene_trail_fallback", pass, format!("landed={scene}"), rules));
            }
            Err(e) => out.push(scenario("scene_trail_fallback", false, e, vec![])),
        }
    }
    // start fallback
    {
        let dir = scratch.join("sc-game-start");
        copy_tree(&source, &dir);
        delete_scene(&dir, &id_güven, Some(&id_yalnız), false);
        delete_scene(&dir, &id_baslangic, Some(&id_yalnız), false);
        edit_json(&dir.join("project.rowl.json"), |p| {
            p["start_scene"] = json!(id_yalnız);
        });
        match load_ok(&dir, &saves, "start") {
            Ok((_, rules, scene)) => {
                let pass = scene == id_yalnız && rules.iter().any(|r| r == "scene_start_fallback");
                out.push(scenario("scene_start_fallback", pass, format!("landed={scene}"), rules));
            }
            Err(e) => out.push(scenario("scene_start_fallback", false, e, vec![])),
        }
    }
    // line deleted -> clamped
    {
        let dir = scratch.join("sc-game-line");
        copy_tree(&source, &dir);
        for entry in std::fs::read_dir(dir.join("scenes")).expect("scenes") {
            let path = entry.expect("entry").path();
            let v: Json = serde_json::from_slice(&std::fs::read(&path).expect("read")).expect("parse");
            if v.get("id").and_then(|x| x.as_str()) == Some(id_güven.as_str()) {
                edit_json(&path, |x| {
                    if let Some(objs) = x.get_mut("objects").and_then(|o| o.as_array_mut()) {
                        for o in objs.iter_mut() {
                            if let Some(comps) = o.get_mut("components").and_then(|c| c.as_array_mut()) {
                                for c in comps.iter_mut() {
                                    if c.get("type").and_then(|t| t.as_str()) == Some("rowl.dialogue") {
                                        if let Some(lines) =
                                            c.get_mut("data").and_then(|d| d.get_mut("lines")).and_then(|l| l.as_array_mut())
                                        {
                                            lines.pop();
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
            }
        }
        match load_ok(&dir, &saves2, "line") {
            Ok((g, rules, scene)) => {
                let pass = scene == id_güven && g.snapshot().line_index == 1 && rules.iter().any(|r| r == "line_clamped");
                out.push(scenario("line_clamped", pass, format!("line_index={}", g.snapshot().line_index), rules));
            }
            Err(e) => out.push(scenario("line_clamped", false, e, vec![])),
        }
    }
    // variable deleted
    {
        let dir = scratch.join("sc-game-vardel");
        copy_tree(&source, &dir);
        edit_json(&dir.join("variables.json"), |v| {
            if let Some(vars) = v.get_mut("variables").and_then(|x| x.as_array_mut()) {
                vars.retain(|x| x.get("name").and_then(|n| n.as_str()) != Some("trusted"));
            }
        });
        match load_ok(&dir, &saves, "vardel") {
            Ok((g, rules, _)) => {
                let pass = g.variable_named("trusted").is_none()
                    && rules.iter().any(|r| r == &format!("variable_dropped:{trusted_id}"));
                out.push(scenario("variable_deleted", pass, format!("trusted={:?}", g.variable_named("trusted")), rules));
            }
            Err(e) => out.push(scenario("variable_deleted", false, e, vec![])),
        }
    }
    // variable added
    {
        let dir = scratch.join("sc-game-varadd");
        copy_tree(&source, &dir);
        edit_json(&dir.join("variables.json"), |v| {
            if let Some(vars) = v.get_mut("variables").and_then(|x| x.as_array_mut()) {
                vars.push(json!({
                    "id": "0192a6c0-0000-7000-8000-000000000999",
                    "name": "yeni_sayi", "type": "int", "default": 7
                }));
            }
        });
        match load_ok(&dir, &saves, "varadd") {
            Ok((g, rules, _)) => {
                let pass = g.variable_named("yeni_sayi") == Some(ExprValue::Num(7.0))
                    && rules.iter().any(|r| r == "variable_added:yeni_sayi");
                out.push(scenario("variable_added", pass, format!("yeni_sayi={:?}", g.variable_named("yeni_sayi")), rules));
            }
            Err(e) => out.push(scenario("variable_added", false, e, vec![])),
        }
    }
    // variable type changed, convertible
    {
        let dir = scratch.join("sc-game-vartype");
        copy_tree(&source, &dir);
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
        match load_ok(&dir, &saves, "vartype") {
            Ok((g, rules, _)) => {
                let pass = g.variable_named("affinity_margot") == Some(ExprValue::Str("2".to_string()))
                    && rules.iter().any(|r| r == "variable_type_converted:affinity_margot");
                out.push(scenario("variable_type_converted", pass, format!("affinity={:?}", g.variable_named("affinity_margot")), rules));
            }
            Err(e) => out.push(scenario("variable_type_converted", false, e, vec![])),
        }
    }
    // foreign game_id
    {
        let dir = scratch.join("sc-game-foreign");
        copy_tree(&source, &dir);
        edit_json(&dir.join("project.rowl.json"), |p| {
            p["game_id"] = json!("0192a6c0-0000-7000-8000-000000000999");
        });
        let save_copy = scratch.join("sc-saves-foreign");
        copy_tree(&saves, &save_copy);
        let before = std::fs::read(save_copy.join("save-1.json")).unwrap_or_default();
        let mut g = match make_game(&dir, &save_copy, &scratch.join("sc-run-foreign/telemetry")) {
            Ok(g) => g,
            Err(e) => {
                out.push(scenario("foreign_game_rejected", false, e, vec![]));
                let pass = out.iter().all(|s| s["pass"].as_bool().unwrap_or(false));
                return (out, pass);
            }
        };
        let err = g.input(Input::Load(1)).err().unwrap_or_default();
        let after = std::fs::read(save_copy.join("save-1.json")).unwrap_or_default();
        let pass = err.contains("başka oyuna") && before == after;
        out.push(scenario("foreign_game_rejected", pass, format!("hata={err}"), vec![]));
    }
    // future format read-only
    {
        let save_copy = scratch.join("sc-saves-future");
        copy_tree(&saves, &save_copy);
        let p = save_copy.join("save-2.json");
        let _ = std::fs::write(&p, json!({"format": "rowl.save/2"}).to_string());
        let before = std::fs::read(&p).unwrap_or_default();
        let mut g = match make_game(&source, &save_copy, &scratch.join("sc-run-future/telemetry")) {
            Ok(g) => g,
            Err(e) => {
                out.push(scenario("future_format_readonly", false, e, vec![]));
                let pass = out.iter().all(|s| s["pass"].as_bool().unwrap_or(false));
                return (out, pass);
            }
        };
        let err = g.input(Input::Load(2)).err().unwrap_or_default();
        let after = std::fs::read(&p).unwrap_or_default();
        let pass = err.contains("salt okunur") && before == after && !save_copy.join("save-2.json.corrupt").exists();
        out.push(scenario("future_format_readonly", pass, format!("hata={err}"), vec![]));
    }
    // corrupt quarantine
    {
        let save_copy = scratch.join("sc-saves-corrupt");
        copy_tree(&saves, &save_copy);
        let p = save_copy.join("save-3.json");
        let _ = std::fs::write(&p, "bozuk {");
        let mut g = match make_game(&source, &save_copy, &scratch.join("sc-run-corrupt/telemetry")) {
            Ok(g) => g,
            Err(e) => {
                out.push(scenario("corrupt_quarantined", false, e, vec![]));
                let pass = out.iter().all(|s| s["pass"].as_bool().unwrap_or(false));
                return (out, pass);
            }
        };
        let err = g.input(Input::Load(3)).err().unwrap_or_default();
        let pass = err.contains("karantina") && !p.exists() && save_copy.join("save-3.json.corrupt").exists();
        out.push(scenario("corrupt_quarantined", pass, format!("hata={err}"), vec![]));
    }
    // component state dropped
    {
        let save_copy = scratch.join("sc-saves-state");
        copy_tree(&saves, &save_copy);
        let p = save_copy.join("save-1.json");
        let ghost = "0192a6c0-0000-7000-8000-000000000777";
        edit_json(&p, |v| {
            v["state"] = json!({ ghost: {"visible": false} });
        });
        match load_ok(&source, &save_copy, "state") {
            Ok((_, rules, _)) => {
                let pass = rules.iter().any(|r| r == &format!("component_state_dropped:{ghost}"));
                out.push(scenario("component_state_dropped", pass, String::new(), rules));
            }
            Err(e) => out.push(scenario("component_state_dropped", false, e, vec![])),
        }
    }

    let pass = out.iter().all(|s| s["pass"].as_bool().unwrap_or(false));
    (out, pass)
}

fn id_yalniz(s: &str) -> String {
    s.to_string()
}

// ---------------- (d) measurements ----------------

fn stats(samples: &[f64]) -> Json {
    if samples.is_empty() {
        return json!({"n": 0, "median_ms": Json::Null, "p99_ms": Json::Null, "min_ms": Json::Null, "max_ms": Json::Null});
    }
    let mut v: Vec<f64> = samples.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = if v.len() % 2 == 1 {
        v[v.len() / 2]
    } else {
        (v[v.len() / 2 - 1] + v[v.len() / 2]) / 2.0
    };
    let p99_idx = (((v.len() as f64) * 0.99).ceil() as usize).saturating_sub(1).min(v.len() - 1);
    let round = |x: f64| (x * 1_000_000.0).round() / 1_000_000.0;
    json!({
        "n": v.len(),
        "median_ms": round(median),
        "p99_ms": round(v[p99_idx]),
        "min_ms": round(v[0]),
        "max_ms": round(v[v.len() - 1]),
    })
}

fn measure_all(game_dir: &Path, scratch: &Path, guven_option: &Option<String>) -> serde_json::Map<String, Json> {
    let mut out = serde_json::Map::new();
    let guven_id = guven_option.clone().unwrap_or_default();

    // Scene change: only the Choose input is timed (setup excluded).
    {
        let mut samples = Vec::new();
        for i in 0..33usize {
            let root = scratch.join(format!("measure-scene-{i}"));
            if let Ok(mut g) = make_game(game_dir, &root.join("saves"), &root.join("telemetry")) {
                advance_to_choices(&mut g);
                let t0 = Instant::now();
                let r = g.input(Input::Choose(guven_id.clone()));
                if r.is_ok() && i >= 3 {
                    samples.push(t0.elapsed().as_secs_f64() * 1e3);
                }
            }
        }
        out.insert("scene_change".to_string(), stats(&samples));
    }
    // Line advance (click -> next text).
    {
        let mut samples = Vec::new();
        for i in 0..33usize {
            let root = scratch.join(format!("measure-line-{i}"));
            if let Ok(mut g) = make_game(game_dir, &root.join("saves"), &root.join("telemetry")) {
                let t0 = Instant::now();
                let r = g.input(Input::Advance);
                if r.is_ok() && i >= 3 {
                    samples.push(t0.elapsed().as_secs_f64() * 1e3);
                }
            }
        }
        out.insert("line_advance".to_string(), stats(&samples));
    }
    // Condition evaluation.
    {
        let root = scratch.join("measure-cond");
        let mut samples = Vec::new();
        if let Ok(mut g) = make_game(game_dir, &root.join("saves"), &root.join("telemetry")) {
            for _ in 0..20 {
                let _ = g.eval_condition("ending_a_seen");
            }
            for _ in 0..300 {
                let t0 = Instant::now();
                let _ = g.eval_condition("ending_a_seen");
                samples.push(t0.elapsed().as_secs_f64() * 1e3);
            }
        }
        out.insert("cond_eval".to_string(), stats(&samples));
    }
    // Script call (direct engine; VM setup excluded).
    {
        let mut samples = Vec::new();
        let source_path = game_dir.join("scripts/secim.luau");
        if let (Ok(src), Ok(engine)) = (std::fs::read_to_string(&source_path), ScriptEngine::new()) {
            let mut vars: BTreeMap<String, ExprValue> = BTreeMap::new();
            vars.insert("affinity_margot".to_string(), ExprValue::Num(0.0));
            vars.insert("trusted".to_string(), ExprValue::Bool(false));
            vars.insert("ending_a_seen".to_string(), ExprValue::Bool(false));
            for i in 0..103usize {
                engine.set_vars(&vars);
                let t0 = Instant::now();
                let r = engine.call_on_choice(&src, "scripts/secim.luau", &guven_id);
                if r.is_ok() && i >= 3 {
                    samples.push(t0.elapsed().as_secs_f64() * 1e3);
                }
            }
        }
        out.insert("script_call".to_string(), stats(&samples));
    }
    // Save write.
    {
        let root = scratch.join("measure-save");
        let mut samples = Vec::new();
        if let Ok(mut g) = make_game(game_dir, &root.join("saves"), &root.join("telemetry")) {
            let _ = g.input(Input::Advance);
            let _ = g.input(Input::Advance);
            for _ in 0..3 {
                let _ = g.input(Input::Save(1));
            }
            for _ in 0..30 {
                let t0 = Instant::now();
                let _ = g.input(Input::Save(1));
                samples.push(t0.elapsed().as_secs_f64() * 1e3);
            }
        }
        out.insert("save_write".to_string(), stats(&samples));
    }
    // Save load (fresh game per sample; construction excluded).
    {
        let root = scratch.join("measure-load-setup");
        let shared_saves = root.join("saves");
        let mut samples = Vec::new();
        if let Ok(mut g) = make_game(game_dir, &shared_saves, &root.join("telemetry")) {
            let _ = g.input(Input::Advance);
            let _ = g.input(Input::Save(1));
            drop(g);
            for i in 0..33usize {
                let troot = scratch.join(format!("measure-load-{i}"));
                if let Ok(mut g2) = make_game(game_dir, &shared_saves, &troot.join("telemetry")) {
                    let t0 = Instant::now();
                    let r = g2.input(Input::Load(1));
                    if r.is_ok() && i >= 3 {
                        samples.push(t0.elapsed().as_secs_f64() * 1e3);
                    }
                }
            }
        }
        out.insert("save_load".to_string(), stats(&samples));
    }
    // Telemetry event cost.
    {
        let root = scratch.join("measure-telemetry");
        let mut samples = Vec::new();
        if let Ok(mut g) = make_game(game_dir, &root.join("saves"), &root.join("telemetry")) {
            for _ in 0..20 {
                let _ = g.telemetry_event("bot.warmup", json!({"i": 0}));
            }
            for i in 0..300i64 {
                let d = g.telemetry_event("bot.measure", json!({"i": i}));
                samples.push(d.as_secs_f64() * 1e3);
            }
            g.flush_telemetry();
        }
        out.insert("telemetry_event".to_string(), stats(&samples));
    }
    out
}
