//! Portable windows, input and file access for Rowl.

#![deny(unsafe_code)]

#[cfg(target_os = "android")]
pub mod android;
mod dir_storage;
pub mod folders;
pub mod input;
mod memory_storage;
/// Programs in the menu of a computer.
pub mod menu;
#[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
mod pad;
mod path;
mod random_read;
pub mod reader;
mod sink;
mod storage;
mod time;
pub mod window;

pub use dir_storage::DirStorage;
pub use memory_storage::MemoryStorage;
pub use path::{PathError, RelPath};
pub use random_read::{FileSource, RandomRead};
pub use sink::{AchievementSink, MemorySink};
pub use storage::{Claim, Entry, FileError, FileErrorKind, Storage};
pub use time::{file_time, local_time};
