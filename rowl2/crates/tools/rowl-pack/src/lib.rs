//! Packaging and export core: makes one signed file of a project, as players get it.
//!
//! Pictures become KTX2 files (ADR 0009), which graphics cards take as they are. They keep their
//! names, so nothing in the project changes. Making them takes seconds each, so they are kept in
//! `.rowl/cache` of the project.
#![deny(unsafe_code)]

mod apple;
mod bundle;
mod export;
mod icon;
mod key;
mod manifest;
mod modding;
mod names;
mod proto;
mod refresh;
mod sign;
mod web;
mod windows;

use std::fmt;
use std::io::{self, Write};
use std::sync::Arc;

pub use export::{ExportError, GAME, Target, export, ready};
pub use key::{AuthorKey, KeyError};
pub use modding::{BASE, Modding, NewMod, NotBegun, begin, is_mod};
pub use names::{app_id, file_name, is_app_id, version_number};
pub use refresh::UPDATE;
use rowl_basis::Kind;
use rowl_platform::{FileErrorKind, RelPath, Storage};
pub use rowl_vfs::SigningKey;
use rowl_vfs::{Content, LayerSource, Vfs, VfsError, WriteError, write_package};
pub use windows::{Installed, installer};

/// The largest file that fits in a package.
const MAX_FILE: u64 = 1 << 30;
/// A change here makes all pictures anew.
const CACHE: &str = "1";

/// Why no package was made.
#[derive(Debug)]
pub enum PackError {
    /// The project cannot be read.
    Files(VfsError),
    /// The package cannot be written.
    Write(WriteError),
    /// A picture is damaged; its path and why.
    Picture(RelPath, String),
    /// A mod does not know its game any more; why.
    Base(String),
    /// Somebody did not want to wait.
    Stopped,
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Files(error) => write!(f, "{error}"),
            Self::Write(error) => write!(f, "{error}"),
            Self::Picture(path, why) => write!(f, "`{path}` is no picture that can be read: {why}"),
            Self::Base(why) => write!(f, "`{BASE}` cannot be read: {why}"),
            Self::Stopped => write!(f, "stopped"),
        }
    }
}

impl std::error::Error for PackError {}

/// What a package holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Packed {
    /// All files.
    pub files: usize,
    /// The pictures among them.
    pub pictures: usize,
    /// Those pictures that had to be made now.
    pub made: usize,
}

/// A picture that takes a while.
#[derive(Clone, Copy, Debug)]
pub struct Making<'a> {
    /// Its file.
    pub path: &'a RelPath,
    /// How many pictures come before it.
    pub done: usize,
    /// How many pictures there are.
    pub all: usize,
}

