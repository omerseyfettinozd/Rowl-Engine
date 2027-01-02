//! Lets the author play the game inside the editor: the same player as in a window, in a thread of
//! its own, with what is needed to find out why a story goes the way it does.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rowl_a11y::{Danger, Flashes};
use rowl_audio::{Audio, Read, Speaker};
use rowl_game::{Files, GameError};
use rowl_platform::MemoryStorage;
use rowl_platform::input::{Button, Pointer, PointerKind, Raw};
use rowl_platform::window::{Key, Next, WindowInput};
use rowl_render::{Gpu, GpuWish, RenderError};
use rowl_save::SaveFiles;
use rowl_schema::{Profile, Scope, Value};
use rowl_stage::{Canvas, Frame, Play, Player, Setup, Sheet, Start, Surface};
use rowl_story::{Shown, Story};
use rowl_util::Id;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::error::EditError;

/// How long the files have to stay as they are before the game takes them.
const CALM: Duration = Duration::from_millis(250);
/// How long a caller waits for an answer.
const PATIENCE: Duration = Duration::from_secs(20);
/// The longest side of the picture.
const MOST: u32 = 4096;
/// How much of the time that passes at once counts, so that nobody misses anything after a break.
const LONGEST: Duration = Duration::from_millis(250);
/// Nothing is waited for longer than this at once.
const LONG: Duration = Duration::from_secs(3600);
/// How often it is looked whether the speakers are still there, also while nothing else happens.
const LISTEN: Duration = Duration::from_secs(1);

/// Gives the texts of the project as they are now.
type Texts = Arc<dyn Fn() -> BTreeMap<String, Vec<u8>> + Send + Sync>;

/// The variables that all saves share, as far as they no longer have their defaults.
type Kept = Arc<Mutex<BTreeMap<Id, Value>>>;

/// Everything that can be done with a game that is played in the editor, as JSON:
/// `{"play": "start", "scene": "<id>", "size": [1280, 720]}`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "play", rename_all = "snake_case", deny_unknown_fields)]
pub enum PlayOrder {
    /// Begins. A game that is played already ends.
    Start(PlayStart),
    /// Ends. What was reached is gone, but for the variables that all saves share: the next game
    /// of this [`Playing`] begins with them, as it would for a player.
    Stop,
    /// The variables that all saves share have their defaults again, as for a new player.
    Forget,
    /// The picture has another size from now on, in pixels.
    Size {
        size: [u32; 2],
        #[serde(default = "one")]
        scale: f64,
    },
    /// Everything stands still.
    Pause,
    /// Goes on after a pause or a stop.
    GoOn,
    /// The next line at once.
    Step,
    /// The line before.
    Back,
    /// Takes the option with this number, counted from 0 among those that can be chosen.
    Choose { option: usize },
    /// How fast time goes by.
    Speed { times: f64 },
    /// Gives a variable another value.
    Set { name: String, value: Json },
    /// The game stands still when it comes to one of these scenes, lines, or components that ask.
    Stops { ids: BTreeSet<Id> },
    /// What the player does.
    Input { all: Vec<PlayInput> },
    /// How it stands.
    Now,
}

/// Where and how a game begins.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayStart {
    /// The scene to begin with. Without one the game begins as for a player, with its title.
    pub scene: Option<Id>,
    /// The line, or the component that asks.
    pub line: Option<Id>,
    /// What variables have instead of their defaults.
    #[serde(default)]
    pub values: BTreeMap<String, Json>,
    pub size: [u32; 2],
    #[serde(default = "one")]
    pub scale: f64,
    /// The language of the player; that of the author without one.
    pub language: Option<String>,
    /// Nobody hears anything.
    #[serde(default)]
    pub muted: bool,
    /// See [`PlayOrder::Stops`].
    #[serde(default)]
    pub stops: BTreeSet<Id>,
    #[serde(default = "one")]
    pub speed: f64,
}

fn one() -> f64 {
    1.0
}

