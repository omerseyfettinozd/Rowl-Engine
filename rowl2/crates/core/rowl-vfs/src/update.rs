//! What makes a new version of a package out of an older one.
//!
//! An update holds the header and the index of the new package and those entries that are not in
//! the older ones. So what comes out is the new package byte by byte, with the signature that its
//! author gave it, and an update needs none of its own.
//!
//! ```text
//! magic 7, version 1 | header of the package | its index | for each entry 1 if it is here, else 0
//! | the stored bytes of the entries that are here
//! ```

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::sync::Arc;

use ed25519_dalek::VerifyingKey as PublicKey;
use rowl_platform::{RandomRead, RelPath};

use crate::format::HEADER_LEN;
use crate::package::{EntryInfo, Head, Package, PackageError, Section, Trust};

const MAGIC: [u8; 7] = *b"ROWLUPD";
const VERSION: u8 = 1;
const START: u64 = MAGIC.len() as u64 + 1;

/// Writes what somebody with any of the `older` packages needs for the `new` one; everything if
/// there are none. Tells how many
/// entries that are.
pub fn write_update(
    new: &Package,
    older: &[&[EntryInfo]],
    out: &mut impl Write,
) -> Result<usize, PackageError> {
    out.write_all(&MAGIC)?;
    out.write_all(&[VERSION])?;
    copy(new, 0, HEADER_LEN as u64, out)?;
    let (at, len) = new.index();
    copy(new, at, len, out)?;
    let older: Vec<HashSet<_>> = older
        .iter()
        .map(|old| old.iter().map(EntryInfo::stored_as).collect())
        .collect();
    let known = |entry: &EntryInfo| {
        !older.is_empty() && older.iter().all(|old| old.contains(&entry.stored_as()))
    };
    let needed: Vec<bool> = new.entries().iter().map(|entry| !known(entry)).collect();
    let marks: Vec<u8> = needed.iter().copied().map(u8::from).collect();
    out.write_all(&marks)?;
    let entries = new.entries().iter().zip(&needed);
    for (entry, _) in entries.filter(|(_, needed)| **needed) {
        copy(new, entry.offset(), entry.stored_len(), out)?;
    }
    out.flush()?;
    Ok(needed.into_iter().filter(|needed| *needed).count())
}

fn copy(from: &Package, at: u64, len: u64, out: &mut impl Write) -> io::Result<()> {
    pour(from.source(), at, len, out, &mut |_| true).map(drop)
}

/// So many bytes are copied at once.
const PIECE: usize = 1 << 20;

/// Copies a part of a source. `told` hears of every piece and says whether to go on.
fn pour(
    source: &dyn RandomRead,
    at: u64,
    len: u64,
    out: &mut impl Write,
    told: &mut dyn FnMut(u64) -> bool,
) -> io::Result<bool> {
    let mut from = Section::new(source, at, len);
    // Most entries are much smaller than one piece.
    let mut piece = vec![0; usize::try_from(len).map_or(PIECE, |len| len.clamp(1, PIECE))];
    loop {
        let read = io::Read::read(&mut from, &mut piece)?;
        if read == 0 {
            return Ok(true);
        }
        out.write_all(&piece[..read])?;
        if !told(read as u64) {
            return Ok(false);
        }
    }
}

/// An opened update. Its header and index are verified, but none of the entries.
pub struct Update {
    source: Arc<dyn RandomRead>,
    head: Head,
    entries: Vec<EntryInfo>,
    /// Where each entry is in the update, if it is there.
    here: Vec<Option<u64>>,
}

impl std::fmt::Debug for Update {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let here = self.here.iter().flatten().count();
        f.debug_struct("Update")
            .field("entries", &self.entries.len())
            .field("here", &here)
            .finish_non_exhaustive()
    }
}

