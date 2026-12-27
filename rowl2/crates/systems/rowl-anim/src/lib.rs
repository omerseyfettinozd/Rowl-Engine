//! Changes component fields over time.
//!
//! Everything here is a function of the time that went by, so the same moment always looks the
//! same. The scene itself, and with it every save, only knows where things come to rest.
#![deny(unsafe_code)]

mod curve;
mod flipbook;
mod module;
mod particles;
mod shake;
mod track;

pub use curve::Curve;
pub use flipbook::{Blink, Flipbook};
pub use module::AnimModule;
pub use particles::{Kind, Particles, Reach, Shape, Space, Speck};
pub use shake::Shake;
pub use track::{Animation, Channel, Key, Pose, Repeat, Track};

mod motions;
pub use motions::{
    CameraMove, Change, Direction, Effect, Flash, Glide, Motions, Part, Role, Tint, Video, Vignette,
};
