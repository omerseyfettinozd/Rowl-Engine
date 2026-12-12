//! Save / load (veri-modeli.md §9 + §13.2). Format `rowl.save/1`, profile in
//! `profile.json` for persistent variables. Atomic writes (tmp + rename),
//! corrupt files are quarantined to `.corrupt`, future formats are read-only.

use crate::components::HistoryEntry;
use crate::expr::Value as ExprValue;
use crate::project::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};
#[cfg(target_arch = "wasm32")]
use web_time::{SystemTime, UNIX_EPOCH};

pub const SAVE_FORMAT: &str = "rowl.save/1";
pub const PROFILE_FORMAT: &str = "rowl.profile/1";
pub const STORY_CHANGED_NOTICE: &str = "Hikâye güncellendi, en yakın noktadan devam ediliyor";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveLabel {
    pub chapter: String,
    pub scene: String,
    pub line: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavePosition {
    pub scene: String,
    pub line: String,
    pub line_index: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveHistoryEntry {
    pub scene: String,
    pub line: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveData {
    pub format: String,
    pub game_id: String,
    pub game_version: String,
    pub saved_at: String,
    pub playtime_s: f64,
    pub label: SaveLabel,
    pub position: SavePosition,
    pub variables: BTreeMap<String, Json>,
    #[serde(default)]
    pub state: BTreeMap<String, Json>,
    pub trail: Vec<String>,
    pub history: Vec<SaveHistoryEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfileData {
    pub format: String,
    pub game_id: String,
    pub variables: BTreeMap<String, Json>,
}

#[derive(Clone, Debug)]
pub struct LoadReport {
    pub slot: u32,
    pub applied_rules: Vec<String>,
    pub fallback_scene: Option<String>,
    pub notice: Option<String>,
}

#[derive(Clone, Debug)]
pub struct LoadResolution {
    pub vars: Vec<ExprValue>,
    pub scene_id: String,
    pub from_scene: String,
    pub line_index: usize,
    pub trail: Vec<String>,
    pub history: Vec<HistoryEntry>,
    pub playtime_s: f64,
    pub applied_rules: Vec<String>,
    pub fallback_scene: Option<String>,
    pub is_fallback: bool,
}

pub fn slot_path(dir: &Path, slot: u32) -> PathBuf {
    dir.join(format!("save-{slot}.json"))
}

pub fn profile_path(dir: &Path) -> PathBuf {
    dir.join("profile.json")
}

pub fn expr_to_json(v: &ExprValue) -> Json {
    match v {
        ExprValue::Nil => Json::Null,
        ExprValue::Bool(b) => Json::Bool(*b),
        ExprValue::Num(n) => {
            // Upper bound is exclusive: i64::MAX as f64 rounds up to 2^63, so
            // with `<=` the value 2^63 would pass and `as i64` would saturate
            // it to i64::MAX, silently changing the saved number.
            if n.fract() == 0.0 && *n >= i64::MIN as f64 && *n < 9_223_372_036_854_776_808.0 {
                json!(*n as i64)
            } else {
                json!(*n)
            }
        }
        ExprValue::Str(s) => Json::String(s.clone()),
        ExprValue::List(l) => Json::Array(l.iter().map(expr_to_json).collect()),
        ExprValue::Map(m) => {
            let mut o = serde_json::Map::new();
            for (k, val) in m {
                o.insert(k.clone(), expr_to_json(val));
            }
            Json::Object(o)
        }
    }
}

// Web save backend: wasm32-unknown-unknown has no filesystem, so saves
// and profiles live in this in-memory map for the page lifetime (the task
// allows localStorage or memory; memory keeps the sync read API unchanged).
#[cfg(target_arch = "wasm32")]
thread_local! {
    static MEM_FILES: std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

#[cfg(target_arch = "wasm32")]
fn mem_key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(target_arch = "wasm32")]
fn mem_insert(path: &Path, bytes: Vec<u8>) {
    MEM_FILES.with(|m| {
        m.borrow_mut().insert(mem_key(path), bytes);
    });
}

#[cfg(target_arch = "wasm32")]
fn mem_take(path: &Path) -> Option<Vec<u8>> {
    MEM_FILES.with(|m| m.borrow_mut().remove(&mem_key(path)))
}

#[cfg(target_arch = "wasm32")]
fn read_path_bytes(path: &Path) -> Option<Vec<u8>> {
    MEM_FILES.with(|m| m.borrow().get(&mem_key(path)).cloned())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_path_bytes(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

fn atomic_write_json(path: &Path, value: &Json) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        let mut bytes = serde_json::to_string_pretty(value)
            .map_err(|e| e.to_string())?
            .into_bytes();
        bytes.push(b'\n');
        mem_insert(path, bytes);
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    let tmp = suffixed(path, ".tmp");
    let mut bytes = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?.into_bytes();
    bytes.push(b'\n');
    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: yazılamadı: {e}", path.display()));
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: atomik taşıma başarısız: {e}", path.display())
    })
}

fn quarantine(path: &Path) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        let corrupt = suffixed(path, ".corrupt");
        return match mem_take(path) {
            Some(bytes) => {
                mem_insert(&corrupt, bytes);
                Ok(())
            }
            None => Err(format!("{}: karantinaya alınamadı: bulunamadı", path.display())),
        };
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let corrupt = suffixed(path, ".corrupt");
        if corrupt.exists() {
            let _ = std::fs::remove_file(&corrupt);
        }
        std::fs::rename(path, &corrupt)
            .map_err(|e| format!("{}: karantinaya alınamadı: {e}", path.display()))
    }
}

pub fn write_save(dir: &Path, slot: u32, data: &SaveData) -> Result<PathBuf, String> {
    if slot == 0 {
        return Err("kayıt yuvası 0 geçersiz (1.. ile başlamalı)".into());
    }
    let path = slot_path(dir, slot);
    let value = serde_json::to_value(data).map_err(|e| e.to_string())?;
    atomic_write_json(&path, &value)?;
    Ok(path)
}

/// Reads a save slot as raw JSON. Corrupt JSON is quarantined; a future
/// `rowl.save/<n> niche>` format is rejected WITHOUT touching the file.
pub fn read_save_raw(dir: &Path, slot: u32) -> Result<Json, String> {
    let path = slot_path(dir, slot);
    let bytes = read_path_bytes(&path).ok_or_else(|| format!("kayıt bulunamadı: {}", path.display()))?;
    let value: Json = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => {
            quarantine(&path)?;
            return Err(format!("bozuk kayıt karantinaya alındı: {} ({e})", path.display()));
        }
    };
    let format = value.get("format").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if format == SAVE_FORMAT {
        return Ok(value);
    }
    if let Some(rest) = format.strip_prefix("rowl.save/") {
        let rest = rest.trim();
        // A version number too large for u64 still counts as "future": the
        // file must stay untouched (read-only), never quarantined.
        let is_future = rest
            .parse::<u64>()
            .map(|n| n > 1)
            .unwrap_or_else(|_| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()));
        if is_future {
            return Err(format!(
                "kayıt gelecek sürümde (format {format}); salt okunur, yüklenmedi ve dosyaya dokunulmadı"
            ));
        }
    }
    quarantine(&path)?;
    Err(format!("bozuk kayıt karantinaya alındı: {} (beklenmeyen format '{format}')", path.display()))
}

