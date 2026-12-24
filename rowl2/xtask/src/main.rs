//! Command-line entry point for the workspace `xtask` binary.
//!
//! `check-layers` reads `layers.toml` and Cargo metadata at the workspace
//! root and reports any crate-layering violations. `check-api` looks for types of
//! owned libraries in the public API of their owner. `bindings` writes the C# side of the
//! bridge, and `bindings --check` tells whether that has been done. `notices <file>` writes down the
//! licenses of what is inside of a game.

#![deny(unsafe_code)]

mod api;
mod bindings;
mod editor;
mod layers;
mod notices;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args == ["check-api"] {
        return match api::run() {
            Ok((lines, count)) if lines.is_empty() => {
                println!("check-api: ok ({count} crates)");
                ExitCode::from(0)
            }
            Ok((lines, _)) => {
                println!("{}", lines.join("\n"));
                ExitCode::from(1)
            }
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::from(2)
            }
        };
    }
    if args == ["bindings"] || args == ["bindings", "--check"] {
        let write = args.len() == 1;
        return match bindings::run(write) {
            Ok(true) => {
                println!("bindings: ok");
                ExitCode::from(0)
            }
            Ok(false) if write => {
                println!("bindings: written");
                ExitCode::from(0)
            }
            Ok(false) => {
                eprintln!("bindings: old; run `cargo xtask bindings`");
                ExitCode::from(1)
            }
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::from(2)
            }
        };
    }
    if let [name, file] = &args[..]
        && name == "notices"
    {
        return match notices::run(file.as_ref()) {
            Ok(count) => {
                println!("notices: ok ({count} packages)");
                ExitCode::from(0)
            }
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::from(2)
            }
        };
    }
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
