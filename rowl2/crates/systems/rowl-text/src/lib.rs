//! Lays out text and markup with parley.
#![deny(unsafe_code)]

mod atlas;
mod layout;
mod markup;

pub use atlas::Show;
pub use layout::{Align, BadFont, DEFAULT_FONT, Look, TextBlock, Typesetter};
pub use markup::{MAX_MARKUP, Markup, Problem, Ruby, Style, Warning};