/// What a player does. Places are pixels of the picture.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "input", rename_all = "snake_case", deny_unknown_fields)]
pub enum PlayInput {
    /// The mouse, a finger or a pen goes down.
    Down {
        at: [f32; 2],
        #[serde(default)]
        id: u64,
        #[serde(default)]
        kind: Hand,
        #[serde(default)]
        button: Which,
    },
    Move {
        at: [f32; 2],
        #[serde(default)]
        id: u64,
        #[serde(default)]
        kind: Hand,
    },
    Up {
        at: [f32; 2],
        #[serde(default)]
        id: u64,
        #[serde(default)]
        kind: Hand,
        #[serde(default)]
        button: Which,
    },
    /// The system took the finger away.
    Cancel {
        #[serde(default)]
        id: u64,
        #[serde(default)]
        kind: Hand,
    },
    Wheel {
        at: [f32; 2],
        lines: [f32; 2],
    },
    /// The mouse is somewhere else.
    Left,
    /// `code` is the place on the keyboard as in the web standard, such as `KeyA`.
    Key {
        code: String,
        down: bool,
        #[serde(default)]
        repeat: bool,
        #[serde(default)]
        text: Option<String>,
    },
    /// The keyboard is somewhere else, or here again.
    Focus {
        on: bool,
    },
}

/// What points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hand {
    #[default]
    Mouse,
    Touch,
    Pen,
}

/// A button of the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Which {
    #[default]
    Main,
    Second,
    Middle,
}

impl From<PlayInput> for WindowInput {
    fn from(input: PlayInput) -> Self {
        let pointer = |id, kind| Pointer {
            id,
            kind: match kind {
                Hand::Mouse => PointerKind::Mouse,
                Hand::Touch => PointerKind::Touch,
                Hand::Pen => PointerKind::Pen,
            },
        };
        let button = |which| match which {
            Which::Main => Button::Main,
            Which::Second => Button::Second,
            Which::Middle => Button::Middle,
        };
        Self::Pointer(match input {
            PlayInput::Down {
                at,
                id,
                kind,
                button: which,
            } => Raw::Down {
                pointer: pointer(id, kind),
                button: button(which),
                at,
            },
            PlayInput::Move { at, id, kind } => Raw::Move {
                pointer: pointer(id, kind),
                at,
            },
            PlayInput::Up {
                at,
                id,
                kind,
                button: which,
            } => Raw::Up {
                pointer: pointer(id, kind),
                button: button(which),
                at,
            },
            PlayInput::Cancel { id, kind } => Raw::Cancel {
                pointer: pointer(id, kind),
            },
            PlayInput::Wheel { at, lines } => Raw::Wheel { at, lines },
            PlayInput::Left => return Self::MouseLeft,
            PlayInput::Key {
                code,
                down,
                repeat,
                text,
            } => {
                return Self::Key(Key {
                    code,
                    down,
                    repeat,
                    text,
                });
            }
            PlayInput::Focus { on } => return Self::Focused(on),
        })
    }
}

/// The place in the editor where the game is seen.
struct Place {
    size: Cell<[u32; 2]>,
    scale: Cell<f64>,
    /// Somebody wants a new picture.
    wanted: Cell<bool>,
    full: Cell<bool>,
    sheet: Sheet,
}

impl Surface for Place {
    fn size(&self) -> [u32; 2] {
        self.size.get()
    }

    fn scale(&self) -> f64 {
        self.scale.get()
    }

    fn redraw(&self) {
        self.wanted.set(true);
    }

    fn fullscreen(&self) -> bool {
        self.full.get()
    }

    fn set_fullscreen(&self, on: bool) {
        self.full.set(on);
    }

    fn open(&self, _: &GpuWish) -> Result<(Gpu, Canvas), RenderError> {
        Canvas::open_memory(self.size(), self.sheet.clone())
    }

    fn again(&self, _: &Gpu) -> Result<Canvas, RenderError> {
        Ok(Canvas::memory(self.size(), self.sheet.clone()))
    }
}

fn fitting(size: [u32; 2]) -> [u32; 2] {
    size.map(|side| side.clamp(1, MOST))
}

fn sound(scale: f64) -> f64 {
    if scale.is_finite() {
        scale.clamp(0.25, 8.0)
    } else {
        1.0
    }
}

fn pace(times: f64) -> f64 {
    if times.is_finite() {
        times.clamp(0.1, 16.0)
    } else {
        1.0
    }
}

