//! Makes the game beside its player newer, with a file that its author made for that.
//!
//! Nothing happens to the game before the new one is there as a whole, was checked and can be
//! played. Saves are somewhere else and stay as they are.

use std::fmt;
use std::fs::{self, File, TryLockError};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use rowl_game::{Files, GameError};
use rowl_platform::FileSource;
use rowl_stage::component_types;
use rowl_util::version_order;
use rowl_vfs::{Package, PackageError, Trust, Update};

/// The end of the name of an update.
const UPDATE: &str = "rowlupdate";
/// The new game while it is made.
const HALF: &str = "rowlpkg.new";
/// The engine reads no larger files as a whole.
const MAX_FILE: u64 = 1 << 30;

/// Why a game stays as it is.
#[derive(Debug)]
pub enum NoUpdate {
    /// It is not for this game or damaged.
    Package(PackageError),
    /// It is for a newer engine, for example.
    Game(GameError),
    /// It is for another game of the same author.
    OtherGame,
    /// The game is newer than the update.
    Older,
    /// Another window of the game does it already.
    Busy,
    /// The disk is full, or the game is in a place where nobody may write.
    Write(io::Error),
}

impl fmt::Display for NoUpdate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Package(error) => write!(f, "{error}"),
            Self::Game(error) => write!(f, "this program cannot play the new version: {error}"),
            Self::OtherGame => f.write_str("the update is for another game"),
            Self::Older => f.write_str("the game is newer than the update"),
            Self::Busy => f.write_str("another window of the game updates it"),
            Self::Write(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for NoUpdate {}

impl From<PackageError> for NoUpdate {
    fn from(error: PackageError) -> Self {
        match error {
            PackageError::Io(error) => Self::Write(error),
            error => Self::Package(error),
        }
    }
}

impl From<GameError> for NoUpdate {
    fn from(error: GameError) -> Self {
        Self::Game(error)
    }
}

impl From<io::Error> for NoUpdate {
    fn from(error: io::Error) -> Self {
        Self::Write(error)
    }
}

impl NoUpdate {
    /// Whether it may work another time.
    pub fn may_work(&self) -> bool {
        matches!(self, Self::Busy | Self::Write(_))
    }
}

/// Whether somebody means this file as an update.
pub fn is_update(path: &Path) -> bool {
    path.extension()
        .is_some_and(|end| end.eq_ignore_ascii_case(UPDATE))
}

/// The updates that somebody put beside the game.
pub fn updates(game: &Path) -> Vec<PathBuf> {
    let folder = game.parent().map(fs::read_dir);
    let files = folder.into_iter().flatten().flatten().flatten();
    let files = files.map(|file| file.path());
    let mut found: Vec<PathBuf> = files
        .filter(|path| is_update(path) && path.is_file())
        .collect();
    found.sort();
    found
}

fn source(path: &Path) -> io::Result<FileSource> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    Ok(FileSource::part(file, 0, len))
}

/// The new game while nobody can use it yet; it goes away with this.
struct Half(PathBuf);

impl Half {
    /// Only one player at a time makes one.
    fn beside(game: &Path) -> Result<(Self, File), NoUpdate> {
        let path = game.with_extension(HALF);
        // One that is there was left by a computer that was switched off, or is being written.
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(NoUpdate::Busy),
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
        file.set_len(0)?;
        Ok((Self(path), file))
    }
}

impl Drop for Half {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Makes the game newer. Says its version, or nothing if it was that one already.
pub fn renew(game: &Path, update: &Path) -> Result<Option<String>, NoUpdate> {
    let old = Package::open(source(game)?, &Trust::AnySigner)?;
    // The same author, whoever that is.
    let trust = Trust::Keys(vec![*old.signer()]);
    let update = Update::open(source(update)?, &trust)?;
    if update.is_done(&old) {
        return Ok(None);
    }
    let (half, file) = Half::beside(game)?;
    let mut out = BufWriter::new(file);
    update.apply(&old, &mut out, |_| true)?;
    out.flush()?;
    let out = out.into_inner().map_err(io::IntoInnerError::into_error)?;
    out.sync_all()?;
    Package::open(source(&half.0)?, &trust)?.check(MAX_FILE)?;

    let before = Files::package(source(game)?)?.project()?;
    let files = Files::package(source(&half.0)?)?;
    let now = files.project()?;
    if now.id != before.id {
        return Err(NoUpdate::OtherGame);
    }
    if version_order(&now.version) < version_order(&before.version) {
        return Err(NoUpdate::Older);
    }
    component_types(&files.story()?, &files)?;
    // Windows gives no name to a file that somebody reads.
    drop((old, update, files, out));
    fs::rename(&half.0, game)?;
    // So that a computer that is switched off now still knows the new one.
    if let Some(folder) = game.parent().and_then(|folder| File::open(folder).ok()) {
        let _ = folder.sync_all();
    }
    Ok(Some(now.version))
}
