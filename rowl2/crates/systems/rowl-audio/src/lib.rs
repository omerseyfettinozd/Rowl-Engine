//! Audio output, mixer and decoders.
#![deny(unsafe_code)]

mod audio;
mod decode;
mod desk;
mod mixer;
mod module;
mod opus;
mod order;
mod output;
mod resample;

pub use audio::{Audio, Silence, Speaker};
pub use desk::{Playhead, Read};
pub use module::{AudioModule, Mouth};
pub use order::{Bed, Change, Channel, Filter, Music, Order, Sound};
pub use output::Speakers;

#[cfg(test)]
mod tests;
