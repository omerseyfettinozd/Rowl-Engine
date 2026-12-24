//! Opens a project: its files, scripts and modules, ready to run.
//!
//! The players and the tools start a game the same way, so what a tool finds out is true for the
//! player as well.
#![deny(unsafe_code)]

mod mods;
mod shelf;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock};

use rowl_module::{ModuleKind, ModuleManifest, RegisterErrorKind};
use rowl_platform::{DirStorage, FileError, PathError, RandomRead, RelPath};
use rowl_runtime::{BuildError, DataModule, RuntimeBuilder};
use rowl_save::{SaveModule, SaveSetup};
use rowl_schema::{Project, ProjectFile, ProjectSet, kind_of_path};
use rowl_script::{Limits, LuauScripts, ScriptModule};
use rowl_story::StoryModule;
use rowl_vfs::{LayerSource, Package, PackageError, PublicKey, Trust, Vfs, VfsError};

pub use mods::{BrokenMod, ModError, ModFiles, Mods, mod_info};
pub use rowl_mods::{API, MANIFEST, Manifest, Mistake, Permission};
pub use shelf::{NotInstalled, Shelf, ShelfMod, ShelfRules};

/// No project file comes near this.
const MAX_FILE: u64 = 64 << 20;
/// A picture, sound or font; a film is read in parts.
const MAX_ASSET: u64 = 256 << 20;

/// What the scripts of one mod can hold.
const MOD_MEMORY: usize = 16 << 20;

/// Why a project cannot be played.
#[derive(Debug)]
pub enum GameError {
    /// The folder cannot be opened.
    Folder(FileError),
    /// The name of the package cannot be used.
    Name(PathError),
    /// It is no package, or it is damaged.
    Package(PackageError),
    /// A file cannot be read.
    Files(VfsError),
    /// The engine does not start with it.
    Build(BuildError),
    /// A module cannot be made from it.
    Module(RegisterErrorKind),
    /// The script engine does not start.
    Scripts(String),
    /// Its first file is damaged.
    NoProject,
    /// It has no start scene.
    NoStart,
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameError::Folder(error) => write!(f, "{error}"),
            GameError::Name(error) => write!(f, "{error}"),
            GameError::Package(error) => write!(f, "{error}"),
            GameError::Files(error) => write!(f, "{error}"),
            GameError::Build(error) => write!(f, "{error}"),
            GameError::Module(error) => write!(f, "{error:?}"),
            GameError::Scripts(error) => write!(f, "{error}"),
            GameError::NoProject => f.write_str("the project does not say what it is"),
            GameError::NoStart => f.write_str("the project has no start scene"),
        }
    }
}

impl std::error::Error for GameError {}

