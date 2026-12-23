use std::collections::{BTreeMap, VecDeque};

use rowl_schema::{HistoryEntry, Playing, Position, RollbackStep, Save, Value};
use rowl_util::Id;

/// Everything about a running game that going back restores; the fields are those of [`Save`].
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs, reason = "see `Save`")]
pub struct Moment {
    pub position: Position,
    pub variables: BTreeMap<Id, Value>,
    pub state: BTreeMap<Id, BTreeMap<String, Value>>,
    pub audio: BTreeMap<String, Playing>,
    pub trail: Vec<Id>,
    pub history: Vec<HistoryEntry>,
}

impl Moment {
    /// The moment a save was made.
    pub fn of(save: &Save) -> Self {
        Self {
            position: save.position.clone(),
            variables: save.variables.clone(),
            state: save.state.clone(),
            audio: save.audio.clone(),
            trail: save.trail.clone(),
            history: save.history.clone(),
        }
    }

    /// Puts this moment into a save.
    pub fn store(self, save: &mut Save) {
        save.position = self.position;
        save.variables = self.variables;
        save.state = self.state;
        save.audio = self.audio;
        save.trail = self.trail;
        save.history = self.history;
    }

    fn undo(&mut self, step: &RollbackStep) {
        self.position = step.position.clone();
        for (id, old) in &step.variables {
            put(
                &mut self.variables,
                id,
                Some(old).filter(|old| **old != Value::Null),
            );
        }
        for (id, old) in &step.state {
            put(&mut self.state, id, Some(old).filter(|old| !old.is_empty()));
        }
        for (channel, old) in &step.audio {
            put(&mut self.audio, channel, old.as_ref());
        }
        shorten(&mut self.trail, step.trail_added);
        shorten(&mut self.history, step.history_added);
    }
}

fn put<K: Clone + Ord, V: Clone>(map: &mut BTreeMap<K, V>, key: &K, value: Option<&V>) {
    match value {
        Some(value) => map.insert(key.clone(), value.clone()),
        None => map.remove(key),
    };
}

fn shorten<T>(list: &mut Vec<T>, by: u32) {
    let by = usize::try_from(by).unwrap_or(usize::MAX);
    list.truncate(list.len().saturating_sub(by));
}

/// Number of entries at the end of `new` that are not from `old`, whose oldest may be gone.
///
/// Finds the longest start of `new` that `old` ends with, in linear time (Knuth-Morris-Pratt):
/// both lists can be long and full of repeats.
fn added<T: PartialEq>(old: &[T], new: &[T]) -> u32 {
    // For each start of `new`, the longest shorter start that it ends with.
    let mut shorter = vec![0; new.len()];
    let extend = |shorter: &[usize], mut kept: usize, next: &T| {
        while kept > 0 && new.get(kept) != Some(next) {
            kept = shorter[kept - 1];
        }
        kept + usize::from(new.get(kept) == Some(next))
    };
    for end in 1..new.len() {
        shorter[end] = extend(&shorter, shorter[end - 1], &new[end]);
    }
    let kept = old
        .iter()
        .fold(0, |kept, next| extend(&shorter, kept, next));
    u32::try_from(new.len() - kept).unwrap_or(u32::MAX)
}

/// The keys whose values are not the `same`, each with its old value.
fn changed<K: Clone + Ord, V: Clone>(
    old: &BTreeMap<K, V>,
    new: &BTreeMap<K, V>,
    same: impl Fn(&V, &V) -> bool,
) -> BTreeMap<K, Option<V>> {
    let differs = |(key, value): &(&K, &V)| !new.get(*key).is_some_and(|new| same(value, new));
    let older = old.iter().filter(differs);
    let older = older.map(|(key, value)| (key.clone(), Some(value.clone())));
    let added = new.keys().filter(|key| !old.contains_key(*key));
    older.chain(added.map(|key| (key.clone(), None))).collect()
}

