use std::fs::{self, File, Metadata, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::path::RelPath;
use crate::random_read::{FileSource, RandomRead};
use crate::storage::{Claim, Entry, FileError, FileErrorKind, Storage};

const TEMP_PREFIX: &str = ".rowl-tmp-";
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Storage backed by one directory on the local filesystem.
#[derive(Debug)]
pub struct DirStorage {
    root: PathBuf,
}

impl DirStorage {
    /// Opens an existing directory as the storage root.
    pub fn open(root: &Path) -> Result<Self, FileError> {
        let fail = Fail(&root.to_string_lossy());
        let root = fs::canonicalize(root).map_err(|e| fail.io(e))?;
        if !fs::metadata(&root).map_err(|e| fail.io(e))?.is_dir() {
            return Err(fail.kind(FileErrorKind::NotADirectory));
        }
        Ok(Self { root })
    }

    /// Opens a file for reading by offset, with the same link checks as `read`.
    pub fn open_random(&self, path: &RelPath) -> Result<FileSource, FileError> {
        let (file, len) = self.open_file(path)?;
        Ok(FileSource::new(file, len))
    }

    fn open_file(&self, path: &RelPath) -> Result<(File, u64), FileError> {
        let fail = Fail(path.as_str());
        let resolved = self.resolve(path)?;
        // Checked before opening: opening a pipe would block, opening a directory fails on Windows.
        if !fs::metadata(&resolved).map_err(|e| fail.io(e))?.is_file() {
            return Err(fail.kind(FileErrorKind::NotAFile));
        }
        let file = File::open(&resolved).map_err(|e| fail.io(e))?;
        let len = file.metadata().map_err(|e| fail.io(e))?.len();
        Ok((file, len))
    }

    /// Follows links in every parent directory; the last part is returned unresolved.
    ///
    /// A missing part ends the walk: nothing below it can exist, so nothing can lead outside.
    fn locate(&self, path: &RelPath) -> Result<PathBuf, FileError> {
        let fail = Fail(path.as_str());
        let mut current = self.root.clone();
        let mut parts = path.as_str().split('/').peekable();
        while let Some(part) = parts.next() {
            current.push(part);
            if parts.peek().is_none() {
                break;
            }
            match fs::symlink_metadata(&current) {
                Ok(meta) if is_link(&meta) => current = self.follow(&current, fail)?,
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    current.extend(parts);
                    break;
                }
                Err(e) => return Err(fail.io(e)),
            }
        }
        Ok(current)
    }

    /// Like `locate`, and also follows a link in the last part.
    fn resolve(&self, path: &RelPath) -> Result<PathBuf, FileError> {
        let fail = Fail(path.as_str());
        let located = self.locate(path)?;
        match fs::symlink_metadata(&located) {
            Ok(meta) if is_link(&meta) => self.follow(&located, fail),
            Ok(_) => Ok(located),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(located),
            Err(e) => Err(fail.io(e)),
        }
    }

    /// Resolves a link. A target that is missing cannot be proven to be inside, so it is refused.
    fn follow(&self, link: &Path, fail: Fail<'_>) -> Result<PathBuf, FileError> {
        let target = fs::canonicalize(link)
            .map_err(|e| FileError::new(fail.0.to_owned(), FileErrorKind::Outside, Some(e)))?;
        if target.starts_with(&self.root) {
            Ok(target)
        } else {
            Err(fail.kind(FileErrorKind::Outside))
        }
    }
}

impl Storage for DirStorage {
    fn open(&self, path: &RelPath, _: u64) -> Result<Box<dyn RandomRead>, FileError> {
        Ok(Box::new(self.open_random(path)?))
    }

    fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, FileError> {
        let fail = Fail(path.as_str());
        let (file, len) = self.open_file(path)?;
        if len > max_len {
            return Err(fail.kind(FileErrorKind::TooLarge));
        }
        let mut data = Vec::new();
        data.try_reserve_exact(usize::try_from(len).unwrap_or(usize::MAX))
            .map_err(|_| fail.kind(FileErrorKind::TooLarge))?;
        // The file may grow while it is read.
        file.take(max_len.saturating_add(1))
            .read_to_end(&mut data)
            .map_err(|e| fail.io(e))?;
        if data.len() as u64 > max_len {
            return Err(fail.kind(FileErrorKind::TooLarge));
        }
        Ok(data)
    }

