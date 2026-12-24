//! Rust side of the editor: everything that an author can do to a project and ask about it.
#![deny(unsafe_code)]

mod ask;
mod assets;
mod cast;
mod check;
mod code;
mod command;
mod ear;
mod editor;
mod error;
mod find;
mod json_edit;
mod links;
mod model;
mod past;
mod playing;
mod translate;
mod variables;
mod work;

pub use ask::Ask;
pub use command::{Command, NewComponent, Whole};
pub use ear::{Ear, Hear};
pub use editor::{Editor, ScreenLook, ScreenShot, StyleLook, Trial, View};
pub use error::EditError;
pub use playing::{Hand, PlayInput, PlayOrder, PlayStart, Playing, Which};
pub use translate::Translation;
