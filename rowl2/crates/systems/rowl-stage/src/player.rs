//! A game as its player sees and plays it, in a window or in a place of the editor.
use std::collections::BTreeSet;
use std::time::Duration;

use rowl_frame::{DrawList, Rect, Viewport};
use rowl_platform::input::{Button, Gesture, Gestures, PointerKind, Settings};
use rowl_platform::reader::{Ask, Part, Told, Wanted};
use rowl_platform::window::{Key as Pressed, Next, Window, WindowApp, WindowInput};
use rowl_platform::{FileSource, RandomRead};
use rowl_render::{Gpu, GpuWish, Painter, RenderError, Shown};

use rowl_game::GameError;
use rowl_schema::Value;
use rowl_story::Story;
use rowl_ui::{Action, Key, Way};
use rowl_util::Id;

use crate::aloud::{self, Goal, Heard};
use crate::bag::{Hud, has_items, takes_out};
use crate::films::{Pictures, Showing, Tracks};
use crate::goals::Card;
use crate::keys::{self, Does};
use crate::menus::{Menus, Wish};
use crate::motion::Motion;
use crate::play::Play;
use crate::shot::{SmallAhead, compose, keep_before, overlay, small_picture};
use crate::surface::{Canvas, Surface};
use crate::talk::{Pace, Spot, Talk};

/// Pictures that are not shown may take so much memory of the graphics card.
const IMAGE_BUDGET: u64 = 256 << 20;
/// How long the system gets when it cannot take a picture.
const BUSY: Duration = Duration::from_millis(16);

/// From one picture to the next where letters move.
const FRAME: Duration = Duration::from_millis(16);

/// How often in a row drawing may fail before the player gives up, and the time in between.
const TRIES: u32 = 10;
const AGAIN: Duration = Duration::from_millis(200);
/// The longest time the game is told at once; nothing moves while the player only reads.
const LONGEST: Duration = Duration::from_millis(100);

/// Movement goes on by at most so much from one picture to the next, so that nobody misses the
/// beginning when the images took their time.
const STRIDE: Duration = Duration::from_millis(50);

/// Whether the program may wait for the graphics card. A browser cannot.
const WAITS: bool = !cfg!(target_arch = "wasm32");
/// A game that ran so long does not stop because of how it begins.
const SETTLED: Duration = Duration::from_secs(3);
/// How soon to ask again for a picture that is on its way.
const SOON: Duration = Duration::from_millis(30);
/// How often it is seen what is heard in a music room.
const BEAT: Duration = Duration::from_millis(200);

/// The slot of the quick save.
const QUICK: &str = "quick";
/// The setting of a window that fills the screen.
const FULLSCREEN: &str = "fullscreen";

/// Everything that draws. It is made anew when the graphics card was lost.
struct Eyes {
    gpu: Gpu,
    painter: Painter,
    images: Pictures,
    /// `None` while the system has taken the window away.
    canvas: Option<Canvas>,
    small: SmallAhead,
}

impl Eyes {
    fn open(window: &dyn Surface, wish: &GpuWish) -> Result<Self, RenderError> {
        let (gpu, canvas) = window.open(wish)?;
        tracing::info!("drawing with {}", gpu.name);
        Ok(Self {
            painter: Painter::new(&gpu)?,
            images: Pictures::new(IMAGE_BUDGET),
            canvas: Some(canvas),
            small: SmallAhead::default(),
            gpu,
        })
    }
}

/// Opens the game anew, for its title.
pub type Reopen = Box<dyn Fn() -> Result<Play, GameError>>;

/// A game in a window.
pub struct Player {
    play: Play,
    menus: Menus,
    /// Since when a screen is open. The time in it does not count for the line below.
    paused: Option<Duration>,
    /// `None` when the game goes without a title.
    reopen: Option<Reopen>,
    talk: Talk,
    /// What the player achieved just now.
    card: Card,
    /// What is always over the story.
    hud: Hud,
    /// The item in the hand came by dragging, and is used where it is let go.
    carries: bool,
    motion: Motion,
    /// The clock of what moves in the scene. It stands still while a screen is open.
    film: Duration,
    /// When that clock was last looked at.
    filmed: Duration,
    /// The videos that are seen, and when there will be another picture of one.
    films: Vec<Showing>,
    /// The scene that they belong to, by its numbers.
    films_scene: [u64; 2],
    films_wait: Option<Duration>,
    /// Those of the scene whose end the story went on from.
    films_over: BTreeSet<Id>,
    tracks: Tracks,
    wish: GpuWish,
    eyes: Option<Eyes>,
    gestures: Gestures,
    /// Somebody outside of the game holds it.
    still: bool,
    /// While the key that skips is held: which one it is, and how the story went before.
    held: Option<(String, Pace)>,
    /// The knob of a slider is held.
    sliding: bool,
    /// The key that turns the way around is held.
    shift: bool,
    /// How far the wheel was turned since the last step back, in lines.
    wheel: f32,
    /// Where a finger that moves over the story began, and where it is.
    swipe: Option<[[f32; 2]; 2]>,
    /// When the player was last at a place that was kept, and which one that is.
    kept: (Duration, Option<Reached>),
    /// When the game was last told the time.
    told: Duration,
    /// The game could not be opened anew.
    stays_shut: bool,
    /// When the game was opened.
    opened: Duration,
    /// The game went on, and what it shows was not looked at yet.
    changed: bool,
    /// Images of the next scenes that are still to be loaded.
    ahead: Vec<String>,
    /// What the window shows.
    shown: Option<DrawList>,
    /// The scene without what is said.
    scene: DrawList,
    list: DrawList,
    /// How long to wait before the next try to draw.
    busy: Option<Duration>,
    /// When that is over. Until then nothing is drawn, whatever else happens.
    rest: Option<Duration>,
    /// Nobody can see the window, so nothing of the story goes by.
    hidden: bool,
    failed: u32,
    /// Letters that no font has and that the log told of.
    boxes: BTreeSet<char>,
    /// The graphics card or the surface of the window has to be opened again.
    broken: bool,
    over: bool,
    /// Shows what is known about how the game stopped the last time.
    report: Option<Box<dyn Fn()>>,
    /// How many pictures were shown.
    pictures: u64,
}

/// So much of the game is lost at most when the device goes off or the game breaks.
const KEEP: Duration = Duration::from_secs(60);
/// The same for a place where the player has to choose. Some choose very often.
const KEEP_CHOICE: Duration = Duration::from_secs(10);

/// How far the player is.
#[derive(Clone, Debug, PartialEq)]
struct Reached {
    /// See [`Play::scenes`].
    scenes: [u64; 2],
    line: Option<Id>,
    chooses: bool,
}

/// What a finger does with the story, as with a page of a book.
enum Page {
    Next,
    Last,
}

/// Whether a finger went far enough to one side, and which way.
fn turned([from, to]: [[f32; 2]; 2], window: &dyn Surface) -> Option<Page> {
    let [width, height] = window.size().map(|side| side as f32);
    let far = (48.0 * window.scale() as f32).max(width.min(height) * 0.05);
    let [x, y] = [to[0] - from[0], to[1] - from[1]];
    if x.abs() < far || x.abs() <= y.abs() {
        return None;
    }
    Some(if x < 0.0 { Page::Next } else { Page::Last })
}

