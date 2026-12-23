//! Plays a game in a window. The apps for each system open it with their own start.
#![deny(unsafe_code)]

mod play;
mod talk;
mod window;

pub use play::{Blip, Play, Setup};
pub use talk::{Spot, Talk};
pub use window::{Player, compose};
