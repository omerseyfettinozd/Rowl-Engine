//! A running game and its picture, with a window or without. The player and the editor show the same.
#![deny(unsafe_code)]

mod aloud;
mod bag;
mod cast;
mod chat;
mod extras;
mod fonts;
mod goals;
mod history;
mod keys;
mod menus;
mod mods;
mod motion;
mod panel;
mod play;
mod player;
mod proof;
mod rich;
mod screen;
mod settings;
mod shot;
mod slots;
mod spots;
mod surface;
mod talk;
mod words;

pub use fonts::Fonts;
pub use menus::{Menus, SCREEN_PARTS, STYLE_PARTS, Wish, preview, ready_screens};
pub use motion::{Motion, Placed};
pub use play::{Blip, Play, Setup, Start, component_types};
pub use player::{Player, Reopen};
pub use proof::{Mistake, TextProblem, proofread, proofread_play};
pub use screen::{Area, ScreenPart, ScreenView};
pub use settings::Settings;
pub use shot::{Shot, Studio, compose, keep_before, overlay, small_picture};
pub use surface::{Canvas, Frame, Sheet, Surface};
pub use talk::{Pace, Spot, Talk};
pub use words::{languages, own_words};
