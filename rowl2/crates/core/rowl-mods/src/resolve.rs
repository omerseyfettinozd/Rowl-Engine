use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use rowl_util::Id;
use semver::{Version, VersionReq};

use crate::API;
use crate::manifest::Manifest;

/// Why a mod is off although the player wants it.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Why {
    /// It is not there.
    Gone,
    /// It is there twice.
    Twice,
    /// It belongs to another game.
    OtherGame,
    /// It was made for another engine.
    Api {
        /// What it wants.
        wants: String,
    },
    /// A mod that it needs is not there, or not wanted.
    Needs {
        /// The other mod.
        id: String,
        /// The versions that would do.
        wants: String,
    },
    /// A mod that it needs has another version.
    Version {
        /// The other mod.
        id: String,
        /// The versions that would do.
        wants: String,
        /// The one that is there.
        found: String,
    },
    /// A mod that it needs is off itself.
    Off {
        /// The other mod.
        id: String,
    },
    /// Only one of the two can be there. Both are off until the player takes one.
    Conflict {
        /// The other mod.
        id: String,
    },
    /// These want to be loaded after each other in a circle.
    Circle {
        /// All of them, this one as well.
        ids: Vec<String>,
    },
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gone => write!(f, "it is not there"),
            Self::Twice => write!(f, "it is there twice"),
            Self::OtherGame => write!(f, "it belongs to another game"),
            Self::Api { wants } => write!(f, "it needs the engine {wants}, this is {API}"),
            Self::Needs { id, wants } => write!(f, "it needs `{id}` {wants}"),
            Self::Version { id, wants, found } => {
                write!(f, "it needs `{id}` {wants}, there is {found}")
            }
            Self::Off { id } => write!(f, "`{id}`, which it needs, is off"),
            Self::Conflict { id } => write!(f, "it does not go together with `{id}`"),
            Self::Circle { ids } => {
                write!(f, "they wait for each other: `{}`", ids.join("`, `"))
            }
        }
    }
}

impl Why {
    /// Stable name for texts and reports.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Gone => "mod.gone",
            Self::Twice => "mod.twice",
            Self::OtherGame => "mod.other_game",
            Self::Api { .. } => "mod.api",
            Self::Needs { .. } => "mod.needs",
            Self::Version { .. } => "mod.version",
            Self::Off { .. } => "mod.off",
            Self::Conflict { .. } => "mod.conflict",
            Self::Circle { .. } => "mod.circle",
        }
    }
}

/// Which mods are loaded.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Resolution {
    /// Their ids, the first is loaded first.
    pub order: Vec<String>,
    /// The others that were wanted, with everything that speaks against each.
    pub off: BTreeMap<String, Vec<Why>>,
}

impl Resolution {
    fn refuse(&mut self, id: &str, why: Why) {
        let all = self.off.entry(id.to_owned()).or_default();
        if !all.contains(&why) {
            all.push(why);
        }
    }
}

/// Finds an order for the mods that the player `wanted`, in the order of the player as far as the
/// mods have no wishes themselves. The same always gives the same.
pub fn resolve(there: &[Manifest], wanted: &[String], game: Id) -> Resolution {
    let mut result = Resolution::default();
    let mut by_id: BTreeMap<&str, &Manifest> = BTreeMap::new();
    let chosen: BTreeSet<&str> = wanted.iter().map(String::as_str).collect();
    for one in there.iter().filter(|one| chosen.contains(&*one.id)) {
        if by_id.insert(&one.id, one).is_some() {
            result.refuse(&one.id, Why::Twice);
        }
    }
    for id in chosen.iter().filter(|id| !by_id.contains_key(*id)) {
        result.refuse(id, Why::Gone);
    }
    for one in by_id.values() {
        check(one, &by_id, game, &mut result);
    }
    close_dependants(&by_id, &mut result);
    // One that is off anyway is in nobody's way.
    let live = by_id
        .values()
        .filter(|one| !result.off.contains_key(&one.id));
    let live: Vec<&Manifest> = live.copied().collect();
    for one in &live {
        check_conflicts(one, &live, &mut result);
    }
    close_dependants(&by_id, &mut result);

    loop {
        // In the order of the player, so a smaller number goes first where nothing else is said.
        let mut seen = BTreeSet::new();
        let live = wanted.iter().map(String::as_str);
        let live = live.filter(|id| !result.off.contains_key(*id) && seen.insert(*id));
        let live: Vec<&str> = live.collect();
        let circle = match sort(&live, &by_id) {
            Ok(order) => {
                result.order = order;
                return result;
            }
            Err(circle) => circle,
        };
        for id in &circle {
            let ids = circle.clone();
            result.refuse(id, Why::Circle { ids });
        }
        close_dependants(&by_id, &mut result);
    }
}