impl Player {
    /// Shows the title of a game.
    pub fn with_title(reopen: Reopen, wish: GpuWish) -> Result<Self, GameError> {
        let mut new = Self::new(reopen()?, wish);
        new.menus = Menus::at_title(&mut new.play);
        new.talk.refresh(&new.play, Duration::ZERO);
        // Without a title there is nothing to come back to.
        new.reopen = new.menus.name().is_some().then_some(reopen);
        if new.reopen.is_some() && new.play.shelf().is_some_and(|shelf| shelf.fell()) {
            new.menus.show(&new.play, "mods");
        }
        Ok(new)
    }

    /// Tells the player that the game stopped by itself the last time. `report` shows what is known
    /// about that, for a button that wants it.
    pub fn stopped(&mut self, report: Box<dyn Fn()>) {
        self.report = Some(report);
        self.show(Duration::ZERO, "stopped");
    }

    /// Writes down letters that are seen as boxes, each once.
    fn tell_boxes(&mut self) {
        let mut missing = self.talk.missing();
        if let Some(menu) = self.menus.view() {
            missing.extend(menu.missing());
        }
        if let Some(card) = self.card.view() {
            missing.extend(card.missing());
        }
        missing.retain(|letter| self.boxes.insert(*letter));
        if !missing.is_empty() {
            tracing::warn!("no font has {missing:?}; put one in assets/fonts");
        }
    }

    /// Goes on from a save instead of the title. Tells whether it could be read.
    pub fn go_on_from(&mut self, slot: &str) -> bool {
        let done = self.play.resume(slot);
        if done {
            self.menus = Menus::default();
            self.talk.refresh(&self.play, Duration::ZERO);
        }
        done
    }

    /// The name of the game.
    pub fn title(&self) -> &str {
        self.play.title()
    }

    /// Shows a game that has started.
    pub fn new(play: Play, wish: GpuWish) -> Self {
        let mut talk = Talk::default();
        talk.refresh(&play, Duration::ZERO);
        Self {
            play,
            menus: Menus::default(),
            paused: None,
            reopen: None,
            talk,
            card: Card::default(),
            hud: Hud::default(),
            carries: false,
            motion: Motion::default(),
            film: Duration::ZERO,
            filmed: Duration::ZERO,
            films: Vec::new(),
            films_scene: [0; 2],
            films_wait: None,
            films_over: BTreeSet::new(),
            tracks: Tracks::default(),
            wish,
            eyes: None,
            gestures: Gestures::new(Settings::default()),
            held: None,
            still: false,
            sliding: false,
            shift: false,
            wheel: 0.0,
            swipe: None,
            kept: (Duration::ZERO, None),
            told: Duration::ZERO,
            stays_shut: false,
            opened: Duration::ZERO,
            changed: false,
            ahead: Vec::new(),
            shown: None,
            scene: DrawList::default(),
            list: DrawList::default(),
            busy: None,
            rest: None,
            hidden: false,
            failed: 0,
            boxes: BTreeSet::new(),
            broken: false,
            over: false,
            report: None,
            pictures: 0,
        }
    }

    /// The running game.
    pub fn play(&self) -> &Play {
        &self.play
    }

    /// The same, to change it. [`Player::look_again`] shows what came of that.
    pub fn play_mut(&mut self) -> &mut Play {
        &mut self.play
    }

    /// The name of the screen that is open.
    pub fn screen(&self) -> Option<&str> {
        self.menus.name()
    }

    /// The game is not what it was, whatever the reason.
    pub fn look_again(&mut self, now: Duration) {
        self.play.step(0.0);
        self.talk.refresh(&self.play, now);
        self.changed = true;
    }

    /// The files of the pictures changed.
    pub fn forget_images(&mut self) {
        if let Some(eyes) = &mut self.eyes {
            eyes.images.clear(&mut eyes.painter);
        }
        self.changed = true;
    }

    /// Whether lines rush by.
    pub fn skips(&self) -> bool {
        self.talk.pace().skips()
    }

    /// Everything stands still, or goes on; what is held in the game is let go of.
    pub fn hold(&mut self, window: &dyn Surface, on: bool, now: Duration) {
        self.rest(on);
        if on {
            self.input(window, now, WindowInput::Focused(false));
        }
    }

    /// Nothing moves and nothing is heard while nobody can see the game.
    pub fn rest(&mut self, on: bool) {
        self.still = on;
        self.play.rest(on);
    }

    /// Whether it ended because nothing could be drawn any more.
    pub fn gave_up(&self) -> bool {
        self.failed >= TRIES
    }

    /// All of the line is there at once, and everything stands where it goes.
    pub fn finish_line(&mut self, now: Duration) {
        self.talk.finish(now);
        self.motion.finish();
    }

    /// Goes on in the same place of a game that was made anew because its files changed. What is
    /// on the screen stays there. `false`, and no change, if there is no such place any more. Both
    /// games need the same saves.
    pub fn renew(&mut self, mut new: Play, now: Duration) -> bool {
        const HERE: &str = "here";
        let story = |play: &Play| {
            let story = play.story()?;
            Some((story.menu().is_some(), story.is_over()))
        };
        let (asked, over) = story(&self.play).unwrap_or_default();
        if self.play.playing() {
            // What is seen again has no save.
            if over || self.play.replays() || !self.play.save_now(HERE, None) {
                return false;
            }
            let done = new.resume(HERE);
            new.delete(HERE);
            if !done {
                return false;
            }
            if asked && story(&new).is_some_and(|(asks, _)| !asks) {
                new.advance();
                new.step(0.0);
            }
        }
        let clock = self.paused.unwrap_or(now);
        let (typing, pace) = (self.talk.typing(clock), self.talk.pace());
        self.sliding = false;
        self.held = None;
        self.wheel = 0.0;
        let screen = self.menus.name().map(str::to_owned);
        self.play = new;
        self.play.rest(self.still);
        self.talk = Talk::default();
        self.card = Card::default();
        self.motion = Motion::default();
        self.films.clear();
        self.films_over.clear();
        self.menus = Menus::default();
        self.ahead.clear();
        self.forget_images();
        self.look_again(now);
        self.talk.set_pace(pace, now);
        if !typing {
            self.talk.finish(now);
        }
        match screen {
            Some(title) if title == "title" => self.menus = Menus::at_title(&mut self.play),
            Some(screen) if self.menus.show(&self.play, &screen) => {}
            _ => self.go_on(now),
        }
        true
    }

    /// How many pictures were shown so far.
    pub fn pictures(&self) -> u64 {
        self.pictures
    }

    /// The graphics card in use.
    pub fn graphics(&self) -> &str {
        self.eyes.as_ref().map_or("", |eyes| &eyes.gpu.name)
    }

    /// Whether the window shows everything there is and nothing is left to do.
    pub fn idle(&self) -> bool {
        let done = self.shown.as_ref() == Some(&self.list) && self.ahead.is_empty();
        done && !self.changed && !self.broken && self.busy.is_none() && self.rest.is_none()
    }

    /// Marks an option if there are any.
    pub fn choose_any(&mut self) {
        self.talk.select_next(false);
    }

    /// Lets the game see what was done at once, so that the next key meets what came of it.
    fn step(&mut self, now: Duration) {
        let passed = now.saturating_sub(self.told).min(LONGEST);
        self.told = now;
        self.play.step(passed.as_secs_f64());
        self.talk.refresh(&self.play, now);
        self.changed = true;
    }

    /// Drawing did not work; it is tried again, but not forever.
    fn try_again(&mut self) {
        self.failed += 1;
        self.over |= self.failed >= TRIES;
        self.broken = true;
        self.busy = Some(AGAIN);
    }

