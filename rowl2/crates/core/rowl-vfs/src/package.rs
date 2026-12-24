use std::fmt;
use std::io::{self, BufReader, Read};
use std::sync::Arc;

use ed25519_dalek::{Signature, VerifyingKey};
use rowl_platform::{RandomRead, RelPath};
use rowl_util::{Coded, ErrorCode, Severity};
use ruzstd::decoding::{FrameDecoder, StreamingDecoder};

use crate::format::{self, ENTRY_FIXED, HEADER_LEN, MAX_INDEX, MAX_WINDOW, RAW, SIGNED_LEN, ZSTD};

/// Whose signature a package must carry.
#[derive(Clone, Debug)]
pub enum Trust {
    /// Only these signers.
    Keys(Vec<VerifyingKey>),
    /// Any valid signature, for mods; show [`Package::signer`] to the user.
    AnySigner,
}

/// Why a package could not be opened or read.
#[derive(Debug)]
pub enum PackageError {
    /// Not a package of this kind.
    NotAPackage,
    /// Made by a newer version of the format.
    Newer,
    /// Signed by a key that is not trusted.
    Untrusted([u8; 32]),
    /// The signature does not match the header.
    BadSignature,
    /// The content contradicts itself or its hashes.
    Corrupt(&'static str),
    /// No entry has this path.
    NotFound(RelPath),
    /// The entry is longer than the caller allows.
    TooLarge {
        /// The entry's length.
        len: u64,
        /// The caller's limit.
        max: u64,
    },
    /// An update is made for other packages than this one.
    OtherBase,
    /// The source could not be read.
    Io(io::Error),
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackageError::NotAPackage => f.write_str("not a rowl package"),
            PackageError::Newer => f.write_str("package needs a newer version"),
            PackageError::Untrusted(key) => {
                f.write_str("package signer is not trusted: ")?;
                key.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
            }
            PackageError::BadSignature => f.write_str("package signature is wrong"),
            PackageError::Corrupt(what) => write!(f, "package is damaged: {what}"),
            PackageError::NotFound(path) => write!(f, "no `{path}` in the package"),
            PackageError::TooLarge { len, max } => {
                write!(f, "entry has {len} bytes, more than the limit of {max}")
            }
            PackageError::OtherBase => f.write_str("the update is not for this version"),
            PackageError::Io(error) => write!(f, "package i/o: {error}"),
        }
    }
}

impl std::error::Error for PackageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PackageError::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl Coded for PackageError {
    fn code(&self) -> ErrorCode {
        ErrorCode::new(match self {
            PackageError::NotAPackage => "vfs.not_a_package",
            PackageError::Newer => "vfs.package_newer",
            PackageError::Untrusted(_) => "vfs.untrusted_signer",
            PackageError::BadSignature => "vfs.bad_signature",
            PackageError::Corrupt(_) => "vfs.package_corrupt",
            PackageError::NotFound(_) => "vfs.not_found",
            PackageError::TooLarge { .. } => "vfs.too_large",
            PackageError::OtherBase => "vfs.other_base",
            PackageError::Io(_) => "vfs.package_io",
        })
    }

    fn severity(&self) -> Severity {
        Severity::Recoverable
    }
}

impl From<io::Error> for PackageError {
    fn from(error: io::Error) -> Self {
        PackageError::Io(error)
    }
}

/// See [`EntryInfo::stored_as`].
pub(crate) type StoredAs = ([u8; 32], u8, u64, u64);

/// What the index says about one entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryInfo {
    path: RelPath,
    method: u8,
    offset: u64,
    stored_len: u64,
    len: u64,
    hash: [u8; 32],
}

impl EntryInfo {
    /// The entry's path.
    pub fn path(&self) -> &RelPath {
        &self.path
    }

    /// The length of the content.
    pub fn len(&self) -> u64 {
        self.len
    }

    /// What the content is known by: its blake3 hash.
    pub fn hash(&self) -> &[u8; 32] {
        &self.hash
    }

    /// The same for all entries that have the same bytes in their packages.
    pub(crate) fn stored_as(&self) -> StoredAs {
        (self.hash, self.method, self.stored_len, self.len)
    }

    /// Reads and verifies the content, which is stored at this place.
    pub(crate) fn read(
        &self,
        source: &dyn RandomRead,
        at: u64,
        max_len: u64,
    ) -> Result<Vec<u8>, PackageError> {
        let too_large = || PackageError::TooLarge {
            len: self.len,
            max: max_len,
        };
        if self.len > max_len {
            return Err(too_large());
        }
        let mut content = zeroed(self.len).ok_or_else(too_large)?;
        let mut stored = Section::new(source, at, self.stored_len);
        if self.method == RAW {
            source.read_at(at, &mut content)?;
        } else {
            decode(&mut stored, &mut content)?;
        }
        if *blake3::hash(&content).as_bytes() != self.hash {
            return Err(PackageError::Corrupt("content hash"));
        }
        Ok(content)
    }

