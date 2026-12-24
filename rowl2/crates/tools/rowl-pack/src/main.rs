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

use rowl_pack::{AuthorKey, Making, NewMod, Target, begin, export, pack, ready};
use rowl_platform::{DirStorage, Storage};

const HELP: &str = "rowl-pack <project folder> <game.rowlpkg> --key <file>

  --key <file>  the key that signs the game; made if it is not there. Keep it, and keep it secret:
                updates have to be signed with the same one.

rowl-pack <project folder> <folder> --key <file> --players <folder> --for <system>

  Makes a game that runs by itself and puts it into the folder.

  --players <folder>  the players that `players.sh` makes
  --for <system>      linux, windows, setup (for Windows), android, play (for Google Play), web,
                      update: for those who have one of the older versions in the folder,
                      or mod: what a project adds to its game

rowl-pack <project folder or .rowlpkg file> <folder> --mod <id> --name <name> [--author <name>]

  Begins a mod or an additional package of a game: a project in a new folder.

  --mod <id>          a name such as author.mod";

fn told(making: Making<'_>) {
    let _ = writeln!(io::stderr(), "{}", making.path);
}

fn run(options: &Options) -> Result<String, Box<dyn Error>> {
    if let Some(about) = &options.begins {
        begin(&options.paths[0], &options.paths[1], about)?;
        return Ok(options.paths[1].display().to_string());
    }
    let project: Arc<dyn Storage> = Arc::new(DirStorage::open(&options.paths[0])?);
    let target = &options.paths[1];
    if let Some((to, players)) = &options.to {
        ready(&project, *to, players)?;
    }
    // Only for a game that can be made: a new key is something to take care of.
    let place = options.key.as_ref().ok_or("there is no --key")?;
    let key = AuthorKey::open(place);
    let key = key.map_err(|error| format!("{}: {error}", place.display()))?;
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
    key: Option<PathBuf>,
    /// A mod that is not there yet.
    begins: Option<NewMod>,
    /// For whom, and where the players are.
    to: Option<(Target, PathBuf)>,
}

fn options(mut args: impl Iterator<Item = OsString>) -> Option<Options> {
    let (mut paths, mut key, mut players, mut to) = (Vec::new(), None, None, None);
    let (mut id, mut name, mut author) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--key") => key = Some(args.next()?.into()),
            Some("--players") => players = Some(args.next()?.into()),
            Some("--for") => to = Some(Target::named(args.next()?.to_str()?)?),
            Some("--mod") => id = Some(args.next()?.into_string().ok()?),
            Some("--name") => name = Some(args.next()?.into_string().ok()?),
            Some("--author") => author = Some(args.next()?.into_string().ok()?),
            _ => paths.push(arg.into()),
        }
    }
    let to = match (to, players) {
        (Some(to), Some(players)) => Some((to, players)),
        (None, None) => None,
        _ => return None,
    };
    let begins = id.map(|id| NewMod {
        name: name.unwrap_or_else(|| id.clone()),
        id,
        language: "en".to_owned(),
        author: author.unwrap_or_default(),
    });
    let is_whole = paths.len() == 2 && (key.is_some() || begins.is_some());
    is_whole.then_some(Options {
        paths,
        key,
        begins,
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