/// Why an asset cannot be read.
#[derive(Debug)]
pub enum AssetError {
    /// `asset:` and a path inside of `assets/` were expected.
    Path(PathError),
    /// It is not there, or cannot be read.
    File(VfsError),
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetError::Path(error) => write!(f, "{error}"),
            AssetError::File(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for AssetError {}

/// Every file of a project, from its folder or its package, and those of its mods.
/// Cheap to share.
#[derive(Clone, Debug)]
pub struct Files {
    vfs: Arc<Vfs>,
    signer: Option<PublicKey>,
    mods: Mods,
    /// The languages of the player, the best first.
    spoken: Arc<RwLock<Vec<String>>>,
}

impl Files {
    fn of(vfs: Vfs) -> Self {
        Self {
            vfs: Arc::new(vfs),
            signer: None,
            mods: Mods::default(),
            spoken: Arc::default(),
        }
    }

    /// Assets that are in `assets/locales/<language>/` take the place of those of the same name,
    /// for everybody who has these files. The first language that has one counts.
    pub fn speak(&self, languages: Vec<String>) {
        *self.spoken.write().unwrap_or_else(PoisonError::into_inner) = languages;
    }

    /// The files of a project folder.
    pub fn open(folder: &Path) -> Result<Self, GameError> {
        let mut vfs = Vfs::new();
        let storage = DirStorage::open(folder).map_err(GameError::Folder)?;
        vfs.push("project", LayerSource::Dir(Box::new(storage)));
        Ok(Self::of(vfs))
    }

    /// The files of a package, whoever signed it: who can change the package of a game can change
    /// its program, too.
    pub fn package(source: impl RandomRead + 'static) -> Result<Self, GameError> {
        let package = Package::open(source, &Trust::AnySigner).map_err(GameError::Package)?;
        let signer = Some(*package.signer());
        let mut vfs = Vfs::new();
        vfs.push("project", LayerSource::Package(package));
        Ok(Self {
            signer,
            ..Self::of(vfs)
        })
    }

    /// Who signed the package; `None` for a folder.
    pub fn signer(&self) -> Option<&PublicKey> {
        self.signer.as_ref()
    }

    /// The files of a project folder or of a `.rowlpkg` file.
    pub fn open_any(path: &Path) -> Result<Self, GameError> {
        let (Some(folder), Some(name), true) = (path.parent(), path.file_name(), path.is_file())
        else {
            return Self::open(path);
        };
        let folder = if folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            folder
        };
        let storage = DirStorage::open(folder).map_err(GameError::Folder)?;
        let name = RelPath::new(&name.to_string_lossy()).map_err(GameError::Name)?;
        Self::package(storage.open_random(&name).map_err(GameError::Folder)?)
    }

    /// The mods that lie in the project itself: folders in `mods/`, in the order of their names.
    /// Those that cannot be used come with the name of their folder.
    pub fn mods_inside(&self) -> Result<Vec<Result<ModFiles, BrokenMod>>, GameError> {
        let files = self.vfs.files().map_err(GameError::Files)?;
        let folders = files.iter().filter_map(|file| {
            let (folder, _) = file.path.as_str().strip_prefix("mods/")?.split_once('/')?;
            Some(folder.to_owned())
        });
        let folders: BTreeSet<String> = folders.collect();
        let open = |folder: String| {
            let mod_files = ModFiles::inside(&self.vfs, format!("mods/{folder}/"));
            mod_files.map_err(|error| (folder, error))
        };
        Ok(folders.into_iter().map(open).collect())
    }

    /// The same files with those of `there` that are `wanted` and go together, in the order in
    /// which they are loaded.
    pub fn with_mods(&self, there: Vec<ModFiles>, wanted: &[String]) -> Result<Self, GameError> {
        let mut files = self.clone();
        files.mods = Mods::choose(there, wanted, self.project()?.id)?;
        Ok(files)
    }

    /// The same files with those mods in the project itself that it names, and as the mod that it
    /// is if it says so.
    pub fn with_own_mods(&self) -> Result<Self, GameError> {
        // What the author has not saved yet may be all there is of the project.
        let wanted = match self.project() {
            Ok(project) => project.mods,
            Err(GameError::Files(VfsError::NotFound(_))) => return Ok(self.clone()),
            Err(error) => return Err(error),
        };
        let there = self.mods_inside()?;
        let (mut good, mut broken) = (Vec::new(), Vec::new());
        for one in there {
            match one {
                Ok(one) => good.push(one),
                Err(one) => broken.push(one),
            }
        }
        broken.retain(|(folder, _)| wanted.contains(folder));
        let mut files = self.with_mods(good, &wanted)?;
        files.mods.add_broken(broken);
        match ModFiles::inside(&self.vfs, String::new()) {
            Ok(own) => files.mods.add_self(own),
            Err(ModError::NoManifest) => {}
            Err(error) => files.mods.add_broken(vec![(MANIFEST.to_owned(), error)]),
        }
        Ok(files)
    }

    /// The mods that are loaded.
    pub fn mods(&self) -> &Mods {
        &self.mods
    }

    /// Every file of the project itself, in the order of their paths.
    pub fn paths(&self) -> Result<Vec<RelPath>, GameError> {
        let files = self.vfs.files().map_err(GameError::Files)?;
        Ok(files.into_iter().map(|file| file.path).collect())
    }

    /// A file of the project itself.
    pub fn read(&self, path: &RelPath, max_len: u64) -> Result<Vec<u8>, GameError> {
        self.vfs.read(path, max_len).map_err(GameError::Files)
    }

    /// The content of those files that say how the game goes, by path. Pictures and sounds are
    /// not among them, and neither is anything of mods.
    pub fn story(&self) -> Result<BTreeMap<String, Vec<u8>>, GameError> {
        story(&self.vfs, "")
    }

    /// The fonts that the project and its mods bring, by path. Their order does not change.
    pub fn fonts(&self) -> Vec<RelPath> {
        let mut fonts = BTreeSet::new();
        for (vfs, folder) in self.layers() {
            let files = vfs.files().unwrap_or_default();
            let own = files.iter().filter_map(|file| {
                let path = file.path.as_str().strip_prefix(folder)?;
                is_font(path).then(|| path.to_owned())
            });
            fonts.extend(own);
        }
        fonts
            .iter()
            .filter_map(|path| RelPath::new(path).ok())
            .collect()
    }

    /// Where assets are looked for, one after the other, each with the folder in it.
    fn layers(&self) -> impl Iterator<Item = (&Vfs, &str)> {
        let mods = self.mods.iter().rev().map(ModFiles::layer);
        mods.chain([(&*self.vfs, "")])
    }

    /// What the project says about itself.
    pub fn project(&self) -> Result<Project, GameError> {
        const NAME: &str = "project.rowl.json";
        let path = RelPath::new(NAME).map_err(GameError::Name)?;
        let info = self.vfs.read(&path, MAX_FILE).map_err(GameError::Files)?;
        let project = ProjectSet::load([(NAME, &*info)].into_iter());
        project.project().cloned().ok_or(GameError::NoProject)
    }

    /// The content of an asset as the project names it: `asset:images/meadow.jpg`. See
    /// [`Files::speak`] for those that are not the same in every language.
    pub fn asset(&self, name: &str) -> Result<Vec<u8>, AssetError> {
        let (vfs, path) = self.place(name)?;
        vfs.read(&path, MAX_ASSET).map_err(AssetError::File)
    }

    /// The same to be read bit by bit, for long ones; see [`Vfs::open`].
    pub fn open_asset(&self, name: &str) -> Result<Box<dyn RandomRead>, AssetError> {
        let (vfs, path) = self.place(name)?;
        vfs.open(&path, MAX_ASSET).map_err(AssetError::File)
    }

    fn place(&self, name: &str) -> Result<(&Vfs, RelPath), AssetError> {
        let path = name.strip_prefix("asset:").unwrap_or(name);
        // A picture with words in it, or a voice, can be another one in another language.
        let spoken = self.spoken.read().unwrap_or_else(PoisonError::into_inner);
        let usual = RelPath::new(&format!("assets/{path}")).map_err(AssetError::Path)?;
        // What a mod has in any language takes the place of what lies below it.
        for (vfs, folder) in self.layers() {
            let own = spoken.iter();
            let own = own.map(|language| format!("{folder}assets/locales/{language}/{path}"));
            for place in own.chain([format!("{folder}{usual}")]) {
                if let Ok(place) = RelPath::new(&place)
                    && matches!(vfs.layer_of(&place), Ok(Some(_)))
                {
                    return Ok((vfs, place));
                }
            }
        }
        Ok((&self.vfs, usual))
    }
}

/// What the files of a project say.
pub struct Game {
    project: Arc<ProjectSet>,
    scripts: Arc<LuauScripts>,
    mods: Mods,
}

impl fmt::Debug for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game").finish_non_exhaustive()
    }
}

