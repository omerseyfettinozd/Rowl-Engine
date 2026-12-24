use std::fmt;
use std::sync::Arc;

use rowl_platform::{FileError, FileErrorKind, RelPath, Storage};
use rowl_schema::{DocError, Document, Profile, Save, SaveLabel, SavedMod};
use rowl_util::{Coded, ErrorCode, Id, Severity};

use crate::signature::SaveKey;

/// No honest save comes near this.
const MAX_LEN: u64 = 64 << 20;
/// Far more than a small picture needs.
const MAX_PICTURE: u64 = 4 << 20;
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
    /// The file is damaged. This is its name; it was moved there when it was to be loaded.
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
    /// The mods it was played with.
    pub mods: Vec<SavedMod>,
    /// Whether [`SaveFiles::picture`] has something for it.
    pub picture: bool,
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

/// The name of a save's own picture. Each save has another one, so that it is never seen with
/// that of the save before it.
fn picture_name(save: Id) -> String {
    format!("picture-{save}.png")
}

fn parse<T: Document>(name: &str, bytes: &[u8]) -> Result<T, SaveError> {
    T::from_json(bytes).map_err(|error| match error {
        DocError::NewerVersion { .. } => SaveError::Newer,
        error => SaveError::Broken(name.to_owned(), error),
    })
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

    /// The same, but a damaged file stays where it is.
    fn look(&self, slot: &str) -> Result<Save, SaveError> {
        let save: Save = parse(&file_name(slot)?, &self.bytes(&file_name(slot)?)?)?;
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
        let before = match self.read(slot) {
            Ok(before) => Some(before.save_id),
            Err(SaveError::Empty | SaveError::Broken(..)) => None,
            Err(error) => return Err(error),
        };
        let new = save.save_id;
        if let Some(key) = &self.key {
            key.sign(&mut save);
        }
        self.storage.write(&rel(&name)?, &save.to_json())?;
        self.remove_picture(before.filter(|before| *before != new));
        Ok(())
    }

    /// Empties a slot, whatever is in it.
    pub fn remove(&self, slot: &str) -> Result<(), SaveError> {
        let name = file_name(slot)?;
        let before = self.look(slot).ok();
        self.storage.remove(&rel(&name)?)?;
        self.remove_picture(before.map(|save| save.save_id));
        Ok(())
    }

    /// Without its save nobody would ever look at it. Another slot may have a copy of the save;
    /// that one is then without a picture.
    fn remove_picture(&self, save: Option<Id>) {
        if let Some(name) = save.and_then(|save| rel(&picture_name(save)).ok()) {
            // Most often there is none. One that stays harms nobody.
            let _ = self.storage.remove(&name);
        }
    }

    /// Keeps a small picture, a PNG file, for the save in a slot.
    pub fn add_picture(&self, slot: &str, png: &[u8]) -> Result<(), SaveError> {
        let save = self.look(slot)?.save_id;
        Ok(self.storage.write(&rel(&picture_name(save))?, png)?)
    }

    /// The picture of a save.
    pub fn picture(&self, save: Id) -> Result<Vec<u8>, SaveError> {
        Ok(self.storage.read(&rel(&picture_name(save))?, MAX_PICTURE)?)
    }

    /// Every slot that has a file, by name. Damaged files stay where they are, so that they are
    /// seen again the next time.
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
                content: self.look(&name).map(|save| SlotContent {
                    picture: files
                        .iter()
                        .any(|file| file.name == picture_name(save.save_id)),
                    label: save.label,
                    mods: save.mods,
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

    fn bytes(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        let bytes = self.storage.read(&rel(name)?, MAX_LEN);
        bytes.map_err(|error| match error.kind() {
            FileErrorKind::NotFound => SaveError::Empty,
            _ => SaveError::File(error),
        })
    }

    fn read_document<T: Document>(&self, name: &str) -> Result<T, SaveError> {
        let bytes = self.bytes(name)?;
        parse(name, &bytes).or_else(|error| match error {
            SaveError::Broken(_, error) => {
                let kept = self.move_aside(&rel(name)?, &bytes)?;
                Err(SaveError::Broken(kept, error))
            }
            error => Err(error),
        })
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
