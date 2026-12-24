//! Installs a game for Windows, and takes it away again.
#![deny(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// Everything is only used on Windows, but tried everywhere.
#![cfg_attr(not(windows), allow(dead_code))]

mod bundle;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod talk;

use std::process::ExitCode;

#[cfg(windows)]
fn main() -> ExitCode {
    talk::main()
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("this is a program for Windows");
    ExitCode::FAILURE
}
