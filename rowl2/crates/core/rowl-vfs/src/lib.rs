//! File, .rowlpkg and mod layers.
#![deny(unsafe_code)]

mod format;
mod package;
mod update;
mod vfs;
mod write;

/// Keys of package signers.
pub use ed25519_dalek::{SigningKey, VerifyingKey as PublicKey};
pub use package::{EntryInfo, Package, PackageError, Trust};
pub use update::{Update, write_update};
pub use vfs::{FileRef, LayerSource, Vfs, VfsError};
pub use write::{Content, WriteError, write_package};
