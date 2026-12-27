//! Frame data only: draw list, glyph list, accessibility tree.
//!
//! The systems that make a picture and the one that draws it do not know each other; they meet
//! here. Lengths are pixels of the project's own resolution, with the origin at the top left.
//! The renderer fits them to the window.
#![deny(unsafe_code)]

mod draw;
mod view;

pub use draw::{
    Blend, Color, DrawList, Filter, ImagePart, Quad, Rect, TextureId, Transform, color,
};
pub use view::Viewport;
