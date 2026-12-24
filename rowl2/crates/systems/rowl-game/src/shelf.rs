use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rowl_mods::{Manifest, Why, resolve};
use rowl_platform::{FileError, FileErrorKind, RandomRead, RelPath, Storage};
use rowl_util::Id;
use rowl_vfs::{Package, PackageError, PublicKey, Trust};
use serde::{Deserialize, Serialize};

use crate::{BrokenMod, Files, GameError, MAX_ASSET, ModError, ModFiles};

const FOLDER: &str = "mods";
const END: &str = ".rowlmod";
/// What the player chose.
const CHOICE: &str = "mods/choice.json";
/// It is there while nobody knows whether the game starts with these mods.
const TRYING: &str = "mods/trying";
/// A mod that is being copied.
const HALF: &str = "mods/half.part";
const MAX_CHOICE: u64 = 1 << 20;
/// Larger ones have to be read as a whole on some systems.
const MAX_MOD: u64 = 4 << 30;
const CHUNK: usize = 4 << 20;

/// What the player chose, as it is kept.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct Choice {
    format: String,
    /// All that were ever there, in the order in which they are loaded.
    order: Vec<String>,
    /// Those that are not as they would be by themselves.
    on: BTreeMap<String, bool>,
    /// Who signed the mods that the player said yes to, by mod.
    trust: BTreeMap<String, String>,
}

/// What may be installed here.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShelfRules {
    /// Only mods without scripts and plugins: some systems let no program load code later.
    pub no_code: bool,
    /// Only those that the author of the game signed.
    pub author_only: bool,
}

/// Why a file was not installed.
#[derive(Debug)]
pub enum NotInstalled {
    /// It is no mod, or it is damaged.
    Mod(ModError),
    /// It belongs to another game.
    OtherGame,
    /// A mod of this name is there, and somebody else signed it.
    OtherAuthor,
    /// It came with the game, and only the game can bring another one.
    Own,
    /// See [`ShelfRules::author_only`].
    NotAllowed,
    /// See [`ShelfRules::no_code`].
    Code,
    /// It cannot be written.
    File(FileError),
}

impl NotInstalled {
    /// Stable name for texts and reports.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Mod(_) => "mod.broken",
            Self::OtherGame => "mod.other_game",
            Self::OtherAuthor => "mod.other_author",
            Self::Own => "mod.own",
            Self::NotAllowed => "mod.not_allowed",
            Self::Code => "mod.code",
            Self::File(_) => "mod.unwritten",
        }
    }
}

impl fmt::Display for NotInstalled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mod(error) => write!(f, "{error}"),
            Self::OtherGame => f.write_str("the mod belongs to another game"),
            Self::OtherAuthor => f.write_str("the mod that is there was signed by somebody else"),
            Self::Own => f.write_str("the mod came with the game"),
            Self::NotAllowed => f.write_str("the game takes only mods of its author"),
            Self::Code => f.write_str("the mod has scripts, which this system does not allow"),
            Self::File(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for NotInstalled {}

/// A mod as the player sees it.
#[derive(Clone, Debug)]
pub struct ShelfMod {
    /// What it says about itself.
    pub manifest: Manifest,
    /// Whether it is wanted. It may be off all the same, see `why`.
    pub on: bool,
    /// It lies in the game itself and cannot be removed.
    pub own: bool,
    /// The author of the game signed it.
    pub by_author: bool,
    /// The player has to say yes to its author first.
    pub stranger: bool,
    /// The beginning of the key of its author, to compare.
    pub key: String,
    /// See [`ShelfRules::no_code`]; it stays off.
    pub code: bool,
    /// What speaks against it although it is wanted.
    pub why: Vec<Why>,
}

struct There {
    files: ModFiles,
    /// `None` for one of the game itself.
    path: Option<RelPath>,
    /// Would be on if nobody chose.
    usual: bool,
    /// Other files with the same mod; the game may bring one that was installed before.
    copies: Vec<RelPath>,
}

struct State {
    there: Vec<There>,
    /// Those of the game that nobody can use; told once.
    broken: Vec<BrokenMod>,
    choice: Choice,
    /// Something is not as in the game that runs.
    changed: bool,
    /// All were switched off, because the game did not start with them the last time.
    fell: bool,
}

/// The mods of one player for one game: those that came with it, and those that were installed.
///
/// They lie beside the saves in `mods/`. A file that is put there by hand is found as well.
pub struct Shelf {
    storage: Arc<dyn Storage>,
    game: Id,
    author: Option<PublicKey>,
    rules: ShelfRules,
    state: Mutex<State>,
    trying: AtomicBool,
}

impl fmt::Debug for Shelf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shelf").finish_non_exhaustive()
    }
}

