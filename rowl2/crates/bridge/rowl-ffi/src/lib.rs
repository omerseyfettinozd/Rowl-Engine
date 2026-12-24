//! Thin C ABI used by the editor.
//!
//! The contract (ADR 0003): every function gives a [`RowlStatus`]; the words to it come from
//! `rowl_last_error` on the same thread. Texts are UTF-8 with a length and are only borrowed for
//! the call. What is given back is written into memory of the caller; when that is too small,
//! `BufferTooSmall` comes back with the size that is needed, and nothing was changed. A handle is
//! a number, never an address, so a closed one is noticed. Every function may be called from any
//! thread; calls for one project wait for each other.
//!
//! After a panic every function answers `Panic` until `rowl_shutdown` has closed all projects.
#![deny(unsafe_code)]

mod abi;
mod activity;
mod bridge;
mod listeners;

pub use bridge::RowlStatus;
