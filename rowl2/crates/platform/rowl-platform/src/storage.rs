use crate::path::RelPath;
use crate::random_read::RandomRead;
use std::error::Error;
use std::fmt;
use std::io;

/// Metadata for one direct child of a directory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// The direct child's name.
    pub name: String,
    /// Whether the child is a directory.
    pub is_dir: bool,
    /// The child's length in bytes, or zero for a directory.
    pub len: u64,
}

/// The category of a file error.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FileErrorKind {
    /// The path does not exist.
    NotFound,
    /// The path is not a file.
    NotAFile,
    /// The path is not a directory.
    NotADirectory,
    /// The path leads outside the storage root, or through a link whose target is missing.
    Outside,
    /// The content exceeds the requested size limit.
    TooLarge,
    /// Access was denied by the operating system.
    Denied,
    /// The storage has no space left.
    NoSpace,
    /// Another operating system error occurred.
    Other,
}

/// An error returned by a storage backend.
#[derive(Debug)]
pub struct FileError {
    path: String,
    kind: FileErrorKind,
    source: Option<io::Error>,
}

/// A storage backend for files addressed by validated relative paths.
pub trait Storage: Send + Sync {
    /// Reads a file, rejecting content longer than `max_len`.
    fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, FileError>;
    /// A file to be read bit by bit. Where that cannot be done it is read at once, and must not
    /// be longer than `max_len`.
    fn open(&self, path: &RelPath, max_len: u64) -> Result<Box<dyn RandomRead>, FileError> {
        Ok(Box::new(self.read(path, max_len)?))
    }
    /// Atomically writes a file, creating parent directories as needed.
    fn write(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError>;
    /// Writes something behind the end of a file, or a new file. After a crash only a part of it
    /// may be there; what was there before is never lost.
    fn append(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        let mut all = match self.read(path, u64::MAX) {
            Ok(all) => all,
            Err(error) if error.kind() == FileErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        all.extend_from_slice(data);
        self.write(path, &all)
    }
    /// Claims a file for as long as the result lives; `None` while another program or another part
    /// of this one has it. Where nobody else can come, everybody gets it.
    fn claim(&self, _path: &RelPath) -> Result<Option<Claim>, FileError> {
        Ok(Some(Claim { _file: None }))
    }
    /// Gives a file another name; one that has it already is replaced.
    fn rename(&self, from: &RelPath, to: &RelPath) -> Result<(), FileError> {
        self.write(to, &self.read(from, u64::MAX)?)?;
        self.remove(from)
    }
    /// Removes a regular file or a symbolic link.
    fn remove(&self, path: &RelPath) -> Result<(), FileError>;
    /// Lists direct children, or the root's children when `path` is `None`.
    fn list(&self, path: Option<&RelPath>) -> Result<Vec<Entry>, FileError>;
}

/// A file that nobody else has; see [`Storage::claim`].
#[derive(Debug)]
pub struct Claim {
    pub(crate) _file: Option<std::fs::File>,
}

/// Several may share one storage.
impl<S: Storage + ?Sized> Storage for std::sync::Arc<S> {
    fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, FileError> {
        (**self).read(path, max_len)
    }

    fn open(&self, path: &RelPath, max_len: u64) -> Result<Box<dyn RandomRead>, FileError> {
        (**self).open(path, max_len)
    }

    fn write(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        (**self).write(path, data)
    }

    fn append(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        (**self).append(path, data)
    }

    fn claim(&self, path: &RelPath) -> Result<Option<Claim>, FileError> {
        (**self).claim(path)
    }

    fn rename(&self, from: &RelPath, to: &RelPath) -> Result<(), FileError> {
        (**self).rename(from, to)
    }

    fn remove(&self, path: &RelPath) -> Result<(), FileError> {
        (**self).remove(path)
    }

    fn list(&self, path: Option<&RelPath>) -> Result<Vec<Entry>, FileError> {
        (**self).list(path)
    }
}

impl FileError {
    /// Returns the path associated with this error.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the category of this error.
    pub fn kind(&self) -> FileErrorKind {
        self.kind
    }

    pub(crate) fn new(path: String, kind: FileErrorKind, source: Option<io::Error>) -> Self {
        Self { path, kind, source }
    }

    pub(crate) fn from_io(path: String, source: io::Error) -> Self {
        let kind = kind_from_io(&source);
        Self {
            path,
            kind,
            source: Some(source),
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} error at `{}`", self.kind, self.path)
    }
}

impl Error for FileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self.source.as_ref() {
            Some(error) => Some(error),
            None => None,
        }
    }
}

pub(crate) fn kind_from_io(error: &io::Error) -> FileErrorKind {
    use io::ErrorKind as E;
    match error.kind() {
        E::NotFound => FileErrorKind::NotFound,
        E::PermissionDenied | E::ReadOnlyFilesystem => FileErrorKind::Denied,
        E::NotADirectory => FileErrorKind::NotADirectory,
        E::IsADirectory => FileErrorKind::NotAFile,
        E::StorageFull | E::QuotaExceeded => FileErrorKind::NoSpace,
        _ => FileErrorKind::Other,
    }
}
