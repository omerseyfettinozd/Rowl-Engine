//! `rowl-release <folder of the editor> <folder for the files> …`; see `release.sh`.
#![deny(unsafe_code)]

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use rowl_release::{Order, release};

const HELP: &str = "rowl-release <folder of the editor> <folder for the files>
  --version <version> --program <file of the editor> --start <rowl-start> --name <name>
  --key <file>        signs the editor; made if it is not there. Keep it, and keep it secret
  [--setup <file>]    rowl-setup.exe, for Windows
  [--older <file>]…   whole updates to older versions, for a small one";

fn order(mut args: impl Iterator<Item = OsString>) -> Option<Order> {
    let mut folders = Vec::new();
    let mut older = Vec::new();
    let (mut version, mut program, mut start) = (None, None, None);
    let (mut name, mut key, mut setup) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--version") => version = args.next()?.into_string().ok(),
            Some("--program") => program = args.next()?.into_string().ok(),
            Some("--name") => name = args.next()?.into_string().ok(),
            Some("--start") => start = Some(args.next()?.into()),
            Some("--key") => key = Some(args.next()?.into()),
            Some("--setup") => setup = Some(args.next()?.into()),
            Some("--older") => older.push(args.next()?.into()),
            Some(other) if other.starts_with("--") => return None,
            _ => folders.push(arg.into()),
        }
    }
    let [editor, out] = folders.try_into().ok()?;
    Some(Order {
        editor,
        version: version?,
        program: program?,
        start: start?,
        setup,
        name: name?,
        older,
        key: key?,
        out,
    })
}

fn main() -> ExitCode {
    let mut out = io::stderr();
    let Some(order) = order(std::env::args_os().skip(1)) else {
        let _ = writeln!(out, "{HELP}");
        return ExitCode::from(2);
    };
    match release(&order) {
        Ok(files) => {
            for file in files {
                let size = std::fs::metadata(&file).map_or(0, |about| about.len());
                let _ = writeln!(out, "{} KB  {}", size / 1024, file.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            let _ = writeln!(out, "error: {error}");
            ExitCode::FAILURE
        }
    }
}
