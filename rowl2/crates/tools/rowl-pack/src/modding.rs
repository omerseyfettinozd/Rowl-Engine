//! A mod while it is made: a project like any other that began as a copy of a game. What the
//! copy looked like is written down beside it, and the mod is what differs from that. So every
//! part of the editor works in it, and nothing of the game goes into the mod.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use std::sync::Arc;

use rowl_game::{API, Files, MANIFEST, Manifest, is_story};
use rowl_platform::{DirStorage, FileErrorKind, RelPath, Storage};
use rowl_schema::{Kind, Project, ProjectSet, kind_of_path};
use rowl_util::Id;
use rowl_vfs::{LayerSource, Vfs};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{MAX_FILE, PackError, icon, io_error, is_picture, web};

/// What the game was when the mod began.
pub const BASE: &str = "base.rowl.json";
const FORMAT: &str = "rowl.base/1";
const PROJECT: &str = "project.rowl.json";

/// See [`BASE`].
#[derive(Debug, Deserialize, Serialize)]
struct Base {
    format: String,
    game: Id,
    name: String,
    version: String,
    /// The files that say how the game goes.
    story: BTreeMap<String, String>,
    /// All others, by what is in them.
    files: BTreeMap<String, String>,
}

/// What a new mod says about itself.
#[derive(Clone, Debug, Deserialize)]
pub struct NewMod {
    /// Such as `author.mod`.
    pub id: String,
    /// For the player.
    pub name: String,
    /// The language of the name. When the game does not have it, its first one is taken.
    pub language: String,
    /// Who makes it.
    pub author: String,
}

/// Why no mod could be begun.
#[derive(Debug)]
pub enum NotBegun {
    /// There is no game that can be read.
    NoGame(rowl_game::GameError),
    /// The makers of this game want no mods of others.
    NotAllowed,
    /// This is a mod itself.
    IsMod,
    /// It cannot have this id.
    Id,
    /// Something lies in the folder already.
    Taken,
    /// It cannot be written.
    Write(io::Error),
}

impl NotBegun {
    /// Stable name for texts.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoGame(_) => "no_game",
            Self::NotAllowed => "not_allowed",
            Self::IsMod => "is_mod",
            Self::Id => "id",
            Self::Taken => "taken",
            Self::Write(_) => "write",
        }
    }
}

impl std::fmt::Display for NotBegun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoGame(error) => write!(f, "{error}"),
            Self::NotAllowed => f.write_str("the makers of this game want no mods of others"),
            Self::IsMod => f.write_str("this is a mod itself"),
            Self::Id => f.write_str("a mod cannot have this id"),
            Self::Taken => f.write_str("something lies in this folder already"),
            Self::Write(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for NotBegun {}

/// What stays out of a mod: what is hidden, the page around the game, and what tells of the mod
/// itself. The mods that lie in a game are not taken into the copy either.
fn is_own(path: &str) -> bool {
    let mut parts = path.split('/');
    let first = parts.next();
    path.split('/').any(|part| part.starts_with('.'))
        || first == Some(web::OWN)
        || first == Some("mods")
        || path == BASE
        || path == MANIFEST
}

fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_string()
}

/// Begins a mod of the game `from`, a project folder or a `.rowlpkg` file, in the new or empty
/// folder `into`. The pictures of a package are turned back into what a painting program opens.
pub fn begin(from: &Path, into: &Path, about: &NewMod) -> Result<(), NotBegun> {
    let files = Files::open_any(from).map_err(NotBegun::NoGame)?;
    let project = files.project().map_err(NotBegun::NoGame)?;
    let is_package = files.signer().is_some();
    if is_package && project.only_own_mods {
        return Err(NotBegun::NotAllowed);
    }
    let all = files.paths().map_err(NotBegun::NoGame)?;
    if all
        .iter()
        .any(|path| [BASE, MANIFEST].contains(&path.as_str()))
    {
        return Err(NotBegun::IsMod);
    }
    let manifest = manifest(&project, about);
    let bytes = serde_json::to_vec_pretty(&manifest).expect("only texts");
    Manifest::from_json(&bytes).map_err(|_| NotBegun::Id)?;
    let write = |error: rowl_platform::FileError| NotBegun::Write(io::Error::other(error));
    std::fs::create_dir_all(into).map_err(NotBegun::Write)?;
    let to = DirStorage::open(into).map_err(write)?;
    if !to.list(None).map_err(write)?.is_empty() {
        return Err(NotBegun::Taken);
    }
    let mut base = Base {
        format: FORMAT.to_owned(),
        game: project.id,
        name: project.name.clone(),
        version: project.version.clone(),
        story: BTreeMap::new(),
        files: BTreeMap::new(),
    };
    for path in all.iter().filter(|path| !is_own(path.as_str())) {
        let mut file = files.read(path, MAX_FILE).map_err(NotBegun::NoGame)?;
        if path.as_str() == PROJECT {
            file = without_mods(&file).unwrap_or(file);
        }
        if is_picture(path) && rowl_basis::is_ktx2(&file) {
            // One that cannot be opened stays what it is; the engine shows it all the same.
            file = icon::back(&file).unwrap_or(file);
        }
        to.write(path, &file).map_err(write)?;
        let name = path.as_str().to_owned();
        match String::from_utf8(file) {
            Ok(text) if is_story(&name) => drop(base.story.insert(name, text)),
            Ok(text) => drop(base.files.insert(name, hash(text.as_bytes()))),
            Err(file) => drop(base.files.insert(name, hash(file.as_bytes()))),
        }
    }
    let at = |name| RelPath::new(name).expect("a plain name");
    to.write(&at(MANIFEST), &bytes).map_err(write)?;
    // The last one: a copy that is not whole is no mod.
    let base = serde_json::to_vec(&base).expect("only texts");
    to.write(&at(BASE), &base).map_err(write)
}