fn or_empty<K: Ord, V>(map: BTreeMap<K, Option<V>>, empty: impl Fn() -> V) -> BTreeMap<K, V> {
    let filled = map.into_iter();
    filled
        .map(|(key, old)| (key, old.unwrap_or_else(&empty)))
        .collect()
}

/// The steps the player can go back. Each holds only what it changed.
#[derive(Clone, Debug)]
pub struct Rollback {
    limit: usize,
    steps: VecDeque<RollbackStep>,
}

impl Rollback {
    /// Continues from the steps of a save, or starts with none. `limit` is
    /// [`rowl_schema::Project::rollback_steps`]; the oldest steps beyond it are dropped.
    pub fn new(limit: u32, steps: Vec<RollbackStep>) -> Self {
        let mut rollback = Self {
            limit: usize::try_from(limit).unwrap_or(usize::MAX),
            steps: steps.into(),
        };
        rollback.trim();
        rollback
    }

    fn trim(&mut self) {
        let extra = self.steps.len().saturating_sub(self.limit);
        self.steps.drain(..extra);
    }

    /// Records the step from `before` to `after`. One that changed nothing is not a step.
    pub fn record(&mut self, before: &Moment, after: &Moment) {
        // The position in a track moves all the time; that alone is no change.
        let same_track = |old: &Playing, new: &Playing| {
            let there = Playing {
                position_s: new.position_s,
                ..old.clone()
            };
            there == *new
        };
        let step = RollbackStep {
            position: before.position.clone(),
            variables: or_empty(
                changed(&before.variables, &after.variables, PartialEq::eq),
                || Value::Null,
            ),
            state: or_empty(
                changed(&before.state, &after.state, PartialEq::eq),
                BTreeMap::new,
            ),
            audio: changed(&before.audio, &after.audio, same_track),
            trail_added: added(&before.trail, &after.trail),
            history_added: added(&before.history, &after.history),
            extra: BTreeMap::new(),
        };
        let nothing = RollbackStep {
            position: after.position.clone(),
            variables: BTreeMap::new(),
            state: BTreeMap::new(),
            audio: BTreeMap::new(),
            trail_added: 0,
            history_added: 0,
            extra: BTreeMap::new(),
        };
        if step != nothing {
            self.steps.push_back(step);
            self.trim();
        }
    }

    /// Goes back to the last moment whose position still exists, which `exists` tells: the
    /// story may have changed since the save. `false`, and no change, when there is none.
    ///
    /// Like after loading, enter effects must not run again, and variables go through
    /// [`rowl_schema::Variables::restore`].
    pub fn back(&mut self, now: &mut Moment, exists: impl Fn(&Position) -> bool) -> bool {
        let Some(target) = self.steps.iter().rposition(|step| exists(&step.position)) else {
            return false;
        };
        for step in self.steps.drain(target..).rev() {
            now.undo(&step);
        }
        true
    }

    /// Number of steps recorded.
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// Whether there is nothing to go back to.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The steps for [`Save::rollback`].
    pub fn to_steps(&self) -> Vec<RollbackStep> {
        self.steps.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::added;

    #[test]
    fn added_entries_agree_with_the_plain_search() {
        // All pairs of lists of up to 5 entries from {0, 1, 2}.
        let lists: Vec<Vec<u8>> = (0..=5_u32)
            .flat_map(|len| {
                (0..3_u32.pow(len)).map(move |n| {
                    let digit = |place| u8::try_from(n / 3_u32.pow(place) % 3).unwrap();
                    (0..len).map(digit).collect()
                })
            })
            .collect();
        for old in &lists {
            for new in &lists {
                let kept = (0..=new.len())
                    .rev()
                    .find(|kept| old.ends_with(&new[..*kept]));
                let plain = u32::try_from(new.len() - kept.unwrap()).unwrap();
                assert_eq!(added(old, new), plain, "{old:?} {new:?}");
            }
        }
    }
}