impl Update {
    /// Verifies the header and the index of the new package.
    pub fn open(source: impl RandomRead + 'static, trust: &Trust) -> Result<Self, PackageError> {
        const CUT: PackageError = PackageError::Corrupt("update is cut off");
        let source: Arc<dyn RandomRead> = Arc::new(source);
        let mut start = [0; START as usize];
        if source.len() < START {
            return Err(PackageError::NotAPackage);
        }
        source.read_at(0, &mut start)?;
        if start[..MAGIC.len()] != MAGIC || start[MAGIC.len()] == 0 {
            return Err(PackageError::NotAPackage);
        }
        if start[MAGIC.len()] > VERSION {
            return Err(PackageError::Newer);
        }
        let head = Head::read(&*source, START, trust)?;
        let index_at = START + HEADER_LEN as u64;
        let entries = head.entries(&*source, index_at)?;
        let marks_at = index_at + head.index_len;
        let mut at = marks_at + entries.len() as u64;
        if at > source.len() {
            return Err(CUT);
        }
        let mut marks = vec![0; entries.len()];
        source.read_at(marks_at, &mut marks)?;
        let mut here = Vec::with_capacity(entries.len());
        for (entry, mark) in entries.iter().zip(marks) {
            here.push(match mark {
                0 => None,
                1 => {
                    let place = at;
                    let end = at.checked_add(entry.stored_len());
                    at = end.filter(|end| *end <= source.len()).ok_or(CUT)?;
                    Some(place)
                }
                _ => return Err(PackageError::Corrupt("unknown mark")),
            });
        }
        if at != source.len() {
            return Err(PackageError::Corrupt("bytes left in the update"));
        }
        Ok(Self {
            source,
            head,
            entries,
            here,
        })
    }

    /// How long the new package is.
    pub fn len(&self) -> u64 {
        self.head.index_offset + self.head.index_len
    }

    /// Never: a package has a header.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The key that signed the new package.
    pub fn signer(&self) -> &PublicKey {
        &self.head.signer
    }

    /// What is in the new package, ascending by path.
    pub fn entries(&self) -> &[EntryInfo] {
        &self.entries
    }

    /// The content of an entry of at most `max_len` bytes; `None` if older ones have it.
    pub fn read(&self, path: &RelPath, max_len: u64) -> Result<Option<Vec<u8>>, PackageError> {
        let at = self
            .entries
            .binary_search_by(|entry| entry.path().cmp(path));
        let at = at.map_err(|_| PackageError::NotFound(path.clone()))?;
        let (Some(entry), Some(here)) = (self.entries.get(at), self.here.get(at)) else {
            return Err(PackageError::NotFound(path.clone()));
        };
        let read = here.map(|place| entry.read(&*self.source, place, max_len));
        read.transpose()
    }

    /// Writes the same without any entry: what is left to know of a package that was unpacked.
    pub fn write_index(&self, out: &mut impl Write) -> Result<(), PackageError> {
        let len = START + HEADER_LEN as u64 + self.head.index_len;
        pour(&*self.source, 0, len, out, &mut |_| true)?;
        out.write_all(&vec![0; self.entries.len()])?;
        Ok(out.flush()?)
    }

    /// Whether this package is the new one already.
    pub fn is_done(&self, package: &Package) -> bool {
        self.head.index_hash == package.index_hash()
    }

    /// Writes the new package. `told` hears how many bytes were written since the last time, and
    /// says whether to go on; the answer is whether everything was written. Whoever wants to use
    /// the new package has to open and [`Package::check`] it: damaged entries are copied as they
    /// are.
    pub fn apply(
        &self,
        old: &Package,
        out: &mut impl Write,
        mut told: impl FnMut(u64) -> bool,
    ) -> Result<bool, PackageError> {
        let known: HashMap<_, _> = old
            .entries()
            .iter()
            .map(|entry| (entry.stored_as(), entry.offset()))
            .collect();
        // First of all, so that nobody waits for something that cannot be done.
        let mut places: Vec<(&dyn RandomRead, u64)> = Vec::with_capacity(self.entries.len());
        for (entry, here) in self.entries.iter().zip(&self.here) {
            places.push(match here {
                Some(at) => (&*self.source, *at),
                None => {
                    let same = known.get(&entry.stored_as());
                    (old.source(), *same.ok_or(PackageError::OtherBase)?)
                }
            });
        }
        let index = (
            self.source.as_ref(),
            START + HEADER_LEN as u64,
            self.head.index_len,
        );
        let entries = places.into_iter().zip(&self.entries);
        let entries = entries.map(|((source, at), entry)| (source, at, entry.stored_len()));
        let header = (self.source.as_ref(), START, HEADER_LEN as u64);
        for (source, at, len) in [header].into_iter().chain(entries).chain([index]) {
            if !pour(source, at, len, out, &mut told)? {
                return Ok(false);
            }
        }
        out.flush()?;
        Ok(true)
    }
}