/// The mods in a game are not there while another one is made for it.
fn without_mods(project: &[u8]) -> Option<Vec<u8>> {
    let mut project: Map<String, Value> = serde_json::from_slice(project).ok()?;
    project.remove("mods")?;
    serde_json::to_vec_pretty(&project).ok()
}

fn manifest(project: &Project, about: &NewMod) -> Value {
    let own = project.languages.contains(&about.language);
    let first = project.languages.first().filter(|_| !own);
    let language = first.unwrap_or(&about.language);
    let name = Map::from_iter([(language.clone(), json!(about.name))]);
    let api = API.split('.').next().unwrap_or(API);
    json!({"id": about.id, "version": "1.0.0", "rowl_api": format!("^{api}"),
        "game": project.id.to_string(), "name": name, "author": about.author})
}

/// How a mod differs from its game.
#[derive(Debug)]
pub struct Modding {
    base: Base,
    manifest: Result<Manifest, Vec<rowl_game::Mistake>>,
    /// The file of the manifest as it was read.
    about: Vec<u8>,
    /// The names of what goes into the mod.
    pub changed: BTreeSet<String>,
    /// What the author deleted. The game still has it.
    pub gone: Vec<String>,
    /// Whether the settings of the game were changed, which a mod cannot do.
    pub settings: bool,
    story: BTreeMap<String, Vec<u8>>,
}

/// Whether a project is a mod.
pub fn is_mod(project: &dyn Storage) -> bool {
    let path = RelPath::new(BASE).expect("a plain name");
    // One that cannot be read is a mod all the same, and not a game to be given away.
    !matches!(project.open(&path, MAX_FILE), Err(error) if error.kind() == FileErrorKind::NotFound)
}

impl Modding {
    /// Compares a project with its game. `None` for one that is no mod.
    pub fn look(project: &Arc<dyn Storage>) -> Result<Option<Self>, PackError> {
        let read = |name: &str| {
            let path = RelPath::new(name).expect("a plain name");
            match project.read(&path, MAX_FILE) {
                Ok(file) => Ok(Some(file)),
                Err(error) if error.kind() == FileErrorKind::NotFound => Ok(None),
                Err(error) => Err(io_error(error)),
            }
        };
        let Some(base) = read(BASE)? else {
            return Ok(None);
        };
        let damaged = |why: String| PackError::Base(why);
        let base: Base = serde_json::from_slice(&base).map_err(|e| damaged(e.to_string()))?;
        if base.format != FORMAT {
            return Err(damaged(format!("the format is `{}`", base.format)));
        }
        let about = read(MANIFEST)?.unwrap_or_default();
        let manifest = Manifest::from_json(&about);
        let mut vfs = Vfs::new();
        vfs.push("project", LayerSource::Dir(Box::new(Arc::clone(project))));
        let mut there = BTreeSet::new();
        let (mut changed, mut story) = (BTreeSet::new(), BTreeMap::new());
        let mut settings = false;
        for file in vfs.files().map_err(PackError::Files)? {
            let name = file.path.as_str();
            if is_own(name) {
                continue;
            }
            there.insert(name.to_owned());
            let bytes = vfs.read(&file.path, MAX_FILE).map_err(PackError::Files)?;
            if base.files.get(name) == Some(&hash(&bytes)) {
                continue;
            }
            if !is_story(name) {
                changed.insert(name.to_owned());
                continue;
            }
            let old = base.story.get(name).map(String::as_bytes);
            if old == Some(&*bytes) || same(old, &bytes) {
                continue;
            }
            if name == PROJECT {
                settings = true;
                continue;
            }
            let only_new = old.and_then(|old| difference(name, old, &bytes));
            match only_new {
                Some(None) => continue,
                Some(Some(new)) => story.insert(name.to_owned(), new),
                None => story.insert(name.to_owned(), bytes),
            };
            changed.insert(name.to_owned());
        }
        let known = base.story.keys().chain(base.files.keys());
        let gone = known.filter(|name| !there.contains(*name)).cloned();
        let gone = gone.filter(|name| !base_moved(&base, name, &story));
        Ok(Some(Self {
            gone: gone.collect(),
            base,
            manifest,
            about,
            changed,
            settings,
            story,
        }))
    }