    /// Opens a screen; the story waits for it.
    fn pause(&mut self, now: Duration) {
        self.show(now, "pause");
    }

    fn show(&mut self, now: Duration, screen: &str) {
        self.stop_skipping(now);
        self.held = None;
        self.carries = false;
        if self.menus.show(&self.play, screen) {
            self.paused = Some(now);
            self.changed = true;
        }
    }

    /// The line goes on where it was when the last screen is closed.
    fn go_on(&mut self, now: Duration) {
        if self.menus.name().is_none()
            && let Some(since) = self.paused.take()
        {
            self.talk.resume(since, now);
            self.told = now;
        }
    }

    /// The scene as it stands, for a save.
    fn small_picture(&mut self) -> Option<Vec<u8>> {
        if std::mem::take(&mut self.changed) {
            self.look();
        }
        let eyes = self.eyes.as_mut().filter(|_| self.play.playing())?;
        if !WAITS {
            return eyes.small.png();
        }
        for part in self.motion.new_parts() {
            let set = eyes.painter.set_part(&eyes.gpu, &part);
            set.inspect_err(|error| tracing::warn!("no picture for an effect: {error}"))
                .ok();
        }
        let scene = self.motion.still(|name| eyes.images.get(name));
        let picture = small_picture(&eyes.gpu, &mut eyes.painter, &scene);
        picture
            .inspect_err(|error| tracing::warn!("no picture for the save: {error}"))
            .ok()
    }

    /// Writes the save that the player goes on from the next time.
    pub fn save_for_later(&mut self) {
        let picture = self.small_picture();
        self.play.save_for_later(picture.as_deref());
    }

    /// Keeps what was reached also when the player does not leave as they should.
    fn keep(&mut self, now: Duration) {
        let Some(story) = self.play.story() else {
            return;
        };
        let reached = Reached {
            scenes: self.play.scenes(),
            line: story.line().and_then(|line| line.id),
            chooses: story.menu().is_some(),
        };
        let pause = if reached.chooses { KEEP_CHOICE } else { KEEP };
        let (then, last) = &self.kept;
        if now.saturating_sub(*then) < pause || last.as_ref() == Some(&reached) {
            return;
        }
        self.kept = (now, Some(reached));
        // The one that waits below it was kept when this began.
        if !self.play.replays() {
            self.save_for_later();
        }
    }

    /// The game runs, so its mods do not break it.
    fn settle_mods(&self) {
        if self.stays_shut {
            return;
        }
        if let Some(shelf) = self.play.shelf() {
            shelf.settle();
        }
    }

    /// Installs a mod and shows what came of it.
    pub fn add_mod(&mut self, source: Box<dyn RandomRead>, now: Duration) {
        if self.menus.add_mod(&self.play, source) {
            self.held = None;
            self.paused.get_or_insert(now);
            self.changed = true;
        }
    }

    /// Leaves the story for the title.
    fn leave(&mut self, now: Duration) {
        self.save_for_later();
        let Some(reopen) = &self.reopen else {
            self.over = true;
            return;
        };
        match reopen() {
            Ok(play) => {
                self.play = play;
                self.opened = now;
                self.paused = None;
                self.menus = Menus::at_title(&mut self.play);
                if let Some(eyes) = &mut self.eyes {
                    eyes.small = SmallAhead::default();
                }
                self.talk = Talk::default();
                self.motion = Motion::default();
                self.films.clear();
                self.films_over.clear();
                self.talk.refresh(&self.play, now);
                self.told = now;
                self.wheel = 0.0;
                self.ahead.clear();
                self.changed = true;
            }
            Err(error) => {
                tracing::error!("{error}");
                self.stays_shut = true;
                self.over = true;
            }
        }
    }

    /// The end of what the player sees again: the game that waited goes on, or the list is there
    /// from which it began.
    fn come_back(&mut self, now: Duration) {
        let list = self.play.replay_list();
        if self.play.leave_replay() {
            self.go_on(now);
            self.talk.refresh(&self.play, now);
            self.changed = true;
            return;
        }
        if self.reopen.is_none() {
            // Without a title there is only the list.
            self.menus.show(&self.play, list);
            self.paused.get_or_insert(now);
            self.changed = true;
            return;
        }
        self.leave(now);
        if self.menus.name() == Some("title") {
            self.menus.show(&self.play, list);
        }
    }

    /// Does what the chosen button of a screen is for.
    fn press(&mut self, window: &dyn Surface, now: Duration) {
        let wish = self.menus.press(&mut self.play);
        self.grant(window, now, wish);
    }

    /// Does what a button outside of the menus is for.
    fn act(&mut self, window: &dyn Surface, now: Duration, action: &Action) {
        let wish = self.menus.act(&mut self.play, action);
        if self.menus.name().is_some() {
            self.held = None;
            self.paused.get_or_insert(now);
        }
        self.grant(window, now, wish);
    }

    fn grant(&mut self, window: &dyn Surface, now: Duration, wish: Option<Wish>) {
        self.go_on(now);
        match wish {
            Some(Wish::Title) => return self.leave(now),
            Some(Wish::Return) => return self.come_back(now),
            Some(Wish::Quit) => {
                self.save_for_later();
                self.over = true;
            }
            Some(Wish::Save(slot)) => {
                let picture = self.small_picture();
                let done = self.play.save_now(&slot, picture.as_deref());
                self.menus.saved(&mut self.play, done);
                self.go_on(now);
            }
            Some(Wish::Fullscreen) => self.fill_screen(window),
            Some(Wish::Report) => match &self.report {
                Some(report) => report(),
                None => tracing::warn!("`report` has nothing to show"),
            },
            Some(Wish::Auto) if self.talk.pace() == Pace::Auto => {
                self.talk.set_pace(Pace::Own, now);
            }
            Some(Wish::Auto) => self.talk.set_pace(Pace::Auto, now),
            Some(Wish::Hold(item)) => self.talk.hold(&self.play, now, Some(&item)),
            Some(Wish::Skip) => self.talk.set_pace(self.talk.skipping(), now),
            None => {}
        }
        self.talk.refresh(&self.play, now);
        self.changed = true;
    }

    /// Fills the screen, or no longer. It is so again the next time.
    fn fill_screen(&mut self, window: &dyn Surface) {
        let on = !window.fullscreen();
        window.set_fullscreen(on);
        self.play.set(FULLSCREEN, Some(Value::Bool(on)));
    }

    /// Whether the window fills the screen: what the player chose the last time, or what the
    /// project says.
    pub fn fullscreen(&self) -> bool {
        self.play.setting(FULLSCREEN) != Some(&Value::Bool(false))
    }

    /// Closes a screen. At the title it is asked whether that is the end.
    fn close(&mut self, now: Duration) {
        if self.menus.name() == Some("title") {
            self.menus.show(&self.play, "quit");
        } else {
            self.menus.close(&mut self.play);
            self.go_on(now);
        }
        self.changed = true;
    }

    /// Finds out where the buttons are when nothing was drawn since the screen changed. Without
    /// that a quick click would meet nothing.
    fn settle(&mut self) {
        if std::mem::take(&mut self.changed) {
            self.look();
        }
        self.lay_out();
    }

    fn lay_out(&mut self) {
        let size = self.play.size().map(|side| side as f32);
        if let (Some(view), Some(eyes)) = (self.menus.view(), &self.eyes) {
            view.lay_out(size, |name| eyes.images.get(name).map(|(_, size)| size));
        }
    }

