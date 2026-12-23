//! Scene, object and component model; the only owner of bevy_ecs.
#![deny(unsafe_code)]

mod commands;
mod dynamic;
mod error;
mod query;
mod row;
mod scene;

pub use commands::{Commands, Target};
pub use error::SceneError;
pub use query::{ObjectRef, PreparedQuery, QuerySpec};
#[doc(hidden)]
pub use row::CellRef;
pub use row::ReadField;
pub use scene::{ComponentMut, ComponentRef, EntityId, Scene};
