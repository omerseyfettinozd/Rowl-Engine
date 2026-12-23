use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rowl_audio::{AudioModule, Mouth, Read, Silence, Speaker};
use rowl_game::{Files, Game, GameError};
use rowl_module::{EventRecord, EventSink, EventTypeDesc};
use rowl_platform::{MemoryStorage, Storage};
use rowl_render::{RenderModule, SceneView};
use rowl_runtime::{Runtime, RuntimeBuilder};
use rowl_save::{PlayerSettings, ReadLines, SaveSetup};
use rowl_schema::{ProjectSet, SchemaRegistry, Value};
use rowl_script::Limits;
use rowl_story::{Shown, Story};
use rowl_util::Id;

use crate::fonts::Fonts;
use crate::settings::{Settings, volumes};

/// What a player needs to know to start a game.
pub struct Setup {
    /// The files of the project.
    pub files: Files,
    /// Where the saves of this game go.
    pub saves: Arc<dyn Storage>,
    /// This computer, for saves that come from several.
    pub device: Id,
    /// The scene to begin with; `None` for the first one of the game.
    pub scene: Option<Id>,
    /// Makes who plays the sounds, out of what reads their files.
    pub speaker: Box<dyn FnOnce(Read) -> Box<dyn Speaker>>,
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
    files: Files,
    runtime: Runtime,
    title: String,
    size: [u32; 2],
    project: Arc<ProjectSet>,
    fonts: Fonts,
    lines: Arc<AtomicU64>,
    known: bool,
}

impl fmt::Debug for Play {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Play")
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

/// Counts lines and tells the author what goes wrong.
struct Listener(Arc<AtomicU64>);

impl EventSink for Listener {
    fn accept(&mut self, desc: &EventTypeDesc, event: &EventRecord) {
        let text = |name| match event.data.get(name) {
            Some(Value::Text(text)) => text.as_str(),
            _ => "",
        };
        match desc.name.as_str() {
            "rowl.engine.error" | "rowl.story.problem" | "rowl.save.failed" => {
                tracing::warn!("{}: {}", text("code"), text("message"));
            }
            "rowl.story.line_shown" => {
                self.0.fetch_add(1, Ordering::Relaxed);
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

fn since_1970() -> Duration {
    // A clock before 1970 is wrong anyway.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap_or_default()
}

/// The engine with all that a game can use, and the size of its picture.
fn engine(
    game: &Game,
    files: &Files,
    saves: SaveSetup,
    speaker: Box<dyn FnOnce(Read) -> Box<dyn Speaker>>,
) -> Result<(RuntimeBuilder, [u32; 2]), GameError> {
    let info = game.project().project();
    let size = info.map_or([1920, 1080], |info| info.resolution);
    let render = RenderModule::new(size).map_err(GameError::Module)?;
    let sounds = files.clone();
    let read = move |name: &str| sounds.asset(name).map_err(|error| error.to_string());
    let audio = AudioModule::new(speaker(Box::new(read))).map_err(GameError::Module)?;
    Ok((game.runtime(saves)?.module(render).module(audio), size))
}

/// Every component type that objects of a project can have, those of the project among them.
pub fn component_types(
    story: &BTreeMap<String, Vec<u8>>,
    files: &Files,
) -> Result<Arc<SchemaRegistry>, GameError> {
    let game = Game::new(story, Limits::default())?;
    let saves = SaveSetup {
        storage: Arc::new(MemoryStorage::default()),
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

    /// Starts a game whose story is not the one in its files; `story` has what [`Files::story`]
    /// would give. The files only serve pictures and sounds.
    pub fn with_story(story: &BTreeMap<String, Vec<u8>>, setup: Setup) -> Result<Self, GameError> {
        let files = setup.files;
        let game = Game::new(story, Limits::default())?;
        let lines = Arc::default();
        let listener = Listener(Arc::clone(&lines));
        let saves = SaveSetup {
            storage: setup.saves,
            device: setup.device,
            secret: Vec::new(),
            clock: Box::new(since_1970),
        };
        let (builder, size) = engine(&game, &files, saves, setup.speaker)?;
        let info = game.project().project();
        let mut play = Self {
            fonts: Fonts::read(&files, info.and_then(|info| info.font.clone())),
            files,
            runtime: builder.sink(listener).build().map_err(GameError::Build)?,
            title: info.map_or_else(String::new, |info| info.name.clone()),
            size,
            project: Arc::clone(game.project()),
            lines,
            known: false,
        };
        // The settings of the player are read before anything is heard.
        play.step(0.0);
        play.set_volumes(&BTreeMap::new());
        let scene = setup.scene.map(|scene| ("scene", scene.to_string()));
        play.send("rowl.story.start", scene);
        play.step(0.0);
        match play.story().and_then(Story::scene) {
            Some(_) => Ok(play),
            None => Err(GameError::NoStart),
        }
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

    /// Whether the line is still being spoken.
    pub fn speaks(&self) -> bool {
        let mouth = self.runtime.assembly().resources.get();
        mouth.is_some_and(Mouth::speaks)
    }

    fn set_values(&self) -> Option<&BTreeMap<String, Value>> {
        let settings = self.runtime.assembly().resources.get::<PlayerSettings>();
        settings.map(|settings| &settings.0)
    }

    /// What the player has set.
    pub fn settings(&self) -> Settings {
        self.set_values().map(Settings::of).unwrap_or_default()
    }

    /// A setting as it was set, one of the game's own among them.
    pub fn setting(&self, name: &str) -> Option<&Value> {
        self.set_values()?.get(name)
    }

    /// Changes a setting, see [`Settings`]; `None` makes it as usual. `volume` is for everything
    /// that is heard, `volume_music`, `volume_sound`, `volume_voice`, `volume_ambience` and
    /// `volume_ui` for some of it, each from 0 to 1. A game may use other names for its own.
    pub fn set(&mut self, name: &str, value: Option<Value>) {
        let before = self.set_values().cloned().unwrap_or_default();
        let data = [
            ("name", Value::Text(name.to_owned())),
            ("value", value.unwrap_or(Value::Null)),
        ];
        self.emit("rowl.save.setting", data);
        self.step(0.0);
        self.set_volumes(&before);
        self.step(0.0);
    }

    /// Orders the volumes that are not as they were.
    fn set_volumes(&mut self, before: &BTreeMap<String, Value>) {
        let now = self.set_values().cloned().unwrap_or_default();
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

    /// Whether the player had read the line before it was shown this time, in any save.
    pub fn known(&self) -> bool {
        self.known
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
            let mut open = options.filter(|(_, shown)| *shown == Shown::Open);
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

    /// Writes down what is not yet on the disk; to be called before the program may end.
    pub fn flush(&mut self) {
        self.send("rowl.save.flush", None);
        self.step(0.0);
    }

    /// What there is to see.
    pub fn view(&self) -> Option<&SceneView> {
        self.runtime.assembly().resources.get()
    }

    /// The images of the scenes that may come next, to have them ready.
    pub fn images_ahead(&self) -> BTreeSet<&str> {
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
                let objects = scene.doc().objects.iter();
                for component in objects.flat_map(|object| &object.components) {
                    if component.type_name.as_str() == "rowl.sprite"
                        && let Some(Value::Text(image)) = component.data.get("image")
                    {
                        images.insert(image.as_str());
                    }
                }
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