    /// Puts the knob of the chosen slider at a place, if it is one.
    fn slide_to(&mut self, now: Duration, place: Option<[f32; 2]>) -> bool {
        let done = place.is_some_and(|place| self.menus.slide_to(&mut self.play, place));
        if done {
            self.talk.refresh(&self.play, now);
            self.changed = true;
        }
        done
    }

    /// A pointer while a screen is open.
    fn point(&mut self, window: &dyn Surface, now: Duration, gesture: Gesture) {
        // A mouse tells of many places between two pictures, and a held knob needs only its track.
        if self.sliding && matches!(gesture, Gesture::Drag { .. }) {
            self.lay_out();
        } else {
            self.settle();
        }
        if matches!(gesture, Gesture::Tap { .. }) {
            // Whoever points at something does not press the key that was asked for.
            self.menus.give(&mut self.play, None);
        }
        let place = |play: &Play, at| {
            let view = Viewport::fit(
                play.size().map(|side| side as f32),
                window.size().map(|side| side as f32),
            );
            view.map(|view| view.to_picture(at))
        };
        let on = |this: &mut Self, at| {
            let place = place(&this.play, at);
            let view = this.menus.view();
            place.zip(view).is_some_and(|(at, view)| view.point(at))
        };
        match gesture {
            Gesture::Hover { at } => {
                on(self, at);
            }
            Gesture::Tap {
                button: Button::Main,
                at,
                ..
            } if on(self, at) => {
                if !self.slide_to(now, place(&self.play, at)) {
                    self.press(window, now);
                }
            }
            Gesture::DragStart {
                button: Button::Main,
                kind,
                from,
                ..
            } => {
                let place = place(&self.play, from);
                // A finger that could scroll there scrolls.
                let view = self.menus.view().zip(place);
                let item = view.and_then(|(view, place)| {
                    let free = kind != PointerKind::Touch || !view.grab(place);
                    let (_, open, action) = view.button_at(place).filter(|_| free)?;
                    Some(action).filter(|action| open && takes_out(action))
                });
                if let Some(item) = item {
                    return self.pick_up(window, now, &item, place);
                }
                self.sliding = on(self, from) && self.slide_to(now, place);
                if let (false, Some(place), Some(view)) = (self.sliding, place, self.menus.view()) {
                    view.grab(place);
                }
            }
            Gesture::Drag { at, .. } if self.sliding => {
                self.slide_to(now, place(&self.play, at));
            }
            Gesture::Drag { at, .. } => {
                if let (Some(place), Some(view)) = (place(&self.play, at), self.menus.view()) {
                    view.drag(place);
                }
            }
            Gesture::DragEnd { velocity: [_, y] } => {
                let size = self.play.size().map(|side| side as f32);
                let fit = Viewport::fit(size, window.size().map(|side| side as f32));
                if let (Some(fit), Some(view)) = (fit, self.menus.view()) {
                    view.drop(y / fit.scale);
                }
            }
            Gesture::DragCancel => {
                if let Some(view) = self.menus.view() {
                    view.drop(0.0);
                }
            }
            Gesture::Scroll { at, lines: [_, y] } => {
                if let (Some(place), Some(view)) = (place(&self.play, at), self.menus.view()) {
                    view.wheel(place, y);
                }
            }
            Gesture::Tap {
                button: Button::Second,
                ..
            } => self.close(now),
            _ => {}
        }
    }

    /// A key while a screen is open.
    fn menu_key(&mut self, window: &dyn Surface, now: Duration, key: &Pressed, does: &[Does]) {
        self.settle();
        let is_moving = |code: &str| {
            let known = [
                "Enter",
                "NumpadEnter",
                "Space",
                "Tab",
                "Escape",
                "BrowserBack",
            ];
            known.contains(&code) || code.starts_with("Arrow")
        };
        let code = Self::pad(&key.code).unwrap_or(&key.code);
        if !is_moving(code) && !key.repeat {
            let name = self.menus.name();
            // The key that opened a screen closes it, too.
            let own = [("history", Does::History), ("bag", Does::Bag)];
            let own = own.iter().find(|(own, _)| name == Some(own));
            // The key for a pause does not end the game.
            let pause = name != Some("title") && does.contains(&Does::Pause);
            if pause || own.is_some_and(|(_, own)| does.contains(own)) {
                return self.close(now);
            }
        }
        let none = |menus: &mut Menus| menus.view().is_some_and(|view| view.choose().is_none());
        let way = match code {
            // Whoever holds a controller presses first and looks for the cross afterwards.
            "Enter" | "NumpadEnter" | "Space" if none(&mut self.menus) => Way::Next,
            "ArrowLeft" => Way::Left,
            "ArrowRight" => Way::Right,
            "ArrowUp" => Way::Up,
            "ArrowDown" => Way::Down,
            "Tab" if self.shift => Way::Back,
            "Tab" => Way::Next,
            "Enter" | "NumpadEnter" | "Space" if !key.repeat => {
                self.press(window, now);
                if self.menus.name().is_none() && self.talk.held().is_some() {
                    self.talk.select_next(false);
                }
                return;
            }
            "PageUp" | "PageDown" | "Home" | "End" => {
                let by = match code {
                    "PageUp" => -0.9,
                    "PageDown" => 0.9,
                    "Home" => f32::NEG_INFINITY,
                    _ => f32::INFINITY,
                };
                if let Some(view) = self.menus.view() {
                    view.leap(by);
                }
                return;
            }
            "Escape" | "BrowserBack" if !key.repeat => return self.close(now),
            _ if does.contains(&Does::Fullscreen) && !key.repeat => {
                return self.fill_screen(window);
            }
            _ => return,
        };
        // The knob in the hand of the pointer may be another one than that of the keys.
        self.sliding = false;
        if self.menus.slide(&mut self.play, way) {
            self.talk.refresh(&self.play, now);
            self.changed = true;
        } else {
            self.menus.go(way);
        }
    }

    /// The pointer begins to drag an item out of the bag.
    fn pick_up(
        &mut self,
        window: &dyn Surface,
        now: Duration,
        action: &Action,
        at: Option<[f32; 2]>,
    ) {
        self.act(window, now, action);
        self.carries = self.menus.name().is_none() && self.talk.held().is_some();
        self.talk.carry(at);
    }

    /// Puts what the player holds back into the bag.
    fn put_back(&mut self, now: Duration) {
        self.carries = false;
        self.talk.hold(&self.play, now, None);
        self.changed = true;
    }

    /// Takes an option, unless something is needed for it that the player does not hold.
    fn choose(&mut self, now: Duration, option: usize) {
        if !self.talk.waits(option) {
            self.play.choose(option);
            if self.talk.held().is_some() {
                self.put_back(now);
            }
        }
    }

    /// The pointer moves while it drags an item, or lets it go.
    fn drag_item(&mut self, window: &dyn Surface, now: Duration, gesture: Gesture) {
        match gesture {
            Gesture::Drag { at, .. } | Gesture::Hover { at } => {
                let place = self.place(window, at);
                let covered = self.hud.hover(place);
                self.talk.carry(place);
                self.talk.hover(place.filter(|_| !covered));
            }
            Gesture::DragEnd { .. } => {
                let option = self.talk.selected();
                if let Some(option) = option.filter(|own| self.talk.takes(*own)) {
                    self.choose(now, option);
                }
                self.put_back(now);
                self.step(now);
            }
            _ => self.put_back(now),
        }
    }

