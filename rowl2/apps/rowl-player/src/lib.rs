//! Plays a game in a window. The apps for each system open it with their own start.
#![deny(unsafe_code)]

mod home;
mod play;
mod shot;
mod talk;
mod trial;
mod window;

pub use home::{device, saves};
pub use play::{Blip, Play, Setup};
pub use shot::shot;
pub use talk::{Spot, Talk};
pub use trial::Trial;
pub use window::{Player, compose};