/// What the thread is told.
enum Told {
    Order(PlayOrder, Sender<Result<Json, EditError>>),
    /// Nobody waits for these.
    Input(Vec<PlayInput>),
    Size([u32; 2], f64),
    /// The files of the project changed.
    Changed,
}

/// The project as the game reads it.
struct Source {
    files: Files,
    texts: Texts,
    saves: Arc<MemoryStorage>,
    device: Id,
    kept: Kept,
    language: Option<String>,
    muted: bool,
    /// What the running game was made of.
    last: RefCell<BTreeMap<String, Vec<u8>>>,
}

impl Source {
    /// Whether the texts are other ones than those of the running game.
    fn changed(&self) -> bool {
        (self.texts)() != *self.last.borrow()
    }

    fn open(&self) -> Result<Play, GameError> {
        let texts = (self.texts)();
        self.last.borrow_mut().clone_from(&texts);
        let muted = self.muted;
        let setup = Setup {
            files: self.files.with_own_mods()?,
            saves: Arc::clone(&self.saves) as Arc<_>,
            store: None,
            mods: None,
            device: self.device,
            scene: None,
            languages: self.language.iter().cloned().collect(),
            speaker: Box::new(move |read: Read| -> Box<dyn Speaker> {
                match muted {
                    true => Box::new(Audio::pretend(read)),
                    false => Box::new(Audio::open(read)),
                }
            }),
        };
        Play::with_story_at_rest(&texts, setup)
    }

    /// Gives the first game the variables that the one before left.
    fn remember(&self) -> Result<(), EditError> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.is_empty() {
            return Ok(());
        }
        let Some(game_id) = self.game() else {
            return Ok(());
        };
        let profile = Profile {
            profile_id: Id::new_v7(),
            game_id,
            settings: BTreeMap::new(),
            read_lines: Vec::new(),
            persistent_vars: kept.clone(),
            unlocked_extras: BTreeMap::new(),
            pending_platform_sync: Vec::new(),
            extra: BTreeMap::new(),
        };
        let files = SaveFiles::new(Arc::clone(&self.saves) as Arc<_>, game_id, None);
        let done = files.write_profile(&profile);
        done.map_err(|error| EditError::Picture(error.to_string()))
    }

    fn game(&self) -> Option<Id> {
        let texts = (self.texts)();
        let project = serde_json::from_slice::<Json>(texts.get("project.rowl.json")?).ok()?;
        project["id"].as_str()?.parse().ok()
    }

    /// As for a player, who begins where the author wants it.
    fn open_at_start(&self) -> Result<Play, GameError> {
        let play = self.open()?;
        let start = play
            .story()
            .is_some_and(|story| story.book().start().is_some());
        start.then_some(play).ok_or(GameError::NoStart)
    }
}

/// Where the story stands: its scene, and its line or what asks.
type Spot = (Option<Id>, Option<Id>, u64);

struct Table {
    player: Player,
    place: Place,
    source: Rc<Source>,
    clock: Duration,
    speed: f64,
    paused: bool,
    /// What the game was stopped by.
    stopped: Option<Id>,
    stops: BTreeSet<Id>,
    spot: Spot,
    /// How many scenes were visited, to find those that were passed by.
    trail: usize,
    /// When the changed files are to be taken.
    due: Option<Instant>,
    /// Why the changed files could not be taken.
    stale: Option<String>,
    flashes: Flashes,
    /// The scenes in which something flashed too often, and the last picture that was looked at.
    dangers: BTreeMap<Id, Danger>,
    seen: u64,
    state: Arc<Mutex<Json>>,
}

fn story(play: &Play) -> Option<&Story> {
    play.story().filter(|_| play.playing())
}

fn spot(play: &Play) -> Spot {
    let Some(story) = story(play) else {
        return (None, None, play.lines());
    };
    let scene = story.scene();
    let asks = story
        .menu()
        .and(scene)
        .and_then(|scene| scene.choice.as_ref());
    let line = match asks {
        Some(choice) => Some(choice.component),
        None => story.line().and_then(|line| line.id),
    };
    (scene.map(|scene| scene.id), line, play.lines())
}

