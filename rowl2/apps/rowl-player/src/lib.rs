//! Plays a game in a window. The apps for each system open it with their own start.
#![deny(unsafe_code)]

mod home;
mod menu;
mod record;
mod report;
mod trial;
mod update;
mod watched;

pub use home::{device, saves};
pub use menu::{into_menu, name_for_systems, out_of_menu};
pub use record::Records;
pub use report::{Report, about};
pub use rowl_stage::{Player, Reopen};
pub use trial::Trial;
pub use update::{NoUpdate, is_update, renew, updates};
pub use watched::Watched;
