//! Projects that several people work on (K29): everybody has a copy, sends what they did to a
//! common place and takes what the others did. Under it is an ordinary git repository, so that
//! those who know git can use it, and nobody else has to know.
#![deny(unsafe_code)]

mod error;
mod merge;
mod place;
mod tree;
mod wire;

pub use error::ShareError;
pub use merge::{Answer, Answers, Conflict};
pub use place::{Exchange, Journey, Shared, Taken, Told, address_of, get};
pub use rowl_online::Login;