pub fn write_profile(dir: &Path, project: &Project, vars: &[ExprValue]) -> Result<(), String> {
    if vars.len() != project.vars.len() {
        return Err("profil: değişken sayısı proje ile uyuşmuyor".into());
    }
    let mut variables = BTreeMap::new();
    for (def, v) in project.vars.iter().zip(vars.iter()) {
        if def.persistent {
            variables.insert(def.id.clone(), expr_to_json(v));
        }
    }
    let data = ProfileData { format: PROFILE_FORMAT.to_string(), game_id: project.game_id.clone(), variables };
    let value = serde_json::to_value(&data).map_err(|e| e.to_string())?;
    atomic_write_json(&profile_path(dir), &value)
}

/// Persistent variable values (uuid -> JSON) from profile.json. Missing,
/// foreign or corrupt profiles yield an empty map (corrupt is quarantined).
pub fn read_profile_values(dir: &Path, game_id: &str) -> BTreeMap<String, Json> {
    let path = profile_path(dir);
    let Some(bytes) = read_path_bytes(&path) else { return BTreeMap::new() };
    let value: Json = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(_) => {
            let _ = quarantine(&path);
            return BTreeMap::new();
        }
    };
    if value.get("game_id").and_then(|v| v.as_str()) != Some(game_id) {
        return BTreeMap::new();
    }
    let mut out = BTreeMap::new();
    if let Some(obj) = value.get("variables").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// Applies every "hikâye değişmişse" rule from veri-modeli.md §9 / §13.2 and