    pub(crate) fn offset(&self) -> u64 {
        self.offset
    }

    /// Whether the content is empty.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The length inside the package.
    pub fn stored_len(&self) -> u64 {
        self.stored_len
    }

    /// Whether the content is stored as a zstd frame.
    pub fn is_compressed(&self) -> bool {
        self.method == ZSTD
    }
}

/// An opened package. Header and index are verified; each entry is verified when read.
pub struct Package {
    source: Arc<dyn RandomRead>,
    head: Head,
    entries: Vec<EntryInfo>,
}

/// What a header says, after its signature was verified.
pub(crate) struct Head {
    // Boxed: the expanded key is large, and packages are moved around.
    pub(crate) signer: Box<VerifyingKey>,
    pub(crate) index_offset: u64,
    pub(crate) index_len: u64,
    pub(crate) index_hash: [u8; 32],
}

impl Head {
    /// Reads the header that begins here.
    pub(crate) fn read(
        source: &dyn RandomRead,
        at: u64,
        trust: &Trust,
    ) -> Result<Self, PackageError> {
        let total = source.len().saturating_sub(at);
        let mut header = [0u8; HEADER_LEN];
        let have = usize::try_from(total).map_or(HEADER_LEN, |total| total.min(HEADER_LEN));
        source.read_at(at, &mut header[..have])?;
        let mut rest = Cursor(&header[..have]);
        if rest.array() != Some(format::MAGIC) {
            return Err(PackageError::NotAPackage);
        }
        match rest.array::<1>() {
            Some([format::VERSION]) => {}
            Some([version]) if version > format::VERSION => return Err(PackageError::Newer),
            _ => return Err(PackageError::NotAPackage),
        }
        let cut = || PackageError::Corrupt("header is cut off");
        if u32::from_le_bytes(rest.array().ok_or_else(cut)?) != 0 {
            return Err(PackageError::Newer);
        }
        let index_offset = u64::from_le_bytes(rest.array().ok_or_else(cut)?);
        let index_len = u64::from_le_bytes(rest.array().ok_or_else(cut)?);
        let index_hash: [u8; 32] = rest.array().ok_or_else(cut)?;
        let signer: [u8; 32] = rest.array().ok_or_else(cut)?;
        let signature: [u8; 64] = rest.array().ok_or_else(cut)?;

        if let Trust::Keys(keys) = trust
            && !keys.iter().any(|key| key.as_bytes() == &signer)
        {
            return Err(PackageError::Untrusted(signer));
        }
        let signer = VerifyingKey::from_bytes(&signer).map_err(|_| PackageError::BadSignature)?;
        let signed = header.first_chunk::<SIGNED_LEN>().ok_or_else(cut)?;
        signer
            .verify_strict(
                &format::signed_message(signed),
                &Signature::from_bytes(&signature),
            )
            .map_err(|_| PackageError::BadSignature)?;
        if index_len > MAX_INDEX {
            return Err(PackageError::Corrupt("index is too large"));
        }
        if index_offset < HEADER_LEN as u64 || index_offset.checked_add(index_len).is_none() {
            return Err(PackageError::Corrupt("file length does not match"));
        }
        Ok(Self {
            signer: Box::new(signer),
            index_offset,
            index_len,
            index_hash,
        })
    }

    /// Reads the index that begins here.
    pub(crate) fn entries(
        &self,
        source: &dyn RandomRead,
        at: u64,
    ) -> Result<Vec<EntryInfo>, PackageError> {
        let end = at.checked_add(self.index_len);
        if end.is_none_or(|end| end > source.len()) {
            return Err(PackageError::Corrupt("index is cut off"));
        }
        let mut index =
            zeroed(self.index_len).ok_or_else(|| io::Error::from(io::ErrorKind::OutOfMemory))?;
        source.read_at(at, &mut index)?;
        if *blake3::hash(&index).as_bytes() != self.index_hash {
            return Err(PackageError::Corrupt("index hash"));
        }
        parse_index(&index, self.index_offset)
    }
}