impl Table {
    fn begin(
        start: PlayStart,
        source: Source,
        sheet: Sheet,
        state: Arc<Mutex<Json>>,
    ) -> Result<Self, EditError> {
        let failed = |error: GameError| EditError::Picture(error.to_string());
        source.remember()?;
        let source = Rc::new(source);
        let player = if start.scene.is_some() || start.line.is_some() || !start.values.is_empty() {
            let mut play = source.open().map_err(failed)?;
            let values = start.values.into_iter().map(|(name, value)| {
                let value = serde_json::from_value::<Value>(value);
                value.map(|value| (name, value))
            });
            let values: Result<_, _> = values.collect();
            play.begin_at(Start {
                replay: false,
                scene: start.scene,
                line: start.line,
                values: values.map_err(|error| EditError::Invalid(error.to_string()))?,
            });
            if !play.playing() {
                return Err(failed(GameError::NoStart));
            }
            Player::new(play, GpuWish::default())
        } else {
            let source = Rc::clone(&source);
            let reopen = Box::new(move || source.open_at_start());
            Player::with_title(reopen, GpuWish::default()).map_err(failed)?
        };
        let place = Place {
            size: Cell::new(fitting(start.size)),
            scale: Cell::new(sound(start.scale)),
            wanted: Cell::new(false),
            full: Cell::new(false),
            sheet,
        };
        let mut table = Self {
            player,
            place,
            source,
            clock: Duration::ZERO,
            speed: pace(start.speed),
            paused: false,
            stopped: None,
            stops: start.stops,
            spot: (None, None, 0),
            trail: 0,
            due: None,
            stale: None,
            flashes: Flashes::default(),
            dangers: BTreeMap::new(),
            seen: 0,
            state,
        };
        table.player.opened(&table.place);
        Ok(table)
    }

    fn pause(&mut self, on: bool) {
        if self.paused != on {
            self.paused = on;
            self.player.hold(&self.place, on, self.clock);
        }
        if !on {
            self.stopped = None;
        }
    }

    /// Stands still if the story came to a place where the author wants that.
    fn look_for_stops(&mut self) {
        let now = spot(self.player.play());
        let trail = story(self.player.play()).map_or(&[][..], Story::trail);
        let new = trail.get(self.trail..).unwrap_or_default();
        let scene = new.iter().find(|scene| self.stops.contains(scene)).copied();
        self.trail = trail.len();
        if now == self.spot {
            return;
        }
        self.spot = now;
        let line = now.1.filter(|line| self.stops.contains(line));
        if let Some(stop) = line.or(scene) {
            self.pause(true);
            self.stopped = Some(stop);
            // Nobody has to wait for the letters to see where the game stopped.
            self.player.finish_line(self.clock);
        }
    }

    fn obey(&mut self, order: PlayOrder) -> Result<Json, EditError> {
        match order {
            PlayOrder::Pause => self.pause(true),
            PlayOrder::GoOn => self.pause(false),
            PlayOrder::Step => {
                self.player.play_mut().advance();
                self.player.look_again(self.clock);
                self.player.finish_line(self.clock);
                self.stopped = None;
            }
            PlayOrder::Back => {
                self.player.play_mut().back();
                self.player.look_again(self.clock);
                self.player.finish_line(self.clock);
                self.stopped = None;
            }
            PlayOrder::Choose { option } => {
                self.player.play_mut().choose(option);
                self.player.look_again(self.clock);
                self.stopped = None;
            }
            PlayOrder::Speed { times } => self.speed = pace(times),
            PlayOrder::Set { name, value } => {
                let value = serde_json::from_value::<Value>(value)
                    .map_err(|error| EditError::Invalid(error.to_string()))?;
                if !self.player.play_mut().set_variable(&name, &value) {
                    let text = format!("the variable {name} cannot have this value");
                    return Err(EditError::Invalid(text));
                }
                self.player.look_again(self.clock);
            }
            PlayOrder::Forget => {
                let all = self.player.play().story().into_iter();
                let all = all.flat_map(|story| story.book().variables().iter());
                let all = all.filter(|own| own.scope == Scope::Persistent);
                let all: Vec<_> = all
                    .map(|own| (own.name.clone(), own.default.clone()))
                    .collect();
                for (name, value) in all {
                    self.player.play_mut().set_variable(&name, &value);
                }
                self.player.look_again(self.clock);
            }
            PlayOrder::Stops { ids } => self.stops = ids,
            // The others are done before they come here.
            PlayOrder::Start(_)
            | PlayOrder::Stop
            | PlayOrder::Size { .. }
            | PlayOrder::Input { .. }
            | PlayOrder::Now => {}
        }
        Ok(Json::Null)
    }

