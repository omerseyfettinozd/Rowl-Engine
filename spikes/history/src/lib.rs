//! K36 spike: the editor's project history store (`<project>/.rowl/history/`).
//!
//! - Every edit is a command. The journal entry is written first (write-ahead, fsync), then the
//!   project files are replaced atomically (temp file + fsync + rename + directory fsync).
//!   On open, only the last entry can be half-applied; it is rolled forward.
//! - Objects are content-addressed (blake3 of the raw bytes), zstd-compressed, optionally stored as
//!   a delta against the file's previous version (zstd with the old bytes as a raw dictionary).
//! - Undo/redo stacks are rebuilt from the journal, so they survive closing the editor.
//! - Points (automatic and named), revert of the whole project or one file, trial branch.
//! - Retention compaction (all changes for 1 day, hourly for 7 days, daily for 30 days, named
//!   points forever) and mark-and-sweep garbage collection.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Hex blake3 of the raw content. Empty string = file absent.
pub type Hash = String;
pub type Tree = BTreeMap<String, Hash>;

pub const HOUR: u64 = 3_600_000;
pub const DAY: u64 = 24 * HOUR;
const TMP: &str = ".rowltmp";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Change {
    pub path: String,
    pub before: Hash,
    pub after: Hash,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    /// Base state: everything before it was compacted away. Clears the undo/redo stacks.
    Checkpoint { seq: u64, t: u64, tree: Hash },
    Cmd { seq: u64, t: u64, label: String, changes: Vec<Change> },
    Undo { seq: u64, t: u64, target: u64, changes: Vec<Change> },
    Redo { seq: u64, t: u64, target: u64, changes: Vec<Change> },
    Point { seq: u64, t: u64, label: String, named: bool, tree: Hash },
    TrialBegin { seq: u64, t: u64, tree: Hash },
    TrialEnd { seq: u64, t: u64, accepted: bool },
}

