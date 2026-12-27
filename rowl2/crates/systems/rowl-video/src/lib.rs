//! Videos as pictures that change with time: cutscenes, backgrounds, and characters with clear
//! places. The sound in the same file is for `rowl-audio`.
#![deny(unsafe_code)]

mod colors;
mod file;

#[cfg(all(feature = "av1", not(target_arch = "wasm32")))]
mod av1;
#[cfg(all(not(feature = "av1"), not(target_arch = "wasm32")))]
#[path = "none.rs"]
mod av1;
#[cfg(not(target_arch = "wasm32"))]
mod reel;
#[cfg(target_arch = "wasm32")]
#[path = "web.rs"]
mod reel;

pub use file::{Film, is_video};
pub use reel::Reel;

/// A picture of a video.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// Width and height.
    pub size: [u32; 2],
    /// Row by row from the top: red, green, blue, each multiplied by how solid it is, and that.
    pub rgba: Vec<u8>,
}