    /// Takes the files of the project as they are now, and stays where the story is.
    fn renew(&mut self) {
        if !self.source.changed() {
            return self.player.forget_images();
        }
        self.stale = match self.source.open() {
            Err(error) => Some(error.to_string()),
            Ok(new) => {
                let over = story(self.player.play()).is_some_and(Story::is_over);
                if !self.player.renew(new, self.clock) {
                    self.stale = Some(if over { "over" } else { "gone" }.to_owned());
                    return;
                }
                // The author may have changed what flashed.
                self.dangers.clear();
                self.flashes = Flashes::default();
                // The same place again is no reason to stop.
                self.spot = spot(self.player.play());
                self.trail = story(self.player.play()).map_or(0, |story| story.trail().len());
                None
            }
        };
    }

    fn describe(&self) -> Json {
        let play = self.player.play();
        let told = story(play);
        let scene = told.and_then(Story::scene);
        let line = told.and_then(Story::line);
        let asks = told.is_some_and(|story| story.menu().is_some());
        let choice = scene
            .and_then(|scene| scene.choice.as_ref())
            .filter(|_| asks);
        let options = told.and_then(Story::menu).into_iter().flatten();
        let options = options.map(|(option, shown)| {
            let open = play.is_open(shown);
            json!({"id": option.id, "open": open, "hidden": !open && shown != Shown::Locked})
        });
        let variables = play.story().into_iter().flat_map(|story| {
            let all = story.book().variables().iter();
            all.map(|own| json!({"name": own.name, "value": story.variable(&own.name)}))
        });
        json!({
            "running": true,
            "paused": self.paused,
            "stopped": self.stopped,
            "speed": self.speed,
            "fullscreen": self.place.full.get(),
            "screen": self.player.screen(),
            "scene": scene.map(|scene| scene.id),
            "component": choice.map(|choice| choice.component).or(line.map(|line| line.component)),
            "line": line.filter(|_| !asks).and_then(|line| line.id),
            "index": line.filter(|_| !asks).map(|line| line.index),
            "over": told.is_some_and(Story::is_over),
            "options": options.collect::<Vec<_>>(),
            "variables": variables.collect::<Vec<_>>(),
            "problems": play.problems(),
            "lasting": told.is_some_and(|story| {
                let mut all = story.book().variables().iter();
                all.any(|own| own.scope == Scope::Persistent)
            }),
            "stale": self.stale,
            "silent": play.silent(),
            "flashes": self.dangers.iter().map(|(scene, danger)| {
                json!({"scene": scene, "kind": danger.name()})
            }).collect::<Vec<_>>(),
        })
    }

    /// Looks whether the new picture flashes so that it can harm a player.
    fn look_for_flashes(&mut self) {
        // Who goes through the lines quickly makes the light change as well, and so do menus.
        if self.player.screen().is_some() || self.player.skips() {
            self.flashes = Flashes::default();
            return;
        }
        let (now, seen) = (self.clock, self.seen);
        let flashes = &mut self.flashes;
        let (number, danger) = self.place.sheet.look(|frame| {
            let new = frame.number != seen;
            let danger = new.then(|| flashes.see(now, frame.size, &frame.rgba));
            (frame.number, danger.flatten())
        });
        self.seen = number;
        let scene = story(self.player.play()).and_then(Story::scene);
        let Some((danger, scene)) = danger.zip(scene.map(|scene| scene.id)) else {
            return;
        };
        if self.dangers.get(&scene) < Some(&danger) {
            self.dangers.insert(scene, danger);
            self.publish();
        }
    }

    /// Notes what the next game begins with. The title knows nothing of it.
    fn keep(&self) {
        let Some(story) = story(self.player.play()) else {
            return;
        };
        let all = story.book().variables().iter();
        let all = all.filter(|own| own.scope == Scope::Persistent);
        let all = all.filter_map(|own| {
            let value = story.variable(&own.name)?;
            (*value != own.default).then(|| (own.id, value.clone()))
        });
        let mut kept = self
            .source
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *kept = all.collect();
    }

