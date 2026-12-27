//! Draws frame data with wgpu.
//!
//! Colours are mixed as the values images are stored in (sRGB), like browsers and paint programs
//! do, so a half transparent layer looks as it did where it was painted.
#![deny(unsafe_code)]

mod choice;
mod error;
mod filter;
mod gpu;
mod images;
mod mesh;
mod module;
mod painter;
mod picture;
mod screen;
mod texture;
mod view;

pub use choice::GpuWish;
pub use error::RenderError;
pub use gpu::Gpu;
pub use images::Images;
pub use module::RenderModule;
pub use painter::{Painted, Painter, Shown};
pub use picture::{Picture, Reading, png};
pub use screen::{Screen, ScreenWindow};
pub use view::{Camera, Fit, SceneView, Sprite, fit};
