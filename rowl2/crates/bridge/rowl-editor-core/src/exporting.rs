//! Makes a game that players get, while the author goes on.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use rowl_game::Files;
use rowl_pack::{
    AuthorKey, BASE, ExportError, Making, Modding, Target, app_id, export, is_mod, ready,
    version_number,
};
use rowl_platform::{DirStorage, Storage};
use rowl_schema::ProjectSet;
use rowl_stage::component_types;
use rowl_story::StoryBook;
use rowl_storybot::{Game, Limits, explore_while, play_while};
use rowl_util::Coded;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::EditError;

/// How much the bot plays; some seconds.
const MAX_FRAMES: u64 = 400_000;

/// `{"export": "start", "for": "linux", …}`
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "export", rename_all = "snake_case")]
pub enum ExportOrder {
    /// What is known before anything is made: `targets` are the systems that can be served,
    /// `app_id` and `number` what phones know the game by.
    About {
        /// The folder with the players for all systems (`rowl-pack`).
        players: PathBuf,
    },
    /// For a mod: its `game`, the files that are `changed` and `gone`, whether the `settings` of the
    /// game are, which a mod cannot do, and the `problems` that only players would have.
    Changes,
    /// Begins; another one that is still at work is stopped.
    Start(ExportStart),
    /// How it stands.
    Now,
    /// Ends it. Nothing is left of the game.
    Stop,
}

/// See [`ExportOrder::Start`].
#[derive(Clone, Debug, Deserialize)]
pub struct ExportStart {
    /// The name of a [`Target`].
    #[serde(rename = "for")]
    pub to: String,
    /// The folder with the players.
    pub players: PathBuf,
    /// The file with the secret of the author; made if it is not there.
    pub key: PathBuf,
    /// The folder where the game goes.
    pub out: PathBuf,
    /// Whether the story is played first, and nothing made if it breaks somewhere.
    #[serde(default = "yes")]
    pub checks: bool,
}

fn yes() -> bool {
    true
}

type State = Arc<Mutex<Json>>;

struct Work {
    stop: Arc<AtomicBool>,
    state: State,
    thread: JoinHandle<()>,
}

impl Work {
    fn end(self) {
        self.stop.store(true, Ordering::SeqCst);
        self.thread.join().ok();
    }
}

/// See [`ExportOrder`].
pub struct Exporting {
    folder: PathBuf,
    work: Mutex<Option<Work>>,
}

impl fmt::Debug for Exporting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exporting").finish_non_exhaustive()
    }
}

impl Drop for Exporting {
    fn drop(&mut self) {
        let work = self.work.get_mut().unwrap_or_else(PoisonError::into_inner);
        if let Some(work) = work.take() {
            work.end();
        }
    }
}

fn set(state: &State, now: Json) {
    *state.lock().unwrap_or_else(PoisonError::into_inner) = now;
}

fn failed(code: &str, text: impl fmt::Display) -> Json {
    json!({"running": false, "error": {"code": code, "text": text.to_string()}})
}

fn code(error: &ExportError) -> &'static str {
    match error {
        ExportError::Pack(rowl_pack::PackError::Picture(..)) => "picture",
        ExportError::Pack(_) | ExportError::Write(_) => "write",
        ExportError::NoProject => "project",
        ExportError::NoPlayer(_) | ExportError::BadPlayer(_) => "player",
        ExportError::OldPlayer(_) => "old_player",
        ExportError::AppId(_) => "app_id",
        ExportError::Icon(_) => "icon",
        ExportError::Page => "page",
        ExportError::TooLarge(_) => "too_large",
        ExportError::NoOlder => "no_older",
        ExportError::NoSuch(_) => "no_such",
        ExportError::Mod(_) => "mod",
        ExportError::NothingNew => "nothing_new",
        ExportError::Stopped => "stopped",
    }
}

/// What goes wrong for somebody who plays the story, in the order in which it is found.
fn mistakes(folder: &Path, goes_on: &dyn Fn() -> bool) -> Result<Vec<Json>, String> {
    let game = Game::open(folder).map_err(|error| error.to_string())?;
    let walk = explore_while(&game, Limits::default(), goes_on);
    let engine =
        play_while(&game, &walk, MAX_FRAMES, goes_on).map_err(|error| error.to_string())?;
    let report = rowl_storybot::report(&game, &walk, &engine, &[]);
    let all = report.json["problems"].as_array().cloned();
    let breaks = |one: &Json| {
        let code = one["code"].as_str().unwrap_or_default();
        // The others are worth a look, but the game goes on.
        code == "bot.engine" || code.starts_with("story.")
    };
    Ok(all.unwrap_or_default().into_iter().filter(breaks).collect())
}

fn look(folder: &Path) -> Result<Modding, EditError> {
    let project: Arc<dyn Storage> = Arc::new(DirStorage::open(folder).map_err(EditError::File)?);
    let modding = Modding::look(&project);
    let modding = modding.map_err(|error| EditError::Invalid(error.to_string()))?;
    modding.ok_or_else(|| EditError::NotFound(BASE.to_owned()))
}

/// What is wrong with a mod only when it is put over its game: there it may do less than here.
fn mistakes_of_mod(folder: &Path, modding: &Modding) -> Vec<Json> {
    let Some((with, alone)) = modding.sets() else {
        return Vec::new();
    };
    let own = modding.manifest().map_or("", |one| &one.id);
    let own = format!("mods/{own}/");
    let wrong = with.problems().iter().filter_map(|one| {
        let place = one.path().strip_prefix(&own)?;
        Some(json!({"code": one.code().as_str(), "place": place, "message": one.message()}))
    });
    let mut all: Vec<Json> = wrong.collect();
    let types = Files::open(folder).and_then(|files| {
        let story = files.story()?;
        component_types(&story, &files)
    });
    if let Ok(types) = types {
        let before = StoryBook::new(&alone, &types);
        let book = StoryBook::new(&with, &types);
        for one in book.problems() {
            if !before.problems().contains(one) {
                let message = one.error.to_string();
                all.push(json!({"code": one.error.code().as_str(), "scene": one.scene,
                    "place": book.scene(one.scene).map_or("", |scene| &scene.doc().title), "message": message}));
            }
        }
    }
    all
}