    fn publish(&self) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = self.describe();
    }

    /// How it stands once it is over.
    fn end(&self) -> Json {
        let why = "nothing can be drawn".to_owned();
        at_rest(self.player.gave_up().then_some(why))
    }

    /// Plays until somebody ends it.
    fn run(&mut self, told: &Receiver<Told>) {
        let mut before = Instant::now();
        let mut next = Next::After(Duration::ZERO);
        loop {
            let mut wait = match next {
                Next::End => return,
                Next::After(time) if !self.paused => Some(time.min(LONG).div_f64(self.speed)),
                _ => None,
            };
            if !self.source.muted {
                wait = Some(wait.map_or(LISTEN, |wait| wait.min(LISTEN)));
            }
            if let Some(due) = self.due {
                let left = due.saturating_duration_since(Instant::now());
                wait = Some(wait.map_or(left, |wait| wait.min(left)));
            }
            let first = match wait {
                Some(wait) => match told.recv_timeout(wait) {
                    Ok(told) => Some(told),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match told.recv() {
                    Ok(told) => Some(told),
                    Err(_) => return,
                },
            };
            let now = Instant::now();
            if !self.paused {
                let passed = now
                    .saturating_duration_since(before)
                    .min(LONGEST.max(wait.unwrap_or_default()));
                self.clock += passed.mul_f64(self.speed);
            }
            before = now;
            let mut asked = Vec::new();
            for told in first.into_iter().chain(told.try_iter()) {
                match told {
                    Told::Order(PlayOrder::Stop, _) => return,
                    Told::Order(order, answer) => asked.push((self.obey(order), answer)),
                    Told::Input(all) if !self.paused => {
                        for input in all {
                            self.player.input(&self.place, self.clock, input.into());
                        }
                    }
                    Told::Input(_) => {}
                    Told::Size(size, scale) => {
                        self.place.size.set(fitting(size));
                        self.place.scale.set(sound(scale));
                        self.player
                            .input(&self.place, self.clock, WindowInput::Resized);
                    }
                    Told::Changed => self.due = Some(now + CALM),
                }
            }
            if self.due.is_some_and(|due| due <= now) {
                self.due = None;
                self.renew();
            }
            next = self.player.update(&self.place, self.clock);
            self.look_for_stops();
            if self.stopped.is_some() {
                // It may have stopped in the middle of what was just made ready.
                next = self.player.update(&self.place, self.clock);
            }
            self.keep();
            if next == Next::End {
                *self.state.lock().unwrap_or_else(PoisonError::into_inner) = self.end();
            } else {
                self.publish();
            }
            // Who asked need not wait for the picture.
            for (done, answer) in asked {
                let state = || {
                    self.state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone()
                };
                answer.send(done.map(|_| state())).ok();
            }
            if self.place.wanted.take() {
                self.player.draw(&self.place);
                self.look_for_flashes();
            }
        }
    }
}

struct Session {
    told: Sender<Told>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Session {
    fn drop(&mut self) {
        let (answer, _) = channel();
        self.told.send(Told::Order(PlayOrder::Stop, answer)).ok();
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

/// See [`PlayOrder`]. It has nothing to do with the rest of the editor, so nobody waits for it.
pub struct Playing {
    files: Files,
    texts: Texts,
    session: Mutex<Option<Session>>,
    kept: Kept,
    /// Files changed, and the game does not know it yet.
    missed: AtomicBool,
    state: Mutex<Arc<Mutex<Json>>>,
    sheet: Sheet,
}

impl fmt::Debug for Playing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Playing").finish_non_exhaustive()
    }
}

fn at_rest(error: Option<String>) -> Json {
    json!({"running": false, "error": error})
}

impl Playing {
    /// Plays the project with these files; `texts` gives its texts as they are now.
    pub fn new(
        files: Files,
        texts: impl Fn() -> BTreeMap<String, Vec<u8>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            files,
            texts: Arc::new(texts),
            session: Mutex::default(),
            kept: Kept::default(),
            missed: AtomicBool::new(false),
            state: Mutex::new(Arc::new(Mutex::new(at_rest(None)))),
            sheet: Sheet::default(),
        }
    }

