use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rowl_game::Files;
pub use rowl_game::{GameError, Mods};
use rowl_module::{EventRecord, EventSink, EventTypeDesc};
use rowl_platform::{MemoryStorage, Storage};
use rowl_runtime::Runtime;
use rowl_save::SaveSetup;
use rowl_schema::ProjectSet;
use rowl_script::Limits;
use rowl_story::{StoryBook, StoryScripts};
use rowl_util::Id;

/// A computer that is busy with something else must not make the bot find problems, so a script
/// may take longer than in the game.
const SCRIPT_TIME: Duration = Duration::from_millis(100);

/// The files of a project and what they say.
pub struct Game {
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    mods: Mods,
    game: rowl_game::Game,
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

impl Game {
    /// Reads a project folder, with the mods it names.
    pub fn open(folder: &Path) -> Result<Self, GameError> {
        let files = Files::open(folder)?.with_own_mods()?;
        Self::new(files.story()?, files.mods().clone())
    }

    /// Reads a project from the content of its files by path, and its mods.
    pub fn new(files: BTreeMap<String, Vec<u8>>, mods: Mods) -> Result<Self, GameError> {
        let limits = Limits {
            time: SCRIPT_TIME,
            ..Limits::default()
        };
        let game = rowl_game::Game::new(&files, &mods, limits)?;
        // The engine is started once to learn which components exist.
        let runtime = start(&game, Arc::new(MemoryStorage::default()), Ignore)?;
        let schemas = &runtime.assembly().schemas;
        let book = Arc::new(StoryBook::new(game.project(), schemas));
        if book.start().is_none() {
            return Err(GameError::NoStart);
        }
        Ok(Self {
            files,
            mods,
            project: Arc::clone(game.project()),
            book,
            game,
        })
    }

    /// The same project after the author deleted a scene, or, when it is one of a mod, after the
    /// player took all mods away.
    pub(crate) fn without(&self, scene: Id) -> Result<Self, GameError> {
        let mut files = self.files.clone();
        if let Some(path) = self.project.path_of(scene) {
            if self.project.owner_of(path).is_some() {
                return Self::new(files, Mods::default());
            }
            files.remove(path);
        }
        Self::new(files, self.mods.clone())
    }

    /// The engine with this project, not started yet.
    pub(crate) fn start(
        &self,
        saves: Arc<dyn Storage>,
        sink: impl EventSink,
    ) -> Result<Runtime, GameError> {
        start(&self.game, saves, sink)
    }

    /// Runs the scripts of the project for a story outside of the engine.
    pub(crate) fn scripts(&self) -> Arc<dyn StoryScripts> {
        self.game.scripts().clone()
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
    game: &rowl_game::Game,
    saves: Arc<dyn Storage>,
    sink: impl EventSink,
) -> Result<Runtime, GameError> {
    let setup = SaveSetup {
        storage: saves,
        store: None,
        device: Id::new_v7(),
        secret: Vec::new(),
        clock: Box::new(Default::default),
    };
    let builder = game.runtime(setup)?.sink(sink);
    builder.build().map_err(GameError::Build)
}