impl Game {
    /// Reads a project from the content of its files, as [`Files::story`] gives them, and of its
    /// mods.
    pub fn new(
        files: &BTreeMap<String, Vec<u8>>,
        mods: &Mods,
        limits: Limits,
    ) -> Result<Self, GameError> {
        fn documents(files: &BTreeMap<String, Vec<u8>>) -> impl Iterator<Item = (&str, &[u8])> {
            let all = files.iter().map(|(path, bytes)| (&**path, &**bytes));
            all.filter(|(path, _)| !is_script(path))
        }
        let layers = mods.iter().map(|one| (one.info(), documents(one.story())));
        let project = ProjectSet::load_with_mods(documents(files), layers.collect());
        let base = texts(files);
        let mut scripts = scripts(vec![Arc::clone(&base)], limits)?;
        for one in mods.iter() {
            let limits = Limits {
                memory: limits.memory.min(MOD_MEMORY),
                ..limits
            };
            // Its own first, then those of the mods that it names. No other one can put anything
            // into it, because all that runs there may do what this mod may do.
            let needed = mods.iter().filter(|other| {
                let mut depends = one.manifest().depends.iter();
                depends.any(|need| need.id == other.manifest().id)
            });
            let all = [one].into_iter().chain(needed);
            let mut all: Vec<_> = all.map(|one| self::texts(one.story())).collect();
            all.push(Arc::clone(&base));
            let mut own = self::scripts(all, limits)?;
            if let Some(plugin) = one.plugin() {
                own.plug_in(move |name, all| match &*plugin {
                    Ok(plugin) => plugin.call(name, all).map_err(|why| why.to_string()),
                    Err(why) => Err(why.clone()),
                });
            }
            scripts.add_mod(one.manifest().id.clone(), own);
        }
        Ok(Self {
            project: Arc::new(project),
            scripts: Arc::new(scripts),
            mods: mods.clone(),
        })
    }

