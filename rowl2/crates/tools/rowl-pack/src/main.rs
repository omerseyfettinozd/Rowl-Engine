//! `rowl-pack <project folder> <game.rowlpkg> --key <file>`
#![deny(unsafe_code)]

use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use rowl_pack::{SigningKey, pack};
use rowl_platform::{DirStorage, Storage};

const HELP: &str = "rowl-pack <project folder> <game.rowlpkg> --key <file>

  --key <file>  the key that signs the game; made if it is not there. Keep it, and keep it secret:
                updates have to be signed with the same one.";

fn key(path: &Path) -> Result<SigningKey, Box<dyn Error>> {
    match fs::read(path) {
        Ok(bytes) => {
            let seed = bytes.try_into().map_err(|_| "the file is no key")?;
            return Ok(SigningKey::from_bytes(&seed));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|error| error.to_string())?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(&seed)?;
    Ok(SigningKey::from_bytes(&seed))
}

fn run(project: &Path, target: &Path, key_file: &Path) -> Result<String, Box<dyn Error>> {
    let key = key(key_file).map_err(|error| format!("{}: {error}", key_file.display()))?;
    let project: Arc<dyn Storage> = Arc::new(DirStorage::open(project)?);
    // A half written game must not take the place of the last good one.
    let half = target.with_extension("rowlpkg.part");
    let mut out = BufWriter::new(File::create(&half)?);
    let told = |path: &_| {
        let _ = writeln!(io::stderr(), "{path}");
    };
    let packed = match pack(&project, &key, &mut out, told) {
        Ok(packed) => packed,
        Err(error) => {
            let _ = fs::remove_file(&half);
            return Err(error.into());
        }
    };
    out.into_inner()?.sync_all()?;
    fs::rename(&half, target)?;
    let size = fs::metadata(target)?.len() / 1024;
    let (files, pictures, made) = (packed.files, packed.pictures, packed.made);
    Ok(format!(
        "{size} KB, {files} files, {pictures} pictures ({made} new)"
    ))
}

fn main() -> ExitCode {
    let mut key = None;
    let mut paths = Vec::new();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--key" {
            key = args.next().map(PathBuf::from);
        } else {
            paths.push(PathBuf::from(arg));
        }
    }
    let ([project, target], Some(key)) = (&paths[..], key) else {
        let _ = writeln!(io::stderr(), "{HELP}");
        return ExitCode::from(2);
    };
    let (text, code) = match run(project, target, &key) {
        Ok(text) => (text, ExitCode::SUCCESS),
        Err(error) => (format!("error: {error}"), ExitCode::FAILURE),
    };
    let _ = writeln!(io::stderr(), "{text}");
    code
}