impl Entry {
    pub fn seq(&self) -> u64 {
        match self {
            Entry::Checkpoint { seq, .. }
            | Entry::Cmd { seq, .. }
            | Entry::Undo { seq, .. }
            | Entry::Redo { seq, .. }
            | Entry::Point { seq, .. }
            | Entry::TrialBegin { seq, .. }
            | Entry::TrialEnd { seq, .. } => *seq,
        }
    }
    pub fn t(&self) -> u64 {
        match self {
            Entry::Checkpoint { t, .. }
            | Entry::Cmd { t, .. }
            | Entry::Undo { t, .. }
            | Entry::Redo { t, .. }
            | Entry::Point { t, .. }
            | Entry::TrialBegin { t, .. }
            | Entry::TrialEnd { t, .. } => *t,
        }
    }
    pub fn changes(&self) -> &[Change] {
        match self {
            Entry::Cmd { changes, .. } | Entry::Undo { changes, .. } | Entry::Redo { changes, .. } => changes,
            _ => &[],
        }
    }
    fn trees(&self) -> Option<&Hash> {
        match self {
            Entry::Checkpoint { tree, .. } | Entry::Point { tree, .. } | Entry::TrialBegin { tree, .. } => Some(tree),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Opts {
    pub sync: bool,
    pub delta: bool,
    pub max_depth: u8,
    pub level: i32,
}
impl Default for Opts {
    fn default() -> Self {
        Opts { sync: true, delta: true, max_depth: 32, level: 3 }
    }
}

#[derive(Default, Debug, Clone, Serialize)]
pub struct OpenStats {
    pub entries: usize,
    pub rolled_forward: u64,
    pub torn_bytes: u64,
    pub tmp_removed: u64,
    pub external: u64,
}

#[derive(Default, Debug, Clone, Serialize)]
pub struct CompactStats {
    pub entries_before: usize,
    pub entries_after: usize,
    pub kept_points: usize,
    pub objects_before: usize,
    pub objects_after: usize,
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub repacked: usize,
    pub ms: f64,
}

pub fn hash(b: &[u8]) -> Hash {
    blake3::hash(b).to_hex().to_string()
}

fn tmp_of(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(TMP);
    PathBuf::from(s)
}

fn sync_dir(p: &Path) -> io::Result<()> {
    File::open(p)?.sync_all()
}

/// Temp file + fsync + rename + directory fsync: a reader (or a crash) sees the old or the new file, never half.
pub fn atomic_write(path: &Path, bytes: &[u8], sync: bool) -> io::Result<()> {
    atomic_write_via(path, &tmp_of(path), bytes, sync)
}

/// Same, with the temp file elsewhere on the same file system (objects use one `tmp/` folder,
/// so crash cleanup never has to walk the object store).
pub fn atomic_write_via(path: &Path, tmp: &Path, bytes: &[u8], sync: bool) -> io::Result<()> {
    let tmp = tmp.to_path_buf();
    {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        if sync {
            f.sync_all()?;
        }
    }
    fs::rename(&tmp, path)?;
    if sync {
        sync_dir(path.parent().unwrap())?;
    }
    Ok(())
}

pub fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        if e.file_type()?.is_dir() {
            walk(&p, out)?;
        } else {
            out.push(p);
        }
    }
    Ok(())
}

/// Project files only (`.rowl/` skipped).
pub fn walk_project(root: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for e in fs::read_dir(root)? {
        let e = e?;
        if e.file_name() == ".rowl" {
            continue;
        }
        let p = e.path();
        if e.file_type()?.is_dir() {
            walk(&p, out)?;
        } else {
            out.push(p);
        }
    }
    Ok(())
}

pub fn dir_size(dir: &Path) -> (usize, u64) {
    let mut v = Vec::new();
    let _ = walk(dir, &mut v);
    (v.len(), v.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum())
}

pub struct Store {
    pub root: PathBuf,
    hist: PathBuf,
    journal: File,
    pub entries: Vec<Entry>,
    by_seq: HashMap<u64, usize>,
    next_seq: u64,
    undo: Vec<u64>,
    redo: Vec<u64>,
    /// Known current state of touched files: hash and bytes (the bytes are the next delta base).
    cur: HashMap<String, (Hash, Option<Vec<u8>>)>,
    pub opts: Opts,
    /// Fake clock (ms) for retention tests.
    pub now: Option<u64>,
    pub open_stats: OpenStats,
    /// Last tree manifest written: the next one is stored as a delta against it.
    last_tree: Option<(Hash, Vec<u8>)>,
}

impl Store {
    pub fn open(root: &Path, opts: Opts) -> io::Result<Store> {
        let hist = root.join(".rowl/history");
        fs::create_dir_all(hist.join("objects"))?;
        fs::create_dir_all(hist.join("tmp"))?;
        let mut st = OpenStats::default();
        // 1. Leftover temp files from a crash are never valid data. Project files keep their temp
        //    next to them; objects use `history/tmp/`. The object store itself is not walked.
        let mut files = Vec::new();
        walk_project(root, &mut files)?;
        walk(&hist.join("tmp"), &mut files)?;
        for f in files.iter().filter(|p| p.to_string_lossy().ends_with(TMP)) {
            fs::remove_file(f)?;
            st.tmp_removed += 1;
        }
        // 2. Journal: only newline-terminated lines count; a torn tail is cut off.
        let jp = hist.join("journal.log");
        let mut bytes = Vec::new();
        if let Ok(mut f) = File::open(&jp) {
            f.read_to_end(&mut bytes)?;
        }
        let good = bytes.iter().rposition(|&b| b == b'\n').map(|i| i + 1).unwrap_or(0);
        if good < bytes.len() {
            st.torn_bytes = (bytes.len() - good) as u64;
            let f = OpenOptions::new().write(true).create(true).truncate(false).open(&jp)?;
            f.set_len(good as u64)?;
            f.sync_all()?;
        }
        let mut entries = Vec::new();
        for (n, line) in bytes[..good].split(|&b| b == b'\n').enumerate() {
            if line.is_empty() {
                continue;
            }
            let e: Entry = serde_json::from_slice(line)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("günlük satır {}: {e}", n + 1)))?;
            entries.push(e);
        }
        let journal = OpenOptions::new().append(true).create(true).open(&jp)?;
        if opts.sync {
            sync_dir(&hist)?;
        }
        let mut s = Store {
            root: root.to_path_buf(),
            hist,
            journal,
            entries: Vec::new(),
            by_seq: HashMap::new(),
            next_seq: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            cur: HashMap::new(),
            opts,
            now: None,
            open_stats: OpenStats::default(),
            last_tree: None,
        };
        s.set_entries(entries);
        st.entries = s.entries.len();
        if s.entries.is_empty() {
            // First open: the project as it is becomes the base.
            let th = s.snapshot()?;
            let (seq, t) = s.next();
            s.append(Entry::Checkpoint { seq, t, tree: th })?;
        } else if let Some(last) = s.entries.last().cloned() {
            // 3. Roll the last command forward (files are written only after its entry is durable).
            for c in last.changes() {
                let now = s.current(&c.path)?;
                if now == c.after {
                    continue;
                }
                if now == c.before {
                    s.write_file(&c.path, &c.after, None)?;
                    st.rolled_forward += 1;
                } else {
                    st.external += 1;
                }
            }
        }
        s.open_stats = st;
        Ok(s)
    }

    fn set_entries(&mut self, entries: Vec<Entry>) {
        self.entries = entries;
        self.by_seq = self.entries.iter().enumerate().map(|(i, e)| (e.seq(), i)).collect();
        self.next_seq = self.entries.last().map(|e| e.seq() + 1).unwrap_or(1);
        self.undo.clear();
        self.redo.clear();
        for e in &self.entries {
            match e {
                Entry::Cmd { seq, .. } => {
                    self.undo.push(*seq);
                    self.redo.clear();
                }
                Entry::Undo { target, .. } => {
                    if self.undo.last() == Some(target) {
                        self.undo.pop();
                        self.redo.push(*target);
                    }
                }
                Entry::Redo { target, .. } => {
                    if self.redo.last() == Some(target) {
                        self.redo.pop();
                        self.undo.push(*target);
                    }
                }
                Entry::Checkpoint { .. } => {
                    self.undo.clear();
                    self.redo.clear();
                }
                _ => {}
            }
        }
    }

    pub fn stacks(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    fn next(&mut self) -> (u64, u64) {
        let seq = self.next_seq;
        self.next_seq += 1;
        let t = self.now.unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
        });
        (seq, t)
    }

    fn append(&mut self, e: Entry) -> io::Result<()> {
        let mut line = serde_json::to_vec(&e).unwrap();
        line.push(b'\n');
        self.journal.write_all(&line)?;
        if self.opts.sync {
            self.journal.sync_data()?;
        }
        self.by_seq.insert(e.seq(), self.entries.len());
        self.entries.push(e);
        Ok(())
    }

    fn obj_path(&self, h: &str) -> PathBuf {
        self.hist.join("objects").join(&h[..2]).join(&h[2..])
    }

    fn depth_of(&self, h: &str) -> u8 {
        let mut b = [0u8; 6];
        match File::open(self.obj_path(h)).and_then(|mut f| f.read_exact(&mut b)) {
            Ok(()) if b[0] == b'D' => b[5],
            _ => 0,
        }
    }

    /// Object layout: kind ('F' full | 'D' delta), u32 LE raw size, ['D': u8 depth, 64-byte base hash], zstd data.
    pub fn put_blob(&mut self, content: &[u8], base: Option<(&str, &[u8])>) -> io::Result<Hash> {
        let h = hash(content);
        let p = self.obj_path(&h);
        if p.exists() {
            return Ok(h);
        }
        let mut out = Vec::with_capacity(content.len() / 4 + 80);
        let delta_base = base.filter(|(bh, _)| self.opts.delta && !bh.is_empty() && *bh != h);
        let depth = delta_base.map(|(bh, _)| self.depth_of(bh)).unwrap_or(0);
        match delta_base {
            Some((bh, bytes)) if depth < self.opts.max_depth => {
                let z = zstd::bulk::Compressor::with_dictionary(self.opts.level, bytes)?.compress(content)?;
                out.push(b'D');
                out.extend_from_slice(&(content.len() as u32).to_le_bytes());
                out.push(depth + 1);
                out.extend_from_slice(bh.as_bytes());
                out.extend_from_slice(&z);
            }
            _ => {
                out.push(b'F');
                out.extend_from_slice(&(content.len() as u32).to_le_bytes());
                out.extend_from_slice(&zstd::bulk::compress(content, self.opts.level)?);
            }
        }
        fs::create_dir_all(p.parent().unwrap())?;
        let tmp = self.hist.join("tmp").join(format!("{h}{TMP}"));
        atomic_write_via(&p, &tmp, &out, self.opts.sync)?;
        Ok(h)
    }

    fn read_obj(&self, h: &str) -> io::Result<Vec<u8>> {
        let mut b = Vec::new();
        File::open(self.obj_path(h))?.read_to_end(&mut b)?;
        Ok(b)
    }

    pub fn get_blob(&self, h: &str) -> io::Result<Vec<u8>> {
        let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, format!("nesne {}: {m}", &h[..12.min(h.len())]));
        let b = self.read_obj(h)?;
        if b.len() < 5 {
            return Err(bad("kısa"));
        }
        let size = u32::from_le_bytes(b[1..5].try_into().unwrap()) as usize;
        let out = match b[0] {
            b'F' => zstd::bulk::decompress(&b[5..], size)?,
            b'D' if b.len() >= 70 => {
                let base_h = std::str::from_utf8(&b[6..70]).map_err(|_| bad("taban"))?;
                let base = self.get_blob(base_h)?;
                zstd::bulk::Decompressor::with_dictionary(&base)?.decompress(&b[70..], size)?
            }
            _ => return Err(bad("tür")),
        };
        if hash(&out) != h {
            return Err(bad("özet tutmuyor"));
        }
        Ok(out)
    }

    fn base_of(&self, h: &str) -> Option<String> {
        let b = self.read_obj(h).ok()?;
        (b.first() == Some(&b'D') && b.len() >= 70).then(|| String::from_utf8_lossy(&b[6..70]).into_owned())
    }

    /// Current hash of a project file (cached after the first read).
    pub fn current(&mut self, rel: &str) -> io::Result<Hash> {
        if let Some((h, _)) = self.cur.get(rel) {
            return Ok(h.clone());
        }
        let (h, bytes) = match fs::read(self.root.join(rel)) {
            Ok(b) => (hash(&b), Some(b)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (String::new(), None),
            Err(e) => return Err(e),
        };
        self.cur.insert(rel.to_string(), (h.clone(), bytes));
        Ok(h)
    }

    fn write_file(&mut self, rel: &str, after: &str, content: Option<Vec<u8>>) -> io::Result<()> {
        let p = self.root.join(rel);
        if after.is_empty() {
            match fs::remove_file(&p) {
                Ok(()) => {
                    if self.opts.sync {
                        sync_dir(p.parent().unwrap())?;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            self.cur.insert(rel.to_string(), (String::new(), None));
            return Ok(());
        }
        let bytes = match content {
            Some(b) => b,
            None => self.get_blob(after)?,
        };
        fs::create_dir_all(p.parent().unwrap())?;
        atomic_write(&p, &bytes, self.opts.sync)?;
        self.cur.insert(rel.to_string(), (after.to_string(), Some(bytes)));
        Ok(())
    }

    /// One user action = one command (may touch several files). `None` deletes the file.
    pub fn command(&mut self, label: &str, writes: Vec<(String, Option<Vec<u8>>)>) -> io::Result<u64> {
        let mut changes = Vec::new();
        let mut contents = Vec::new();
        for (path, content) in writes {
            let before = self.current(&path)?;
            // A file that existed before history started has no object yet: store it so undo works.
            self.ensure_blob(&path, &before)?;
            let after = match &content {
                Some(c) => {
                    let base = self.cur.get(&path).and_then(|(h, b)| b.clone().map(|b| (h.clone(), b)));
                    self.put_blob(c, base.as_ref().map(|(h, b)| (h.as_str(), b.as_slice())))?
                }
                None => String::new(),
            };
            if before == after {
                continue;
            }
            changes.push(Change { path, before, after });
            contents.push(content);
        }
        if changes.is_empty() {
            return Ok(0);
        }
        let (seq, t) = self.next();
        self.append(Entry::Cmd { seq, t, label: label.to_string(), changes: changes.clone() })?;
        for (c, content) in changes.iter().zip(contents) {
            self.write_file(&c.path, &c.after, content)?;
        }
        self.undo.push(seq);
        self.redo.clear();
        Ok(seq)
    }

    fn cmd_changes(&self, target: u64) -> Vec<Change> {
        self.by_seq.get(&target).map(|&i| self.entries[i].changes().to_vec()).unwrap_or_default()
    }

    pub fn undo(&mut self) -> io::Result<Option<u64>> {
        let Some(&target) = self.undo.last() else { return Ok(None) };
        let changes: Vec<Change> = self
            .cmd_changes(target)
            .into_iter()
            .rev()
            .map(|c| Change { path: c.path, before: c.after, after: c.before })
            .collect();
        let (seq, t) = self.next();
        self.append(Entry::Undo { seq, t, target, changes: changes.clone() })?;
        for c in &changes {
            self.write_file(&c.path, &c.after, None)?;
        }
        self.undo.pop();
        self.redo.push(target);
        Ok(Some(target))
    }

    pub fn redo(&mut self) -> io::Result<Option<u64>> {
        let Some(&target) = self.redo.last() else { return Ok(None) };
        let changes = self.cmd_changes(target);
        let (seq, t) = self.next();
        self.append(Entry::Redo { seq, t, target, changes: changes.clone() })?;
        for c in &changes {
            self.write_file(&c.path, &c.after, None)?;
        }
        self.redo.pop();
        self.undo.push(target);
        Ok(Some(target))
    }

    /// Hashes of every project file (`.rowl/` excluded).
    pub fn tree(&mut self) -> io::Result<Tree> {
        let mut files = Vec::new();
        walk_project(&self.root, &mut files)?;
        let mut t = Tree::new();
        for f in files {
            let rel = f.strip_prefix(&self.root).unwrap().to_string_lossy().replace('\\', "/");
            if rel.starts_with(".rowl/") || rel.ends_with(TMP) {
                continue;
            }
            let h = self.current(&rel)?;
            t.insert(rel, h);
        }
        // Files deleted through commands are cached as absent; make sure they stay out.
        t.retain(|_, h| !h.is_empty());
        Ok(t)
    }

    fn ensure_blob(&mut self, rel: &str, h: &str) -> io::Result<()> {
        if h.is_empty() || self.obj_path(h).exists() {
            return Ok(());
        }
        let bytes = match self.cur.get(rel).and_then(|(_, b)| b.clone()) {
            Some(b) => b,
            None => fs::read(self.root.join(rel))?,
        };
        self.put_blob(&bytes, None)?;
        Ok(())
    }

    /// Current tree with every file's content stored, so the tree can be restored later.
    pub fn snapshot(&mut self) -> io::Result<Hash> {
        let t = self.tree()?;
        for (p, h) in &t {
            self.ensure_blob(p, h)?;
        }
        self.put_tree(&t)
    }

    pub fn put_tree(&mut self, t: &Tree) -> io::Result<Hash> {
        let bytes = serde_json::to_vec(t).unwrap();
        let base = self.last_tree.take();
        let h = self.put_blob(&bytes, base.as_ref().map(|(h, b)| (h.as_str(), b.as_slice())))?;
        self.last_tree = Some((h.clone(), bytes));
        Ok(h)
    }

    pub fn get_tree(&self, h: &str) -> io::Result<Tree> {
        serde_json::from_slice(&self.get_blob(h)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
    }

    pub fn point(&mut self, label: &str, named: bool) -> io::Result<Hash> {
        let th = self.snapshot()?;
        let (seq, t) = self.next();
        self.append(Entry::Point { seq, t, label: label.to_string(), named, tree: th.clone() })?;
        Ok(th)
    }

    /// Return to a stored tree as a normal (undoable) command; `only` limits it to one file.
    pub fn revert_to(&mut self, tree: &str, only: Option<&str>, label: &str) -> io::Result<u64> {
        let target = self.get_tree(tree)?;
        let now = self.tree()?;
        let paths: std::collections::BTreeSet<&String> = target.keys().chain(now.keys()).collect();
        let mut writes = Vec::new();
        for p in paths {
            if only.is_some_and(|o| o != p) {
                continue;
            }
            let want = target.get(p).cloned().unwrap_or_default();
            if now.get(p).cloned().unwrap_or_default() == want {
                continue;
            }
            writes.push((p.clone(), if want.is_empty() { None } else { Some(self.get_blob(&want)?) }));
        }
        self.command(label, writes)
    }

    pub fn trial_begin(&mut self) -> io::Result<()> {
        let th = self.snapshot()?;
        let (seq, t) = self.next();
        self.append(Entry::TrialBegin { seq, t, tree: th })
    }

    pub fn in_trial(&self) -> bool {
        for e in self.entries.iter().rev() {
            match e {
                Entry::TrialBegin { .. } => return true,
                Entry::TrialEnd { .. } | Entry::Checkpoint { .. } => return false,
                _ => {}
            }
        }
        false
    }

    /// Accept keeps the trial's changes; discard reverts to the tree at `trial_begin` (itself undoable).
    pub fn trial_end(&mut self, accept: bool) -> io::Result<()> {
        if !accept {
            let base = self.entries.iter().rev().find_map(|e| match e {
                Entry::TrialBegin { tree, .. } => Some(tree.clone()),
                _ => None,
            });
            if let Some(b) = base {
                self.revert_to(&b, None, "deneme dalı: vazgeç")?;
            }
        }
        let (seq, t) = self.next();
        self.append(Entry::TrialEnd { seq, t, accepted: accept })
    }

    /// The tree the journal says the project must have now (checkpoint + all changes).
    pub fn journal_tree(&self) -> io::Result<Tree> {
        let mut state = Tree::new();
        for e in &self.entries {
            if let Entry::Checkpoint { tree, .. } = e {
                state = self.get_tree(tree)?;
            }
            for c in e.changes() {
                if c.after.is_empty() {
                    state.remove(&c.path);
                } else {
                    state.insert(c.path.clone(), c.after.clone());
                }
            }
        }
        Ok(state)
    }

    /// Retention: every entry newer than 1 day; older: last state per hour (to 7 days) and per day
    /// (to 30 days); named points forever; everything else is folded into one checkpoint. Then GC.
    pub fn compact(&mut self, now: u64) -> io::Result<CompactStats> {
        let t0 = std::time::Instant::now();
        let objs = self.hist.join("objects");
        let (ob, bb) = dir_size(&objs);
        let mut cs = CompactStats { entries_before: self.entries.len(), objects_before: ob, bytes_before: bb, ..Default::default() };
        let cut = now.saturating_sub(DAY);
        let split = self.entries.iter().position(|e| e.t() >= cut).unwrap_or(self.entries.len());
        if split > 1 {
            let bucket = |t: u64| -> Option<(u8, u64)> {
                let age = now.saturating_sub(t);
                if age < 7 * DAY {
                    Some((0, t / HOUR))
                } else if age < 30 * DAY {
                    Some((1, t / DAY))
                } else {
                    None
                }
            };
            let mut state = Tree::new();
            let mut kept: Vec<Entry> = Vec::new();
            let mut open: Option<((u8, u64), u64, u64)> = None; // bucket, seq, t of its last entry
            let old: Vec<Entry> = self.entries[..split].to_vec();
            for e in &old {
                let b = bucket(e.t());
                if let Some((ob, oseq, ot)) = open {
                    if Some(ob) != b {
                        let th = self.put_tree(&state)?;
                        kept.push(Entry::Point { seq: oseq, t: ot, label: "saklama".into(), named: false, tree: th });
                        open = None;
                    }
                }
                if let Entry::Checkpoint { tree, .. } = e {
                    state = self.get_tree(tree)?;
                }
                for c in e.changes() {
                    if c.after.is_empty() {
                        state.remove(&c.path);
                    } else {
                        state.insert(c.path.clone(), c.after.clone());
                    }
                }
                if let Entry::Point { named: true, .. } = e {
                    kept.push(e.clone());
                }
                if let Some(b) = b {
                    open = Some((b, e.seq(), e.t()));
                }
            }
            if let Some((_, oseq, ot)) = open {
                let th = self.put_tree(&state)?;
                kept.push(Entry::Point { seq: oseq, t: ot, label: "saklama".into(), named: false, tree: th });
            }
            kept.sort_by_key(|e| e.seq());
            kept.dedup_by_key(|e| e.seq());
            cs.kept_points = kept.len();
            let last_old = &old[old.len() - 1];
            let th = self.put_tree(&state)?;
            kept.push(Entry::Checkpoint { seq: last_old.seq(), t: last_old.t(), tree: th });
            // Same seq as a kept point is possible; the checkpoint must come last among the old ones.
            kept.extend_from_slice(&self.entries[split..]);
            let mut buf = Vec::new();
            for e in &kept {
                buf.extend_from_slice(&serde_json::to_vec(e).unwrap());
                buf.push(b'\n');
            }
            let jp = self.hist.join("journal.log");
            atomic_write(&jp, &buf, true)?;
            self.journal = OpenOptions::new().append(true).open(&jp)?;
            self.set_entries(kept);
        }
        // Mark: trees, their files, every change. Per path, the live versions in journal order.
        let mut live: HashSet<String> = HashSet::new();
        let mut by_path: Vec<(String, Vec<String>)> = Vec::new();
        let mut path_ix: HashMap<String, usize> = HashMap::new();
        let mut note = |live: &mut HashSet<String>, path: &str, h: &str| {
            if h.is_empty() || !live.insert(h.to_string()) {
                return;
            }
            let i = *path_ix.entry(path.to_string()).or_insert_with(|| {
                by_path.push((path.to_string(), Vec::new()));
                by_path.len() - 1
            });
            by_path[i].1.push(h.to_string());
        };
        for e in &self.entries {
            if let Some(th) = e.trees() {
                note(&mut live, "\0tree", th);
                for (p, h) in self.get_tree(th)? {
                    note(&mut live, &p, &h);
                }
            }
            for c in e.changes() {
                note(&mut live, &c.path, &c.before);
                note(&mut live, &c.path, &c.after);
            }
        }
        // Repack: a live delta whose base is dead would pin the dead chain. Re-delta it against the
        // previous live version of the same file (as git repacks), or store it full.
        let mut repacked = 0usize;
        for (_, versions) in &by_path {
            for (k, h) in versions.iter().enumerate() {
                let Some(b) = self.base_of(h) else { continue };
                if live.contains(&b) {
                    continue;
                }
                let content = self.get_blob(h)?;
                let mut out = Vec::new();
                let prev = k.checked_sub(1).map(|j| &versions[j]);
                // The new base must not depend on h (no cycles) and must stay under the depth limit.
                let usable = prev.filter(|p| {
                    let mut cur = Some((*p).clone());
                    let mut n = 0;
                    while let Some(c) = cur {
                        if &c == h || n > self.opts.max_depth as usize {
                            return false;
                        }
                        cur = self.base_of(&c);
                        n += 1;
                    }
                    self.depth_of(p) < self.opts.max_depth
                });
                match usable {
                    Some(p) => {
                        let base = self.get_blob(p)?;
                        out.push(b'D');
                        out.extend_from_slice(&(content.len() as u32).to_le_bytes());
                        out.push(self.depth_of(p) + 1);
                        out.extend_from_slice(p.as_bytes());
                        out.extend_from_slice(&zstd::bulk::Compressor::with_dictionary(self.opts.level, &base)?.compress(&content)?);
                    }
                    None => {
                        out.push(b'F');
                        out.extend_from_slice(&(content.len() as u32).to_le_bytes());
                        out.extend_from_slice(&zstd::bulk::compress(&content, self.opts.level)?);
                    }
                }
                let tmp = self.hist.join("tmp").join(format!("{h}{TMP}"));
                atomic_write_via(&self.obj_path(h), &tmp, &out, self.opts.sync)?;
                repacked += 1;
            }
        }
        cs.repacked = repacked;
        // Sweep.
        let mut files = Vec::new();
        walk(&objs, &mut files)?;
        for f in files {
            let parent = f.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned();
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            if !live.contains(&(parent + &name)) {
                fs::remove_file(&f)?;
            }
        }
        let (oa, ba) = dir_size(&objs);
        cs.entries_after = self.entries.len();
        cs.objects_after = oa;
        cs.bytes_after = ba;
        cs.ms = t0.elapsed().as_secs_f64() * 1e3;
        Ok(cs)
    }
}