    /// What it says about itself, or what is wrong with that.
    pub fn manifest(&self) -> Result<&Manifest, &[rowl_game::Mistake]> {
        self.manifest.as_ref().map_err(Vec::as_slice)
    }

    /// What was looked at of a file, so that nothing else is packed. The author may go on meanwhile.
    /// `None` for pictures, sounds and other large files.
    pub(crate) fn read(&self, name: &str) -> Option<Vec<u8>> {
        if name == MANIFEST {
            return Some(self.about.clone());
        }
        self.story.get(name).cloned()
    }

    /// The name and the version of the game.
    pub fn game(&self) -> (&str, &str) {
        (&self.base.name, &self.base.version)
    }

    /// The game with the mod as players will have it, and the game alone. What is wrong with
    /// files of the mod has a path that begins with `mods/` and its id.
    pub fn sets(&self) -> Option<(ProjectSet, ProjectSet)> {
        let manifest = self.manifest.as_ref().ok()?;
        let story = &self.base.story;
        let below = || story.iter().map(|(path, text)| (&**path, text.as_bytes()));
        let own = self.story.iter().map(|(path, file)| (&**path, &**file));
        let info = Arc::new(rowl_game::mod_info(manifest));
        let with = ProjectSet::load_with_mods(below(), vec![(info, own)]);
        Some((with, ProjectSet::load(below())))
    }
}

/// A scene that has got another name is not gone: the mod brings one with its id.
fn base_moved(base: &Base, name: &str, story: &BTreeMap<String, Vec<u8>>) -> bool {
    let id = |bytes: &[u8]| {
        let file: Value = serde_json::from_slice(bytes).ok()?;
        Some(file.get("id")?.as_str()?.to_owned())
    };
    let Some(old) = base.story.get(name).and_then(|text| id(text.as_bytes())) else {
        return false;
    };
    let kind = kind_of_path(name);
    story
        .iter()
        .any(|(path, file)| kind_of_path(path) == kind && id(file).as_ref() == Some(&old))
}

/// Whether two files say the same, however they are written.
fn same(old: Option<&[u8]>, new: &[u8]) -> bool {
    let read = |bytes| serde_json::from_slice::<Value>(bytes).ok();
    old.and_then(read).is_some_and(|old| read(new) == Some(old))
}

/// Those entries of a file that are not in the older one. The engine puts these files together
/// entry by entry, and the mod shall not bring back what the game changes later. `None` for a
/// file that is only taken as a whole, and nothing inside when nothing is new.
fn difference(path: &str, old: &[u8], new: &[u8]) -> Option<Option<Vec<u8>>> {
    let lists: &[&str] = match kind_of_path(path)? {
        Kind::Variables => &["variables"],
        Kind::Locale => &["entries", "words"],
        Kind::Redirects => &["redirects"],
        Kind::Achievements => &["achievements"],
        Kind::Items => &["items"],
        Kind::Chats => &["chats"],
        Kind::Gallery => &["pictures"],
        Kind::MusicRoom => &["tracks"],
        Kind::Endings => &["endings"],
        _ => return None,
    };
    let old: Map<String, Value> = serde_json::from_slice(old).ok()?;
    let mut new: Map<String, Value> = serde_json::from_slice(new).ok()?;
    let mut left = 0;
    for list in lists {
        match (new.get_mut(*list), old.get(*list)) {
            (Some(Value::Array(new)), Some(Value::Array(old))) => {
                new.retain(|one| !old.contains(one));
                left += new.len();
            }
            (Some(Value::Object(new)), Some(Value::Object(old))) => {
                new.retain(|key, one| old.get(key) != Some(one));
                left += new.len();
            }
            (Some(Value::Array(new)), None) => left += new.len(),
            (Some(Value::Object(new)), None) => left += new.len(),
            (None, None) => {}
            // It is not there on one side, or something else: only the whole file says that.
            _ => return None,
        }
    }
    let rest = |all: &Map<String, Value>| {
        let mut all = all.clone();
        all.retain(|key, _| !lists.contains(&&**key));
        all
    };
    let is_new = left > 0 || rest(&old) != rest(&new);
    Some(is_new.then(|| serde_json::to_vec(&new).expect("it was read")))
}
