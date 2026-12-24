//! Headless bot that walks every story branch.
//!
//! [`explore`] finds everything a player can reach and the shortest way there. [`play`] walks
//! those ways in the real engine, saving and loading in every scene. [`report`] tells the result.
#![deny(unsafe_code)]

mod engine;
mod live;
mod project;
mod report;
mod search;

pub use engine::{EngineProblem, EngineResult, play, play_while};
pub use project::{Game, GameError, Mods};
pub use report::{Report, report};
pub use search::{Limits, Move, Walk, explore, explore_while};
