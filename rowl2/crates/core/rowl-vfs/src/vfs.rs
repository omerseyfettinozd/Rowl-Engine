use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use rowl_platform::{FileError, FileErrorKind, RandomRead, RelPath, Storage};
use rowl_util::{Coded, ErrorCode, Severity};

use crate::package::{Package, PackageError};

// Links inside a directory layer can form cycles, which would make a walk endless.
const MAX_DEPTH: usize = 64;
const MAX_WALK: usize = 1 << 20;

/// Where the files of a layer come from.
pub enum LayerSource {
    /// A directory on disk.
    Dir(Box<dyn Storage>),
    /// A signed package.
    Package(Package),
}

struct Layer {
    name: String,
    source: LayerSource,
}

/// One visible file and the layer that provides it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileRef<'a> {
    /// The file's path.
    pub path: RelPath,
    /// The name of the layer.
    pub layer: &'a str,
}

/// Why a lookup failed. A failing layer is never skipped in favour of a lower one.
#[derive(Debug)]
pub enum VfsError {
    /// No layer shows a file at this path.
    NotFound(RelPath),
    /// A directory layer failed.
    Dir {
        /// The layer's name.
        layer: String,
        /// What it reported.
        source: FileError,
    },
    /// A package layer failed.
    Package {
        /// The layer's name.
        layer: String,
        /// The entry being read.
        path: RelPath,
        /// What it reported.
        source: PackageError,
    },
    /// A directory layer is too deep or too big to list, probably through a cycle of links.
    Endless {
        /// The layer's name.
        layer: String,
    },
}

impl fmt::Display for VfsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VfsError::NotFound(path) => write!(f, "no file `{path}`"),
            VfsError::Dir { layer, source } => write!(f, "layer `{layer}`: {source}"),
            VfsError::Package {
                layer,
                path,
                source,
            } => write!(f, "layer `{layer}`, `{path}`: {source}"),
            VfsError::Endless { layer } => write!(f, "layer `{layer}` cannot be listed to the end"),
        }
    }
}

impl std::error::Error for VfsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            VfsError::Dir { source, .. } => Some(source),
            VfsError::Package { source, .. } => Some(source),
            VfsError::NotFound(_) | VfsError::Endless { .. } => None,
        }
    }
}

impl Coded for VfsError {
    fn code(&self) -> ErrorCode {
        match self {
            VfsError::NotFound(_) => ErrorCode::new("vfs.not_found"),
            VfsError::Dir { .. } => ErrorCode::new("vfs.layer_io"),
            VfsError::Package { source, .. } => source.code(),
            VfsError::Endless { .. } => ErrorCode::new("vfs.layer_endless"),
        }
    }

    fn severity(&self) -> Severity {
        Severity::Recoverable
    }
}

/// What one layer says about a path.
enum Seen {
    File,
    /// A directory here, or a file above it: lower layers are hidden.
    Hidden,
    Absent,
}

/// The parent directories of a path, nearest first.
fn ancestors(path: &RelPath) -> impl Iterator<Item = RelPath> {
    std::iter::successors(path.parent(), RelPath::parent)
}

impl Layer {
    fn dir_error(&self, source: FileError) -> VfsError {
        VfsError::Dir {
            layer: self.name.clone(),
            source,
        }
    }

    fn look(&self, path: &RelPath) -> Result<Seen, VfsError> {
        match &self.source {
            LayerSource::Package(package) => Ok(if package.entry(path).is_some() {
                Seen::File
            } else if package.has_dir(path)
                || ancestors(path).any(|parent| package.entry(&parent).is_some())
            {
                Seen::Hidden
            } else {
                Seen::Absent
            }),
            LayerSource::Dir(storage) => match probe(storage.as_ref(), path) {
                Ok(seen) => Ok(seen),
                Err(error) => Err(self.dir_error(error)),
            },
        }
    }
}

/// Asks a storage what it has at a path, through the only calls it offers.
fn probe(storage: &dyn Storage, path: &RelPath) -> Result<Seen, FileError> {
    // Reading with no room tells a file from the rest without loading it.
    let kind = |path: &RelPath| match storage.read(path, 0) {
        Ok(_) => Ok(Seen::File),
        Err(e) => match e.kind() {
            FileErrorKind::TooLarge => Ok(Seen::File),
            FileErrorKind::NotAFile => Ok(Seen::Hidden),
            FileErrorKind::NotFound | FileErrorKind::NotADirectory => Ok(Seen::Absent),
            _ => Err(e),
        },
    };
    let seen = kind(path)?;
    if !matches!(seen, Seen::Absent) {
        return Ok(seen);
    }
    for parent in ancestors(path) {
        if matches!(kind(&parent)?, Seen::File) {
            return Ok(Seen::Hidden);
        }
    }
    Ok(Seen::Absent)
}

/// The files and directories of one layer.
#[derive(Default)]
struct Tree {
    files: Vec<RelPath>,
    dirs: Vec<RelPath>,
}

