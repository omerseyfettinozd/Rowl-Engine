//! Command-line entry point for the workspace `xtask` binary.
//!
//! `check-layers` reads `layers.toml` and Cargo metadata at the workspace
//! root and reports any crate-layering violations.

#![deny(unsafe_code)]

mod layers;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match layers::run(&args) {
        Ok(layers::Outcome::Ok(count)) => {
            println!("check-layers: ok ({count} crates)");
            ExitCode::from(0)
        }
        Ok(layers::Outcome::Violations(lines)) => {
            for line in &lines {
                println!("{line}");
            }
            eprintln!("check-layers: {} violation(s)", lines.len());
            ExitCode::from(1)
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}
