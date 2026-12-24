//! Audio output, mixer and decoders.
#![deny(unsafe_code)]

mod audio;
mod decode;
mod desk;
mod meter;
mod mixer;
mod module;
mod opus;
mod order;
mod output;
mod resample;
mod wave;

pub use audio::{Audio, Silence, Speaker};
pub use desk::{Playhead, Read};
pub use meter::{Level, Levels};
pub use module::{AudioModule, Mouth};
pub use order::{Bed, Change, Channel, Duck, Filter, Music, Order, Sound};
pub use output::Speakers;
pub use wave::{Wave, wave};

#[cfg(test)]
mod tests;
