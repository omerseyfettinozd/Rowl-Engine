//! Puts a new version into the slot that is not used.

use std::collections::HashMap;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use rowl_platform::RelPath;
use rowl_util::version_order;
use rowl_vfs::{PackageError, Trust, Update};

use crate::slots::{Home, Release, Slot, State, source};

/// No file of an editor is nearly as large.
const MAX_FILE: u64 = 1 << 30;

/// Why there is no new version.
#[derive(Debug)]
pub enum NoUpdate {
    /// The file is damaged, of somebody else, or not for this version.
    Package(PackageError),
    /// A file of the editor that is used was changed, so nothing can be made of it.
    Damaged(String),
    /// It is no editor.
    NoEditor,
    /// The one that is used is newer.
    Older,
    /// Another window of the editor does the same, or still uses the other slot.
    Busy,
    /// The disk is full, or nobody may write there.
    Write(io::Error),
}

impl NoUpdate {
    /// A word for programs.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Package(PackageError::Untrusted(_) | PackageError::BadSignature) => "stranger",
            Self::Package(PackageError::OtherBase) => "other_base",
            Self::Package(_) => "damaged",
            Self::Damaged(_) => "changed",
            Self::NoEditor => "no_editor",
            Self::Older => "older",
            Self::Busy => "busy",
            Self::Write(_) => "write",
        }
    }
}

impl fmt::Display for NoUpdate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Package(error) => write!(f, "{error}"),
            Self::Damaged(file) => write!(f, "{file} is not as it was installed"),
            Self::NoEditor => f.write_str("this is no editor"),
            Self::Older => f.write_str("the editor is newer than the update"),
            Self::Busy => f.write_str("another window of the editor is open"),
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

impl From<io::Error> for NoUpdate {
    fn from(error: io::Error) -> Self {
        Self::Write(error)
    }
}

/// Files of an editor that is there, by the hash of their content.
type Known<'a> = HashMap<&'a [u8; 32], &'a RelPath>;

fn known(index: &Update) -> Known<'_> {
    let entries = index.entries().iter();
    entries.map(|entry| (entry.hash(), entry.path())).collect()
}

/// The content of a file of the new version, from the update or from the older one.
fn content(
    update: &Update,
    path: &RelPath,
    older: Option<(&Known<'_>, &Path)>,
) -> Result<Vec<u8>, NoUpdate> {
    if let Some(content) = update.read(path, MAX_FILE)? {
        return Ok(content);
    }
    let entry = update.entries().iter().find(|entry| entry.path() == path);
    let entry = entry.ok_or(NoUpdate::NoEditor)?;
    let (known, folder) = older.ok_or(PackageError::OtherBase)?;
    let from = known.get(entry.hash()).ok_or(PackageError::OtherBase)?;
    let damaged = || NoUpdate::Damaged(from.to_string());
    let file = folder.join(from.as_str());
    if !fs::metadata(&file).is_ok_and(|about| about.len() == entry.len()) {
        return Err(damaged());
    }
    let content = fs::read(&file)?;
    match blake3::hash(&content).as_bytes() == entry.hash() {
        true => Ok(content),
        false => Err(damaged()),
    }
}

/// Writes every file of a version into a folder that is not there yet.
fn unpack(
    update: &Update,
    older: Option<(&Known<'_>, &Path)>,
    folder: &Path,
    index: &Path,
) -> Result<(), NoUpdate> {
    fs::create_dir_all(folder)?;
    for entry in update.entries() {
        let content = content(update, entry.path(), older)?;
        let path = folder.join(entry.path().as_str());
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        let mut file = File::create(&path)?;
        file.write_all(&content)?;
        runs(&file, &content)?;
        file.sync_all()?;
    }
    let mut out = BufWriter::new(File::create(index)?);
    update.write_index(&mut out)?;
    let out = out.into_inner().map_err(io::IntoInnerError::into_error)?;
    Ok(out.sync_all()?)
}

/// Lets the system start a file that is a program.
#[cfg(unix)]
fn runs(file: &File, content: &[u8]) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let program = content.starts_with(b"\x7fELF") || content.starts_with(b"#!");
    if program {
        file.set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn runs(_: &File, _: &[u8]) -> io::Result<()> {
    Ok(())
}

fn release(update: &Update, older: Option<(&Known<'_>, &Path)>) -> Result<Release, NoUpdate> {
    let name = RelPath::new(Release::FILE).map_err(|_| NoUpdate::NoEditor)?;
    let bytes = content(update, &name, older).map_err(|error| match error {
        NoUpdate::Package(PackageError::NotFound(_)) => NoUpdate::NoEditor,
        error => error,
    })?;
    let release = Release::read(&bytes).ok_or(NoUpdate::NoEditor)?;
    let mut paths = update.entries().iter().map(|entry| entry.path().as_str());
    match paths.any(|path| path == release.program) {
        true => Ok(release),
        false => Err(NoUpdate::NoEditor),
    }
}

/// Puts a whole version into the first slot of a folder that has none.
pub fn install(home: &Home, file: &Path) -> Result<Release, NoUpdate> {
    let update = Update::open(source(file)?, &Trust::AnySigner)?;
    let release = release(&update, None)?;
    unpack(&update, None, &home.folder(Slot::A), &home.index(Slot::A))?;
    Ok(release)
}

/// Puts a new version into the slot that is not used, for the next start. Tells which, or nothing
/// if the editor is that one already.
pub fn renew(home: &Home, file: &Path) -> Result<Option<Release>, NoUpdate> {
    let _change = home.change()?.ok_or(NoUpdate::Busy)?;
    let state = home.state();
    let (now, other) = (state.now, state.now.other());
    let index = Update::open(source(&home.index(now))?, &Trust::AnySigner)?;
    // Whoever made the editor that is here.
    let update = Update::open(source(file)?, &Trust::Keys(vec![*index.signer()]))?;
    let (known, folder) = (known(&index), home.folder(now));
    let older = Some((&known, &*folder));
    let new = release(&update, older)?;
    if update.entries() == index.entries() {
        return Ok(None);
    }
    let own = home.release(now).ok_or(NoUpdate::NoEditor)?;
    if version_order(&new.version) < version_order(&own.version) {
        return Err(NoUpdate::Older);
    }
    let _unused = home.unused(other)?.ok_or(NoUpdate::Busy)?;
    // From here on there is no other one.
    home.put_state(State {
        now,
        ..State::default()
    })?;
    let place = home.folder(other);
    if place.exists() {
        fs::remove_dir_all(&place)?;
    }
    if let Err(error) = unpack(&update, older, &place, &home.index(other)) {
        let _ = fs::remove_dir_all(&place);
        return Err(error);
    }
    home.put_state(State {
        now,
        waits: true,
        tried: false,
    })?;
    Ok(Some(new))
}
