//! What mods say about themselves, and which of them go together (docs/design/mod-api.md).
//!
//! Nothing here reads files or runs anything.
#![deny(unsafe_code)]

mod manifest;
mod resolve;
mod saved;

pub use manifest::{MANIFEST, Manifest, Mistake, Need, Permission};
pub use resolve::{Overlap, Resolution, Why, overlaps, resolve};
pub use saved::{Change, Used, changes};

/// The version of everything a mod can rely on: scripts, files and their places. A smaller number
/// only adds to it, the first one takes something away.
pub const API: &str = "1.0.0";
