//! Plays a game in a window. The apps for each system open it with their own start.
#![deny(unsafe_code)]

mod home;
mod record;
mod trial;

pub use home::{device, saves};
pub use record::Records;
pub use rowl_stage::{Player, Reopen};
pub use trial::Trial;