    /// All letters of the line, or the next line.
    fn advance(&mut self, now: Duration) {
        if self.talk.typing(now) {
            self.talk.finish(now);
            self.motion.finish();
        } else if self.films_waited_for().any(|one| !one.video.skip) {
            // Its author wants it to be seen to its end.
        } else if !self.play.story().is_none_or(Story::is_over) {
            self.play.advance();
        } else if self.play.replays() {
            self.come_back(now);
        } else if self.reopen.is_some() {
            self.leave(now);
        } else {
            self.play.advance();
        }
    }

    /// The videos that the story waits for.
    fn films_waited_for(&self) -> impl Iterator<Item = &Showing> {
        let eyes = self.eyes.as_ref();
        let eyes = eyes.filter(|_| self.films_scene == self.play.scenes());
        eyes.into_iter().flat_map(|eyes| {
            let films = self.films.iter();
            films.filter(|one| one.video.goes_on && !eyes.images.is_over(one))
        })
    }

    /// Whether the story may go on by itself, as far as the videos are concerned.
    fn films_let_go(&self) -> bool {
        let skips = self.talk.pace().skips();
        // What is said over a video goes on, but not into the next scene.
        let story = self.play.story();
        let more = story.is_some_and(|story| {
            let last = story.scene().and_then(|scene| scene.lines.last());
            story.line().is_some_and(|line| Some(line) != last)
        });
        let holds = |one: &Showing| !(more || skips && one.video.skip);
        !self.films_waited_for().any(holds)
    }

    /// The story goes on at the end of a video, once for each.
    fn follow_films(&mut self, now: Duration) {
        let eyes = self.eyes.as_ref();
        let Some(eyes) = eyes.filter(|_| self.films_scene == self.play.scenes()) else {
            return;
        };
        let over = self.films.iter();
        let mut over = over.filter(|one| one.video.goes_on && eyes.images.is_over(one));
        if over.any(|one| self.films_over.insert(one.object)) {
            self.play.advance();
            self.step(now);
        }
    }

    /// What there is at a place of the window.
    fn spot(&mut self, window: &dyn Surface, at: [f32; 2]) -> Spot {
        let place = self.place(window, at);
        match place.and_then(|place| self.hud.button_at(place)) {
            Some((true, action)) => return Spot::Does(action),
            Some((false, _)) => return Spot::Locked,
            None => {}
        }
        place.map_or(Spot::Empty, |place| self.talk.spot(place))
    }

    /// A place of the window in the picture, once everything in it has its place.
    fn place(&mut self, window: &dyn Surface, at: [f32; 2]) -> Option<[f32; 2]> {
        // How large its pictures are decides where the buttons are.
        if std::mem::take(&mut self.changed) {
            self.look();
        }
        let size = self.play.size().map(|side| side as f32);
        if let Some(eyes) = &self.eyes {
            let talk = &mut self.talk;
            talk.lay_out(size, |name| eyes.images.get(name).map(|(_, size)| size));
            talk.find_places(&self.motion, |name| eyes.images.get(name));
            self.hud
                .lay_out(size, |name| eyes.images.get(name).map(|(_, size)| size));
        }
        let view = Viewport::fit(size, window.size().map(|side| side as f32));
        view.map(|view| view.to_picture(at))
    }

    fn gesture(&mut self, window: &dyn Surface, now: Duration, gesture: Gesture) {
        if matches!(gesture, Gesture::DragEnd { .. } | Gesture::DragCancel) {
            self.sliding = false;
        }
        let swipe = match gesture {
            Gesture::DragEnd { .. } => self.swipe.take(),
            _ => None,
        };
        if self.menus.name().is_some() {
            self.swipe = None;
            return self.point(window, now, gesture);
        }
        // It may have gone back into the bag meanwhile.
        self.carries &= self.talk.held().is_some();
        if self.carries {
            return self.drag_item(window, now, gesture);
        }
        match gesture {
            // Who skips wants to stop with it, not to go on.
            Gesture::Tap { .. } if self.stop_skipping(now) => return,
            Gesture::Tap {
                button: Button::Main,
                at,
                ..
            } => match self.spot(window, at) {
                Spot::Open(option) => self.choose(now, option),
                Spot::Does(action) => return self.act(window, now, &action),
                // A finger does not point before, and nothing would tell why.
                Spot::Locked => {
                    let place = self.place(window, at);
                    let covered = self.hud.hover(place);
                    return self.talk.hover(place.filter(|_| !covered));
                }
                Spot::Empty if self.talk.held().is_some() => return self.put_back(now),
                Spot::Empty => self.advance(now),
            },
            Gesture::Tap {
                button: Button::Second,
                ..
            } if self.talk.held().is_some() => return self.put_back(now),
            Gesture::Tap {
                button: Button::Second,
                ..
            } => return self.pause(now),
            Gesture::Hover { at } => {
                let place = self.place(window, at);
                let covered = self.hud.hover(place);
                self.talk.carry(place);
                return self.talk.hover(place.filter(|_| !covered));
            }
            Gesture::DragStart {
                button: Button::Main,
                from,
                ..
            } if let Spot::Does(action) = self.spot(window, from)
                && takes_out(&action) =>
            {
                let place = self.place(window, from);
                return self.pick_up(window, now, &action, place);
            }
            Gesture::DragStart {
                kind: PointerKind::Touch,
                from,
                ..
            } => {
                self.swipe = Some([from, from]);
                if let Some(place) = self.place(window, from) {
                    self.talk.grab(place);
                }
                return;
            }
            Gesture::Drag { at, .. } => {
                if let Some([_, now]) = &mut self.swipe {
                    *now = at;
                }
                if let Some(place) = self.place(window, at) {
                    self.talk.drag(place);
                }
                return;
            }
            // Another finger, or a mouse in between.
            Gesture::DragCancel | Gesture::DragStart { .. } => {
                self.swipe = None;
                self.talk.drop(0.0);
                if let Gesture::DragStart {
                    button: Button::Main,
                    from,
                    ..
                } = gesture
                    && let Some(place) = self.place(window, from)
                {
                    self.talk.grab(place);
                }
                return;
            }
            Gesture::DragEnd { velocity: [_, y] } => {
                match swipe.and_then(|way| turned(way, window)) {
                    None => {
                        let size = self.play.size().map(|side| side as f32);
                        let fit = Viewport::fit(size, window.size().map(|side| side as f32));
                        return self.talk.drop(fit.map_or(0.0, |fit| y / fit.scale));
                    }
                    Some(_) if self.stop_skipping(now) => return,
                    Some(Page::Next) => self.advance(now),
                    Some(Page::Last) => self.play.back(),
                }
            }
            Gesture::Scroll { at, lines: [_, y] } => {
                if let Some(place) = self.place(window, at)
                    && self.talk.wheel(place, y)
                {
                    self.wheel = 0.0;
                    return;
                }
                // A touchpad sends many small steps for what a wheel does in one.
                self.wheel = (self.wheel + y).max(0.0);
                if self.wheel < 1.0 {
                    return;
                }
                self.wheel = 0.0;
                self.play.back();
            }
            _ => return,
        }
        self.step(now);
    }

    /// Ends skipping; whether there was some.
    fn stop_skipping(&mut self, now: Duration) -> bool {
        let skips = matches!(self.talk.pace(), Pace::Skip | Pace::SkipAll);
        if skips {
            self.talk.set_pace(Pace::Own, now);
        }
        skips
    }

