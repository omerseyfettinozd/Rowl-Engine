//! A file that makes the newest version out of the older ones that players have.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use rowl_game::Files;
use rowl_platform::FileSource;
use rowl_util::Id;
use rowl_vfs::{Package, SigningKey, Trust, write_update};
use zip::{CompressionMethod, ZipArchive};

use crate::GoesOn;
use crate::export::{ExportError, GAME};

/// The end of the name of such a file.
pub const UPDATE: &str = "rowlupdate";

/// Where the game is inside of a game that was made for players: nothing in there is compressed
/// twice, so it can be read in its place.
fn inside(path: &Path, file: &File) -> Option<FileSource> {
    let len = file.metadata().ok()?.len();
    let part = |start, len| Some(FileSource::part(file.try_clone().ok()?, start, len));
    let end = path.extension().unwrap_or_default();
    if end.eq_ignore_ascii_case("rowlpkg") {
        return part(0, len);
    }
    let mut zip = ZipArchive::new(BufReader::new(file.try_clone().ok()?)).ok()?;
    let index = (0..zip.len()).find(|index| {
        let entry = zip.by_index_raw(*index);
        entry.is_ok_and(|entry| {
            let name = entry.name().map(|name| name.into_owned());
            name.is_ok_and(|name| name.rsplit('/').next() == Some(GAME))
                && entry.compression() == CompressionMethod::Stored
                && !entry.encrypted()
        })
    })?;
    let entry = zip.by_index_raw(index).ok()?;
    part(entry.data_start()?, entry.size())
}

/// Every other version of the game that lies in the folder, whatever system it is for.
fn older(folder: &Path, id: Id, new: &Package, trust: &Trust) -> Vec<Package> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut paths: Vec<PathBuf> = files
        .map(|file| file.path())
        .filter(|path| path.is_file())
        .collect();
    // The same folder gives the same file.
    paths.sort();
    let mut found: Vec<Package> = Vec::new();
    for path in paths {
        let Ok(file) = File::open(&path) else {
            continue;
        };
        let open = || Package::open(inside(&path, &file)?, trust).ok();
        let same = || Files::package(inside(&path, &file)?).ok()?.project().ok();
        let Some(package) = open().filter(|_| same().is_some_and(|other| other.id == id)) else {
            continue;
        };
        // One that lies there for three systems is the same one three times.
        let known = package.is_same(new) || found.iter().any(|other| other.is_same(&package));
        if !known {
            found.push(package);
        }
    }
    found
}

/// Writes what players of any version in the folder need for the new one.
pub(crate) fn refresh(
    game: File,
    id: Id,
    key: &SigningKey,
    folder: &Path,
    file: File,
    goes_on: GoesOn<'_>,
) -> Result<File, ExportError> {
    let failed = |error: rowl_vfs::PackageError| std::io::Error::other(error);
    let trust = Trust::Keys(vec![key.verifying_key()]);
    let len = game.metadata()?.len();
    let new = Package::open(FileSource::part(game, 0, len), &trust).map_err(failed)?;
    let older = older(folder, id, &new, &trust);
    if older.is_empty() {
        return Err(ExportError::NoOlder);
    }
    let mut out = Stops {
        out: BufWriter::new(file),
        goes_on,
    };
    let older: Vec<_> = older.iter().map(Package::entries).collect();
    let written = write_update(&new, &older, &mut out);
    if !goes_on() {
        return Err(ExportError::Stopped);
    }
    written.map_err(failed)?;
    Ok(out
        .out
        .into_inner()
        .map_err(std::io::IntoInnerError::into_error)?)
}

/// Takes no more once somebody does not want to wait.
struct Stops<'a> {
    out: BufWriter<File>,
    goes_on: GoesOn<'a>,
}

impl Write for Stops<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if !(self.goes_on)() {
            return Err(std::io::Error::other("stopped"));
        }
        self.out.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.out.flush()
    }
}
