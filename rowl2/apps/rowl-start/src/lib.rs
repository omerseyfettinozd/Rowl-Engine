//! An editor in two places. One is used, and the other gets the next version; that one is only
//! kept if it gets as far as its window.
//!
//! ```text
//! rowl            this program
//! a/ and b/       an editor each, with `release.json` and `rowl-release`: its signed index
//! slots.json      which one is used
//! slots.lock, a.lock, b.lock
//! ```
#![deny(unsafe_code)]

mod slots;
mod start;
mod update;

pub use slots::{Home, Release, Slot, State};
pub use start::{Outcome, start};
pub use update::{NoUpdate, install, renew};

/// The environment variable that tells an editor the path of this program, for updates.
pub const START: &str = "ROWL_START";
/// The one that tells an editor on trial the file to make once its window is there.
pub const GOOD: &str = "ROWL_START_GOOD";
/// The one that tells an editor the version that did not work, so that it is used again.
pub const FAILED: &str = "ROWL_START_FAILED";
