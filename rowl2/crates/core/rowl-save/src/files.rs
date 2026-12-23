use std::fmt;
use std::sync::Arc;

use rowl_platform::{FileError, FileErrorKind, RelPath, Storage};
use rowl_schema::{DocError, Document, Profile, Save, SaveLabel};
use rowl_util::{Coded, ErrorCode, Id, Severity};

use crate::signature::SaveKey;

/// No honest save comes near this.
const MAX_LEN: u64 = 64 << 20;
const PROFILE: &str = "player-profile.json";

/// Why a save or profile could not be read or written.
#[derive(Debug)]
pub enum SaveError {
    /// Slot names have 1 to 32 of the characters `a-z`, `0-9` and `-`.
    BadSlot(String),
    /// The slot is empty.
    Empty,
    /// A newer version of the engine wrote the file. It is left alone and not overwritten.
    Newer,
    /// The file belongs to another game. It is left alone and not overwritten.
    OtherGame,
    /// The file is damaged; it was moved to this name.
    Broken(String, DocError),
    /// The story has not started, or has no scene to continue in.
    NoScene,
    /// The storage failed.
    File(FileError),
}

impl Coded for SaveError {
    fn code(&self) -> ErrorCode {
        ErrorCode::new(match self {
            SaveError::BadSlot(_) => "save.bad_slot",
            SaveError::Empty => "save.empty_slot",
            SaveError::Newer => "save.newer_version",
            SaveError::OtherGame => "save.other_game",
            SaveError::Broken(..) => "save.broken",
            SaveError::NoScene => "save.no_scene",
            SaveError::File(_) => "save.file",
        })
    }

    fn severity(&self) -> Severity {
        Severity::Recoverable
    }
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::BadSlot(slot) => write!(f, "`{slot}` cannot be the name of a slot"),
            SaveError::Empty => f.write_str("the slot is empty"),
            SaveError::Newer => f.write_str("a newer version of the game wrote this file"),
            SaveError::OtherGame => f.write_str("the file belongs to another game"),
            SaveError::Broken(kept, error) => {
                write!(f, "the file is damaged and was kept as `{kept}`: {error}")
            }
            SaveError::NoScene => f.write_str("there is no scene to continue in"),
            SaveError::File(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<FileError> for SaveError {
    fn from(error: FileError) -> Self {
        SaveError::File(error)
    }
}

/// What the load screen shows of a slot.
#[derive(Debug)]
pub struct Slot {
    /// Its name.
    pub name: String,
    /// The save, or why it cannot be loaded.
    pub content: Result<SlotContent, SaveError>,
}

/// See [`Slot`].
#[derive(Clone, Debug, PartialEq)]
pub struct SlotContent {
    /// Titles and the line on the screen.
    pub label: SaveLabel,
    /// Later saves have greater ones, also within a second.
    pub save_id: Id,
    /// UTC time.
    pub saved_at: String,
    /// Seconds played.
    pub playtime_s: f64,
}

/// The saves and the profile of one game in a folder.
///
/// Files are replaced whole, so a crash leaves the old or the new one. Damaged files are never
/// deleted, only moved aside.
pub struct SaveFiles {
    storage: Arc<dyn Storage>,
    game: Id,
    key: Option<SaveKey>,
}

impl fmt::Debug for SaveFiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SaveFiles")
            .field("game", &self.game)
            .finish_non_exhaustive()
    }
}

fn file_name(slot: &str) -> Result<String, SaveError> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if (1..=32).contains(&slot.len()) && slot.bytes().all(plain) {
        Ok(format!("save-{slot}.json"))
    } else {
        Err(SaveError::BadSlot(slot.to_owned()))
    }
}

fn rel(name: &str) -> Result<RelPath, SaveError> {
    RelPath::new(name).map_err(|_| SaveError::BadSlot(name.to_owned()))
}

impl SaveFiles {
    /// The files of `game` at the top of `storage`. With a key, saves are signed.
    pub fn new(storage: Arc<dyn Storage>, game: Id, key: Option<SaveKey>) -> Self {
        Self { storage, game, key }
    }

