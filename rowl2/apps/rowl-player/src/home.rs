//! What a player keeps on a computer or phone.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rowl_game::{Files, GameError, Shelf, ShelfRules};
use rowl_platform::{DirStorage, FileErrorKind, RelPath, Storage};
use rowl_util::Id;

/// The id of this computer, made at the first start.
///
/// `folder` is where what belongs to this computer is kept; `None` where there is no such place.
pub fn device(folder: Option<PathBuf>) -> Id {
    let kept = || {
        let folder = folder?;
        std::fs::create_dir_all(&folder).ok()?;
        let storage = DirStorage::open(&folder).ok()?;
        let file = RelPath::new("device-id").ok()?;
        let text = match storage.read(&file, 1024) {
            Ok(text) => String::from_utf8(text).unwrap_or_default(),
            Err(error) if error.kind() == FileErrorKind::NotFound => String::new(),
            // It may be there the next time.
            Err(_) => return None,
        };
        if let Ok(id) = text.trim().parse() {
            return Some(id);
        }
        let id = Id::new_v7();
        storage.write(&file, id.to_string().as_bytes()).ok()?;
        Some(id)
    };
    kept().unwrap_or_else(Id::new_v7)
}

/// The saves of one game, in a folder that holds those of all.
pub fn saves(folder: &Path, files: &Files) -> Result<Arc<dyn Storage>, Box<dyn Error>> {
    let id = files.project()?.id;
    let data = folder.join("saves").join(id.to_string());
    std::fs::create_dir_all(&data)?;
    Ok(Arc::new(DirStorage::open(&data)?))
}

/// The mods of the player, beside the saves of the game.
pub fn mods(saves: &Arc<dyn Storage>, files: &Files) -> Result<Arc<Shelf>, GameError> {
    let rules = ShelfRules {
        // Apple lets no program bring code along later.
        no_code: cfg!(target_os = "ios"),
        ..ShelfRules::default()
    };
    Shelf::open(Arc::clone(saves), files, rules).map(Arc::new)
}