    fn write(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        let fail = Fail(path.as_str());
        let target = self.resolve(path)?;
        let existing = match fs::metadata(&target) {
            Ok(meta) if meta.is_file() => Some(meta),
            Ok(_) => return Err(fail.kind(FileErrorKind::NotAFile)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(fail.io(e)),
        };
        let Some(parent) = target.parent() else {
            return Err(fail.kind(FileErrorKind::Other));
        };
        fs::create_dir_all(parent).map_err(|e| fail.io(e))?;

        let temp = parent.join(format!(
            "{TEMP_PREFIX}{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let written = write_new(&temp, data, existing.as_ref())
            .and_then(|()| fs::rename(&temp, &target))
            .map_err(|e| fail.io(e));
        if written.is_err() {
            let _ = fs::remove_file(&temp);
            return written;
        }
        sync_dir(parent).map_err(|e| fail.io(e))
    }

    fn rename(&self, from: &RelPath, to: &RelPath) -> Result<(), FileError> {
        let fail = Fail(to.as_str());
        let (from, target) = (self.resolve(from)?, self.resolve(to)?);
        let Some(parent) = target.parent() else {
            return Err(fail.kind(FileErrorKind::Other));
        };
        fs::create_dir_all(parent).map_err(|e| fail.io(e))?;
        fs::rename(&from, &target).map_err(|e| fail.io(e))?;
        sync_dir(parent).map_err(|e| fail.io(e))
    }

    fn append(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        let fail = Fail(path.as_str());
        let target = self.resolve(path)?;
        match fs::metadata(&target) {
            Ok(meta) if meta.is_file() => {}
            Ok(_) => return Err(fail.kind(FileErrorKind::NotAFile)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return self.write(path, data),
            Err(e) => return Err(fail.io(e)),
        }
        let file = OpenOptions::new().append(true).open(&target);
        let mut file = file.map_err(|e| fail.io(e))?;
        let before = file.metadata().map_err(|e| fail.io(e))?.len();
        let written = file.write_all(data).and_then(|()| file.sync_data());
        if written.is_err() {
            // Half of it would be in the way of the next one.
            let _ = file.set_len(before);
        }
        written.map_err(|e| fail.io(e))
    }

    fn claim(&self, path: &RelPath) -> Result<Option<Claim>, FileError> {
        let fail = Fail(path.as_str());
        let target = self.resolve(path)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| fail.io(e))?;
        }
        let mut file = OpenOptions::new();
        let file = file.write(true).create(true).truncate(false).open(target);
        let file = file.map_err(|e| fail.io(e))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Claim { _file: Some(file) })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(fail.io(e)),
        }
    }

    fn remove(&self, path: &RelPath) -> Result<(), FileError> {
        let fail = Fail(path.as_str());
        let located = self.locate(path)?;
        let meta = fs::symlink_metadata(&located).map_err(|e| fail.io(e))?;
        if is_link(&meta) {
            return remove_link(&located, &meta).map_err(|e| fail.io(e));
        }
        if meta.is_dir() {
            return Err(fail.kind(FileErrorKind::NotAFile));
        }
        fs::remove_file(&located).map_err(|e| fail.io(e))
    }

    fn list(&self, path: Option<&RelPath>) -> Result<Vec<Entry>, FileError> {
        let fail = Fail(path.map_or("", RelPath::as_str));
        let dir = match path {
            Some(path) => self.resolve(path)?,
            None => self.root.clone(),
        };
        if !fs::metadata(&dir).map_err(|e| fail.io(e))?.is_dir() {
            return Err(fail.kind(FileErrorKind::NotADirectory));
        }
        let mut entries = Vec::new();
        for child in fs::read_dir(&dir).map_err(|e| fail.io(e))? {
            let child = child.map_err(|e| fail.io(e))?;
            let Ok(name) = child.file_name().into_string() else {
                continue;
            };
            if name.starts_with(TEMP_PREFIX) || RelPath::new(&name).is_err() {
                continue;
            }
            // A child that disappears during the listing is left out.
            let Ok(mut meta) = fs::symlink_metadata(child.path()) else {
                continue;
            };
            if is_link(&meta) {
                let target = self
                    .follow(&child.path(), fail)
                    .and_then(|target| fs::metadata(target).map_err(|e| fail.io(e)));
                // A link that leads nowhere or outside is listed as a file, and reading it fails:
                // leaving it out would hide the mistake.
                let Ok(target) = target else {
                    entries.push(Entry {
                        name,
                        is_dir: false,
                        len: 0,
                    });
                    continue;
                };
                meta = target;
            }
            let is_dir = meta.is_dir();
            entries.push(Entry {
                name,
                is_dir,
                len: if is_dir { 0 } else { meta.len() },
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }
}

/// Builds errors for one path.
#[derive(Clone, Copy)]
struct Fail<'a>(&'a str);

impl Fail<'_> {
    fn io(self, error: io::Error) -> FileError {
        FileError::from_io(self.0.to_owned(), error)
    }

    fn kind(self, kind: FileErrorKind) -> FileError {
        FileError::new(self.0.to_owned(), kind, None)
    }
}

fn write_new(temp: &Path, data: &[u8], existing: Option<&Metadata>) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    file.write_all(data)?;
    #[cfg(unix)]
    if let Some(existing) = existing {
        file.set_permissions(existing.permissions())?;
    }
    #[cfg(not(unix))]
    let _ = existing;
    file.sync_all()
}

/// Makes the rename itself survive a power loss.
#[cfg(unix)]
fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> io::Result<()> {
    Ok(())
}

/// Junctions are not symbolic links for std, but they redirect in the same way.
#[cfg(windows)]
fn is_link(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link(meta: &Metadata) -> bool {
    meta.is_symlink()
}

/// Windows removes links to directories with the directory call.
#[cfg(windows)]
fn remove_link(link: &Path, meta: &Metadata) -> io::Result<()> {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    if meta.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0 {
        fs::remove_dir(link)
    } else {
        fs::remove_file(link)
    }
}

#[cfg(not(windows))]
fn remove_link(link: &Path, _meta: &Metadata) -> io::Result<()> {
    fs::remove_file(link)
}
