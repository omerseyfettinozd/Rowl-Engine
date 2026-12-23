use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::path::RelPath;
use crate::storage::{Entry, FileError, FileErrorKind, Storage};

/// Files that live only as long as the program, for tools, tests and platforms without a disk.
#[derive(Debug)]
pub struct MemoryStorage {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    limit: usize,
}

impl Default for MemoryStorage {
    fn default() -> Self {
        Self::with_limit(usize::MAX)
    }
}

impl MemoryStorage {
    /// A storage that has space for `limit` bytes of content.
    pub fn with_limit(limit: usize) -> Self {
        Self {
            files: Mutex::default(),
            limit,
        }
    }

    fn files(&self) -> MutexGuard<'_, BTreeMap<String, Vec<u8>>> {
        // Every change is a single call, so a panic elsewhere cannot leave half of one.
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn fail(path: &str, kind: FileErrorKind) -> FileError {
    FileError::new(path.to_owned(), kind, None)
}

/// Whether some file lies below the folder `path`.
fn is_dir(files: &BTreeMap<String, Vec<u8>>, path: &str) -> bool {
    let below = format!("{path}/");
    let mut after = files.range(below.clone()..);
    after
        .next()
        .is_some_and(|(name, _)| name.starts_with(&below))
}

impl Storage for MemoryStorage {
    fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, FileError> {
        let files = self.files();
        let path = path.as_str();
        match files.get(path) {
            Some(data) if data.len() as u64 > max_len => Err(fail(path, FileErrorKind::TooLarge)),
            Some(data) => Ok(data.clone()),
            None if is_dir(&files, path) => Err(fail(path, FileErrorKind::NotAFile)),
            None => Err(fail(path, FileErrorKind::NotFound)),
        }
    }

    fn write(&self, path: &RelPath, data: &[u8]) -> Result<(), FileError> {
        let mut files = self.files();
        if is_dir(&files, path.as_str()) {
            return Err(fail(path.as_str(), FileErrorKind::NotAFile));
        }
        let mut above = path.parent();
        while let Some(parent) = above {
            if files.contains_key(parent.as_str()) {
                return Err(fail(path.as_str(), FileErrorKind::NotADirectory));
            }
            above = parent.parent();
        }
        let others = files.iter().filter(|(name, _)| *name != path.as_str());
        let used: usize = others.map(|(_, data)| data.len()).sum();
        if used.saturating_add(data.len()) > self.limit {
            return Err(fail(path.as_str(), FileErrorKind::NoSpace));
        }
        files.insert(path.as_str().to_owned(), data.to_vec());
        Ok(())
    }

    fn remove(&self, path: &RelPath) -> Result<(), FileError> {
        let mut files = self.files();
        let path = path.as_str();
        match files.remove(path) {
            Some(_) => Ok(()),
            None if is_dir(&files, path) => Err(fail(path, FileErrorKind::NotAFile)),
            None => Err(fail(path, FileErrorKind::NotFound)),
        }
    }

    fn list(&self, path: Option<&RelPath>) -> Result<Vec<Entry>, FileError> {
        let files = self.files();
        let folder = path.map_or(String::new(), |path| format!("{path}/"));
        if let Some(path) = path
            && !is_dir(&files, path.as_str())
        {
            let kind = if files.contains_key(path.as_str()) {
                FileErrorKind::NotADirectory
            } else {
                FileErrorKind::NotFound
            };
            return Err(fail(path.as_str(), kind));
        }
        let mut entries: BTreeMap<&str, Entry> = BTreeMap::new();
        for (name, data) in files.iter() {
            let Some(below) = name.strip_prefix(&folder) else {
                continue;
            };
            let (name, is_dir) = match below.split_once('/') {
                Some((dir, _)) => (dir, true),
                None => (below, false),
            };
            entries.entry(name).or_insert_with(|| Entry {
                name: name.to_owned(),
                is_dir,
                len: if is_dir { 0 } else { data.len() as u64 },
            });
        }
        Ok(entries.into_values().collect())
    }
}
