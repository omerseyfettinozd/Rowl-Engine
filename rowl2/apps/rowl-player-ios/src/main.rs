//! iOS player: plays the game that lies beside the program as `game.rowlpkg`.
//!
//! It is only known that this fits together (`check-apple.sh`); nobody has run it on a phone yet.
#![deny(unsafe_code)]

#[cfg(target_os = "ios")]
mod start;

#[cfg(target_os = "ios")]
fn main() {
    start::main();
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("this is a program for iPhones and iPads");
}