fn walk(storage: &dyn Storage, layer: &str) -> Result<Tree, VfsError> {
    let endless = || VfsError::Endless {
        layer: layer.to_owned(),
    };
    let mut tree = Tree::default();
    let mut pending: Vec<(Option<RelPath>, usize)> = vec![(None, 0)];
    while let Some((dir, depth)) = pending.pop() {
        if depth > MAX_DEPTH {
            return Err(endless());
        }
        let entries = storage.list(dir.as_ref()).map_err(|source| VfsError::Dir {
            layer: layer.to_owned(),
            source,
        })?;
        for entry in entries {
            let path = match &dir {
                Some(dir) => dir.join(&entry.name),
                None => RelPath::new(&entry.name),
            };
            // A path too long to name cannot be read either.
            let Ok(path) = path else { continue };
            if entry.is_dir {
                tree.dirs.push(path.clone());
                pending.push((Some(path), depth + 1));
            } else {
                tree.files.push(path);
            }
            if tree.files.len() + tree.dirs.len() > MAX_WALK {
                return Err(endless());
            }
        }
    }
    Ok(tree)
}

/// Ordered layers of files; a later layer covers the earlier ones.
#[derive(Default)]
pub struct Vfs {
    layers: Vec<Layer>,
}

impl fmt::Debug for Vfs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.layers.iter().map(|layer| &layer.name))
            .finish()
    }
}

impl Vfs {
    /// A file system without layers.
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts a layer on top of the others.
    pub fn push(&mut self, name: impl Into<String>, source: LayerSource) {
        self.layers.push(Layer {
            name: name.into(),
            source,
        });
    }

    fn find(&self, path: &RelPath) -> Result<Option<&Layer>, VfsError> {
        for layer in self.layers.iter().rev() {
            match layer.look(path)? {
                Seen::File => return Ok(Some(layer)),
                Seen::Hidden => return Ok(None),
                Seen::Absent => {}
            }
        }
        Ok(None)
    }

    /// Reads at most `max_len` bytes from the topmost layer that has the path.
    pub fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, VfsError> {
        self.with(
            path,
            |storage| storage.read(path, max_len),
            |package| package.read(path, max_len),
        )
    }

    /// The same file to be read bit by bit; see [`Package::stream`]. Where that cannot be done it
    /// is read at once and `max_len` counts.
    pub fn open(&self, path: &RelPath, max_len: u64) -> Result<Box<dyn RandomRead>, VfsError> {
        self.with(
            path,
            |storage| storage.open(path, max_len),
            |package| package.stream(path, max_len),
        )
    }

    fn with<T>(
        &self,
        path: &RelPath,
        dir: impl FnOnce(&dyn Storage) -> Result<T, FileError>,
        package: impl FnOnce(&Package) -> Result<T, PackageError>,
    ) -> Result<T, VfsError> {
        let Some(layer) = self.find(path)? else {
            return Err(VfsError::NotFound(path.clone()));
        };
        match &layer.source {
            LayerSource::Dir(storage) => {
                dir(storage.as_ref()).map_err(|error| layer.dir_error(error))
            }
            LayerSource::Package(content) => package(content).map_err(|source| VfsError::Package {
                layer: layer.name.clone(),
                path: path.clone(),
                source,
            }),
        }
    }

    /// The name of the layer that `read` would use.
    pub fn layer_of(&self, path: &RelPath) -> Result<Option<&str>, VfsError> {
        Ok(self.find(path)?.map(|layer| layer.name.as_str()))
    }

    /// Every visible file, ascending by path.
    pub fn files(&self) -> Result<Vec<FileRef<'_>>, VfsError> {
        let mut found = BTreeMap::new();
        // Everything the layers above have, visible or not.
        let mut upper_files = BTreeSet::new();
        let mut upper_dirs = BTreeSet::new();
        for layer in self.layers.iter().rev() {
            let tree = match &layer.source {
                LayerSource::Dir(storage) => walk(storage.as_ref(), &layer.name)?,
                LayerSource::Package(package) => {
                    let files: Vec<_> = package
                        .entries()
                        .iter()
                        .map(|entry| entry.path().clone())
                        .collect();
                    let mut dirs = BTreeSet::new();
                    for file in &files {
                        for parent in ancestors(file) {
                            if !dirs.insert(parent) {
                                break;
                            }
                        }
                    }
                    Tree {
                        files,
                        dirs: dirs.into_iter().collect(),
                    }
                }
            };
            for path in &tree.files {
                if !upper_files.contains(path)
                    && !upper_dirs.contains(path)
                    && !ancestors(path).any(|parent| upper_files.contains(&parent))
                {
                    found.insert(path.clone(), layer.name.as_str());
                }
            }
            upper_files.extend(tree.files);
            upper_dirs.extend(tree.dirs);
        }
        Ok(found
            .into_iter()
            .map(|(path, layer)| FileRef { path, layer })
            .collect())
    }
}
