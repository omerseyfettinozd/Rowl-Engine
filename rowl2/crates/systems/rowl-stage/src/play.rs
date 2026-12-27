use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rowl_anim::{AnimModule, Motions};
use rowl_audio::{
    AudioModule, Filter, Mouth, Music, Playhead, Read as Open, Silence, Sound, Speaker,
};
use rowl_game::{Files, Game, GameError, Shelf};
use rowl_l10n::{Catalog, Languages};
use rowl_module::{EventRecord, EventSink, EventTypeDesc};
use rowl_platform::{AchievementSink, MemoryStorage, Storage};
use rowl_render::{RenderModule, SceneView};
use rowl_runtime::{Runtime, RuntimeBuilder, TelemetryEvents};
use rowl_save::{
    NowPlaying, PlayerSettings, ReadLines, Replay, SaveFiles, SaveSetup, SeenImages, Slot, Unlocked,
};
use rowl_schema::{ProjectSet, SchemaRegistry, Value};
use rowl_script::Limits;
use rowl_story::{ExtraKind, Extras, Goals, Shown, Story, start_scene};
use rowl_util::Id;

use crate::cast::images_of;
use crate::extras;
use crate::fonts::Fonts;
use crate::panel::{Read, fields};
use crate::settings::{Settings, volumes};
use crate::talk::component;

/// The slot that is written when the player leaves.
pub(crate) const AUTO: &str = "auto";
/// The slot of the quick save.
pub(crate) const QUICK: &str = "quick";
/// Before the id of a save in the name of its picture.
pub(crate) const PICTURE: &str = "save:";

/// What a player needs to know to start a game.
pub struct Setup {
    /// The files of the project.
    pub files: Files,
    /// Where the saves of this game go.
    pub saves: Arc<dyn Storage>,
    /// The mods of the player; without them the game has those that `files` have.
    pub mods: Option<Arc<Shelf>>,
    /// The store the game came from, if it keeps achievements.
    pub store: Option<Arc<dyn AchievementSink>>,
    /// This computer, for saves that come from several.
    pub device: Id,
    /// The scene to begin with; `None` for the first one of the game.
    pub scene: Option<Id>,
    /// The languages the device is set to, the best first. A player who chose one has that.
    pub languages: Vec<String>,
    /// Makes who plays the sounds, out of what reads their files.
    pub speaker: Box<dyn FnOnce(Open) -> Box<dyn Speaker>>,
}

/// Where an author begins to play.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    /// `None` for the first scene of the game.
    pub scene: Option<Id>,
    /// The line of the scene to begin with, or the component that asks.
    pub line: Option<Id>,
    /// What variables have instead of their defaults, by name.
    pub values: BTreeMap<String, Value>,
    /// The player only looks at it again: nothing is noted, and what runs now goes on after
    /// [`Play::leave_replay`].
    pub replay: bool,
}

/// The sound of a letter that appears.
#[derive(Clone, Debug, PartialEq)]
pub struct Blip {
    /// Such as `asset:audio/tick.ogg`.
    pub asset: String,
    /// How loud, from 0 to 1.
    pub gain: f32,
    /// Twice as high with 2.
    pub pitch: f32,
}

/// A running game, without anything to see it with.
pub struct Play {
    languages: Languages,
    /// What the device would like.
    wanted: Vec<String>,
    catalog: Catalog,
    files: Files,
    shelf: Option<Arc<Shelf>>,
    runtime: Runtime,
    title: String,
    size: [u32; 2],
    project: Arc<ProjectSet>,
    fonts: Fonts,
    lines: Arc<AtomicU64>,
    /// How often the player was asked something.
    menus: Arc<AtomicU64>,
    /// How many saves were loaded.
    loads: Arc<AtomicU64>,
    /// How often a scene began, and how often one was gone back to or loaded.
    scenes: Arc<[AtomicU64; 2]>,
    /// The slot that was written last.
    written: Arc<Mutex<Option<String>>>,
    /// The achievements that the player was not told of yet.
    unlocked: Arc<Mutex<Vec<Id>>>,
    goals: Goals,
    extras: Extras,
    /// What was seen or heard and not noted when it was looked at last.
    met: BTreeSet<String>,
    /// Those that were reached and not noted when they were looked at last.
    reached: Vec<Id>,
    /// The chapter that is seen again.
    replayed: Option<Id>,
    problems: Problems,
    known: bool,
    /// How large the letters have to be to be read on this device, see [`Settings::text_scale`].
    letters: f32,
}

