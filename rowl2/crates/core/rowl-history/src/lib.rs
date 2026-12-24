//! Every change of a project, kept in the project itself (`.rowl/history/`), so that it can be
//! taken back at any time, also after the editor was closed.
//!
//! The first change writes all texts of the project into one file, the base. From then on only
//! pieces that changed are appended to a journal, before the files themselves are written. So the
//! texts at any moment are known: those of now without what came later. Pictures and sounds are
//! only kept when they leave the project.
#![deny(unsafe_code)]

mod change;
mod history;
mod store;

pub use history::{Act, Found, History, HistoryError, Kind, Moment, Past, Texts, Turned, Writes};
