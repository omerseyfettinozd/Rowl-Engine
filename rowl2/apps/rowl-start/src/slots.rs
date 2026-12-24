//! The two places and which one is used.

use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use rowl_platform::FileSource;
use serde::{Deserialize, Serialize};

/// What a release says about itself, in its file `release.json`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// The program to start.
    pub program: String,
}

impl Release {
    /// The name of the file.
    pub const FILE: &str = "release.json";

    /// Reads such a file. The program has to be one of the release itself.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let release: Self = serde_json::from_slice(bytes).ok()?;
        rowl_platform::RelPath::new(&release.program).ok()?;
        Some(release)
    }
}

/// One of the two places.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    #[default]
    A,
    B,
}

impl Slot {
    pub fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
        }
    }
}

/// Which one is used.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct State {
    pub now: Slot,
    /// The other one has a new version that nobody has seen yet.
    pub waits: bool,
    /// It was started and did not say so far that it works.
    pub tried: bool,
}

/// The folder with this program.
#[derive(Clone, Debug)]
pub struct Home(PathBuf);

impl Home {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self(folder.into())
    }

    /// Where the editor of a slot is.
    pub fn folder(&self, slot: Slot) -> PathBuf {
        self.0.join(slot.name())
    }

    /// Its signed index.
    pub(crate) fn index(&self, slot: Slot) -> PathBuf {
        self.folder(slot).join("rowl-release")
    }

    /// What an editor on trial makes once it works.
    pub(crate) fn good(&self) -> PathBuf {
        self.0.join("good")
    }

    /// What is in a slot, if anything can be started there.
    pub fn release(&self, slot: Slot) -> Option<Release> {
        let release = Release::read(&fs::read(self.folder(slot).join(Release::FILE)).ok()?)?;
        self.folder(slot)
            .join(&release.program)
            .is_file()
            .then_some(release)
    }

    fn state_file(&self) -> PathBuf {
        self.0.join("slots.json")
    }

    /// Which slot is used. A file that says nothing counts as none, and a slot without an editor
    /// is never used if the other one has one.
    pub fn state(&self) -> State {
        let file = fs::read(self.state_file()).unwrap_or_default();
        let mut state: State = serde_json::from_slice(&file).unwrap_or_default();
        if self.release(state.now).is_none() && self.release(state.now.other()).is_some() {
            state = State {
                now: state.now.other(),
                ..State::default()
            };
        }
        state
    }

    /// Never leaves half of a file.
    pub(crate) fn put_state(&self, state: State) -> io::Result<()> {
        let (file, half) = (self.state_file(), self.0.join("slots.json.new"));
        let mut out = File::create(&half)?;
        out.write_all(serde_json::to_string(&state)?.as_bytes())?;
        out.sync_all()?;
        drop(out);
        fs::rename(half, file)
    }

    fn lock_file(&self, name: &str) -> io::Result<File> {
        let path = self.0.join(format!("{name}.lock"));
        File::options()
            .create(true)
            .truncate(false)
            // A lock that is shared needs a file that can be read.
            .read(true)
            .write(true)
            .open(path)
    }

    /// Whoever has this changes the state and the slot that is not used; nobody else has it.
    pub(crate) fn change(&self) -> io::Result<Option<Held>> {
        alone(self.lock_file("slots")?)
    }

    /// Nobody changes a slot whose editor runs.
    pub(crate) fn in_use(&self, slot: Slot) -> io::Result<Held> {
        let file = self.lock_file(slot.name())?;
        file.lock_shared()?;
        Ok(Held(file))
    }

    /// Whether no editor of this slot runs, for as long as the file is kept.
    pub(crate) fn unused(&self, slot: Slot) -> io::Result<Option<Held>> {
        alone(self.lock_file(slot.name())?)
    }
}

/// A lock that ends with this. Closing the file is not enough: a program that is started at that
/// moment has the file, too, until it runs.
#[derive(Debug)]
pub(crate) struct Held(File);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

fn alone(file: File) -> io::Result<Option<Held>> {
    match file.try_lock() {
        Ok(()) => Ok(Some(Held(file))),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

pub(crate) fn source(path: &Path) -> io::Result<FileSource> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    Ok(FileSource::part(file, 0, len))
}