impl fmt::Debug for Package {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Package")
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl Package {
    /// Verifies the header and the index, without reading any entry.
    pub fn open(source: impl RandomRead + 'static, trust: &Trust) -> Result<Self, PackageError> {
        Self::open_shared(Arc::new(source), trust)
    }

    fn open_shared(source: Arc<dyn RandomRead>, trust: &Trust) -> Result<Self, PackageError> {
        let head = Head::read(&*source, 0, trust)?;
        if head.index_offset.checked_add(head.index_len) != Some(source.len()) {
            return Err(PackageError::Corrupt("file length does not match"));
        }
        let entries = head.entries(&*source, head.index_offset)?;
        Ok(Self {
            source,
            head,
            entries,
        })
    }

    /// The key that signed this package.
    pub fn signer(&self) -> &VerifyingKey {
        &self.head.signer
    }

    /// Where the index is and how long.
    pub(crate) fn index(&self) -> (u64, u64) {
        (self.head.index_offset, self.head.index_len)
    }

    pub(crate) fn index_hash(&self) -> [u8; 32] {
        self.head.index_hash
    }

    pub(crate) fn source(&self) -> &dyn RandomRead {
        &*self.source
    }

    /// Whether both have the same content, whoever signed them.
    pub fn is_same(&self, other: &Self) -> bool {
        self.head.index_hash == other.head.index_hash
    }

    /// Verifies every entry, so that all that could be wrong with the package is known. Nobody
    /// reads compressed ones of more than `max_len` bytes, so those are wrong, too.
    pub fn check(&self, max_len: u64) -> Result<(), PackageError> {
        for entry in &self.entries {
            if entry.method != RAW {
                self.read(&entry.path, max_len)?;
                continue;
            }
            // A film may be larger than the memory.
            let mut hash = blake3::Hasher::new();
            let mut stored = Section::new(&*self.source, entry.offset, entry.len);
            io::copy(&mut stored, &mut hash)?;
            if *hash.finalize().as_bytes() != entry.hash {
                return Err(PackageError::Corrupt("content hash"));
            }
        }
        Ok(())
    }

    /// All entries, ascending by path.
    pub fn entries(&self) -> &[EntryInfo] {
        &self.entries
    }

    /// The entry at exactly this path.
    pub fn entry(&self, path: &RelPath) -> Option<&EntryInfo> {
        let at = self
            .entries
            .binary_search_by(|entry| entry.path.cmp(path))
            .ok()?;
        self.entries.get(at)
    }

    /// Whether any entry lies inside this directory.
    pub(crate) fn has_dir(&self, path: &RelPath) -> bool {
        let prefix = format!("{path}/");
        let at = self
            .entries
            .partition_point(|entry| entry.path.as_str() < prefix.as_str());
        self.entries
            .get(at)
            .is_some_and(|entry| entry.path.as_str().starts_with(&prefix))
    }

    /// An entry to be read bit by bit. Nobody checks its content against its hash, so this is for
    /// sounds and films and not for scripts. A compressed one is read and checked at once, and
    /// must not be longer than `max_len`.
    pub fn stream(
        &self,
        path: &RelPath,
        max_len: u64,
    ) -> Result<Box<dyn RandomRead>, PackageError> {
        match self.entry(path) {
            Some(entry) if entry.method == RAW => Ok(Box::new(Part {
                source: Arc::clone(&self.source),
                start: entry.offset,
                len: entry.len,
            })),
            _ => Ok(Box::new(self.read(path, max_len)?)),
        }
    }

    /// Reads and verifies one entry of at most `max_len` bytes.
    pub fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, PackageError> {
        let entry = self
            .entry(path)
            .ok_or_else(|| PackageError::NotFound(path.clone()))?;
        entry.read(&*self.source, entry.offset, max_len)
    }
}

/// An entry that is stored as it is.
struct Part {
    source: Arc<dyn RandomRead>,
    start: u64,
    len: u64,
}

impl RandomRead for Part {
    fn len(&self) -> u64 {
        self.len
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let end = offset.checked_add(buf.len() as u64);
        if end.is_none_or(|end| end > self.len) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.source.read_at(self.start + offset, buf)
    }
}

/// Decodes exactly one zstd frame that fills `out` and uses up `stored`.
pub(crate) fn decode(stored: &mut impl Read, out: &mut [u8]) -> Result<(), PackageError> {
    const BAD: PackageError = PackageError::Corrupt("zstd frame");
    // The decoder reports a source failure as its own, so it is kept aside.
    let mut stored = BufReader::with_capacity(
        4096,
        Watch {
            inner: stored,
            error: None,
        },
    );
    let mut decoder = FrameDecoder::new();
    decoder.set_max_window_size(MAX_WINDOW);
    let result = (|| {
        let mut frame =
            StreamingDecoder::new_with_decoder(&mut stored, &mut decoder).map_err(|_| BAD)?;
        frame.read_exact(out).map_err(|_| BAD)?;
        // Also drives the decoder to the end of the frame.
        if frame.read(&mut [0]).map_err(|_| BAD)? != 0 {
            return Err(BAD);
        }
        Ok(())
    })();
    let left_over = result.is_ok() && stored.read(&mut [0])? != 0;
    if let Some(error) = stored.into_inner().error {
        return Err(PackageError::Io(error));
    }
    if left_over {
        return Err(BAD);
    }
    result
}

struct Watch<'a, R> {
    inner: &'a mut R,
    error: Option<io::Error>,
}

