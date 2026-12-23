//! Pictures as KTX2 files (ADR 0009): small in a package, a quarter of the memory on the graphics
//! card. A file has the picture and ever smaller copies of it, multiplied by alpha, as UASTC; this
//! is turned into the format that the graphics card of the player knows. Pictures as authors have them
//! are read here as well.
#![deny(unsafe_code)]

mod levels;
mod native;
mod pixels;
mod read;
#[cfg(feature = "encoder")]
mod write;

pub use levels::{Level, levels};
pub use pixels::pixels;
pub use read::{Reader, Target, is_ktx2};
#[cfg(feature = "encoder")]
pub use write::{Kind, WriteError, write};

/// Longest side of a picture; more is a mistake or an attack.
pub const MAX_SIDE: u32 = 16_384;

/// The size of the picture is in this note: that of the file is a multiple of four, as graphics
/// cards want it.
const SIZE_NOTE: &std::ffi::CStr = c"RowlSize";
