//! Opens a project: its files, scripts and modules, ready to run.
//!
//! The players and the tools start a game the same way, so what a tool finds out is true for the
//! player as well.
#![deny(unsafe_code)]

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
use rowl_vfs::{LayerSource, Package, PackageError, Trust, Vfs, VfsError};

/// No project file comes near this.
const MAX_FILE: u64 = 64 << 20;
/// A picture, sound or font; a film is read in parts.
const MAX_ASSET: u64 = 256 << 20;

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

/// Every file of a project, from its folder and later from packages and mods.
/// Cheap to share.
#[derive(Clone, Debug)]
pub struct Files {
    vfs: Arc<Vfs>,
    /// The languages of the player, the best first.
    spoken: Arc<RwLock<Vec<String>>>,
}

impl Files {
    fn of(vfs: Vfs) -> Self {
        Self {
            vfs: Arc::new(vfs),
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
        let mut vfs = Vfs::new();
        vfs.push("project", LayerSource::Package(package));
        Ok(Self::of(vfs))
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

    /// The content of those files that say how the game goes, by path. Pictures and sounds are
    /// not among them.
    pub fn story(&self) -> Result<BTreeMap<String, Vec<u8>>, GameError> {
        let mut files = BTreeMap::new();
        for file in self.vfs.files().map_err(GameError::Files)? {
            let path = file.path.as_str();
            if is_story(path) {
                let bytes = self.vfs.read(&file.path, MAX_FILE);
                files.insert(path.to_owned(), bytes.map_err(GameError::Files)?);
            }
        }
        Ok(files)
    }

    /// The paths of all files in `assets/`, from there, as the project names them.
    pub fn assets(&self) -> Result<BTreeSet<String>, GameError> {
        let files = self.vfs.files().map_err(GameError::Files)?;
        let assets = files
            .iter()
            .filter_map(|file| file.path.as_str().strip_prefix("assets/"));
        Ok(assets.map(str::to_owned).collect())
    }

    /// The fonts that the project brings, by path. Their order does not change.
    pub fn fonts(&self) -> Vec<RelPath> {
        let files = self.vfs.files().unwrap_or_default().into_iter();
        let fonts = files.filter(|file| is_font(file.path.as_str()));
        let mut fonts: Vec<_> = fonts.map(|file| file.path).collect();
        fonts.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        fonts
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
        let path = self.place(name)?;
        self.vfs.read(&path, MAX_ASSET).map_err(AssetError::File)
    }

    /// The same to be read bit by bit, for long ones; see [`Vfs::open`].
    pub fn open_asset(&self, name: &str) -> Result<Box<dyn RandomRead>, AssetError> {
        let path = self.place(name)?;
        self.vfs.open(&path, MAX_ASSET).map_err(AssetError::File)
    }

    fn place(&self, name: &str) -> Result<RelPath, AssetError> {
        let path = name.strip_prefix("asset:").unwrap_or(name);
        // A picture with words in it, or a voice, can be another one in another language.
        let spoken = self.spoken.read().unwrap_or_else(PoisonError::into_inner);
        for language in spoken.iter() {
            let own = RelPath::new(&format!("assets/locales/{language}/{path}"));
            let there = |own: &RelPath| matches!(self.vfs.layer_of(own), Ok(Some(_)));
            if let Some(own) = own.ok().filter(there) {
                return Ok(own);
            }
        }
        RelPath::new(&format!("assets/{path}")).map_err(AssetError::Path)
    }
}

/// What the files of a project say.
pub struct Game {
    project: Arc<ProjectSet>,
    scripts: Arc<LuauScripts>,
}

impl fmt::Debug for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game").finish_non_exhaustive()
    }
}

impl Game {
    /// Reads a project from the content of its files, as [`Files::story`] gives them.
    pub fn new(files: &BTreeMap<String, Vec<u8>>, limits: Limits) -> Result<Self, GameError> {
        let all = files.iter().map(|(path, bytes)| (&**path, &**bytes));
        let project = ProjectSet::load(all.filter(|(path, _)| !is_script(path)));
        Ok(Self {
            project: Arc::new(project),
            scripts: Arc::new(scripts(files, limits)?),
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
    kind_of_path(path).is_some() || is_script(path)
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

fn scripts(files: &BTreeMap<String, Vec<u8>>, limits: Limits) -> Result<LuauScripts, GameError> {
    let mut texts = BTreeMap::new();
    for (path, bytes) in files.iter().filter(|(path, _)| is_script(path)) {
        let text = String::from_utf8(bytes.clone()).map_err(|_| "the file is not UTF-8");
        texts.insert(path.clone(), text);
    }
    let load = move |path: &str| {
        let text = texts.get(&format!("assets/{path}")).cloned();
        text.unwrap_or(Err("the file does not exist"))
            .map_err(str::to_owned)
    };
    LuauScripts::new(limits, load).map_err(GameError::Scripts)
}
