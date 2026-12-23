//! Plays a game in a window. The apps for each system open it with their own start.
#![deny(unsafe_code)]

mod play;
mod window;

pub use play::{Play, Setup};
pub use window::Player;