    /// The key that skips is no longer held.
    fn let_go(&mut self, now: Duration) {
        if let Some((_, before)) = self.held.take() {
            self.stop_skipping(now);
            if before == Pace::Auto {
                self.talk.set_pace(before, now);
            }
        }
    }

    /// What a button of a game controller is for in a screen: the key that does the same.
    fn pad(code: &str) -> Option<&'static str> {
        Some(match code {
            "GamepadSouth" => "Enter",
            // The one to go back with.
            "GamepadEast" => "Escape",
            "GamepadLeftShoulder" | "GamepadLeftTrigger" => "PageUp",
            "GamepadRightShoulder" | "GamepadRightTrigger" => "PageDown",
            _ => return None,
        })
    }

    fn key(&mut self, window: &dyn Surface, now: Duration, key: &Pressed) {
        let code = key.code.as_str();
        // Also in a menu that opened meanwhile.
        if !key.down && self.held.as_ref().is_some_and(|(held, _)| held == code) {
            self.let_go(now);
        }
        if matches!(code, "ShiftLeft" | "ShiftRight") {
            self.shift = key.down;
        }
        if !key.down {
            return;
        }
        if code != "BrowserBack" {
            self.menus.keyed(&self.play);
        }
        if self.menus.asks() {
            if !key.repeat {
                self.menus
                    .give(&mut self.play, Some((code, key.text.as_deref())));
                self.changed = true;
            }
            return;
        }
        let mut does = keys::does(&self.play, code);
        if self.menus.name().is_some() {
            return self.menu_key(window, now, key, &does.collect::<Vec<_>>());
        }
        if key.repeat {
            return;
        }
        let does = does.find(|does| *does != Does::Bag || has_items(&self.play));
        if does == Some(Does::SkipHeld) {
            let before = self.talk.pace();
            self.held.get_or_insert_with(|| (code.to_owned(), before));
            return self.talk.set_pace(self.talk.skipping(), now);
        }
        if self.stop_skipping(now) {
            return;
        }
        // The first press after an item was taken only puts it back.
        if matches!(code, "Escape" | "BrowserBack" | "GamepadEast") && self.talk.held().is_some() {
            return self.put_back(now);
        }
        match does {
            Some(Does::Advance) => match self.talk.selected() {
                Some(option) => self.choose(now, option),
                // The player looks for a place.
                None if self.talk.held().is_some() => return,
                None => self.advance(now),
            },
            Some(Does::Back) => self.play.back(),
            Some(Does::Bag) => return self.show(now, "bag"),
            Some(Does::Pause) => return self.pause(now),
            Some(Does::History) => return self.show(now, "history"),
            Some(Does::Auto) => {
                let auto = self.talk.pace() == Pace::Auto;
                let pace = if auto { Pace::Own } else { Pace::Auto };
                return self.talk.set_pace(pace, now);
            }
            Some(Does::Skip) => return self.talk.set_pace(self.talk.skipping(), now),
            Some(Does::QuickSave) => {
                let picture = self.small_picture();
                self.play.save_now(QUICK, picture.as_deref());
            }
            Some(Does::QuickLoad) => self.play.load(QUICK),
            Some(Does::Fullscreen) => return self.fill_screen(window),
            Some(Does::SkipHeld) => return,
            None => {
                if code.starts_with("Arrow") {
                    self.talk
                        .select_next(matches!(code, "ArrowUp" | "ArrowLeft"));
                    return;
                }
                let digit = code
                    .strip_prefix("Digit")
                    .or_else(|| code.strip_prefix("Numpad"));
                match digit.and_then(|digit| digit.parse::<usize>().ok()) {
                    Some(number @ 1..=9) => self.choose(now, number - 1),
                    _ => return,
                }
            }
        }
        self.step(now);
    }

    /// Everything there is now, for a player who hears it.
    fn aloud(&mut self) -> Vec<Heard> {
        let mut heard = Vec::new();
        if let Some(card) = self.card.view() {
            let parts = card.parts().into_iter();
            heard.extend(parts.map(|own| Heard {
                live: true,
                ..aloud::part("card", own, Goal::Nothing)
            }));
        }
        let name = self.menus.name().map(str::to_owned);
        if let Some((name, view)) = name.zip(self.menus.view()) {
            heard.extend(aloud::menu(&name, view));
        } else {
            heard.extend(aloud::pictures(&self.play));
            heard.extend(self.talk.aloud(&self.play));
            heard.extend(self.hud.aloud());
        }
        heard
    }

    /// What there is in the window, for a program that reads the screen aloud.
    pub fn told(&mut self, window: &dyn Surface) -> Told {
        let size = self.play.size().map(|side| side as f32);
        let view = Viewport::fit(size, window.size().map(|side| side as f32));
        let heard = self.aloud();
        let at = heard.iter().find(|own| own.chosen).map(|own| own.id);
        let area = |area: Rect| {
            view.map_or([0.0; 4], |view| {
                let Rect { x, y, w, h } = area;
                let [left, top] = [view.area.x, view.area.y];
                let scale = view.scale;
                [left + x * scale, top + y * scale, w * scale, h * scale]
            })
        };
        let parts = heard.into_iter().map(|own| Part {
            id: own.id,
            kind: own.kind,
            name: own.name,
            about: own.about,
            area: area(own.area),
            enabled: own.enabled,
            live: own.live,
        });
        Told {
            title: self.play.title().to_owned(),
            language: self.play.catalog().language().to_owned(),
            parts: parts.collect(),
            at,
        }
    }

    /// A program that reads the screen aloud wants something.
    fn asked(&mut self, window: &dyn Surface, now: Duration, ask: Ask) {
        if self.menus.name().is_some() {
            self.settle();
        }
        // It may be gone by now.
        let Some(own) = self.aloud().into_iter().find(|own| own.id == ask.part) else {
            return;
        };
        if let Goal::Part(key) = own.goal {
            return self.ask_menu(window, now, &key, ask.what);
        }
        match (ask.what, own.goal) {
            (Wanted::Press, _) if self.stop_skipping(now) => {}
            (Wanted::Press, Goal::Next) => {
                // All of it was read already.
                if self.talk.typing(now) {
                    self.finish_line(now);
                }
                self.advance(now);
                self.step(now);
            }
            (Wanted::Press, Goal::Option(option)) => {
                self.choose(now, option);
                self.step(now);
            }
            (Wanted::Press, Goal::Does(action)) => self.act(window, now, &action),
            (Wanted::Go, Goal::Option(option)) => {
                self.talk.select(Some(option));
                self.changed = true;
            }
            _ => {}
        }
    }

    /// The same for a part of the screen that is open.
    fn ask_menu(&mut self, window: &dyn Surface, now: Duration, key: &Key, what: Wanted) {
        let Some(view) = self.menus.view() else {
            return;
        };
        view.show_part(key);
        self.changed = true;
        if what == Wanted::Show {
            return;
        }
        view.choose_part(key.part, key.rows.clone());
        self.sliding = false;
        let slid = match what {
            Wanted::More => self.menus.slide(&mut self.play, Way::Right),
            Wanted::Less => self.menus.slide(&mut self.play, Way::Left),
            Wanted::Put(part) => self.menus.put(&mut self.play, part),
            Wanted::Press => return self.press(window, now),
            Wanted::Go | Wanted::Show => false,
        };
        if slid {
            self.talk.refresh(&self.play, now);
            self.changed = true;
        }
    }

    /// Makes sure that the images of the scene are there, and one more.
    fn load(&mut self, more: Option<&str>) {
        let Some(eyes) = &mut self.eyes else {
            return;
        };
        let language = self.play.catalog().language();
        eyes.images.speak(&mut eyes.painter, language);
        let read = self.play.images();
        let shown = self.play.view().into_iter().flat_map(|view| view.images());
        let shown = shown.chain(self.talk.images()).chain(more);
        let moving = self.motion.images(self.film);
        let shown = shown.chain(moving.iter().map(String::as_str));
        let menu = self.menus.view();
        let shown = shown.chain(menu.iter().flat_map(|menu| menu.images()));
        let card = self.card.view();
        let shown = shown.chain(card.iter().flat_map(|card| card.images()));
        let shown = shown.chain(self.hud.images());
        let failed = eyes
            .images
            .prepare(&eyes.gpu, &mut eyes.painter, shown, read);
        for (name, why) in failed {
            tracing::warn!("{name} cannot be shown: {why}");
        }
    }

    /// Loads what the scene needs and makes the list to draw.
    fn look(&mut self) {
        self.hud.refresh(&self.play, self.talk.pace());
        // The picture of the scene before is needed while its images are still there.
        let before = match &self.eyes {
            Some(eyes) => self
                .motion
                .refresh(&self.play, |name| eyes.images.get(name)),
            None => self.motion.refresh(&self.play, |_| None),
        };
        if let Some(before) = before {
            let skips = self.talk.pace().skips();
            let eyes = self.eyes.as_mut().filter(|_| !skips);
            let kept = eyes.is_some_and(|eyes| {
                let Some(size) = eyes.canvas.as_ref().map(Canvas::size) else {
                    return false;
                };
                let kept = keep_before(&eyes.gpu, &mut eyes.painter, &before, size);
                kept.inspect_err(|error| tracing::warn!("a scene changes at once: {error}"))
                    .is_ok()
            });
            if !kept {
                self.motion.finish();
            }
        }
        self.load(None);
        if let Some(eyes) = &self.eyes {
            // The last one is loaded first.
            let ahead = self.play.images_ahead().into_iter();
            let ahead = ahead.chain(self.play.images_here());
            self.ahead = ahead.filter(|name| !eyes.images.knows(name)).collect();
        }
    }
}