    /// The project.
    pub fn project(&self) -> &Arc<ProjectSet> {
        &self.project
    }

    /// Runs the scripts of the project.
    pub fn scripts(&self) -> &Arc<LuauScripts> {
        &self.scripts
    }

    /// The engine with every module that needs neither a screen nor speakers. More can be added
    /// before it is built.
    pub fn runtime(&self, saves: SaveSetup) -> Result<RuntimeBuilder, GameError> {
        let own = self.project.files().filter_map(|(_, file)| match file {
            ProjectFile::ComponentSchema(schema) => Some(schema.clone()),
            _ => None,
        });
        let own = DataModule::new(manifest("game.project")?, own.collect(), Vec::new());
        let story = StoryModule::new(Arc::clone(&self.project)).map_err(GameError::Module)?;
        let save = SaveModule::new(Arc::clone(&self.project), saves).map_err(GameError::Module)?;
        let save = save.with_mods(self.mods.saved());
        let script = ScriptModule::new(Arc::clone(&self.scripts)).map_err(GameError::Module)?;
        Ok(RuntimeBuilder::new()
            .module(script)
            .module(own)
            .module(story)
            .module(save))
    }
}

fn manifest(name: &str) -> Result<ModuleManifest, GameError> {
    let bad = |_| GameError::Module(RegisterErrorKind::Namespace(name.to_owned()));
    Ok(ModuleManifest {
        id: name.parse().map_err(bad)?,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        depends: Vec::new(),
        kind: ModuleKind::Project,
    })
}

/// Whether [`Files::story`] has the file with this path.
pub fn is_story(path: &str) -> bool {
    kind_of_path(path).is_some() || is_script(path) || path == MANIFEST
}

fn is_script(path: &str) -> bool {
    let name = path.strip_prefix("assets/").unwrap_or("");
    name.ends_with(".luau") || name.ends_with(".lua")
}

fn is_font(path: &str) -> bool {
    let name = path.strip_prefix("assets/fonts/").unwrap_or("");
    let Some((name, ending)) = name.rsplit_once('.') else {
        return false;
    };
    let named = !name.is_empty() && !name.ends_with('/');
    named && ["ttf", "otf", "ttc"].contains(&&*ending.to_ascii_lowercase())
}

/// Those files of a layer, below a folder in it, that say how the game goes.
fn story(vfs: &Vfs, folder: &str) -> Result<BTreeMap<String, Vec<u8>>, GameError> {
    let mut files = BTreeMap::new();
    for file in vfs.files().map_err(GameError::Files)? {
        let path = file.path.as_str().strip_prefix(folder);
        if let Some(path) = path.filter(|path| is_story(path)) {
            let bytes = vfs.read(&file.path, MAX_FILE).map_err(GameError::Files)?;
            files.insert(path.to_owned(), bytes);
        }
    }
    Ok(files)
}

/// The scripts among some files, by path.
type Texts = BTreeMap<String, Vec<u8>>;

fn texts(files: &BTreeMap<String, Vec<u8>>) -> Arc<Texts> {
    let scripts = files.iter().filter(|(path, _)| is_script(path));
    Arc::new(
        scripts
            .map(|(path, bytes)| (path.clone(), bytes.clone()))
            .collect(),
    )
}

/// Runs scripts out of the first of `layers` that has them.
fn scripts(layers: Vec<Arc<Texts>>, limits: Limits) -> Result<LuauScripts, GameError> {
    let load = move |path: &str| {
        let path = format!("assets/{path}");
        let bytes = layers.iter().find_map(|texts| texts.get(&path));
        let text = bytes
            .ok_or("the file does not exist")
            .and_then(|bytes| std::str::from_utf8(bytes).map_err(|_| "the file is not UTF-8"));
        text.map(str::to_owned).map_err(str::to_owned)
    };
    LuauScripts::new(limits, load).map_err(GameError::Scripts)
}
