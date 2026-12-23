//! Portable file access for Rowl.

#![deny(unsafe_code)]

mod dir_storage;
mod path;
mod storage;

pub use dir_storage::DirStorage;
pub use path::{PathError, RelPath};
pub use storage::{Entry, FileError, FileErrorKind, Storage};