/// Puts a mod into one file: what is not as in its game.
pub(crate) fn pack_mod(
    project: &Arc<dyn Storage>,
    modding: &Modding,
    key: &SigningKey,
    out: &mut impl Write,
    told: impl FnMut(Making<'_>),
    goes_on: GoesOn<'_>,
) -> Result<Packed, PackError> {
    let mut vfs = Vfs::new();
    vfs.push("project", LayerSource::Dir(Box::new(Arc::clone(project))));
    let names = modding.changed.iter().map(String::as_str);
    let names = names.chain([rowl_game::MANIFEST]);
    let paths = names.filter_map(|name| RelPath::new(name).ok()).collect();
    let own = |name: &str| modding.read(name);
    pack_these(project, &vfs, paths, &own, key, out, told, goes_on)
}

/// Asked again and again whether somebody still wants what is made.
pub type GoesOn<'a> = &'a dyn Fn() -> bool;

/// Puts a project into one file. `project` is its folder; `told` hears of each picture that takes a
/// while. Folders and files whose names begin with a dot stay out.
pub fn pack(
    project: &Arc<dyn Storage>,
    key: &SigningKey,
    out: &mut impl Write,
    told: impl FnMut(Making<'_>),
    goes_on: GoesOn<'_>,
) -> Result<Packed, PackError> {
    let mut vfs = Vfs::new();
    vfs.push("project", LayerSource::Dir(Box::new(Arc::clone(project))));
    let files = vfs.files().map_err(PackError::Files)?;
    let paths = files.into_iter().map(|file| file.path);
    // The page around a game in a browser is no part of the game.
    let is_page = |path: &RelPath| path.as_str().split('/').next() == Some(web::OWN);
    let hidden = |path: &RelPath| {
        is_page(path) || path.as_str().split('/').any(|part| part.starts_with('.'))
    };
    let paths = paths.filter(|path| !hidden(path)).collect();
    pack_these(project, &vfs, paths, &|_| None, key, out, told, goes_on)
}

/// Puts some files of a project into one file. `own` knows those that are not as they lie there.
#[allow(clippy::too_many_arguments, reason = "both callers are in this crate")]
fn pack_these(
    project: &Arc<dyn Storage>,
    vfs: &Vfs,
    paths: Vec<RelPath>,
    own: &dyn Fn(&str) -> Option<Vec<u8>>,
    key: &SigningKey,
    out: &mut impl Write,
    mut told: impl FnMut(Making<'_>),
    goes_on: GoesOn<'_>,
) -> Result<Packed, PackError> {
    let mut packed = Packed {
        files: paths.len(),
        ..Packed::default()
    };
    // Before anything is written, so that a damaged picture is told at once and by its name.
    packed.pictures = paths.iter().filter(|path| is_picture(path)).count();
    for (done, path) in paths.iter().filter(|path| is_picture(path)).enumerate() {
        if !goes_on() {
            return Err(PackError::Stopped);
        }
        let file = vfs.read(path, MAX_FILE).map_err(PackError::Files)?;
        let cached = cached(&file);
        match project.read(&cached, MAX_FILE) {
            Ok(made) if rowl_basis::Reader::open(&made).is_ok() => continue,
            Ok(_) => {}
            Err(error) if error.kind() == FileErrorKind::NotFound => {}
            Err(error) => return Err(io_error(error)),
        }
        let all = packed.pictures;
        told(Making { path, done, all });
        let made = picture(&file).map_err(|why| PackError::Picture(path.clone(), why))?;
        project.write(&cached, &made).map_err(io_error)?;
        packed.made += 1;
    }
    let written = write_package(out, key, paths, |path| {
        if !goes_on() {
            return Err(io::Error::other("stopped"));
        }
        if let Some(data) = own(path.as_str()) {
            return Ok(Content { data, zstd: None });
        }
        let mut data = vfs.read(path, MAX_FILE).map_err(io::Error::other)?;
        if is_picture(path) {
            data = project
                .read(&cached(&data), MAX_FILE)
                .map_err(io::Error::other)?;
        }
        Ok(Content { data, zstd: None })
    });
    if !goes_on() {
        return Err(PackError::Stopped);
    }
    written.map_err(PackError::Write)?;
    Ok(packed)
}

fn io_error(error: rowl_platform::FileError) -> PackError {
    PackError::Write(WriteError::Io(io::Error::other(error)))
}

fn is_picture(path: &RelPath) -> bool {
    let (path, ends) = (path.as_str(), [".png", ".jpg", ".jpeg", ".webp"]);
    let ends_with = |end: &str| {
        let start = path.len().checked_sub(end.len());
        start
            .and_then(|start| path.get(start..))
            .is_some_and(|last| last.eq_ignore_ascii_case(end))
    };
    // Those of mods lie below `mods/` and the name of the mod.
    let own = path
        .strip_prefix("mods/")
        .and_then(|path| path.split_once('/'));
    let own = own.map_or(path, |(_, path)| path);
    own.starts_with("assets/") && ends.into_iter().any(ends_with)
}

/// Where the picture made of this file is kept.
fn cached(file: &[u8]) -> RelPath {
    let name = format!(".rowl/cache/pictures/{CACHE}-{}.ktx2", blake3::hash(file));
    RelPath::new(&name).expect("letters, digits and dots")
}

fn picture(file: &[u8]) -> Result<Vec<u8>, String> {
    let (size, rgba) = rowl_basis::pixels(file)?;
    rowl_basis::write(size, &rgba, Kind::default()).map_err(|error| error.to_string())
}
