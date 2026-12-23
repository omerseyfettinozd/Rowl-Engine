use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::sink::Sink;

const BATCH: usize = 64 * 1024;

/// Size and count limits for rotating files.
#[derive(Clone, Copy, Debug)]
pub struct FileLimits {
    /// A file is closed before it would grow past this; a longer single record gets its own file.
    pub max_bytes: u64,
    /// How many files are kept, at least one.
    pub max_files: u64,
}

impl Default for FileLimits {
    fn default() -> Self {
        Self {
            max_bytes: 50 << 20,
            max_files: 4,
        }
    }
}

/// Appends records to `events-NNN.jsonl` files in one directory, used by one process at a time.
#[derive(Debug)]
pub struct JsonlFileSink {
    dir: PathBuf,
    limits: FileLimits,
    index: u64,
    file: File,
    size: u64,
    buffer: Vec<u8>,
    torn: bool,
}

fn file_path(dir: &Path, index: u64) -> PathBuf {
    dir.join(format!("events-{index:03}.jsonl"))
}

// Only names this sink would produce itself; anything else is never touched.
fn file_index(name: &str) -> Option<u64> {
    let digits = name.strip_prefix("events-")?.strip_suffix(".jsonl")?;
    let index: u64 = digits.parse().ok()?;
    (format!("{index:03}") == digits).then_some(index)
}

fn indexes(dir: &Path) -> io::Result<Vec<u64>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Some(index) = entry.file_name().to_str().and_then(file_index) {
            found.push(index);
        }
    }
    Ok(found)
}

fn open_file(dir: &Path, index: u64) -> io::Result<(File, u64, bool)> {
    let mut file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(file_path(dir, index))?;
    let (size, torn) = file_end(&mut file)?;
    Ok((file, size, torn))
}

// The length, and whether the last line is unfinished: the next record must not be glued to it.
fn file_end(file: &mut File) -> io::Result<(u64, bool)> {
    let size = file.metadata()?.len();
    if size == 0 {
        return Ok((0, false));
    }
    let mut last = [0u8];
    file.seek(SeekFrom::End(-1))?;
    file.read_exact(&mut last)?;
    Ok((size, last != *b"\n"))
}

// Failing to delete an old file must not stop new records from being written.
fn prune(dir: &Path, current: u64, keep: u64) {
    let Ok(found) = indexes(dir) else { return };
    for index in found {
        if index.saturating_add(keep) <= current {
            let _ = fs::remove_file(file_path(dir, index));
        }
    }
}

impl JsonlFileSink {
    /// Creates the directory if needed and continues the newest file.
    pub fn open(dir: impl Into<PathBuf>, mut limits: FileLimits) -> io::Result<Self> {
        let dir = dir.into();
        limits.max_files = limits.max_files.max(1);
        fs::create_dir_all(&dir)?;
        let index = indexes(&dir)?.into_iter().max().unwrap_or(0);
        let (file, size, torn) = open_file(&dir, index)?;
        prune(&dir, index, limits.max_files);
        Ok(Self {
            dir,
            limits,
            index,
            file,
            size,
            buffer: Vec::with_capacity(BATCH),
            torn,
        })
    }

    fn write_buffer(&mut self) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let result = self.file.write_all(&self.buffer);
        match &result {
            Ok(()) => self.size += self.buffer.len() as u64,
            // Part of the buffer may have been written, so the file itself is asked. If that
            // fails too, the old values stay and the next write tries again.
            Err(_) => {
                if let Ok((size, torn)) = file_end(&mut self.file) {
                    self.size = size;
                    self.torn = torn;
                }
            }
        }
        self.buffer.clear();
        result
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.write_buffer()?;
        let next = self.index.saturating_add(1);
        let (file, size, torn) = open_file(&self.dir, next)?;
        self.file = file;
        self.size = size;
        self.torn = torn;
        self.index = next;
        prune(&self.dir, next, self.limits.max_files);
        Ok(())
    }
}

impl Sink for JsonlFileSink {
    fn write(&mut self, record: &str) -> io::Result<()> {
        let used = self.size + self.buffer.len() as u64;
        let added = u64::from(self.torn) + record.len() as u64 + 1;
        if used > 0 && used + added > self.limits.max_bytes {
            self.rotate()?;
        }
        if self.torn {
            self.buffer.push(b'\n');
            self.torn = false;
        }
        self.buffer.extend_from_slice(record.as_bytes());
        self.buffer.push(b'\n');
        if self.buffer.len() >= BATCH {
            self.write_buffer()?;
        }
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.write_buffer()
    }
}

impl Drop for JsonlFileSink {
    fn drop(&mut self) {
        let _ = self.write_buffer();
    }
}
