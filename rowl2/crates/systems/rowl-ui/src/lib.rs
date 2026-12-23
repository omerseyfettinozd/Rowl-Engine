//! In-game interface and themes.
//!
//! A screen of the author becomes a [`Sheet`]. With the values of the moment it gives a [`Page`]:
//! every part that is there now, where it is, and what can be pointed at. Nothing is drawn here,
//! and nothing here knows which screens there are.
#![deny(unsafe_code)]

mod focus;
mod layout;
mod page;
mod scroll;
mod sheet;
mod slide;

pub use focus::Way;
pub use page::{Action, Key, Page, Piece};
pub use scroll::Scroll;
pub use sheet::{Complaint, Kind, Sheet};

/// Values by name.
pub type Data = std::collections::BTreeMap<String, rowl_schema::Value>;