    fn start(&self, start: PlayStart) -> Result<(), EditError> {
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        // The one before has to let go of the speakers first.
        *session = None;
        self.sheet.clear();
        let state = Arc::new(Mutex::new(at_rest(None)));
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = Arc::clone(&state);
        let source = Source {
            files: self.files.clone(),
            texts: Arc::clone(&self.texts),
            saves: Arc::new(MemoryStorage::default()),
            device: Id::new_v7(),
            kept: Arc::clone(&self.kept),
            language: start.language.clone(),
            muted: start.muted,
            last: RefCell::default(),
        };
        let sheet = self.sheet.clone();
        let (told, hears) = channel();
        let (begun, begins) = channel();
        let play = move || {
            let own = Arc::clone(&state);
            let done = catch_unwind(AssertUnwindSafe(|| {
                match Table::begin(start, source, sheet, state) {
                    Ok(mut table) => {
                        table.publish();
                        begun.send(Ok(())).ok();
                        table.run(&hears);
                        table.end()
                    }
                    Err(error) => {
                        begun.send(Err(error)).ok();
                        at_rest(None)
                    }
                }
            }));
            let end = done.unwrap_or_else(|_| at_rest(Some("the game broke down".to_owned())));
            *own.lock().unwrap_or_else(PoisonError::into_inner) = end;
        };
        let thread = std::thread::Builder::new().name("play".to_owned());
        let thread = thread
            .spawn(play)
            .map_err(|error| EditError::Picture(error.to_string()))?;
        *session = Some(Session {
            told,
            thread: Some(thread),
        });
        let broken = |_| EditError::Picture("the game broke down".to_owned());
        let begun = begins.recv().map_err(broken).and_then(|begun| begun);
        if begun.is_err() {
            *session = None;
        }
        drop(session);
        self.catch_up();
        begun
    }

    fn state(&self) -> Json {
        let state = Arc::clone(&self.state.lock().unwrap_or_else(PoisonError::into_inner));
        let state = state.lock().unwrap_or_else(PoisonError::into_inner);
        state.clone()
    }

    fn tell(&self, told: Told) -> bool {
        let session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let heard = session.as_ref();
        let heard = heard.is_some_and(|session| session.told.send(told).is_ok());
        drop(session);
        self.catch_up();
        heard
    }

    /// Tells the game about files that changed, unless somebody else has the session: that one does
    /// it then, since a game can take long to begin.
    fn catch_up(&self) {
        while self.missed.load(Ordering::SeqCst) {
            let Ok(session) = self.session.try_lock() else {
                return;
            };
            if self.missed.swap(false, Ordering::SeqCst)
                && let Some(session) = session.as_ref()
            {
                session.told.send(Told::Changed).ok();
            }
        }
    }

    /// Does what is wanted and tells how it stands after that.
    pub fn order(&self, order: PlayOrder) -> Result<Json, EditError> {
        match order {
            PlayOrder::Start(start) => self.start(start)?,
            PlayOrder::Stop => {
                *self.session.lock().unwrap_or_else(PoisonError::into_inner) = None;
                self.sheet.clear();
            }
            PlayOrder::Input { all } => {
                self.tell(Told::Input(all));
            }
            PlayOrder::Size { size, scale } => {
                self.tell(Told::Size(size, scale));
            }
            PlayOrder::Now => {}
            order => {
                if order == PlayOrder::Forget {
                    let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
                    kept.clear();
                }
                let (answer, answers) = channel();
                if self.tell(Told::Order(order, answer)) {
                    match answers.recv_timeout(PATIENCE) {
                        Ok(answer) => return answer,
                        Err(RecvTimeoutError::Timeout) => {
                            let text = "the game does not answer".to_owned();
                            return Err(EditError::Picture(text));
                        }
                        // It has just ended.
                        Err(RecvTimeoutError::Disconnected) => {}
                    }
                }
            }
        }
        Ok(self.state())
    }

    /// The files of the project changed; a game that is played goes on with the new ones.
    /// This never waits.
    pub fn changed(&self) {
        self.missed.store(true, Ordering::SeqCst);
        self.catch_up();
    }

    /// Looks at the newest picture.
    pub fn look<T>(&self, look: impl FnOnce(&Frame) -> T) -> T {
        self.sheet.look(look)
    }
}