impl fmt::Debug for Play {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Play")
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

/// Counts lines and tells the author what goes wrong.
struct Listener {
    lines: Arc<AtomicU64>,
    menus: Arc<AtomicU64>,
    loads: Arc<AtomicU64>,
    scenes: Arc<[AtomicU64; 2]>,
    /// The slot that was written last.
    saves: Arc<Mutex<Option<String>>>,
    unlocked: Arc<Mutex<Vec<Id>>>,
    problems: Problems,
}

type Problems = Arc<Mutex<VecDeque<String>>>;

/// How many problems are kept.
const MOST_PROBLEMS: usize = 100;

impl EventSink for Listener {
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord) {
        let text = |name| match event.data.get(name) {
            Some(Value::Text(text)) => text.as_str(),
            _ => "",
        };
        match desc.name.as_str() {
            "rowl.engine.error" | "rowl.story.problem" | "rowl.save.failed" => {
                let problem = format!("{}: {}", text("code"), text("message"));
                tracing::warn!("{problem}");
                let mut problems = locked(&self.problems);
                if problems.len() == MOST_PROBLEMS {
                    problems.pop_front();
                }
                problems.push_back(problem);
            }
            "rowl.story.line_shown" => {
                self.lines.fetch_add(1, Ordering::Relaxed);
            }
            "rowl.story.menu_shown" => {
                self.menus.fetch_add(1, Ordering::Relaxed);
            }
            "rowl.scene.enter" => {
                self.scenes[0].fetch_add(1, Ordering::Relaxed);
            }
            "rowl.scene.resume" => {
                self.scenes[1].fetch_add(1, Ordering::Relaxed);
            }
            "rowl.save.written" => {
                *locked(&self.saves) = Some(text("slot").to_owned());
            }
            "rowl.extra.unlocked" if text("kind") == "achievement" => {
                locked(&self.unlocked).extend(text("id").parse::<Id>().ok());
            }
            "rowl.save.loaded" => {
                self.loads.fetch_add(1, Ordering::Relaxed);
                let (gone, changed) = (text("gone_mods"), text("changed_mods"));
                if !(gone.is_empty() && changed.is_empty()) {
                    tracing::warn!("the save had other mods; gone: {gone}; changed: {changed}");
                }
            }
            "rowl.audio.speakers" if event.data.get("late") == Some(&Value::Bool(true)) => {
                let late = match event.data.get("latency_ms") {
                    Some(Value::Float(late)) => *late,
                    _ => 0.0,
                };
                tracing::warn!("sounds are heard {late:.0} ms late; wired speakers are faster");
            }
            "rowl.script.print" => tracing::info!("script: {}", text("text")),
            _ => {}
        }
    }
}

fn locked<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn since_1970() -> Duration {
    // A clock before 1970 is wrong anyway.
    let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH);
    now.unwrap_or_default()
}

/// The engine with all that a game can use, and the size of its picture.
fn engine(
    game: &Game,
    files: &Files,
    saves: SaveSetup,
    speaker: Box<dyn FnOnce(Open) -> Box<dyn Speaker>>,
) -> Result<(RuntimeBuilder, [u32; 2]), GameError> {
    let info = game.project().project();
    let size = info.map_or([1920, 1080], |info| info.resolution);
    let render = RenderModule::new(size).map_err(GameError::Module)?;
    let sounds = files.clone();
    let read = move |name: &str| sounds.open_asset(name).map_err(|error| error.to_string());
    let audio = AudioModule::new(speaker(Box::new(read))).map_err(GameError::Module)?;
    let anim = AnimModule::new().map_err(GameError::Module)?;
    let builder = game.runtime(saves)?.module(render).module(anim);
    Ok((builder.module(audio), size))
}

/// Every component type that objects of a project can have, those of the project among them.
pub fn component_types(
    story: &BTreeMap<String, Vec<u8>>,
    files: &Files,
) -> Result<Arc<SchemaRegistry>, GameError> {
    let game = Game::new(story, files.mods(), Limits::default())?;
    let saves = SaveSetup {
        storage: Arc::new(MemoryStorage::default()),
        store: None,
        device: Id::new_v7(),
        secret: Vec::new(),
        clock: Box::new(since_1970),
    };
    let (builder, _) = engine(&game, files, saves, Box::new(|_| Box::new(Silence)))?;
    let runtime = builder.build().map_err(GameError::Build)?;
    Ok(Arc::clone(&runtime.assembly().schemas))
}

impl Play {
    /// Reads the project and starts the game.
    pub fn start(setup: Setup) -> Result<Self, GameError> {
        let story = setup.files.story()?;
        Self::with_story(&story, setup)
    }

    /// Opens a game without starting its story, for a title. [`Play::begin`] starts it.
    pub fn open(setup: Setup) -> Result<Self, GameError> {
        let play = Self::ready(&setup.files.story()?, setup)?;
        let start = play
            .story()
            .and_then(|story| start_scene(story.book(), &BTreeMap::new()));
        start.map(|_| play).ok_or(GameError::NoStart)
    }

