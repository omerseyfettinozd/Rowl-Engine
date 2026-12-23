use std::fmt;
use std::io::{self, Write};

use ed25519_dalek::{Signer, SigningKey};
use rowl_platform::RelPath;
use rowl_util::{Coded, ErrorCode, Severity};

use crate::format::{self, HEADER_LEN, MAX_INDEX, RAW, SIGNED_LEN, ZSTD};
use crate::package::decode;

/// What goes into one entry.
#[derive(Clone, Debug, Default)]
pub struct Content {
    /// The content as it will be read back.
    pub data: Vec<u8>,
    /// The same content as one zstd frame; when given, this is what gets stored.
    pub zstd: Option<Vec<u8>>,
}

/// Why a package could not be written.
#[derive(Debug)]
pub enum WriteError {
    /// The same path was given twice.
    Duplicate(RelPath),
    /// The second path needs the first one, a file, to be a directory.
    Nested(RelPath, RelPath),
    /// The compressed bytes are not an acceptable frame of the content.
    BadCompressed(RelPath),
    /// The second load of an entry gave other bytes than the first.
    Changed(RelPath),
    /// There are too many or too long paths.
    IndexTooLarge,
    /// The content could not be loaded or the package not written.
    Io(io::Error),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::Duplicate(path) => write!(f, "`{path}` is given twice"),
            WriteError::Nested(file, path) => {
                write!(f, "`{path}` is inside `{file}`, which is a file")
            }
            WriteError::BadCompressed(path) => {
                write!(f, "compressed bytes of `{path}` do not match its content")
            }
            WriteError::Changed(path) => write!(f, "`{path}` changed while being packed"),
            WriteError::IndexTooLarge => f.write_str("package index is too large"),
            WriteError::Io(error) => write!(f, "packing i/o: {error}"),
        }
    }
}

impl std::error::Error for WriteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WriteError::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl Coded for WriteError {
    fn code(&self) -> ErrorCode {
        ErrorCode::new(match self {
            WriteError::Duplicate(_) => "vfs.pack_duplicate",
            WriteError::Nested(..) => "vfs.pack_nested",
            WriteError::BadCompressed(_) => "vfs.pack_bad_compressed",
            WriteError::Changed(_) => "vfs.pack_changed",
            WriteError::IndexTooLarge => "vfs.pack_index_too_large",
            WriteError::Io(_) => "vfs.pack_io",
        })
    }

    fn severity(&self) -> Severity {
        Severity::Recoverable
    }
}

impl From<io::Error> for WriteError {
    fn from(error: io::Error) -> Self {
        WriteError::Io(error)
    }
}

/// What the first pass learned about one entry.
struct Measured {
    method: u8,
    stored_len: u64,
    len: u64,
    hash: blake3::Hash,
    stored_hash: blake3::Hash,
}

fn stored(content: &Content) -> (u8, &[u8]) {
    match &content.zstd {
        Some(frame) => (ZSTD, frame),
        None => (RAW, &content.data),
    }
}

fn measure(path: &RelPath, content: &Content) -> Result<Measured, WriteError> {
    let (method, bytes) = stored(content);
    let hash = blake3::hash(&content.data);
    if method == ZSTD {
        let mut decoded = vec![0; content.data.len()];
        let padded = bytes.len() as u64 > format::max_frame(content.data.len() as u64);
        if padded || decode(&mut &*bytes, &mut decoded).is_err() || decoded != content.data {
            return Err(WriteError::BadCompressed(path.clone()));
        }
    }
    Ok(Measured {
        method,
        stored_len: bytes.len() as u64,
        len: content.data.len() as u64,
        hash,
        stored_hash: if method == ZSTD {
            blake3::hash(bytes)
        } else {
            hash
        },
    })
}

/// Writes a signed package; the same input gives the same bytes.
///
/// `load` is called twice for every path, so that only one entry is held in memory at a time.
pub fn write_package(
    out: &mut impl Write,
    key: &SigningKey,
    mut paths: Vec<RelPath>,
    mut load: impl FnMut(&RelPath) -> io::Result<Content>,
) -> Result<(), WriteError> {
    paths.sort();
    let mut parents = Vec::new();
    let mut previous = None;
    let mut index_len = 4;
    for path in &paths {
        if previous == Some(path) {
            return Err(WriteError::Duplicate(path.clone()));
        }
        previous = Some(path);
        if let Some(file) = format::nests(&mut parents, path.as_str()) {
            let file = paths.iter().find(|other| other.as_str() == file);
            return Err(WriteError::Nested(
                file.unwrap_or(path).clone(),
                path.clone(),
            ));
        }
        index_len += (format::ENTRY_FIXED + path.as_str().len()) as u64;
    }
    let count = u32::try_from(paths.len()).map_err(|_| WriteError::IndexTooLarge)?;
    if index_len > MAX_INDEX {
        return Err(WriteError::IndexTooLarge);
    }

    let mut measured = Vec::with_capacity(paths.len());
    for path in &paths {
        measured.push(measure(path, &load(path)?)?);
    }

    let mut index = Vec::new();
    let mut index_offset = HEADER_LEN as u64;
    index.extend_from_slice(&count.to_le_bytes());
    for (path, entry) in paths.iter().zip(&measured) {
        // `RelPath` allows 4096 bytes at most.
        index.extend_from_slice(&(path.as_str().len() as u16).to_le_bytes());
        index.extend_from_slice(path.as_str().as_bytes());
        index.push(entry.method);
        index.extend_from_slice(&entry.stored_len.to_le_bytes());
        index.extend_from_slice(&entry.len.to_le_bytes());
        index.extend_from_slice(entry.hash.as_bytes());
        index_offset += entry.stored_len;
    }

    let mut header = Vec::with_capacity(HEADER_LEN);
    header.extend_from_slice(&format::MAGIC);
    header.push(format::VERSION);
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&index_offset.to_le_bytes());
    header.extend_from_slice(&(index.len() as u64).to_le_bytes());
    header.extend_from_slice(blake3::hash(&index).as_bytes());
    header.extend_from_slice(key.verifying_key().as_bytes());
    let mut signed = [0; SIGNED_LEN];
    signed.copy_from_slice(&header);
    header.extend_from_slice(&key.sign(&format::signed_message(&signed)).to_bytes());
    out.write_all(&header)?;

    for (path, entry) in paths.iter().zip(&measured) {
        let content = load(path)?;
        let (method, bytes) = stored(&content);
        if method != entry.method
            || blake3::hash(bytes) != entry.stored_hash
            || (method == ZSTD && blake3::hash(&content.data) != entry.hash)
        {
            return Err(WriteError::Changed(path.clone()));
        }
        out.write_all(bytes)?;
    }
    out.write_all(&index)?;
    out.flush()?;
    Ok(())
}
