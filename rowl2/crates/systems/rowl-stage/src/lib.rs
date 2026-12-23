//! A running game and its picture, without a window. The player and the editor show the same.
#![deny(unsafe_code)]

mod play;
mod settings;
mod shot;
mod talk;

pub use play::{Blip, Play, Setup, component_types};
pub use settings::Settings;
pub use shot::{Shot, Studio, compose};
pub use talk::{Pace, Spot, Talk};
