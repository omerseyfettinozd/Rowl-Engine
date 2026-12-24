use std::sync::Arc;

use rowl_platform::{Claim, FileError, FileErrorKind, RelPath, Storage};

use crate::change::hash;
use crate::history::{Entry, HistoryError, Texts};

const FOLDER: &str = ".rowl/history";
/// Nothing in here comes near this.
const MAX_FILE: u64 = 1 << 30;
const MAGIC: &[u8] = b"rowl.history/1\n";

/// The files of a history: `1.base`, `1.journal` and `objects/<hash>`. The number goes up when old
/// entries are put together.
pub(crate) struct Store {
    storage: Arc<dyn Storage>,
    number: u32,
    _claim: Claim,
}

/// What was there.
pub(crate) struct Saved {
    pub base: Texts,
    pub entries: Vec<Entry>,
}

fn path(name: &str) -> Result<RelPath, HistoryError> {
    let bad = |_| HistoryError::Damaged(name.to_owned());
    RelPath::new(&format!("{FOLDER}/{name}")).map_err(bad)
}

fn pack(texts: &Texts) -> Vec<u8> {
    let mut plain = Vec::new();
    for (path, bytes) in texts {
        for part in [path.as_bytes(), bytes] {
            plain.extend_from_slice(&(part.len() as u64).to_le_bytes());
            plain.extend_from_slice(part);
        }
    }
    let level = ruzstd::encoding::CompressionLevel::Fastest;
    let mut file = MAGIC.to_vec();
    file.extend_from_slice(blake3::hash(&plain).as_bytes());
    file.extend(ruzstd::encoding::compress_to_vec(&*plain, level));
    file
}

fn unpack(file: &[u8]) -> Option<Texts> {
    let (sum, rest) = file.strip_prefix(MAGIC)?.split_at_checked(32)?;
    let mut plain = Vec::new();
    let mut decoder = ruzstd::decoding::StreamingDecoder::new(rest).ok()?;
    std::io::copy(&mut decoder, &mut plain).ok()?;
    if blake3::hash(&plain).as_bytes() != sum {
        return None;
    }
    let mut rest = plain.as_slice();
    let mut part = || {
        let (size, after) = rest.split_first_chunk::<8>()?;
        let size = usize::try_from(u64::from_le_bytes(*size)).ok()?;
        let (part, after) = after.split_at_checked(size)?;
        rest = after;
        Some(part.to_vec())
    };
    let mut texts = Texts::new();
    while let Some(path) = part() {
        texts.insert(String::from_utf8(path).ok()?, part()?);
    }
    Some(texts)
}

fn line(entry: &Entry) -> Result<Vec<u8>, HistoryError> {
    let mut line =
        serde_json::to_vec(entry).map_err(|error| HistoryError::Damaged(error.to_string()))?;
    line.push(b'\n');
    Ok(line)
}

impl Store {
    /// `None` when somebody else writes there already, or nobody can.
    pub(crate) fn open(
        storage: Arc<dyn Storage>,
    ) -> Result<Option<(Self, Option<Saved>)>, HistoryError> {
        let claim = match storage.claim(&path("lock")?) {
            // A project that can only be looked at.
            Err(error) if error.kind() == FileErrorKind::Denied => None,
            claim => claim?,
        };
        let Some(claim) = claim else { return Ok(None) };
        let mut store = Self {
            storage,
            number: 0,
            _claim: claim,
        };
        // The newest that is whole counts; one that was not finished has no journal yet.
        let mut numbers = store.numbers()?;
        numbers.sort_unstable();
        store.number = numbers.last().copied().unwrap_or(0);
        let saved = match store.number {
            0 => None,
            _ => store.read()?,
        };
        Ok(Some((store, saved)))
    }

    fn numbers(&self) -> Result<Vec<u32>, HistoryError> {
        let folder = RelPath::new(FOLDER).map_err(|_| HistoryError::Damaged(FOLDER.to_owned()))?;
        let files = match self.storage.list(Some(&folder)) {
            Err(error) if error.kind() == FileErrorKind::NotFound => Vec::new(),
            files => files?,
        };
        let names = files.iter().filter_map(|file| {
            let number = file.name.strip_suffix(".journal")?;
            number.parse().ok()
        });
        Ok(names.collect())
    }

