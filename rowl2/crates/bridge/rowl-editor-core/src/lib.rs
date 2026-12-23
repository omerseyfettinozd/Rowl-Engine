//! Rust side of the editor: edit commands, undo, inspector data.
#![deny(unsafe_code)]

mod editor;
mod json_edit;

pub use editor::{EditError, Editor};
