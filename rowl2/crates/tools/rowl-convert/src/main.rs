//! `rowl-convert <old project folder> <new folder>`
#![deny(unsafe_code)]

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [source, target] = paths.as_slice() else {
        // Nothing is left to do when even the message cannot be written.
        let _ = writeln!(
            io::stderr(),
            "usage: rowl-convert <old project folder> <new folder>"
        );
        return ExitCode::from(2);
    };
    match rowl_convert::convert_folder(source, target) {
        Ok(report) => {
            let mut out = io::stdout().lock();
            for line in report {
                if writeln!(out, "{line}").is_err() {
                    break;
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "error: {error}");
            ExitCode::FAILURE
        }
    }
}
