//! `rowl-pack <project folder> <game.rowlpkg> --key <file>`
//! `rowl-pack <project folder> <folder> --key <file> --players <folder> --for linux`
#![deny(unsafe_code)]

use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use rowl_pack::{AuthorKey, Making, Target, export, pack, ready};
use rowl_platform::{DirStorage, Storage};

const HELP: &str = "rowl-pack <project folder> <game.rowlpkg> --key <file>

  --key <file>  the key that signs the game; made if it is not there. Keep it, and keep it secret:
                updates have to be signed with the same one.

rowl-pack <project folder> <folder> --key <file> --players <folder> --for <system>

  Makes a game that runs by itself and puts it into the folder.

  --players <folder>  the players that `players.sh` makes
  --for <system>      linux, windows, setup (for Windows), android, play (for Google Play), web,
                      or update: for those who have one of the older versions in the folder";

fn told(making: Making<'_>) {
    let _ = writeln!(io::stderr(), "{}", making.path);
}

fn run(options: &Options) -> Result<String, Box<dyn Error>> {
    let project: Arc<dyn Storage> = Arc::new(DirStorage::open(&options.paths[0])?);
    let target = &options.paths[1];
    if let Some((to, players)) = &options.to {
        ready(&project, *to, players)?;
    }
    // Only for a game that can be made: a new key is something to take care of.
    let key = AuthorKey::open(&options.key);
    let key = key.map_err(|error| format!("{}: {error}", options.key.display()))?;
    if let Some((to, players)) = &options.to {
        let game = export(&project, *to, players, &key, target, told, &|| true)?;
        return Ok(game.display().to_string());
    }
    // A half written game must not take the place of the last good one.
    let half = target.with_extension("rowlpkg.part");
    let mut out = BufWriter::new(File::create(&half)?);
    let packed = match pack(&project, &key.package(), &mut out, told, &|| true) {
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

struct Options {
    paths: Vec<PathBuf>,
    key: PathBuf,
    /// For whom, and where the players are.
    to: Option<(Target, PathBuf)>,
}

fn options(mut args: impl Iterator<Item = OsString>) -> Option<Options> {
    let (mut paths, mut key, mut players, mut to) = (Vec::new(), None, None, None);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--key") => key = Some(args.next()?.into()),
            Some("--players") => players = Some(args.next()?.into()),
            Some("--for") => to = Some(Target::named(args.next()?.to_str()?)?),
            _ => paths.push(arg.into()),
        }
    }
    let to = match (to, players) {
        (Some(to), Some(players)) => Some((to, players)),
        (None, None) => None,
        _ => return None,
    };
    (paths.len() == 2).then_some(Options {
        paths,
        key: key?,
        to,
    })
}

fn main() -> ExitCode {
    let Some(options) = options(std::env::args_os().skip(1)) else {
        let _ = writeln!(io::stderr(), "{HELP}");
        return ExitCode::from(2);
    };
    let (text, code) = match run(&options) {
        Ok(text) => (text, ExitCode::SUCCESS),
        Err(error) => (format!("error: {error}"), ExitCode::FAILURE),
    };
    let _ = writeln!(io::stderr(), "{text}");
    code
}