/// returns the resolved runtime state plus human-readable rule codes.
pub fn resolve_load(project: &Project, raw: &Json, profile: &BTreeMap<String, Json>) -> Result<LoadResolution, String> {
    let saved_game_id = raw.get("game_id").and_then(|v| v.as_str()).unwrap_or("");
    if saved_game_id.is_empty() {
        return Err("bozuk kayıt: game_id yok".into());
    }
    if saved_game_id != project.game_id {
        return Err("kayıt başka oyuna ait: game_id uyuşmuyor".into());
    }
    let mut rules: Vec<String> = Vec::new();
    let mut vars = project.default_vars();

    // Persistent variables come from profile.json (current values win over defaults).
    for (idx, def) in project.vars.iter().enumerate() {
        if def.persistent {
            if let Some(j) = profile.get(&def.id) {
                if let Ok((v, _)) = project.convert_for_var(def, ExprValue::from_json(j)) {
                    vars[idx] = v;
                }
            }
        }
    }

    // Game variables from the save, keyed by UUID.
    let save_vars = raw
        .get("variables")
        .and_then(|v| v.as_object())
        .ok_or("bozuk kayıt: 'variables' nesnesi yok")?;
    let mut seen: HashSet<String> = HashSet::new();
    for (uuid, jv) in save_vars {
        let Some(&idx) = project.var_by_id.get(uuid) else {
            rules.push(format!("variable_dropped:{uuid}"));
            continue;
        };
        let def = &project.vars[idx];
        if def.persistent {
            continue;
        }
        seen.insert(uuid.clone());
        match project.convert_for_var(def, ExprValue::from_json(jv)) {
            Ok((v, converted)) => {
                vars[idx] = v;
                if converted {
                    rules.push(format!("variable_type_converted:{}", def.name));
                }
            }
            Err(_) => {
                vars[idx] = def.default.clone();
                rules.push(format!("variable_type_default:{}", def.name));
            }
        }
    }
    for def in &project.vars {
        if !def.persistent && !seen.contains(&def.id) {
            rules.push(format!("variable_added:{}", def.name));
        }
    }

    // Saved component state for components that no longer exist is dropped.
    if let Some(state) = raw.get("state").and_then(|v| v.as_object()) {
        for comp_id in state.keys() {
            if !project.component_ids.contains(comp_id) {
                rules.push(format!("component_state_dropped:{comp_id}"));
            }
        }
    }

    let pos = raw.get("position").and_then(|v| v.as_object()).ok_or("bozuk kayıt: 'position' yok")?;
    let from_scene = pos.get("scene").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let line_raw = pos.get("line").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let line_index_raw = pos.get("line_index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let playtime_s = raw.get("playtime_s").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let trail: Vec<String> = raw
        .get("trail")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default();
    let history: Vec<HistoryEntry> = raw
        .get("history")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(HistoryEntry {
                        scene: x.get("scene")?.as_str()?.to_string(),
                        line: x.get("line")?.as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let (scene_id, line_index, is_fallback) = if let Some(scene) = project.scene(&from_scene) {
        let lines = scene.lines();
        let idx = if lines.is_empty() {
            0
        } else if let Some(found) = lines.iter().position(|l| l.content_id == line_raw) {
            // The choice-point sentinel (index == len) is only meaningful
            // when the saved line is still the last line. A corrupt or
            // hand-edited huge index must not teleport past the line that
            // the content_id names.
            if found + 1 == lines.len() && line_index_raw == lines.len() {
                lines.len()
            } else {
                found
            }
        } else {
            rules.push("line_clamped".to_string());
            line_index_raw.min(lines.len() - 1)
        };
        (from_scene.clone(), idx, false)
    } else {
        // 1) redirects.json chain (cycle-safe), 2) trail backwards,
        // 3) chapter start (no chapters in this spike) -> game start.
        let mut target: Option<String> = None;
        let mut cur = from_scene.clone();
        let mut visited: HashSet<String> = HashSet::new();
        while visited.insert(cur.clone()) {
            match project.redirects.get(&cur) {
                Some(next) => {
                    if project.scene(next).is_some() {
                        target = Some(next.clone());
                        break;
                    }
                    cur = next.clone();
                }
                None => break,
            }
        }
        let (landed, rule) = if let Some(t) = target {
            (t, "scene_redirect")
        } else if let Some(t) = trail.iter().rev().find(|id| project.scene(id).is_some()).cloned() {
            (t, "scene_trail_fallback")
        } else {
            (project.start_scene.clone(), "scene_start_fallback")
        };
        rules.push(rule.to_string());
        rules.push("entry_effects_skipped".to_string());
        (landed, 0usize, true)
    };

    let mut out_trail = trail;
    if out_trail.last() != Some(&scene_id) {
        out_trail.push(scene_id.clone());
    }

    Ok(LoadResolution {
        vars,
        scene_id: scene_id.clone(),
        from_scene,
        line_index,
        trail: out_trail,
        history,
        playtime_s,
        applied_rules: rules,
        fallback_scene: if is_fallback { Some(scene_id) } else { None },
        is_fallback,
    })
}

/// Current UTC time as RFC3339 (`2026-…Z`) without a date crate.
pub fn rfc3339_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (hh, mm, ss) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Howard Hinnant's civil-from-days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100 + yoe / 400);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}
