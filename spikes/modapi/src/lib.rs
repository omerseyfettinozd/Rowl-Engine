//! K33 spike: mod manifest, dependency resolution, load order, override (conflict) report,
//! save compatibility. Every problem is collected (not first-fail) so the editor and the
//! player's mod screen can show the full list.

use semver::{Version, VersionReq};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Engine script/content API version the running engine implements.
pub const ENGINE_API: &str = "1.4.0";

#[derive(Deserialize, Clone, Debug)]
pub struct Dep {
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Manifest {
    pub id: String,
    pub version: String,
    /// Engine API range, e.g. "^1.2".
    pub rowl_api: String,
    #[serde(default)]
    pub depends: Vec<Dep>,
    #[serde(default)]
    pub conflicts: Vec<Dep>,
    #[serde(default)]
    pub load_after: Vec<String>,
    #[serde(default)]
    pub load_before: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    /// UUIDs of scenes/assets this mod replaces (from its VFS layer).
    #[serde(default)]
    pub overrides: Vec<String>,
    /// Registry names it replaces on purpose (e.g. "rowl.ui.choice_menu"); needs `patch` permission.
    #[serde(default)]
    pub patches: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    BadManifest { id: String, why: String },
    DuplicateId { id: String },
    ApiIncompatible { id: String, wants: String, engine: String },
    MissingDep { id: String, dep: String },
    DepVersion { id: String, dep: String, wants: String, found: String },
    Conflict { id: String, with: String },
    Cycle { ids: Vec<String> },
    UnknownPermission { id: String, perm: String },
    PatchWithoutPermission { id: String, name: String },
    NamespaceViolation { id: String, name: String },
    /// Disabled because something it depends on was disabled.
    DisabledDependency { id: String, dep: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Override {
    pub uuid: String,
    pub winner: String,
    pub losers: Vec<String>,
    /// true when the winner declared the order (load_after / depends) → info, not a warning.
    pub intended: bool,
}

#[derive(Debug, Default)]
pub struct Resolution {
    pub order: Vec<String>,
    pub disabled: BTreeSet<String>,
    pub problems: Vec<Problem>,
    pub overrides: Vec<Override>,
}

pub const PERMISSIONS: &[&str] = &["files", "patch", "network", "persistent_vars"];

/// `rowl.*` is reserved for built-in modules; `resolve` only sees installed mods.
fn reserved(id: &str) -> bool {
    id.starts_with("rowl.")
}

/// `enabled` is the user's list (project.rowl.json → mods), in their preferred order.
pub fn resolve(installed: &[Manifest], enabled: &[String]) -> Resolution {
    let mut r = Resolution::default();
    let engine = Version::parse(ENGINE_API).unwrap();
    let mut by_id: BTreeMap<String, (&Manifest, Version)> = BTreeMap::new();
    let mut bad = BTreeSet::new();
    for m in installed {
        if !enabled.contains(&m.id) {
            continue;
        }
        let v = match Version::parse(&m.version) {
            Ok(v) => v,
            Err(e) => {
                r.problems.push(Problem::BadManifest { id: m.id.clone(), why: e.to_string() });
                bad.insert(m.id.clone());
                continue;
            }
        };
        if by_id.insert(m.id.clone(), (m, v)).is_some() {
            r.problems.push(Problem::DuplicateId { id: m.id.clone() });
            bad.insert(m.id.clone());
        }
    }
    // Per-mod checks.
    for (id, (m, _)) in &by_id {
        match VersionReq::parse(&m.rowl_api) {
            Ok(req) if req.matches(&engine) => {}
            Ok(_) => {
                r.problems.push(Problem::ApiIncompatible { id: id.clone(), wants: m.rowl_api.clone(), engine: ENGINE_API.into() });
                bad.insert(id.clone());
            }
            Err(e) => {
                r.problems.push(Problem::BadManifest { id: id.clone(), why: format!("rowl_api: {e}") });
                bad.insert(id.clone());
            }
        }
        for p in &m.permissions {
            if !PERMISSIONS.contains(&p.as_str()) {
                r.problems.push(Problem::UnknownPermission { id: id.clone(), perm: p.clone() });
                bad.insert(id.clone());
            }
        }
        for name in &m.patches {
            if !m.permissions.iter().any(|p| p == "patch") {
                r.problems.push(Problem::PatchWithoutPermission { id: id.clone(), name: name.clone() });
                bad.insert(id.clone());
            }
        }
        if reserved(id) {
            r.problems.push(Problem::NamespaceViolation { id: id.clone(), name: id.clone() });
            bad.insert(id.clone());
        }
        for d in &m.depends {
            let req = match VersionReq::parse(&d.version) {
                Ok(q) => q,
                Err(e) => {
                    r.problems.push(Problem::BadManifest { id: id.clone(), why: format!("depends {}: {e}", d.id) });
                    bad.insert(id.clone());
                    continue;
                }
            };
            match by_id.get(&d.id) {
                None if d.optional => {}
                None => {
                    r.problems.push(Problem::MissingDep { id: id.clone(), dep: d.id.clone() });
                    bad.insert(id.clone());
                }
                Some((_, v)) if !req.matches(v) => {
                    r.problems.push(Problem::DepVersion { id: id.clone(), dep: d.id.clone(), wants: d.version.clone(), found: v.to_string() });
                    bad.insert(id.clone());
                }
                _ => {}
            }
        }
        for c in &m.conflicts {
            if let (Some((_, v)), Ok(req)) = (by_id.get(&c.id), VersionReq::parse(&c.version)) {
                if req.matches(v) {
                    // Both sides are disabled: the user must choose one.
                    r.problems.push(Problem::Conflict { id: id.clone(), with: c.id.clone() });
                    bad.insert(id.clone());
                    bad.insert(c.id.clone());
                }
            }
        }
    }
    // Propagate: anything depending (non-optionally) on a disabled mod is disabled too.
    loop {
        let mut changed = false;
        for (id, (m, _)) in &by_id {
            if bad.contains(id) {
                continue;
            }
            if let Some(d) = m.depends.iter().find(|d| !d.optional && bad.contains(&d.id)) {
                r.problems.push(Problem::DisabledDependency { id: id.clone(), dep: d.id.clone() });
                bad.insert(id.clone());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // Ordering: edges a → b mean "a loads before b".
    // Indices follow the user's list, so the index is also the tie-break rank.
    let live: Vec<String> = enabled.iter().filter(|id| by_id.contains_key(*id) && !bad.contains(*id)).cloned().collect();
    let rank: HashMap<String, usize> = live.iter().enumerate().map(|(i, id)| (id.clone(), i)).collect();
    let mut out_edges: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); live.len()];
    let mut indeg = vec![0usize; live.len()];
    let mut add = |a: &str, b: &str| {
        if let (Some(&x), Some(&y)) = (rank.get(a), rank.get(b)) {
            if out_edges[x].insert(y) {
                indeg[y] += 1;
            }
        }
    };
    for id in &live {
        let m = by_id[id].0;
        for d in &m.depends {
            add(&d.id, id);
        }
        for a in &m.load_after {
            add(a, id);
        }
        for b in &m.load_before {
            add(id, b);
        }
    }
    // Kahn with the user's order as tie-break (stable, deterministic).
    let mut ready: BTreeSet<usize> = (0..live.len()).filter(|&i| indeg[i] == 0).collect();
    while let Some(i) = ready.pop_first() {
        r.order.push(live[i].clone());
        for &b in &out_edges[i] {
            indeg[b] -= 1;
            if indeg[b] == 0 {
                ready.insert(b);
            }
        }
    }
    if r.order.len() < live.len() {
        let ids: Vec<String> = live.iter().filter(|id| !r.order.contains(id)).cloned().collect();
        for id in &ids {
            bad.insert(id.clone());
        }
        r.problems.push(Problem::Cycle { ids });
    }
    // Override report on the final order.
    let pos: HashMap<&str, usize> = r.order.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let mut touched: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for id in &r.order {
        for u in &by_id[id].0.overrides {
            touched.entry(u.as_str()).or_default().push(id.as_str());
        }
    }
    for (uuid, mut mods) in touched {
        if mods.len() < 2 {
            continue;
        }
        mods.sort_by_key(|m| pos[m]);
        let winner = *mods.last().unwrap();
        let wm = by_id[winner].0;
        let losers: Vec<String> = mods[..mods.len() - 1].iter().map(|s| s.to_string()).collect();
        let intended = losers.iter().all(|l| wm.load_after.contains(l) || wm.depends.iter().any(|d| &d.id == l));
        r.overrides.push(Override { uuid: uuid.to_string(), winner: winner.to_string(), losers, intended });
    }
    r.disabled = bad;
    r.problems.sort();
    r.problems.dedup();
    r
}

/// What a save file remembers about mods.
#[derive(Debug, Clone)]
pub struct SavedMod {
    pub id: String,
    pub version: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SaveIssue {
    /// Mod used by the save is not active now: load, mark "missing content", fall back per K1 §13.3.
    Missing(String),
    /// Major version changed: run the mod's save migration if it has one, otherwise warn.
    MajorChanged { id: String, saved: String, now: String },
    /// New mod not in the save: fine, its defaults apply.
    Added(String),
}

pub fn check_save(saved: &[SavedMod], active: &[(String, String)]) -> Vec<SaveIssue> {
    let mut v = Vec::new();
    for s in saved {
        match active.iter().find(|(id, _)| id == &s.id) {
            None => v.push(SaveIssue::Missing(s.id.clone())),
            Some((_, now)) => {
                let (a, b) = (Version::parse(&s.version), Version::parse(now));
                if let (Ok(a), Ok(b)) = (a, b) {
                    if a.major != b.major {
                        v.push(SaveIssue::MajorChanged { id: s.id.clone(), saved: s.version.clone(), now: now.clone() });
                    }
                }
            }
        }
    }
    for (id, _) in active {
        if !saved.iter().any(|s| &s.id == id) {
            v.push(SaveIssue::Added(id.clone()));
        }
    }
    v
}
