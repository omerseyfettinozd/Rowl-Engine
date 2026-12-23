use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rowl_module::{
    EventRecord, EventSink, EventTypeDesc, ModuleKind, ModuleManifest, RegisterErrorKind,
};
use rowl_platform::{DirStorage, FileError, MemoryStorage, Storage};
use rowl_runtime::{BuildError, DataModule, Runtime, RuntimeBuilder};
use rowl_save::{SaveModule, SaveSetup};
use rowl_schema::{ProjectFile, ProjectSet, kind_of_path};
use rowl_script::{Limits, LuauScripts, ScriptModule};
use rowl_story::{StoryBook, StoryModule, StoryScripts};
use rowl_util::Id;
use rowl_vfs::{LayerSource, Vfs, VfsError};

/// No project file comes near this.
const MAX_LEN: u64 = 64 << 20;

/// A computer that is busy with something else must not make the bot find problems, so a script
/// may take longer than in the game.
const SCRIPT_TIME: Duration = Duration::from_millis(100);

/// Why the bot cannot play a project.
#[derive(Debug)]
pub enum GameError {
    /// The folder cannot be opened.
    Folder(FileError),
    /// A file cannot be read.
    Files(VfsError),
    /// The engine does not start with it.
    Build(BuildError),
    /// A module cannot be made from it.
    Module(RegisterErrorKind),
    /// The script engine does not start.
    Scripts(String),
    /// It has no start scene.
    NoStart,
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameError::Folder(error) => write!(f, "{error}"),
            GameError::Files(error) => write!(f, "{error}"),
            GameError::Build(error) => write!(f, "{error}"),
            GameError::Module(error) => write!(f, "{error:?}"),
            GameError::Scripts(error) => write!(f, "{error}"),
            GameError::NoStart => f.write_str("the project has no start scene"),
        }
    }
}

impl std::error::Error for GameError {}

/// The files of a project and what they say.
pub struct Game {
    files: BTreeMap<String, Vec<u8>>,
    pub(crate) project: Arc<ProjectSet>,
    pub(crate) book: Arc<StoryBook>,
    scripts: Arc<LuauScripts>,
}

impl fmt::Debug for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game")
            .field("files", &self.files.len())
            .finish_non_exhaustive()
    }
}

fn manifest(name: &str, kind: ModuleKind) -> Result<ModuleManifest, GameError> {
    let bad = |_| GameError::Module(RegisterErrorKind::Namespace(name.to_owned()));
    Ok(ModuleManifest {
        id: name.parse().map_err(bad)?,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        depends: Vec::new(),
        kind,
    })
}

impl Game {
    /// Reads a project folder.
    pub fn open(folder: &Path) -> Result<Self, GameError> {
        let mut vfs = Vfs::new();
        let storage = DirStorage::open(folder).map_err(GameError::Folder)?;
        vfs.push("project", LayerSource::Dir(Box::new(storage)));
        let mut files = BTreeMap::new();
        for file in vfs.files().map_err(GameError::Files)? {
            let path = file.path.as_str();
            // Pictures and sounds have no part in the story.
            if kind_of_path(path).is_some() || is_script(path) {
                let bytes = vfs.read(&file.path, MAX_LEN).map_err(GameError::Files)?;
                files.insert(path.to_owned(), bytes);
            }
        }
        Self::new(files)
    }

    /// Reads a project from the content of its files by path.
    pub fn new(files: BTreeMap<String, Vec<u8>>) -> Result<Self, GameError> {
        let all = files.iter().map(|(path, bytes)| (&**path, &**bytes));
        let project = Arc::new(ProjectSet::load(all.filter(|(path, _)| !is_script(path))));
        let scripts = Arc::new(scripts(&files)?);
        // The engine is started once to learn which components exist.
        let saves = Arc::new(MemoryStorage::default());
        let runtime = start(&project, &scripts, saves, Ignore)?;
        let schemas = &runtime.assembly().schemas;
        let book = Arc::new(StoryBook::new(&project, schemas));
        if book.start().is_none() {
            return Err(GameError::NoStart);
        }
        Ok(Self {
            files,
            project,
            book,
            scripts,
        })
    }

    /// The same project after the author deleted a scene.
    pub(crate) fn without(&self, scene: Id) -> Result<Self, GameError> {
        let mut files = self.files.clone();
        if let Some(path) = self.project.path_of(scene) {
            files.remove(path);
        }
        Self::new(files)
    }

    /// The engine with this project, not started yet.
    pub(crate) fn start(
        &self,
        saves: Arc<dyn Storage>,
        sink: impl EventSink,
    ) -> Result<Runtime, GameError> {
        start(&self.project, &self.scripts, saves, sink)
    }

    /// Runs the scripts of the project for a story outside of the engine.
    pub(crate) fn scripts(&self) -> Arc<dyn StoryScripts> {
        self.scripts.clone()
    }

    /// The title of a scene.
    pub(crate) fn title(&self, scene: Id) -> &str {
        let found = self.book.scene(scene);
        found.map_or("?", |scene| scene.doc().title.as_str())
    }
}

struct Ignore;

impl EventSink for Ignore {
    fn accept(&mut self, _: &EventTypeDesc, _: &EventRecord) {}
}

fn is_script(path: &str) -> bool {
    let name = path.strip_prefix("assets/").unwrap_or("");
    name.ends_with(".luau") || name.ends_with(".lua")
}

fn scripts(files: &BTreeMap<String, Vec<u8>>) -> Result<LuauScripts, GameError> {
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
    let limits = Limits {
        time: SCRIPT_TIME,
        ..Limits::default()
    };
    LuauScripts::new(limits, load).map_err(GameError::Scripts)
}

fn start(
    project: &Arc<ProjectSet>,
    scripts: &Arc<LuauScripts>,
    saves: Arc<dyn Storage>,
    sink: impl EventSink,
) -> Result<Runtime, GameError> {
    let own = project.files().filter_map(|(_, file)| match file {
        ProjectFile::ComponentSchema(schema) => Some(schema.clone()),
        _ => None,
    });
    let own = own.collect();
    let game = manifest("game.project", ModuleKind::Project)?;
    let setup = SaveSetup {
        storage: saves,
        device: Id::new_v7(),
        secret: Vec::new(),
        clock: Box::new(Default::default),
    };
    let story = StoryModule::new(Arc::clone(project)).map_err(GameError::Module)?;
    let save = SaveModule::new(Arc::clone(project), setup).map_err(GameError::Module)?;
    RuntimeBuilder::new()
        .module(ScriptModule::new(Arc::clone(scripts)).map_err(GameError::Module)?)
        .module(DataModule::new(game, own, Vec::new()))
        .module(story)
        .module(save)
        .sink(sink)
        .build()
        .map_err(GameError::Build)
}
