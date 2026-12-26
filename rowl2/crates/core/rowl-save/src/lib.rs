//! Saves, profiles, rollback and redirects.
#![deny(unsafe_code)]

mod files;
mod module;
mod rollback;
mod signature;
mod time;

pub use files::{SaveError, SaveFiles, Slot, SlotContent};
pub use module::{
    NowPlaying, PlayerSettings, ReadLines, Replay, SaveModule, SaveSetup, SeenImages, Unlocked,
};
pub use rollback::{Moment, Rollback};
pub use signature::SaveKey;