    /// Starts a game whose story is not the one in its files; `story` has what [`Files::story`]
    /// would give. The files only serve pictures and sounds.
    pub fn with_story(story: &BTreeMap<String, Vec<u8>>, setup: Setup) -> Result<Self, GameError> {
        let scene = setup.scene;
        let mut play = Self::ready(story, setup)?;
        play.begin(scene);
        match play.playing() {
            true => Ok(play),
            false => Err(GameError::NoStart),
        }
    }

    /// The same without starting the story.
    pub fn with_story_at_rest(
        story: &BTreeMap<String, Vec<u8>>,
        setup: Setup,
    ) -> Result<Self, GameError> {
        Self::ready(story, setup)
    }

    /// Starts the story, or starts it again.
    pub fn begin(&mut self, scene: Option<Id>) {
        self.begin_at(Start {
            scene,
            ..Start::default()
        });
    }

    /// The same at any place and with other values.
    pub fn begin_at(&mut self, start: Start) {
        let id = |name, id: Option<Id>| Some((name, Value::Text(id?.to_string())));
        let place = [id("scene", start.scene), id("line", start.line)];
        let values = ("values", Value::Map(start.values));
        self.emit(
            "rowl.story.start",
            place
                .into_iter()
                .flatten()
                .chain([values, ("replay", Value::Bool(start.replay))]),
        );
        self.forget_met();
        self.step(0.0);
    }

    /// Begins at an end or a chapter that is open for the player. Tells whether it is.
    pub(crate) fn begin_extra(&mut self, id: Id, replay: bool) -> bool {
        let Some(scene) = self.extras.get(id).and_then(|own| own.scene) else {
            return false;
        };
        let mut chapters = self.extras.chapters().iter();
        let chapter = chapters.find(|own| own.id == id);
        let mut endings = self.extras.endings().iter();
        // An end is no place to begin a game.
        let allowed = chapter.is_some() || replay && endings.any(|own| own.id == id && own.replay);
        if !allowed || !extras::is_open(self, id) {
            return false;
        }
        let values = chapter.iter().flat_map(|own| &own.values);
        let story = self.story();
        let values = values.filter_map(|own| {
            let mut variables = story?.book().variables().iter();
            let variable = variables.find(|variable| Some(variable.id) == own.var)?;
            Some((variable.name.clone(), own.value.clone()))
        });
        let values = values.collect();
        // Its first scene may lie in another chapter, which is the one to be left then.
        let here = story.and_then(|story| story.book().scene(scene));
        let chapter = chapter.and(here).map(|here| here.chapter);
        if !replay {
            // The game that runs is not lost.
            self.save_for_later(None);
        }
        self.begin_at(Start {
            scene: Some(scene),
            line: None,
            values,
            replay,
        });
        self.replayed = chapter.filter(|_| replay);
        true
    }

    /// Whether the player sees a part of the story again.
    pub fn replays(&self) -> bool {
        self.replay().on
    }

    fn replay(&self) -> Replay {
        let replay = self.runtime.assembly().resources.get::<Replay>();
        replay.copied().unwrap_or_default()
    }