fn make(folder: &Path, start: &ExportStart, to: Target, stop: &AtomicBool, state: &State) -> Json {
    let goes_on = || !stop.load(Ordering::SeqCst);
    if start.checks {
        let found = mistakes(folder, &goes_on).map(|mut found| {
            if to == Target::Mod {
                found.splice(
                    0..0,
                    look(folder)
                        .ok()
                        .iter()
                        .flat_map(|own| mistakes_of_mod(folder, own)),
                );
            }
            found
        });
        if !goes_on() {
            return failed("stopped", "stopped");
        }
        match found {
            Ok(found) if found.is_empty() => {}
            Ok(found) => return json!({"running": false, "mistakes": found}),
            Err(error) => return failed("project", error),
        }
    }
    set(state, json!({"running": true, "step": "pack"}));
    let project: Arc<dyn Storage> = match DirStorage::open(folder) {
        Ok(project) => Arc::new(project),
        Err(error) => return failed("project", error),
    };
    if let Err(error) = ready(&project, to, &start.players) {
        return failed(code(&error), error);
    }
    let key = match AuthorKey::open(&start.key) {
        Ok(key) => key,
        Err(error) => return failed("key", error),
    };
    let told = |making: Making<'_>| {
        set(
            state,
            json!({"running": true, "step": "pictures", "what": making.path.as_str(),
                "done": making.done, "all": making.all}),
        );
    };
    match export(
        &project,
        to,
        &start.players,
        &key,
        &start.out,
        told,
        &goes_on,
    ) {
        Ok(file) => {
            let size = std::fs::metadata(&file).map_or(0, |about| about.len());
            json!({"running": false, "file": file.to_string_lossy(), "size": size})
        }
        Err(error) => failed(code(&error), error),
    }
}

impl Exporting {
    /// For the project in this folder.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            work: Mutex::default(),
        }
    }

    fn about(&self, players: &Path) -> Json {
        let is_mod = DirStorage::open(&self.folder).is_ok_and(|project| is_mod(&project));
        let targets = Target::ALL
            .into_iter()
            .filter(|to| to.is_there(players) && (*to == Target::Mod) == is_mod);
        let targets: Vec<_> = targets.map(Target::name).collect();
        const NAME: &str = "project.rowl.json";
        let bytes = std::fs::read(self.folder.join(NAME)).unwrap_or_default();
        let set = ProjectSet::load([(NAME, &*bytes)].into_iter());
        let info = set.project();
        json!({"targets": targets, "app_id": info.map(app_id),
            "number": info.map(|info| version_number(&info.version))})
    }

    fn changes(&self) -> Result<Json, EditError> {
        let own = look(&self.folder)?;
        let (name, version) = own.game();
        let changed: Vec<_> = own.changed.iter().collect();
        Ok(
            json!({"game": {"name": name, "version": version}, "changed": changed, "gone": own.gone,
            "settings": own.settings, "problems": mistakes_of_mod(&self.folder, &own)}),
        )
    }

    fn start(&self, start: ExportStart) -> Result<Json, EditError> {
        let to = Target::named(&start.to);
        let to = to.ok_or_else(|| EditError::Invalid(format!("no system is {}", start.to)))?;
        let mut work = self.work.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(before) = work.take() {
            before.end();
        }
        let step = if start.checks { "check" } else { "pack" };
        let first = json!({"running": true, "step": step});
        let state = Arc::new(Mutex::new(first.clone()));
        let stop = Arc::new(AtomicBool::new(false));
        let (folder, own, stops) = (self.folder.clone(), Arc::clone(&state), Arc::clone(&stop));
        let run = move || {
            let make = || make(&folder, &start, to, &stops, &own);
            let done = catch_unwind(AssertUnwindSafe(make));
            set(
                &own,
                done.unwrap_or_else(|_| failed("broken", "the engine broke down")),
            );
        };
        let thread = std::thread::Builder::new().name("export".to_owned());
        let thread = thread
            .spawn(run)
            .map_err(|error| EditError::Picture(error.to_string()))?;
        *work = Some(Work {
            stop,
            state,
            thread,
        });
        Ok(first)
    }

    /// Does what is wanted and tells how it stands: `running` with its `step` (`check`, `pictures`
    /// or `pack`), or the `file` and its `size`, or an `error`, or the `mistakes` of the story.
    pub fn order(&self, order: ExportOrder) -> Result<Json, EditError> {
        match order {
            ExportOrder::About { players } => return Ok(self.about(&players)),
            ExportOrder::Changes => return self.changes(),
            ExportOrder::Start(start) => return self.start(start),
            ExportOrder::Now => {}
            ExportOrder::Stop => {
                let work = self.work.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(work) = &*work {
                    work.stop.store(true, Ordering::SeqCst);
                }
            }
        }
        let work = self.work.lock().unwrap_or_else(PoisonError::into_inner);
        let state = work.as_ref().map(|work| Arc::clone(&work.state));
        drop(work);
        let state = state.map(|state| state.lock().unwrap_or_else(PoisonError::into_inner).clone());
        Ok(state.unwrap_or_else(|| json!({"running": false})))
    }
}
