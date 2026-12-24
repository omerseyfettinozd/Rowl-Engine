use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

/// A store or a console that keeps the achievements of a player, too. The game itself always keeps
/// them, so nothing is lost where there is none.
pub trait AchievementSink: Send + Sync {
    /// What achievements call it in their `platform_ids`, such as `steam`.
    fn platform(&self) -> &str;

    /// Tells it that the player has the achievement with this name. This must not wait for
    /// anything: `true` says that the store has it for certain, after `false` the same is asked
    /// again later. It may come more than once.
    fn unlock(&self, name: &str) -> bool;
}

/// A store that is nowhere but in memory, for tests and for trying a game.
#[derive(Debug, Default)]
pub struct MemorySink {
    offline: AtomicBool,
    unlocked: Mutex<Vec<String>>,
}

impl MemorySink {
    /// Whether it cannot be reached.
    pub fn set_offline(&self, offline: bool) {
        self.offline.store(offline, Ordering::Relaxed);
    }

    /// What it was told, in that order.
    pub fn unlocked(&self) -> Vec<String> {
        let all = self.unlocked.lock();
        all.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl AchievementSink for MemorySink {
    fn platform(&self) -> &str {
        "memory"
    }

    fn unlock(&self, name: &str) -> bool {
        if self.offline.load(Ordering::Relaxed) {
            return false;
        }
        let all = self.unlocked.lock();
        all.unwrap_or_else(PoisonError::into_inner)
            .push(name.to_owned());
        true
    }
}