    /// Reads a slot.
    pub fn read(&self, slot: &str) -> Result<Save, SaveError> {
        let save: Save = self.read_document(&file_name(slot)?)?;
        if save.game_id == self.game {
            Ok(save)
        } else {
            Err(SaveError::OtherGame)
        }
    }

    /// Whether the save counts as edited; always `false` in a game that does not sign.
    pub fn is_modified(&self, save: &Save) -> bool {
        let intact = |key: &SaveKey| key.is_intact(save);
        save.modified || !self.key.as_ref().is_none_or(intact)
    }

    /// Signs a save, if the game does that, and writes it into a slot.
    pub fn write(&self, slot: &str, mut save: Save) -> Result<(), SaveError> {
        let name = file_name(slot)?;
        // Only what may be lost is overwritten; reading also moves a damaged file aside.
        match self.read(slot) {
            Ok(_) | Err(SaveError::Empty | SaveError::Broken(..)) => {}
            Err(error) => return Err(error),
        }
        if let Some(key) = &self.key {
            key.sign(&mut save);
        }
        Ok(self.storage.write(&rel(&name)?, &save.to_json())?)
    }

    /// Empties a slot, whatever is in it.
    pub fn remove(&self, slot: &str) -> Result<(), SaveError> {
        Ok(self.storage.remove(&rel(&file_name(slot)?)?)?)
    }

    /// Every slot that has a file, by name.
    pub fn list(&self) -> Result<Vec<Slot>, SaveError> {
        let files = self.storage.list(None)?;
        let names = files.iter().filter(|entry| !entry.is_dir);
        let names = names.filter_map(|entry| {
            let name = entry.name.strip_prefix("save-")?;
            let name = name.strip_suffix(".json")?;
            file_name(name).is_ok().then(|| name.to_owned())
        });
        let mut slots: Vec<Slot> = names
            .map(|name| Slot {
                content: self.read(&name).map(|save| SlotContent {
                    label: save.label,
                    save_id: save.save_id,
                    saved_at: save.saved_at,
                    playtime_s: save.playtime_s,
                }),
                name,
            })
            .collect();
        slots.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(slots)
    }

    /// Reads the profile of the player.
    pub fn read_profile(&self) -> Result<Profile, SaveError> {
        let profile: Profile = self.read_document(PROFILE)?;
        if profile.game_id == self.game {
            Ok(profile)
        } else {
            Err(SaveError::OtherGame)
        }
    }

    /// Writes the profile. The caller has read it before, so a file that must stay is known.
    pub fn write_profile(&self, profile: &Profile) -> Result<(), SaveError> {
        Ok(self.storage.write(&rel(PROFILE)?, &profile.to_json())?)
    }

    fn read_document<T: Document>(&self, name: &str) -> Result<T, SaveError> {
        let path = rel(name)?;
        let bytes = self.storage.read(&path, MAX_LEN);
        let bytes = bytes.map_err(|error| match error.kind() {
            FileErrorKind::NotFound => SaveError::Empty,
            _ => SaveError::File(error),
        })?;
        match T::from_json(&bytes) {
            Ok(document) => Ok(document),
            Err(DocError::NewerVersion { .. }) => Err(SaveError::Newer),
            Err(error) => Err(SaveError::Broken(self.move_aside(&path, &bytes)?, error)),
        }
    }

    /// Keeps the bytes under a free name, then removes the file. Returns the name.
    fn move_aside(&self, path: &RelPath, bytes: &[u8]) -> Result<String, SaveError> {
        let taken = self.storage.list(None)?;
        let names = (1_u32..).map(|n| format!("{path}.broken-{n}"));
        let mut free = names.filter(|name| !taken.iter().any(|e| e.name == *name));
        let name = free.next().unwrap_or_default();
        self.storage.write(&rel(&name)?, bytes)?;
        self.storage.remove(path)?;
        Ok(name)
    }
}