    /// `None` when it is damaged. Its files stay then, and a new history begins beside them.
    fn read(&self) -> Result<Option<Saved>, HistoryError> {
        let journal = path(&format!("{}.journal", self.number))?;
        let mut lines = self.storage.read(&journal, MAX_FILE)?;
        let base = path(&format!("{}.base", self.number))?;
        let base = match self.storage.read(&base, MAX_FILE) {
            Ok(base) => unpack(&base),
            Err(error) if error.kind() == FileErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        let Some(base) = base else { return Ok(None) };
        // A line without an end was being written when the power went.
        let whole = lines.iter().rposition(|byte| *byte == b'\n');
        let whole = whole.map_or(0, |end| end + 1);
        if whole < lines.len() {
            lines.truncate(whole);
            self.storage.write(&journal, &lines)?;
        }
        let lines = lines.split(|byte| *byte == b'\n');
        let lines = lines.filter(|line| !line.is_empty());
        let entries: Result<Vec<Entry>, _> = lines.map(serde_json::from_slice).collect();
        Ok(entries.ok().map(|entries| Saved { base, entries }))
    }

    /// Begins anew from these texts, with entries that are known already.
    pub(crate) fn begin(&mut self, base: &Texts, entries: &[Entry]) -> Result<(), HistoryError> {
        let old = self.number;
        let number = old + 1;
        // Nobody wants to see this in the changes of a version control.
        self.storage.write(&path(".gitignore")?, b"*\n")?;
        let base = pack(base);
        self.storage
            .write(&path(&format!("{number}.base"))?, &base)?;
        let mut lines = Vec::new();
        for entry in entries {
            lines.extend(line(entry)?);
        }
        let journal = path(&format!("{number}.journal"))?;
        self.storage.write(&journal, &lines)?;
        self.number = number;
        Ok(())
    }

    /// Takes away the files from before [`Store::begin`].
    pub(crate) fn forget_last(&self) -> Result<(), HistoryError> {
        let old = self.number - 1;
        // Without its journal a base does not count.
        for kind in ["journal", "base"] {
            self.remove(&path(&format!("{old}.{kind}"))?)?;
        }
        Ok(())
    }

    fn remove(&self, path: &RelPath) -> Result<(), FileError> {
        match self.storage.remove(path) {
            Err(error) if error.kind() == FileErrorKind::NotFound => Ok(()),
            done => done,
        }
    }

    pub(crate) fn begun(&self) -> bool {
        self.number > 0
    }

    pub(crate) fn append(&self, entry: &Entry) -> Result<(), HistoryError> {
        let journal = path(&format!("{}.journal", self.number))?;
        self.storage.append(&journal, &line(entry)?)?;
        Ok(())
    }

    /// Keeps something that is about to leave the project.
    pub(crate) fn keep(&self, bytes: &[u8]) -> Result<(), HistoryError> {
        let path = path(&format!("objects/{}", hash(bytes)))?;
        match self.storage.open(&path, MAX_FILE) {
            Ok(_) => Ok(()),
            Err(_) => Ok(self.storage.write(&path, bytes)?),
        }
    }

    pub(crate) fn kept(&self, hash_of: &str) -> Result<Option<Vec<u8>>, HistoryError> {
        match self
            .storage
            .read(&path(&format!("objects/{hash_of}"))?, MAX_FILE)
        {
            Ok(bytes) if hash(&bytes) == hash_of => Ok(Some(bytes)),
            Ok(_) => Err(HistoryError::Damaged(hash_of.to_owned())),
            Err(error) if error.kind() == FileErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Takes away all objects but these.
    pub(crate) fn only(&self, wanted: impl Fn(&str) -> bool) -> Result<(), HistoryError> {
        let objects = match self.storage.list(Some(&path("objects")?)) {
            Err(error) if error.kind() == FileErrorKind::NotFound => return Ok(()),
            objects => objects?,
        };
        for object in objects.iter().filter(|object| !wanted(&object.name)) {
            self.remove(&path(&format!("objects/{}", object.name))?)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_base_comes_back_as_it_was_or_not_at_all() {
        let texts = Texts::from([
            ("a.json".to_owned(), b"{}".repeat(9000)),
            ("empty".to_owned(), Vec::new()),
            ("odd".to_owned(), vec![0xff, 0, 1]),
        ]);
        let file = pack(&texts);
        assert!(file.len() < 2000, "{}", file.len());
        assert_eq!(unpack(&file), Some(texts));
        for at in [0, 20, file.len() - 1] {
            let mut broken = file.clone();
            broken[at] ^= 1;
            assert_eq!(unpack(&broken), None, "{at}");
        }
        assert_eq!(unpack(&file[..file.len() - 3]), None);
        assert_eq!(unpack(&pack(&Texts::new())), Some(Texts::new()));
    }
}