fn check(one: &Manifest, by_id: &BTreeMap<&str, &Manifest>, game: Id, result: &mut Resolution) {
    // It is a version, a test says so.
    let fits = |wants: &VersionReq| Version::parse(API).is_ok_and(|api| wants.matches(&api));
    if !fits(&one.rowl_api) {
        let wants = one.rowl_api.to_string();
        result.refuse(&one.id, Why::Api { wants });
    }
    if one.game.is_some_and(|own| own != game) {
        result.refuse(&one.id, Why::OtherGame);
    }
    for need in &one.depends {
        let (id, wants) = (need.id.clone(), need.version.to_string());
        match by_id.get(&*need.id) {
            None if need.optional => {}
            None => result.refuse(&one.id, Why::Needs { id, wants }),
            Some(other) if !need.version.matches(&other.version) => {
                let found = other.version.to_string();
                result.refuse(&one.id, Why::Version { id, wants, found });
            }
            Some(_) => {}
        }
    }
}

fn check_conflicts(one: &Manifest, live: &[&Manifest], result: &mut Resolution) {
    for need in one.conflicts.iter().filter(|need| need.id != one.id) {
        if let Some(other) = live.iter().find(|other| other.id == need.id)
            && need.version.matches(&other.version)
        {
            let (id, own) = (other.id.clone(), one.id.clone());
            result.refuse(&one.id, Why::Conflict { id });
            result.refuse(&other.id, Why::Conflict { id: own });
        }
    }
}

/// What needs a mod that is off is off as well, and so on.
fn close_dependants(by_id: &BTreeMap<&str, &Manifest>, result: &mut Resolution) {
    let mut above: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for one in by_id.values() {
        for need in one.depends.iter().filter(|need| !need.optional) {
            above.entry(&need.id).or_default().push(&one.id);
        }
    }
    let mut closed: Vec<String> = result.off.keys().cloned().collect();
    while let Some(id) = closed.pop() {
        // One that is not there has been told of.
        if !by_id.contains_key(&*id) {
            continue;
        }
        for other in above.get(&*id).into_iter().flatten() {
            if !result.off.contains_key(*other) {
                closed.push((*other).to_owned());
            }
            result.refuse(other, Why::Off { id: id.clone() });
        }
    }
}

/// An order, or those that stand in the way of one.
fn sort(live: &[&str], by_id: &BTreeMap<&str, &Manifest>) -> Result<Vec<String>, Vec<String>> {
    let rank: BTreeMap<&str, usize> = live.iter().zip(0..).map(|(id, at)| (*id, at)).collect();
    let mut later: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); live.len()];
    let mut open = vec![0_usize; live.len()];
    let mut add = |first: &str, then: &str| {
        if let (Some(&first), Some(&then)) = (rank.get(first), rank.get(then))
            && first != then
            && later[first].insert(then)
        {
            open[then] += 1;
        }
    };
    for one in live.iter().filter_map(|id| by_id.get(id)) {
        let first = one.depends.iter().map(|need| &need.id);
        for other in first.chain(&one.load_after) {
            add(other, &one.id);
        }
        for other in &one.load_before {
            add(&one.id, other);
        }
    }
    let mut ready: BTreeSet<usize> = (0..live.len()).filter(|at| open[*at] == 0).collect();
    let mut left: BTreeSet<usize> = (0..live.len()).collect();
    let mut order = Vec::new();
    while let Some(at) = ready.pop_first() {
        order.push(live[at].to_owned());
        left.remove(&at);
        for &next in &later[at] {
            open[next] -= 1;
            if open[next] == 0 {
                ready.insert(next);
            }
        }
    }
    if left.is_empty() {
        return Ok(order);
    }
    // Those that only wait for others in a circle are not in it themselves.
    loop {
        let waits = left.iter().find(|at| later[**at].is_disjoint(&left));
        let Some(&at) = waits else {
            break;
        };
        left.remove(&at);
    }
    Err(left.into_iter().map(|at| live[at].to_owned()).collect())
}

/// Something that several mods change.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Overlap {
    /// What it is, as the mods were asked for it.
    pub what: String,
    /// The mod that is seen.
    pub winner: String,
    /// Those below it, the first loaded one first.
    pub hidden: Vec<String>,
    /// The winner knows all the others, so it is meant to be like that.
    pub meant: bool,
}

/// What more than one of the mods changes. `order` as they are loaded, each with the names of what
/// it brings.
pub fn overlaps(order: &[(&Manifest, BTreeSet<String>)]) -> Vec<Overlap> {
    let mut by_name: BTreeMap<&str, Vec<&Manifest>> = BTreeMap::new();
    for (one, brings) in order {
        for name in brings {
            by_name.entry(name).or_default().push(one);
        }
    }
    let shared = by_name.into_iter().filter_map(|(what, mut mods)| {
        let winner = mods.pop().filter(|_| !mods.is_empty())?;
        let knows = |other: &&Manifest| {
            winner.load_after.contains(&other.id)
                || winner.depends.iter().any(|need| need.id == other.id)
                || other.load_before.contains(&winner.id)
        };
        Some(Overlap {
            what: what.to_owned(),
            winner: winner.id.clone(),
            meant: mods.iter().all(knows),
            hidden: mods.iter().map(|one| one.id.clone()).collect(),
        })
    });
    shared.collect()
}
