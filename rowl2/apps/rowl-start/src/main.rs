//! Starts the editor.
#![deny(unsafe_code)]
// The editor has its own window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rowl_start::{Home, renew, start};
use serde_json::json;

const HELP: &str = "rowl [project folder]
rowl --update <file.rowlupdate>

  --update  gets a new version ready for the next start, and says in JSON what came of it";

/// Gets a new version ready, and says what came of it to whoever started this.
fn update(home: &Home, file: &Path) -> ExitCode {
    let (said, code) = match renew(home, file) {
        Ok(Some(release)) => (json!({"version": release.version}), ExitCode::SUCCESS),
        Ok(None) => (json!({"version": null}), ExitCode::SUCCESS),
        Err(error) => (
            json!({"error": error.code(), "text": error.to_string()}),
            ExitCode::FAILURE,
        ),
    };
    let _ = writeln!(io::stdout(), "{said}");
    code
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let own = match std::env::current_exe() {
        Ok(own) => own,
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error}");
            return ExitCode::FAILURE;
        }
    };
    let home = Home::new(own.parent().map_or_else(PathBuf::new, Path::to_owned));
    match &args[..] {
        [name, file] if name == "--update" => return update(&home, Path::new(file)),
        [name, ..] if name == "--update" || name == "--help" => {
            let _ = writeln!(io::stderr(), "{HELP}");
            return ExitCode::from(2);
        }
        _ => {}
    }
    match start(&home, &own, &args) {
        Ok(outcome) if outcome.status.success() => ExitCode::SUCCESS,
        Ok(outcome) => {
            let code = outcome
                .status
                .code()
                .and_then(|code| u8::try_from(code).ok());
            code.map_or(ExitCode::FAILURE, ExitCode::from)
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "the editor cannot be started: {error}");
            ExitCode::FAILURE
        }
    }
}
