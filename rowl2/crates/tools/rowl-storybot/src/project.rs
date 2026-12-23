use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use rowl_module::{
    EventRecord, EventSink, EventTypeDesc, Module, ModuleKind, ModuleManifest, RegisterErrorKind,
    Registrar,
};
use rowl_platform::{DirStorage, FileError, MemoryStorage, Storage};
use rowl_runtime::{BuildError, DataModule, Runtime, RuntimeBuilder};
use rowl_save::{SaveModule, SaveSetup};
use rowl_schema::{ProjectFile, ProjectSet, Value, kind_of_path};
use rowl_story::{ConditionScripts, StoryBook, StoryModule};
use rowl_util::Id;
use rowl_vfs::{LayerSource, Vfs, VfsError};

/// No project file comes near this.
const MAX_LEN: u64 = 64 << 20;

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
}

impl fmt::Debug for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game")
            .field("files", &self.files.len())
            .finish_non_exhaustive()
    }
}

/// Conditions only scripts can compute: the bot follows both ways as far as it can and takes
/// them as true.
pub(crate) struct Assume;

impl ConditionScripts for Assume {
    fn holds(&self, _: &str, _: &dyn Fn(&str) -> Option<Value>) -> Result<bool, String> {
        Ok(true)
    }
}

struct AssumeModule(ModuleManifest);

impl Module for AssumeModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.0
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        registrar.service::<dyn ConditionScripts>(Arc::new(Assume))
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
            if kind_of_path(path).is_some() {
                let bytes = vfs.read(&file.path, MAX_LEN).map_err(GameError::Files)?;
                files.insert(path.to_owned(), bytes);
            }
        }
        Self::new(files)
    }

    /// Reads a project from the content of its files by path.
    pub fn new(files: BTreeMap<String, Vec<u8>>) -> Result<Self, GameError> {
        let all = files.iter().map(|(path, bytes)| (&**path, &**bytes));
        let project = Arc::new(ProjectSet::load(all));
        // The engine is started once to learn which components exist.
        let runtime = start(&project, Arc::new(MemoryStorage::default()), Ignore)?;
        let schemas = &runtime.assembly().schemas;
        let book = Arc::new(StoryBook::new(&project, schemas));
        if book.start().is_none() {
            return Err(GameError::NoStart);
        }
        Ok(Self {
            files,
            project,
            book,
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
        start(&self.project, saves, sink)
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

fn start(
    project: &Arc<ProjectSet>,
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
        .module(AssumeModule(manifest("rowl.bot", ModuleKind::Builtin)?))
        .module(DataModule::new(game, own, Vec::new()))
        .module(story)
        .module(save)
        .sink(sink)
        .build()
        .map_err(GameError::Build)
}