    /// The screen that lists what is seen again.
    pub(crate) fn replay_list(&self) -> &'static str {
        match self.replayed {
            Some(_) => "chapters",
            None => "endings",
        }
    }

    /// Whether the story went on into another chapter than the one that is seen again.
    pub(crate) fn left_replay(&self) -> bool {
        let here = self.story().and_then(Story::scene);
        let left = self.replayed.zip(here);
        self.replays() && left.is_some_and(|(own, here)| here.chapter != own)
    }

    /// The end of what the player sees again. Tells whether a game waited, which goes on now.
    pub fn leave_replay(&mut self) -> bool {
        if !self.replays() {
            return false;
        }
        self.replayed = None;
        self.send("rowl.save.leave", None);
        self.forget_met();
        self.step(0.0);
        !self.replays()
    }

    /// Gives a variable of the story another value. `false` when there is none with this name or
    /// the value does not fit.
    pub fn set_variable(&mut self, name: &str, value: &Value) -> bool {
        let story = self.runtime.resource_mut::<Story>();
        story.is_some_and(|story| story.set_variable(name, value))
    }

    /// Whether the story has started.
    pub fn playing(&self) -> bool {
        self.story().is_some_and(|story| story.scene().is_some())
    }

    fn ready(story: &BTreeMap<String, Vec<u8>>, setup: Setup) -> Result<Self, GameError> {
        let files = match &setup.mods {
            Some(shelf) => shelf.apply(&setup.files)?,
            None => setup.files,
        };
        let game = Game::new(story, files.mods(), Limits::default())?;
        let lines = Arc::default();
        let menus = Arc::default();
        let loads = Arc::default();
        let scenes = Arc::default();
        let written = Arc::default();
        let unlocked = Arc::default();
        let problems = files.mods().problems();
        for problem in &problems {
            tracing::warn!("{problem}");
        }
        let problems: Problems = Arc::new(Mutex::new(problems.into()));
        let listener = Listener {
            lines: Arc::clone(&lines),
            menus: Arc::clone(&menus),
            loads: Arc::clone(&loads),
            scenes: Arc::clone(&scenes),
            saves: Arc::clone(&written),
            unlocked: Arc::clone(&unlocked),
            problems: Arc::clone(&problems),
        };
        let saves = SaveSetup {
            storage: setup.saves,
            store: setup.store,
            device: setup.device,
            secret: Vec::new(),
            clock: Box::new(since_1970),
        };
        let (builder, size) = engine(&game, &files, saves, setup.speaker)?;
        let languages = crate::words::languages(game.project());
        let mut play = Self {
            catalog: Catalog::default(),
            languages,
            wanted: setup.languages,
            fonts: Fonts::default(),
            files,
            shelf: setup.mods,
            runtime: builder
                .sink(listener)
                .sink(TelemetryEvents)
                .build()
                .map_err(GameError::Build)?,
            title: String::new(),
            size,
            project: Arc::clone(game.project()),
            lines,
            menus,
            loads,
            scenes,
            written,
            unlocked,
            goals: Goals::default(),
            extras: Extras::default(),
            met: BTreeSet::new(),
            reached: Vec::new(),
            replayed: None,
            problems,
            known: false,
            letters: 1.0,
        };
        if let Some(story) = play.story() {
            let extras = Extras::new(&play.project, story.book());
            play.goals = Goals::new(&play.project, story.book());
            play.extras = extras;
        }
        // The settings of the player are read before anything is heard.
        play.step(0.0);
        play.set_volumes(&BTreeMap::new());
        play.speak();
        Ok(play)
    }

    /// Takes the language that the player wants.
    fn speak(&mut self) {
        let chosen = match self.setting("language") {
            Some(Value::Text(chosen)) => Some(chosen.as_str()),
            _ => None,
        };
        let wanted = chosen
            .into_iter()
            .chain(self.wanted.iter().map(String::as_str));
        self.catalog = self.languages.catalog(self.languages.best(wanted));
        let spoken = rowl_l10n::parts(self.catalog.language());
        self.files.speak(spoken.map(str::to_owned).collect());
        let info = self.project.project();
        self.fonts = Fonts::read(&self.files, info.and_then(|info| info.font.clone()));
        self.title = info.map_or_else(String::new, |info| {
            let title = self.catalog.text(Some(info.id), &info.name, &|_| None);
            title.into_owned()
        });
    }

    /// The languages of the game.
    pub fn languages(&self) -> &Languages {
        &self.languages
    }

    /// The texts in the language of the player.
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// The text of something with an id, in the language of the player.
    pub(crate) fn told(&self, id: Option<Id>, own: &str) -> String {
        let text = self.catalog.text(id, own, &|name| self.variable(name));
        text.into_owned()
    }

    /// Lets a letter be heard. The story does not go on.
    pub fn blip(&mut self, blip: Blip) {
        let data = [
            ("asset", Value::Text(blip.asset)),
            ("channel", Value::Text("voice".to_owned())),
            ("gain", Value::Float(blip.gain.into())),
            ("pitch", Value::Float(blip.pitch.into())),
            // One takes the place of the other.
            ("slot", Value::Int(1)),
        ];
        self.emit("rowl.audio.play", data);
        self.step(0.0);
    }

    /// Lets a sound of the screens be heard once.
    pub(crate) fn sound(&mut self, asset: String) {
        let data = [
            ("asset", Value::Text(asset)),
            ("channel", Value::Text("ui".to_owned())),
        ];
        self.emit("rowl.audio.play", data);
        self.step(0.0);
    }

    /// Lets a line that was said be heard again, instead of any other; `None` ends it.
    pub(crate) fn say_again(&mut self, asset: Option<String>) {
        let channel = || ("channel", Value::Text("voice".to_owned()));
        self.emit("rowl.audio.stop", [channel()]);
        if let Some(asset) = asset {
            let data = [("asset", Value::Text(asset)), channel()];
            self.emit("rowl.audio.play", data);
        }
        self.step(0.0);
    }

    /// Nothing is heard, and the music waits, as long as `rest` was asked for last; for when the
    /// game cannot be seen.
    pub fn rest(&mut self, rest: bool) {
        if let Some(mouth) = self.runtime.resource_mut::<Mouth>() {
            mouth.rest(rest);
        }
    }

    /// Lets the sound of a video be heard; see [`Mouth::accompany`].
    pub(crate) fn accompany(&mut self, slot: u32, sound: Option<Sound>) {
        if let Some(mouth) = self.runtime.resource_mut::<Mouth>() {
            mouth.accompany(slot, sound);
        }
    }

    /// Whether nothing can be heard because the device has no speakers now.
    pub fn silent(&self) -> bool {
        let mouth = self.runtime.assembly().resources.get();
        mouth.is_some_and(Mouth::silent)
    }

    /// Whether the line is still being spoken.
    pub fn speaks(&self) -> bool {
        let mouth = self.runtime.assembly().resources.get();
        mouth.is_some_and(Mouth::speaks)
    }

    fn set_values(&self) -> Option<&BTreeMap<String, Value>> {
        let settings = self.runtime.assembly().resources.get::<PlayerSettings>();
        settings.map(|settings| &settings.0)
    }

    /// What the player has set, and what the author has set for those who did not.
    pub fn settings(&self) -> Settings {
        Settings::of(&self.all_settings())
    }

    /// A setting as it was set, one of the game's own among them.
    pub fn setting(&self, name: &str) -> Option<&Value> {
        let own = self.set_values().and_then(|set| set.get(name));
        own.or_else(|| self.project.project()?.settings.get(name))
    }

    /// Whether the player has set this.
    pub(crate) fn is_set(&self, name: &str) -> bool {
        self.set_values().is_some_and(|set| set.contains_key(name))
    }

    /// Everything that was set, by name.
    pub(crate) fn all_settings(&self) -> BTreeMap<String, Value> {
        let info = self.project.project();
        let mut all = info.map_or_else(BTreeMap::new, |info| info.settings.clone());
        for (name, value) in self.set_values().into_iter().flatten() {
            all.insert(name.clone(), value.clone());
        }
        if self.letters != 1.0 {
            let usual = || Value::Float(self.letters.into());
            all.entry("text_scale".to_owned()).or_insert_with(usual);
        }
        all
    }

    /// The device has a picture whose shorter side is so many points, or is not held in a hand.
    /// Whether that makes other letters.
    pub(crate) fn seen_at(&mut self, side: Option<f32>) -> bool {
        // As large as on a small tablet. In steps, so that a window that moves a bit changes nothing.
        let scale = side.map_or(1.0, |side| 600.0 / side.max(1.0));
        let letters = ((scale * 20.0).round() / 20.0).clamp(1.0, 1.75);
        std::mem::replace(&mut self.letters, letters) != letters
    }

    /// Changes a setting, see [`Settings`]; `None` makes it as usual. `volume` is for everything
    /// that is heard, `volume_music`, `volume_sound`, `volume_voice`, `volume_ambience` and
    /// `volume_ui` for some of it, each from 0 to 1. `language` is one of [`Play::languages`]. A
    /// game may use other names for its own.
    pub fn set(&mut self, name: &str, value: Option<Value>) {
        let before = self.all_settings();
        let data = [
            ("name", Value::Text(name.to_owned())),
            ("value", value.unwrap_or(Value::Null)),
        ];
        self.emit("rowl.save.setting", data);
        self.step(0.0);
        self.set_volumes(&before);
        self.step(0.0);
        if name == "language" {
            self.speak();
        }
    }

    /// Orders the volumes that are not as they were.
    fn set_volumes(&mut self, before: &BTreeMap<String, Value>) {
        let now = self.all_settings();
        let duck = Settings::of(&now).duck;
        if duck != Settings::of(before).duck {
            let data = [("to", duck.to), ("down", duck.down), ("up", duck.up)];
            let data = data.map(|(name, value)| (name, Value::Float(value.into())));
            self.emit("rowl.audio.duck", data);
        }
        for (new, old) in volumes(&now).zip(volumes(before)) {
            if new != old {
                let (channel, value) = new;
                let data = [
                    ("channel", Value::Text(channel.to_owned())),
                    ("value", Value::Float(value.into())),
                ];
                self.emit("rowl.audio.volume", data);
            }
        }
    }

    /// The name of the game.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The size of its picture.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Lets time go on.
    pub fn step(&mut self, seconds: f64) {
        let before = self.lines();
        if let Err(error) = self.runtime.frame(seconds) {
            tracing::error!("the game had to stop: {}", error.message);
        }
        if self.lines() != before {
            // The line itself is noted only in the next frame.
            let read = self.runtime.assembly().resources.get::<ReadLines>();
            let line = self.story().and_then(Story::line).and_then(|line| line.id);
            self.known = read
                .zip(line)
                .is_some_and(|(read, id)| read.0.contains(&id));
        }
        // Achievements are noted only in the next frame as well, which may be a long time from now.
        let unlocked = self.unlocked();
        let story = self.story().filter(|story| story.scene().is_some());
        let reached = story
            .into_iter()
            .flat_map(|story| self.goals.reached(story));
        let new = reached.map(|own| own.id);
        // The gallery and the music room as well.
        let new = new.chain(
            self.story()
                .filter(|story| story.scene().is_some())
                .into_iter()
                .flat_map(|story| self.extras.reached(story))
                .map(|own| own.id),
        );
        let new: Vec<Id> = new.filter(|id| !unlocked.contains_key(id)).collect();
        // With a save that somebody changed they are never noted; once is enough to find out.
        let mut is_new = !new.is_empty() && new != self.reached;
        self.reached = new;
        let met = self.newly_met();
        if !met.is_empty() && met != self.met {
            is_new = true;
            for asset in &met {
                self.emit("rowl.extra.met", [("asset", Value::Text(asset.clone()))]);
            }
        }
        self.met = met;
        if is_new && let Err(error) = self.runtime.frame(0.0) {
            tracing::error!("the game had to stop: {}", error.message);
        }
    }

    /// With another story what opens nothing now may open something.
    fn forget_met(&mut self) {
        self.reached.clear();
        self.met.clear();
    }

    /// What can be seen and heard now, and opens something that is not open yet.
    fn newly_met(&self) -> BTreeSet<String> {
        let Some(story) = self.story() else {
            return BTreeSet::new();
        };
        let Some(scene) = story.scene().filter(|_| !self.extras.all().is_empty()) else {
            return BTreeSet::new();
        };
        let mut met: BTreeSet<&str> = self.view().map(SceneView::images).unwrap_or_default();
        let resources = &self.runtime.assembly().resources;
        let playing = resources.get::<NowPlaying>();
        let playing = playing.iter().flat_map(|playing| playing.0.values());
        met.extend(playing.map(|playing| playing.asset.as_str()));
        // A picture that somebody sends.
        met.extend(story.line().and_then(|line| {
            let (data, _) = component(scene, line.component)?;
            let line = Read(Some(data)).list("lines").get(line.index);
            Some(fields(line).text("picture")).filter(|picture| !picture.is_empty())
        }));
        let opens = |asset: &&str| {
            self.extras.met(asset).any(|own| {
                let seen = self.seen_images(own.id);
                match own.kind {
                    ExtraKind::Picture if seen.is_some() => {
                        seen.is_some_and(|seen| seen.iter().all(|seen| seen != asset))
                    }
                    _ => !self.unlocked().contains_key(&own.id),
                }
            })
        };
        met.into_iter().filter(opens).map(str::to_owned).collect()
    }

    fn send(&mut self, event: &str, data: Option<(&str, String)>) {
        self.emit(event, data.map(|(name, text)| (name, Value::Text(text))));
    }

    fn emit<'a>(&mut self, event: &str, data: impl IntoIterator<Item = (&'a str, Value)>) {
        let Some(kind) = self.runtime.assembly().event(event) else {
            return;
        };
        let data = data.into_iter();
        let data = data.map(|(name, value)| (name.to_owned(), value)).collect();
        if let Err(problems) = self.runtime.emit(kind, data) {
            tracing::error!("{event}: {}", problems.join("; "));
        }
    }

    /// The story, to look at.
    pub fn story(&self) -> Option<&Story> {
        self.runtime.assembly().resources.get()
    }

    /// The files the story is made of.
    pub fn project(&self) -> &ProjectSet {
        &self.project
    }

    /// How many lines were shown so far. A line that comes again counts again.
    pub fn lines(&self) -> u64 {
        self.lines.load(Ordering::Relaxed)
    }

    /// How often the player was asked something so far.
    pub(crate) fn menus(&self) -> u64 {
        self.menus.load(Ordering::Relaxed)
    }

    /// Whether an option can be chosen now. Without a hurry nothing is only for those who are late.
    pub fn is_open(&self, shown: Shown) -> bool {
        shown == Shown::Open || shown == Shown::Late && self.settings().choice_time.is_none()
    }

    /// The seconds that the player has to choose, as they want it.
    pub fn seconds(&self) -> Option<f32> {
        Some(self.story()?.seconds()? * self.settings().choice_time?)
    }

    /// The player was too slow; what the author wants then happens.
    pub fn be_late(&mut self) {
        let late = self.seconds().and(self.story()).and_then(Story::late);
        if let Some(option) = late {
            self.send("rowl.story.choose", Some(("option", option.to_string())));
        }
    }

    /// Whether the player had read the line before it was shown this time, in any save.
    pub fn known(&self) -> bool {
        self.known
    }

    /// What went wrong last in the story, its scripts and its saves, for the author.
    pub fn problems(&self) -> Vec<String> {
        locked(&self.problems).iter().cloned().collect()
    }

    /// The languages the device is set to, the best first.
    pub(crate) fn languages_wanted(&self) -> &[String] {
        &self.wanted
    }

    /// The mods of the player, if they can have any.
    pub fn shelf(&self) -> Option<&Arc<Shelf>> {
        self.shelf.as_ref()
    }

    /// The value of a variable of the story, as text.
    pub fn variable(&self, name: &str) -> Option<String> {
        words(self.story()?.variable(name)?)
    }

    /// On to the next line. In a menu nothing happens.
    pub fn advance(&mut self) {
        self.send("rowl.story.advance", None);
    }

    /// Takes the `number`th option that can be chosen, counted from 0.
    pub fn choose(&mut self, number: usize) {
        let option = self.story().and_then(Story::menu).and_then(|options| {
            let mut open = options.filter(|(_, shown)| self.is_open(*shown));
            open.nth(number).map(|(option, _)| option.id)
        });
        if let Some(option) = option {
            self.send("rowl.story.choose", Some(("option", option.to_string())));
        }
    }

    /// One line back.
    pub fn back(&mut self) {
        self.send("rowl.save.back", None);
    }

    /// Writes a save.
    pub fn save(&mut self, slot: &str) {
        self.send("rowl.save.write", Some(("slot", slot.to_owned())));
    }

    /// Goes on from a save.
    pub fn load(&mut self, slot: &str) {
        self.send("rowl.save.load", Some(("slot", slot.to_owned())));
    }

    /// Goes on from a save at once. Tells whether it could be read; if not, nothing changed.
    pub fn resume(&mut self, slot: &str) -> bool {
        let before = self.loads.load(Ordering::Relaxed);
        self.load(slot);
        self.forget_met();
        self.step(0.0);
        self.loads.load(Ordering::Relaxed) != before
    }

    /// Writes a save at once, with a small picture for it. Tells whether that worked.
    pub fn save_now(&mut self, slot: &str, picture: Option<&[u8]>) -> bool {
        *locked(&self.written) = None;
        self.save(slot);
        self.step(0.0);
        if locked(&self.written).as_deref() != Some(slot) {
            return false;
        }
        let files = self.save_files();
        if let Some((files, picture)) = files.zip(picture)
            && let Err(error) = files.add_picture(slot, picture)
        {
            tracing::warn!("the save has no picture: {error}");
        }
        true
    }

    /// Throws a save away. Tells whether that worked.
    pub fn delete(&mut self, slot: &str) -> bool {
        let done = self.save_files().map(|files| files.remove(slot));
        if let Some(Err(error)) = &done {
            tracing::warn!("{slot}: {error}");
        }
        matches!(done, Some(Ok(())))
    }

    fn save_files(&self) -> Option<Arc<SaveFiles>> {
        self.runtime.assembly().services.get::<SaveFiles>()
    }

    /// Reads the file of an image, for several threads: one of the game, or `save:` and the id
    /// of a save for its picture.
    pub fn images(&self) -> impl Fn(&str) -> Result<Vec<u8>, String> + Sync {
        let (files, saves) = (self.files.clone(), self.save_files());
        move |name| {
            let Some(save) = name.strip_prefix(PICTURE) else {
                return files.asset(name).map_err(|error| error.to_string());
            };
            let found = saves.as_ref().zip(save.parse().ok());
            let (saves, save) = found.ok_or("there is no such save")?;
            saves.picture(save).map_err(|error| error.to_string())
        }
    }

    /// The saves of this game, the newest first. Those that cannot be read come last.
    pub fn saves(&self) -> Vec<Slot> {
        let Some(Ok(mut slots)) = self.save_files().map(|files| files.list()) else {
            return Vec::new();
        };
        // The times have one form, so that they are in order as texts.
        let time = |slot: &Slot| {
            let content = slot.content.as_ref().ok()?;
            Some((content.saved_at.clone(), content.save_id))
        };
        slots.sort_by_key(|slot| Reverse(time(slot)));
        slots
    }

    /// Goes on from the newest save that can be loaded. Tells whether there was one.
    pub fn resume_newest(&mut self) -> bool {
        let slots = self.saves().into_iter();
        let good = slots.filter(|slot| slot.content.is_ok());
        let names: Vec<_> = good.map(|slot| slot.name).collect();
        names.iter().any(|name| self.resume(name))
    }

    /// Saves for the player who leaves without having done so.
    pub fn save_for_later(&mut self, picture: Option<&[u8]>) {
        let replay = self.replay();
        if replay.waits {
            // Of the game that waits there is no picture.
            self.save_now(AUTO, None);
        } else if !replay.on && self.playing() && !self.story().is_none_or(Story::is_over) {
            self.save_now(AUTO, picture);
        }
        self.flush();
    }

    /// The achievements of the game.
    pub fn goals(&self) -> &Goals {
        &self.goals
    }

    /// The gallery and the music room of the game.
    pub fn extras(&self) -> &Extras {
        &self.extras
    }

    /// The images that the player has seen of an entry of the gallery, if they open one by one.
    pub(crate) fn seen_images(&self, id: Id) -> Option<&[String]> {
        let seen = self.runtime.assembly().resources.get::<SeenImages>()?;
        seen.0.get(&id).map(Vec::as_slice)
    }

    /// Plays music that does not belong to the story, whose own waits until there is `None`.
    pub(crate) fn listen(&mut self, asset: Option<String>) {
        // Where its own music is now is noted in a frame.
        self.step(0.0);
        let waits = self.runtime.assembly().resources.get::<NowPlaying>();
        let waits = waits.cloned().unwrap_or_default();
        let music = asset.map(|asset| Music {
            asset,
            from: 0.0,
            gain: 1.0,
            looped: false,
            filter: Filter::None,
        });
        if let Some(mouth) = self.runtime.resource_mut::<Mouth>() {
            mouth.listen(music, &waits);
        }
    }

    /// Where the music of [`Play::listen`] is.
    pub(crate) fn heard(&self) -> Option<Playhead> {
        let mouth = self.runtime.assembly().resources.get::<Mouth>()?;
        mouth.heard()
    }

    /// Those that the player has, with the UTC time, and what is open in the gallery and the music
    /// room.
    pub fn unlocked(&self) -> &BTreeMap<Id, String> {
        static NONE: BTreeMap<Id, String> = BTreeMap::new();
        let unlocked = self.runtime.assembly().resources.get::<Unlocked>();
        unlocked.map_or(&NONE, |unlocked| &unlocked.0)
    }

    /// The ones that are new since the last call.
    pub fn take_unlocked(&mut self) -> Vec<Id> {
        std::mem::take(&mut locked(&self.unlocked))
    }

    /// Writes down what is not yet on the disk; to be called before the program may end.
    pub fn flush(&mut self) {
        self.send("rowl.save.flush", None);
        self.step(0.0);
    }

    /// What there is to see.
    pub fn view(&self) -> Option<&SceneView> {
        self.runtime.assembly().resources.get()
    }

    /// What moves in it.
    pub fn motions(&self) -> Option<&Motions> {
        self.runtime.assembly().resources.get()
    }

    /// How often a scene began, and how often one was gone back to or loaded.
    pub(crate) fn scenes(&self) -> [u64; 2] {
        [0, 1].map(|at| self.scenes[at].load(Ordering::Relaxed))
    }

    /// The images of this scene, with those that its later lines show.
    pub fn images_here(&self) -> Vec<String> {
        let scene = self.story().and_then(Story::scene);
        scene.map_or_else(Vec::new, |scene| images_of(&self.project, scene))
    }

    /// The images of the scenes that may come next, to have them ready.
    pub fn images_ahead(&self) -> BTreeSet<String> {
        let mut images = BTreeSet::new();
        let Some(story) = self.story() else {
            return images;
        };
        let mut seen = BTreeSet::new();
        let mut open: Vec<_> = story.scene().into_iter().collect();
        while let Some(from) = open.pop() {
            let options = from.choice.iter().flat_map(|choice| &choice.options);
            let chosen = options.filter_map(|option| option.to);
            for to in chosen.chain(from.exits.iter().map(|exit| exit.to)) {
                let Some(scene) = story.book().scene(to).filter(|_| seen.insert(to)) else {
                    continue;
                };
                // The story goes right through scenes that show nothing.
                if !scene.shows {
                    open.push(scene);
                }
                images.extend(images_of(&self.project, scene));
            }
        }
        images
    }

    /// The fonts that the game brings.
    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    /// The files of the game.
    pub fn files(&self) -> &Files {
        &self.files
    }
}

/// A value as a player reads it.
pub(crate) fn words(value: &Value) -> Option<String> {
    Some(match value {
        Value::Text(text) => text.clone(),
        Value::Int(number) => number.to_string(),
        Value::UInt(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Bool(yes) => yes.to_string(),
        Value::Null | Value::List(_) | Value::Map(_) => return None,
    })
}
