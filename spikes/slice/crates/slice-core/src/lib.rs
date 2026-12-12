//! Slice core (M1): project loading, ECS story runtime, conditions, Luau, saves, telemetry.
//!
//! The rest of the engine never sees `mlua` types: Luau lives only in [`script`].

pub mod components;
pub mod expr;
pub mod game;
pub mod json_edit;
pub mod project;
pub mod save;
pub mod script;
pub mod telemetry;

pub use game::{SliceGame, StateSnapshot};
pub use project::Project;
pub use save::LoadReport;
pub use slice_frame::{AssetSource, DirSource, Frame, Game, Input};
