use std::fmt;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use rowl_util::{Coded, ErrorCode, Severity};

use crate::ring_map::RingMap;

// 0xFF never occurs in UTF-8, so a payload cannot imitate a record start.
const MAGIC: [u8; 4] = [0xFF, b'R', b'L', 0xFE];
// magic, length u32, sequence u64, checksum u64
const HEADER: usize = 24;
const MIN_BYTES: usize = 16 * 1024;
const MAX_BYTES: usize = 256 << 20;

/// One intact record read back from a ring.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Recovered {
    /// The record's sequence number.
    pub seq: u64,
    /// The JSON line, without newline.
    pub record: String,
}

/// Why a ring could not be opened.
#[derive(Debug)]
pub enum RingError {
    /// Another owner holds this file.
    Locked,
    /// The file could not be read, prepared or mapped.
    Io(io::Error),
}

impl fmt::Display for RingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RingError::Locked => f.write_str("crash ring is in use"),
            RingError::Io(error) => write!(f, "crash ring i/o: {error}"),
        }
    }
}

impl std::error::Error for RingError {}

impl Coded for RingError {
    fn code(&self) -> ErrorCode {
        match self {
            RingError::Locked => ErrorCode::new("telemetry.ring_locked"),
            RingError::Io(_) => ErrorCode::new("telemetry.ring_io"),
        }
    }

    fn severity(&self) -> Severity {
        Severity::Recoverable
    }
}

impl From<io::Error> for RingError {
    fn from(error: io::Error) -> Self {
        RingError::Io(error)
    }
}

// Each step is a bijection of the running value, so any single changed word changes the sum.
fn checksum(seq: u64, payload: &[u8]) -> u64 {
    fn mix(hash: u64, word: u64) -> u64 {
        let hash = (hash ^ word).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        hash ^ (hash >> 29)
    }
    let mut hash = mix(mix(0x524F_574C, payload.len() as u64), seq);
    let (words, rest) = payload.as_chunks::<8>();
    for word in words {
        hash = mix(hash, u64::from_le_bytes(*word));
    }
    let mut last = [0u8; 8];
    last[..rest.len()].copy_from_slice(rest);
    mix(hash, u64::from_le_bytes(last))
}

/// The longest record a ring of this size takes.
fn max_record(ring_bytes: usize) -> usize {
    ring_bytes / 4
}

fn field<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..)?.first_chunk::<N>().copied()
}

fn record_at(bytes: &[u8], at: usize, budget: &mut usize) -> Option<(Recovered, usize)> {
    if field::<4>(bytes, at)? != MAGIC {
        return None;
    }
    let length = u32::from_le_bytes(field(bytes, at + 4)?) as usize;
    let seq = u64::from_le_bytes(field(bytes, at + 8)?);
    let sum = u64::from_le_bytes(field(bytes, at + 16)?);
    // A damaged length must not use up the budget that intact records need.
    if length > max_record(bytes.len()) {
        return None;
    }
    let start = at + HEADER;
    let payload = bytes.get(start..start.checked_add(length)?)?;
    // Crafted overlapping lengths would otherwise make the scan quadratic.
    *budget = budget.checked_sub(length)?;
    if checksum(seq, payload) != sum {
        return None;
    }
    let record = std::str::from_utf8(payload).ok()?.to_owned();
    Some((Recovered { seq, record }, HEADER + length))
}

fn scan(bytes: &[u8]) -> Vec<Recovered> {
    let mut found = Vec::new();
    let mut budget = bytes.len().saturating_mul(4);
    let mut at = 0;
    while at < bytes.len() {
        match record_at(bytes, at, &mut budget) {
            Some((record, size)) => {
                found.push(record);
                at += size;
            }
            None => at += 1,
        }
    }
    found.sort_by_key(|record| record.seq);
    found.dedup_by_key(|record| record.seq);
    found
}

fn read_all(file: &mut File) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Reads the intact records of a ring file in sequence order.
///
/// Torn or damaged records are skipped, so a gap in `seq` means that something was lost there.
pub fn recover(path: &Path) -> io::Result<Vec<Recovered>> {
    Ok(scan(&read_all(&mut File::open(path)?)?))
}

/// A memory mapped ring of the latest records that outlives a crash of the process.
#[derive(Debug)]
pub struct CrashRing {
    map: RingMap,
    at: usize,
}

impl CrashRing {
    /// The default ring size.
    pub const DEFAULT_BYTES: usize = 4 << 20;

    /// Where `open` keeps a copy of the last non-empty ring; `recover` reads it too.
    pub fn previous_path(path: &Path) -> PathBuf {
        let mut name = path.as_os_str().to_owned();
        name.push(".previous");
        name.into()
    }

    /// Locks the file, returns what it held, then empties it for this session.
    pub fn open(path: &Path, bytes: usize) -> Result<(CrashRing, Vec<Recovered>), RingError> {
        let bytes = bytes.clamp(MIN_BYTES, MAX_BYTES);
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(RingError::Locked),
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
        let content = read_all(&mut file)?;
        let old = scan(&content);
        if !old.is_empty() {
            // If this run crashes before the caller has stored `old`, it is still on disk.
            fs::write(Self::previous_path(path), &content)?;
        }
        drop(content);
        file.set_len(bytes as u64)?;
        // Writing the zeros allocates the blocks now; a full disk would otherwise fault later.
        file.seek(SeekFrom::Start(0))?;
        io::copy(&mut io::repeat(0).take(bytes as u64), &mut file)?;
        let map = RingMap::new(file)?;
        Ok((CrashRing { map, at: 0 }, old))
    }

    pub(crate) fn max_record(&self) -> usize {
        max_record(self.map.len())
    }

    pub(crate) fn write(&mut self, seq: u64, payload: &[u8]) {
        let bytes = self.map.bytes();
        let size = HEADER + payload.len();
        if size > bytes.len() {
            return;
        }
        if self.at + size > bytes.len() {
            self.at = 0;
        }
        let slot = &mut bytes[self.at..self.at + size];
        let (header, body) = slot.split_at_mut(HEADER);
        body.copy_from_slice(payload);
        header[..4].copy_from_slice(&MAGIC);
        header[4..8].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        header[8..16].copy_from_slice(&seq.to_le_bytes());
        header[16..].copy_from_slice(&checksum(seq, payload).to_le_bytes());
        self.at += size;
    }
}
