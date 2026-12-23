//! Draws frame data with wgpu.
//!
//! Colours are mixed as the values images are stored in (sRGB), like browsers and paint programs
//! do, so a half transparent layer looks as it did where it was painted.
#![deny(unsafe_code)]

mod error;
mod gpu;
mod mesh;
mod painter;
mod picture;
mod texture;

pub use error::RenderError;
pub use gpu::Gpu;
pub use painter::{Painted, Painter};
pub use picture::Picture;
