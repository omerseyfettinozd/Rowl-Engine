//! Rust side of the editor: everything that an author can do to a project and ask about it.
#![deny(unsafe_code)]

mod ask;
mod assets;
mod cast;
mod check;
mod command;
mod editor;
mod error;
mod find;
mod json_edit;
mod links;
mod model;
mod work;

pub use ask::Ask;
pub use command::{Command, NewComponent, Whole};
pub use editor::{Editor, Trial, View};
pub use error::EditError;
