//! Shared identifiers and coded errors for Rowl.
#![deny(unsafe_code)]

mod error;
mod id;
mod short_id;
mod slug;
mod version;

/// Stable error codes, severities, and the coded-error trait.
pub use error::{Coded, ErrorCode, Severity};
/// Universally unique identifiers and their error type.
pub use id::{Id, IdError};
/// Compact identifier indexes and their table type.
pub use short_id::{IdTable, IdTableFull, ShortId};
/// Names for files.
pub use slug::slug;
/// Which of two versions is newer.
pub use version::version_order;