impl<R: Read> Read for Watch<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf).map_err(|error| {
            let kind = error.kind();
            if kind != io::ErrorKind::Interrupted {
                self.error = Some(error);
            }
            kind.into()
        })
    }
}

/// The stored bytes of one entry as a stream, so they need no buffer of their own.
pub(crate) struct Section<'a> {
    source: &'a dyn RandomRead,
    at: u64,
    left: u64,
}

impl<'a> Section<'a> {
    pub(crate) fn new(source: &'a dyn RandomRead, at: u64, left: u64) -> Self {
        Self { source, at, left }
    }
}

impl Read for Section<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = usize::try_from(self.left).map_or(buf.len(), |left| left.min(buf.len()));
        self.source.read_at(self.at, &mut buf[..len])?;
        self.at += len as u64;
        self.left -= len as u64;
        Ok(len)
    }
}

/// A zero filled buffer, or `None` when the system cannot give that much.
fn zeroed(len: u64) -> Option<Vec<u8>> {
    let size = usize::try_from(len).ok()?;
    let mut data = Vec::new();
    data.try_reserve_exact(size).ok()?;
    data.resize(size, 0);
    Some(data)
}

struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (part, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(part)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
}

fn parse_index(index: &[u8], data_end: u64) -> Result<Vec<EntryInfo>, PackageError> {
    let cut = || PackageError::Corrupt("index is cut off");
    let mut rest = Cursor(index);
    let count = u32::from_le_bytes(rest.array().ok_or_else(cut)?) as usize;
    // Each entry has at least one path byte, which bounds what a count can reserve.
    if count > rest.0.len() / (ENTRY_FIXED + 1) {
        return Err(cut());
    }
    let mut entries: Vec<EntryInfo> = Vec::new();
    entries
        .try_reserve_exact(count)
        .map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
    let mut parents = Vec::new();
    let mut previous = "";
    let mut offset = HEADER_LEN as u64;
    for _ in 0..count {
        let path_len = u16::from_le_bytes(rest.array().ok_or_else(cut)?);
        let path = rest.take(path_len.into()).ok_or_else(cut)?;
        let path =
            std::str::from_utf8(path).map_err(|_| PackageError::Corrupt("path is not text"))?;
        // Also refuses the empty path, so the first comparison needs no special case.
        if path <= previous {
            return Err(PackageError::Corrupt("paths are not in order"));
        }
        previous = path;
        if format::nests(&mut parents, path).is_some() {
            return Err(PackageError::Corrupt("an entry is inside another"));
        }
        let path = RelPath::new(path).map_err(|_| PackageError::Corrupt("bad path"))?;
        let [method] = rest.array().ok_or_else(cut)?;
        let stored_len = u64::from_le_bytes(rest.array().ok_or_else(cut)?);
        let len = u64::from_le_bytes(rest.array().ok_or_else(cut)?);
        let hash = rest.array().ok_or_else(cut)?;
        match method {
            RAW if stored_len != len => return Err(PackageError::Corrupt("raw lengths differ")),
            RAW | ZSTD => {}
            _ => return Err(PackageError::Corrupt("unknown method")),
        }
        let end = offset
            .checked_add(stored_len)
            .filter(|end| *end <= data_end)
            .ok_or(PackageError::Corrupt("entry reaches past the data"))?;
        if method == ZSTD && stored_len > format::max_frame(len) {
            return Err(PackageError::Corrupt("zstd frame is padded"));
        }
        entries.push(EntryInfo {
            path,
            method,
            offset,
            stored_len,
            len,
            hash,
        });
        offset = end;
    }
    if !rest.0.is_empty() {
        return Err(PackageError::Corrupt("bytes left in the index"));
    }
    if offset != data_end {
        return Err(PackageError::Corrupt("unused data"));
    }
    Ok(entries)
}
