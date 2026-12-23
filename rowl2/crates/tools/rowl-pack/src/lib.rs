//! Packaging and export core: makes one signed file of a project, as players get it.
//!
//! Pictures become KTX2 files (ADR 0009), which graphics cards take as they are. They keep their
//! names, so nothing in the project changes. Making them takes seconds each, so they are kept in
//! `.rowl/cache` of the project.
#![deny(unsafe_code)]

use std::fmt;
use std::io::{self, Write};
use std::sync::Arc;

use rowl_basis::Kind;
use rowl_platform::{FileErrorKind, RelPath, Storage};
pub use rowl_vfs::SigningKey;
use rowl_vfs::{Content, LayerSource, Vfs, VfsError, WriteError, write_package};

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
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Files(error) => write!(f, "{error}"),
            Self::Write(error) => write!(f, "{error}"),
            Self::Picture(path, why) => write!(f, "`{path}` is no picture that can be read: {why}"),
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

/// Puts a project into one file. `project` is its folder; `told` hears the name of each picture
/// that takes a while. Folders and files whose names begin with a dot stay out.
pub fn pack(
    project: &Arc<dyn Storage>,
    key: &SigningKey,
    out: &mut impl Write,
    mut told: impl FnMut(&RelPath),
) -> Result<Packed, PackError> {
    let mut vfs = Vfs::new();
    vfs.push("project", LayerSource::Dir(Box::new(Arc::clone(project))));
    let files = vfs.files().map_err(PackError::Files)?;
    let paths = files.into_iter().map(|file| file.path);
    let hidden = |path: &RelPath| path.as_str().split('/').any(|part| part.starts_with('.'));
    let paths: Vec<_> = paths.filter(|path| !hidden(path)).collect();
    let mut packed = Packed {
        files: paths.len(),
        ..Packed::default()
    };
    // Before anything is written, so that a damaged picture is told at once and by its name.
    for path in paths.iter().filter(|path| is_picture(path)) {
        packed.pictures += 1;
        let file = vfs.read(path, MAX_FILE).map_err(PackError::Files)?;
        let cached = cached(&file);
        match project.read(&cached, MAX_FILE) {
            Ok(made) if rowl_basis::Reader::open(&made).is_ok() => continue,
            Ok(_) => {}
            Err(error) if error.kind() == FileErrorKind::NotFound => {}
            Err(error) => return Err(io_error(error)),
        }
        told(path);
        let made = picture(&file).map_err(|why| PackError::Picture(path.clone(), why))?;
        project.write(&cached, &made).map_err(io_error)?;
        packed.made += 1;
    }
    write_package(out, key, paths, |path| {
        let mut data = vfs.read(path, MAX_FILE).map_err(io::Error::other)?;
        if is_picture(path) {
            data = project
                .read(&cached(&data), MAX_FILE)
                .map_err(io::Error::other)?;
        }
        Ok(Content { data, zstd: None })
    })
    .map_err(PackError::Write)?;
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
    path.starts_with("assets/") && ends.into_iter().any(ends_with)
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