impl Player {
    /// Nothing is held down.
    fn let_all_go(&mut self, window: &dyn Surface) {
        let slop = Settings::default().slop * window.scale() as f32;
        self.gestures = Gestures::new(Settings {
            slop,
            ..Settings::default()
        });
    }

    /// Nobody can read small letters on a phone.
    fn fit_letters(&mut self, window: &dyn Surface, now: Duration) {
        if window.size().contains(&0) {
            return;
        }
        let side = window.held().then(|| {
            let [wide, high] = self.play.size().map(|side| side.max(1) as f32);
            let [width, height] = window.size().map(|side| side as f32);
            wide.min(high) * (width / wide).min(height / high) / window.scale().max(0.1) as f32
        });
        if self.play.seen_at(side) {
            self.talk.refresh(&self.play, now);
            self.menus.refill(&self.play);
            self.changed = true;
        }
    }

    /// There is something to draw on, for the first time or again.
    pub fn opened(&mut self, window: &dyn Surface) {
        self.let_all_go(window);
        self.play.rest(self.still);
        self.shown = None;
        self.hidden = false;
        (self.broken, self.busy, self.rest) = (false, None, None);
        if let Some(eyes) = &mut self.eyes {
            // A window has one surface at a time.
            eyes.canvas = None;
            match window.again(&eyes.gpu) {
                Ok(canvas) => {
                    tracing::info!("the window is back");
                    eyes.canvas = Some(canvas);
                }
                Err(error) => {
                    tracing::warn!("{error}; starting anew");
                    self.eyes = None;
                }
            }
        }
        if self.eyes.is_none() {
            match Eyes::open(window, &self.wish) {
                Ok(eyes) => {
                    self.eyes = Some(eyes);
                    self.talk.forget();
                    self.motion.forget();
                    self.menus.forget();
                    self.hud.forget();
                    if let Some(card) = self.card.view() {
                        card.forget();
                    }
                    // Its textures are gone.
                    self.list = DrawList::default();
                }
                Err(error) => {
                    tracing::error!("{error}");
                    self.over = true;
                }
            }
        }
        self.look();
    }

    /// What was drawn on is gone.
    pub fn closed(&mut self) {
        self.settle_mods();
        self.play.rest(true);
        // On a phone the program may never come back.
        self.save_for_later();
        if let Some(eyes) = &mut self.eyes {
            eyes.canvas = None;
        }
    }

    /// The player did something.
    pub fn input(&mut self, window: &dyn Surface, now: Duration, input: WindowInput) {
        match input {
            WindowInput::Pointer(raw) => {
                let mut gestures = Vec::new();
                self.gestures.feed(now, raw, &mut gestures);
                for gesture in gestures {
                    self.gesture(window, now, gesture);
                }
            }
            WindowInput::Key(key) => self.key(window, now, &key),
            WindowInput::Asked(ask) => self.asked(window, now, ask),
            WindowInput::Resized => {
                if let Some(eyes) = &mut self.eyes
                    && let Some(canvas) = &mut eyes.canvas
                {
                    canvas.resize(&eyes.gpu, window.size());
                }
                self.shown = None;
                self.hidden = false;
            }
            WindowInput::Close => self.over = true,
            WindowInput::Dropped(file) => match FileSource::open(&file) {
                Ok(source) => self.add_mod(Box::new(source), now),
                Err(error) => tracing::warn!("{}: {error}", file.display()),
            },
            WindowInput::MouseLeft => {
                self.hud.hover(None);
                self.talk.hover(None);
            }
            // The key that is held is let go elsewhere.
            WindowInput::Focused(false) => {
                self.menus.give(&mut self.play, None);
                self.let_all_go(window);
                if let Some(view) = self.menus.view() {
                    view.drop(0.0);
                }
                self.shift = false;
                self.sliding = false;
                if self.carries {
                    self.put_back(now);
                }
                self.let_go(now);
                self.stop_skipping(now);
            }
            WindowInput::Focused(true) => {}
        }
    }