fn path(path: &str) -> RelPath {
    RelPath::new(path).expect("letters and dots")
}

fn hex(key: &PublicKey) -> String {
    key.as_bytes()
        .iter()
        .map(|one| format!("{one:02x}"))
        .collect()
}

impl Shelf {
    /// Looks at what is there. `storage` is that of the saves of this game, `files` are its own.
    pub fn open(
        storage: Arc<dyn Storage>,
        files: &Files,
        rules: ShelfRules,
    ) -> Result<Self, GameError> {
        let project = files.project()?;
        let mut there = Vec::new();
        let mut broken = Vec::new();
        for one in files.mods_inside()? {
            match one {
                Ok(files) => there.push(There {
                    usual: project.mods.contains(&files.manifest().id),
                    files,
                    path: None,
                    copies: Vec::new(),
                }),
                Err(error) if project.mods.contains(&error.0) => broken.push(error),
                Err(_) => {}
            }
        }
        let read = storage.read(&path(CHOICE), MAX_CHOICE);
        let read = read
            .ok()
            .and_then(|file| serde_json::from_slice(&file).ok());
        // Without a choice, those of the game go in the order of the game.
        let mut choice: Choice = read.unwrap_or_default();
        for id in &project.mods {
            if !choice.order.contains(id) {
                choice.order.push(id.clone());
            }
        }
        let shelf = Self {
            game: project.id,
            author: files.signer().copied(),
            rules: ShelfRules {
                author_only: rules.author_only || project.only_own_mods,
                ..rules
            },
            state: Mutex::new(State {
                there,
                broken,
                choice,
                changed: false,
                fell: false,
            }),
            trying: AtomicBool::new(false),
            storage,
        };
        shelf.look(&mut shelf.state());
        shelf.catch();
        Ok(shelf)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Finds the installed ones again.
    fn look(&self, state: &mut State) {
        state.there.retain(|one| one.path.is_none());
        let entries = self.storage.list(Some(&path(FOLDER)));
        let mut entries = entries.unwrap_or_default();
        // The newest copy of one comes first, see `place`.
        entries.sort_by(|a, b| {
            let rank = |name: &str| (name.contains('@'), name.to_owned());
            rank(&b.name).cmp(&rank(&a.name))
        });
        for entry in entries {
            let place = RelPath::new(&format!("{FOLDER}/{}", entry.name));
            let (false, true, Ok(place)) = (entry.is_dir, entry.name.ends_with(END), place) else {
                continue;
            };
            let opened = self.storage.open(&place, MAX_MOD);
            let opened = opened.map_err(|error| error.to_string());
            let opened =
                opened.and_then(|file| ModFiles::package(file).map_err(|error| error.to_string()));
            match opened {
                Ok(files) => {
                    let id = &files.manifest().id;
                    let mut known = state.there.iter();
                    let known = known.position(|one| one.files.manifest().id == *id);
                    let Some(known) = known.map(|at| &mut state.there[at]) else {
                        let usual = self.is_author(&files);
                        state.there.push(There {
                            files,
                            path: Some(place),
                            usual,
                            copies: Vec::new(),
                        });
                        continue;
                    };
                    let is_old = known.path.is_some()
                        && known.files.signer() == files.signer()
                        && entry.name.contains('@');
                    drop(files);
                    // It could not go when the next one came.
                    if !is_old || self.storage.remove(&place).is_err() {
                        known.copies.push(place);
                    }
                }
                Err(why) => tracing::warn!("{place}: {why}"),
            }
        }
        let ids = state
            .there
            .iter()
            .map(|one| one.files.manifest().id.clone());
        let ids: BTreeSet<String> = ids.collect();
        let new: Vec<_> = ids
            .into_iter()
            .filter(|id| !state.choice.order.contains(id))
            .collect();
        state.choice.order.extend(new);
    }

    /// Switches the installed ones off when the game did not come far with them the last time.
    fn catch(&self) {
        let trying = path(TRYING);
        if self.storage.read(&trying, 16).is_err() {
            return;
        }
        let mut state = self.state();
        let ids: Vec<String> = state
            .there
            .iter()
            .filter(|one| one.path.is_some())
            .map(|one| one.files.manifest().id.clone())
            .collect();
        for id in ids {
            state.choice.on.insert(id, false);
        }
        state.fell = true;
        self.keep(&state.choice);
        let _ = self.storage.remove(&trying);
    }

    fn keep(&self, choice: &Choice) {
        let choice = Choice {
            format: "rowl.mod-choice/1".to_owned(),
            ..choice.clone()
        };
        let written = serde_json::to_vec_pretty(&choice).map_err(|error| error.to_string());
        let written = written.and_then(|text| {
            let written = self.storage.write(&path(CHOICE), &text);
            written.map_err(|error| error.to_string())
        });
        if let Err(error) = written {
            tracing::warn!("the choice of mods is not kept: {error}");
        }
    }

    fn is_author(&self, files: &ModFiles) -> bool {
        self.author.is_some() && files.signer() == self.author.as_ref()
    }

    fn is_stranger(&self, state: &State, one: &There) -> bool {
        let Some(signer) = one.files.signer() else {
            return false;
        };
        let known = state.choice.trust.get(&one.files.manifest().id);
        !self.is_author(&one.files) && known != Some(&hex(signer))
    }

    fn is_refused(&self, one: &There) -> bool {
        let installed = one.path.is_some();
        installed
            && (self.rules.no_code && one.files.has_code()
                || self.rules.author_only && !self.is_author(&one.files))
    }

    /// Those that are wanted, in the order in which they are loaded.
    fn wanted(&self, state: &State) -> Vec<String> {
        let all = state.choice.order.iter().filter(|id| {
            let one = state
                .there
                .iter()
                .find(|one| one.files.manifest().id == **id);
            one.is_some_and(|one| self.is_on(state, one) && !self.is_refused(one))
        });
        all.cloned().collect()
    }

    fn is_on(&self, state: &State, one: &There) -> bool {
        let chosen = state.choice.on.get(&one.files.manifest().id);
        !self.is_stranger(state, one) && chosen.copied().unwrap_or(one.usual)
    }

    /// The game with the mods that are on.
    pub fn apply(&self, files: &Files) -> Result<Files, GameError> {
        let mut state = self.state();
        let wanted = self.wanted(&state);
        let there: Vec<_> = state.there.iter().map(|one| one.files.clone()).collect();
        let installed = |id: &String| {
            let own = |one: &There| one.path.is_none() && one.files.manifest().id == *id;
            !state.there.iter().any(own)
        };
        let risky = wanted.iter().any(installed);
        if risky && !self.trying.swap(true, Ordering::Relaxed) {
            // Without it, one that breaks the game would do so every time.
            if let Err(error) = self.storage.write(&path(TRYING), b"1") {
                tracing::warn!("{error}");
            }
        }
        let mut files = files.with_mods(there, &wanted)?;
        state.changed = false;
        files.mods.add_broken(std::mem::take(&mut state.broken));
        Ok(files)
    }

    /// The game runs with these mods.
    pub fn settle(&self) {
        if self.trying.swap(false, Ordering::Relaxed) {
            let _ = self.storage.remove(&path(TRYING));
        }
    }

    /// Whether the game has to be opened anew to be as the player wants it.
    pub fn changed(&self) -> bool {
        self.state().changed
    }

    /// Whether all were switched off because the game did not start with them.
    pub fn fell(&self) -> bool {
        self.state().fell
    }

    /// All mods that are there, in the order in which they are loaded.
    pub fn list(&self) -> Vec<ShelfMod> {
        let state = self.state();
        let manifests: Vec<_> = state
            .there
            .iter()
            .map(|one| one.files.manifest().clone())
            .collect();
        let mut off = resolve(&manifests, &self.wanted(&state), self.game).off;
        let place = |one: &&There| {
            let id = &one.files.manifest().id;
            state.choice.order.iter().position(|other| other == id)
        };
        let mut all: Vec<&There> = state.there.iter().collect();
        all.sort_by_key(place);
        let entry = |one: &There| {
            let manifest = one.files.manifest().clone();
            let key = one.files.signer().map(hex).unwrap_or_default();
            ShelfMod {
                on: self.is_on(&state, one),
                own: one.path.is_none(),
                by_author: one.path.is_none() || self.is_author(&one.files),
                stranger: self.is_stranger(&state, one),
                key: key.chars().take(16).collect(),
                code: self.is_refused(one),
                why: off.remove(&manifest.id).unwrap_or_default(),
                manifest,
            }
        };
        all.into_iter().map(entry).collect()
    }

    /// Switches one on or off. One of a stranger only goes on after [`Self::trust`].
    pub fn set_on(&self, id: &str, on: bool) -> bool {
        let mut state = self.state();
        let Some(one) = state.there.iter().find(|one| one.files.manifest().id == id) else {
            return false;
        };
        if on && (self.is_stranger(&state, one) || self.is_refused(one)) {
            return false;
        }
        state.choice.on.insert(id.to_owned(), on);
        self.changed_to(&mut state);
        true
    }

    fn changed_to(&self, state: &mut State) {
        state.changed = true;
        state.fell = false;
        self.keep(&state.choice);
    }

    /// The player says yes to whoever signed it, and wants it on.
    pub fn trust(&self, id: &str) -> bool {
        let mut state = self.state();
        let one = state.there.iter().find(|one| one.files.manifest().id == id);
        let one = one.filter(|one| !self.is_refused(one));
        let Some(key) = one.and_then(|one| one.files.signer()).map(hex) else {
            return false;
        };
        state.choice.trust.insert(id.to_owned(), key);
        drop(state);
        self.set_on(id, true)
    }

    /// Loads one earlier or later than its neighbors.
    pub fn shift(&self, id: &str, by: i64) -> bool {
        let mut state = self.state();
        let there: BTreeSet<String> = state
            .there
            .iter()
            .map(|one| one.files.manifest().id.clone())
            .collect();
        // Those that went away keep a place, but nobody sees them.
        let seen = |id: &&String| there.contains(*id);
        let mut order: Vec<String> = state.choice.order.iter().filter(seen).cloned().collect();
        let Some(at) = order.iter().position(|one| one == id) else {
            return false;
        };
        let to = (at as i64)
            .saturating_add(by)
            .clamp(0, order.len() as i64 - 1) as usize;
        if to == at {
            return false;
        }
        let one = order.remove(at);
        order.insert(to, one);
        let gone = state.choice.order.iter().filter(|id| !there.contains(*id));
        order.extend(gone.cloned().collect::<Vec<_>>());
        state.choice.order = order;
        self.changed_to(&mut state);
        true
    }

    /// Deletes an installed one. What it wrote into saves stays there.
    pub fn remove(&self, id: &str) -> Result<bool, FileError> {
        let mut state = self.state();
        let at = state
            .there
            .iter()
            .position(|one| one.files.manifest().id == id && one.path.is_some());
        let Some(at) = at else {
            return Ok(false);
        };
        let one = state.there.remove(at);
        drop(one.files);
        for place in one.path.iter().chain(&one.copies) {
            if let Err(error) = self.storage.remove(place)
                && error.kind() != FileErrorKind::NotFound
            {
                self.look(&mut state);
                return Err(error);
            }
        }
        state.choice.on.remove(id);
        state.choice.trust.remove(id);
        state.choice.order.retain(|one| one != id);
        self.changed_to(&mut state);
        Ok(true)
    }

    /// Copies a mod to the others and says its id. It is on if its author is known; otherwise the
    /// player has to be asked, see [`ShelfMod::stranger`].
    pub fn install(&self, source: Box<dyn RandomRead>) -> Result<String, NotInstalled> {
        // Two of them would share the file.
        let mut state = self.state();
        // Only the copy is looked at: nobody can change that one in between.
        let half = path(HALF);
        let done = self.copy(&*source, &half);
        let done = done.and_then(|()| self.accept(&mut state, &half));
        if done.is_err() {
            let _ = self.storage.remove(&half);
        }
        done
    }

    fn accept(&self, state: &mut State, half: &RelPath) -> Result<String, NotInstalled> {
        let broken = |error| NotInstalled::Mod(ModError::Package(error));
        let source = self.storage.open(half, MAX_MOD);
        let source: Arc<dyn RandomRead> = Arc::from(source.map_err(NotInstalled::File)?);
        let new = ModFiles::package(Arc::clone(&source)).map_err(NotInstalled::Mod)?;
        let manifest = new.manifest();
        if manifest.game.is_some_and(|game| game != self.game) {
            return Err(NotInstalled::OtherGame);
        }
        if self.rules.author_only && !self.is_author(&new) {
            return Err(NotInstalled::NotAllowed);
        }
        let whole = Package::open(source, &Trust::AnySigner).map_err(broken)?;
        whole.check(MAX_ASSET).map_err(broken)?;
        if self.rules.no_code && new.has_code() {
            return Err(NotInstalled::Code);
        }
        let id = manifest.id.clone();
        let known = state.there.iter().find(|one| one.files.manifest().id == id);
        if known.is_some_and(|known| known.path.is_none()) {
            return Err(NotInstalled::Own);
        }
        if known.is_some_and(|known| known.files.signer() != new.signer()) {
            return Err(NotInstalled::OtherAuthor);
        }
        let old = known.and_then(|known| known.path.clone());
        // A phone may hand over the same file once more.
        let is_new = old.as_ref().is_none_or(|old| !self.is_same(old, &whole));
        if is_new {
            drop((new, whole));
            let to = self.free_place(&id)?;
            self.storage.rename(half, &to).map_err(NotInstalled::File)?;
            state.there.retain(|one| one.files.manifest().id != id);
            if let Some(old) = old
                && let Err(error) = self.storage.remove(&old)
            {
                tracing::warn!("{old}: {error}");
            }
            self.look(state);
        } else {
            drop((new, whole));
            let _ = self.storage.remove(half);
        }
        let find = |one: &&There| one.files.manifest().id == id;
        let one = state.there.iter().find(find);
        if one.is_some_and(|one| self.is_stranger(state, one)) {
            // The game stays as it is until the player says yes.
            self.keep(&state.choice);
            return Ok(id);
        }
        // Installing it says that it is wanted, also when it was off before.
        let on = one.is_some_and(|one| self.is_on(state, one));
        state.choice.on.insert(id.clone(), true);
        let changed = state.changed || is_new || !on;
        self.changed_to(state);
        state.changed = changed;
        Ok(id)
    }

    fn is_same(&self, old: &RelPath, new: &Package) -> bool {
        let old = self.storage.open(old, MAX_MOD).ok();
        let old = old.and_then(|old| Package::open(old, &Trust::AnySigner).ok());
        old.is_some_and(|old| old.is_same(new))
    }

    /// A new name for each copy: the game that runs may still read the last one, which some systems
    /// do not replace then.
    fn free_place(&self, id: &str) -> Result<RelPath, NotInstalled> {
        let entries = self.storage.list(Some(&path(FOLDER))).unwrap_or_default();
        let number = |name: &str| {
            let name = name.strip_suffix(END)?.strip_prefix(id)?;
            name.strip_prefix('@')?.parse::<u32>().ok()
        };
        let last = entries.iter().filter_map(|entry| number(&entry.name)).max();
        let next = last.map_or(1, |last| last.saturating_add(1));
        // Some names mean something else on some systems.
        RelPath::new(&format!("{FOLDER}/{id}@{next:06}{END}"))
            .map_err(|_| NotInstalled::Mod(ModError::NoManifest))
    }

    fn copy(&self, source: &dyn RandomRead, half: &RelPath) -> Result<(), NotInstalled> {
        if source.len() > MAX_MOD {
            let error = PackageError::TooLarge {
                len: source.len(),
                max: MAX_MOD,
            };
            return Err(NotInstalled::Mod(ModError::Package(error)));
        }
        self.storage.write(half, b"").map_err(NotInstalled::File)?;
        let mut at = 0;
        let mut part = Vec::new();
        while at < source.len() {
            let size = (source.len() - at).min(CHUNK as u64);
            part.resize(size as usize, 0);
            // It was read a moment ago, but a phone may have taken the file back.
            let read = source.read_at(at, &mut part).map_err(PackageError::Io);
            read.map_err(|error| NotInstalled::Mod(ModError::Package(error)))?;
            let written = self.storage.append(half, &part);
            written.map_err(NotInstalled::File)?;
            at += size;
        }
        Ok(())
    }
}
