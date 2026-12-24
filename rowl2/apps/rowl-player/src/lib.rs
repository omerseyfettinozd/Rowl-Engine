//! Plays a game in a window. The apps for each system open it with their own start.
#![deny(unsafe_code)]

mod home;
mod record;
mod trial;
mod window;

pub use home::{device, saves};
pub use record::Records;
pub use trial::Trial;
pub use window::{Player, Reopen};