    /// Lets the game go on. Tells how long nothing happens now.
    pub fn update(&mut self, window: &dyn Surface, now: Duration) -> Next {
        if self.over {
            self.settle_mods();
            return Next::End;
        }
        // Long enough for all that happens once.
        if self.pictures > 0 && now.saturating_sub(self.opened) > SETTLED {
            self.settle_mods();
        }
        // The game goes on with other mods as soon as the player is done with them.
        let done = match self.menus.depth() {
            0 => true,
            depth => depth == 1 && self.menus.name() == Some("title"),
        };
        if done && self.reopen.is_some() && self.play.shelf().is_some_and(|shelf| shelf.changed()) {
            self.leave(now);
        }
        if self.play.left_replay() {
            self.come_back(now);
        }
        if self.menus.tend(&mut self.play) {
            self.changed = true;
        }
        self.fit_letters(window, now);
        if self.pictures == 0 {
            // Nobody could see the first line so far.
            self.talk.begin(now);
        }
        // What nobody could see yet is not over.
        let seen = self.shown.as_ref() == Some(&self.list) && !self.hidden;
        let paused = self.still || self.menus.name().is_some();
        self.talk.listen(self.play.speaks(), now);
        if seen && !paused && self.films_let_go() && self.talk.is_due(now) {
            self.play.advance();
            self.step(now);
        }
        if seen && !paused {
            self.follow_films(now);
            self.keep(now);
        }
        self.talk.count(seen && !paused, now);
        if seen && !paused && self.talk.is_late(now) {
            self.play.be_late();
            self.step(now);
        }
        if !paused && self.talk.tick(now) {
            // There may be a picture in it.
            self.load(None);
        }
        if !paused
            && let Some(blip) = self.talk.blip(now)
            && !self.hidden
        {
            self.play.blip(blip);
        }
        if !self.hidden && self.eyes.is_some() && self.card.refresh(&mut self.play, now) {
            self.load(None);
        }
        if std::mem::take(&mut self.changed) {
            self.look();
        }
        if let Some(time) = self.busy.take() {
            self.rest = Some(now + time);
        }
        if let Some(end) = self.rest {
            if now < end {
                return Next::After(end - now);
            }
            self.rest = None;
        }
        if std::mem::take(&mut self.broken) {
            self.opened(window);
        }
        // A pause does not count, and neither does the time that images took to load.
        let most = self.motion.wait().into_iter().chain(self.films_wait).min();
        let most = most.unwrap_or_default() + STRIDE;
        let time = now.saturating_sub(self.filmed).min(most);
        self.filmed = now;
        if !paused {
            self.film += time;
        }
        if self.talk.pace().skips() {
            self.motion.finish();
        }
        self.motion
            .set_talking(self.talk.typing(self.paused.unwrap_or(now)));
        let eyes = self.eyes.as_ref();
        if eyes.is_some_and(|eyes| self.motion.lacks(self.film, |name| eyes.images.knows(name))) {
            self.load(None);
        }
        self.films = self.motion.films(self.film);
        let scene = self.play.scenes();
        if std::mem::replace(&mut self.films_scene, scene) != scene {
            self.films_over.clear();
        }
        if let Some(eyes) = &mut self.eyes {
            let played = eyes
                .images
                .play(&eyes.gpu, &mut eyes.painter, &self.films, false, None);
            self.films_wait = played.wait;
            for (name, why) in played.failed {
                tracing::warn!("{name} cannot be shown: {why}");
            }
            if played.changed {
                self.shown = None;
            }
            // Nobody understands what rushes by.
            let heard = !paused && !self.hidden && !self.talk.pace().skips();
            let heard = eyes.images.heard(&self.films).filter(|_| heard);
            let play = &mut self.play;
            self.tracks
                .follow(now, heard, |slot, sound| play.accompany(slot, sound));
        }
        if let Some(eyes) = &mut self.eyes {
            self.scene = self.motion.draw(self.film, |name| eyes.images.get(name));
            if !self.motion.changes() {
                eyes.painter.remove_image(Motion::BEFORE);
            }
            let (scene, talk) = (&self.scene, &mut self.talk);
            talk.find_places(&self.motion, |name| eyes.images.get(name));
            let clock = self.paused.unwrap_or(now);
            self.list = compose(scene, talk, clock, window.size(), &eyes.images);
            self.hud
                .draw(&mut self.list, clock, window.size(), &eyes.images);
            let side = window.size().map(|side| side as f32);
            if let Some(view) = Viewport::fit(self.list.size, side) {
                let quads = &mut self.list.quads;
                let image = |name: &str| eyes.images.get(name);
                self.talk.draw_hand(clock, view.scale, image, quads);
            }
            let mut parts = self.talk.new_parts();
            parts.extend(self.motion.new_parts());
            parts.extend(self.hud.new_parts());
            if let Some(menu) = self.menus.view() {
                overlay(&mut self.list, menu, now, window.size(), &eyes.images);
                parts.extend(menu.new_parts());
            }
            self.card
                .draw(&mut self.list, now, window.size(), &eyes.images);
            if let Some(card) = self.card.view() {
                parts.extend(card.new_parts());
            }
            for part in parts {
                if let Err(error) = eyes.painter.set_part(&eyes.gpu, &part) {
                    tracing::warn!("letters cannot be shown: {error}");
                }
            }
        }
        if self.shown.as_ref() != Some(&self.list) {
            self.tell_boxes();
            window.redraw();
        } else if let Some(name) = self.ahead.pop() {
            // One at a time while the player reads, so that a click never waits for long.
            self.load(Some(&name));
            return Next::After(Duration::ZERO);
        }
        let mut coming = false;
        if !WAITS
            && self.play.playing()
            && let Some(eyes) = &mut self.eyes
        {
            let scene = self.motion.still(|name| eyes.images.get(name));
            coming = eyes.small.work(&eyes.gpu, &mut eyes.painter, scene);
        }
        let wait = match self.menus.view() {
            Some(menu) if menu.moves() => Some(FRAME),
            Some(_) => self.menus.listens().then_some(BEAT),
            None => {
                let hud = self.hud.moves().then_some(FRAME);
                let over = |eyes: &Eyes| {
                    let mut films = self.films.iter().filter(|one| one.video.goes_on);
                    films.any(|one| {
                        eyes.images.is_over(one) && !self.films_over.contains(&one.object)
                    })
                };
                // The story goes on as soon as the end was seen.
                let over = self.eyes.as_ref().is_some_and(over);
                let films = if over { Some(FRAME) } else { self.films_wait };
                let films = films.filter(|_| !paused);
                let waits = [self.motion.wait(), self.talk.wait(now), hud, films];
                waits.into_iter().flatten().min()
            }
        };
        let card = self.eyes.as_ref().and_then(|_| self.card.wait(now));
        let wait = wait.into_iter().chain(card).min();
        let wait = match coming {
            true => Some(wait.map_or(SOON, |wait| wait.min(SOON))),
            false => wait,
        };
        match wait {
            // The system tells when the window can be seen again.
            Some(time) if !self.hidden => Next::After(time),
            _ => Next::Wait,
        }
    }

    /// Draws what there is to see.
    pub fn draw(&mut self, window: &dyn Surface) {
        let Some(eyes) = &mut self.eyes else {
            return;
        };
        let Some(canvas) = &mut eyes.canvas else {
            return;
        };
        let before = || window.before_show();
        let done = canvas.show(&eyes.gpu, &mut eyes.painter, &self.list, before);
        match done {
            _ if eyes.gpu.lost() => {
                self.eyes = None;
                self.try_again();
            }
            Ok(Shown::Hidden) => {
                self.hidden = true;
                self.shown = Some(self.list.clone());
            }
            Ok(Shown::Now(_)) => {
                self.failed = 0;
                self.hidden = false;
                self.shown = Some(self.list.clone());
                self.pictures += 1;
                if self.pictures == 1 {
                    tracing::info!("the first picture is there");
                }
            }
            Ok(Shown::Later) => self.busy = Some(BUSY),
            Err(error) => {
                tracing::warn!("{error}");
                eyes.canvas = None;
                self.try_again();
            }
        }
    }
}

impl WindowApp for Player {
    fn opened(&mut self, window: &Window) {
        self.opened(window);
    }

    fn closed(&mut self) {
        self.closed();
    }

    fn input(&mut self, window: &Window, now: Duration, input: WindowInput) {
        self.input(window, now, input);
    }

    fn update(&mut self, window: &Window, now: Duration) -> Next {
        self.update(window, now)
    }

    fn draw(&mut self, window: &Window) {
        self.draw(window);
    }

    fn told(&mut self, window: &Window) -> Told {
        self.told(window)
    }
}
