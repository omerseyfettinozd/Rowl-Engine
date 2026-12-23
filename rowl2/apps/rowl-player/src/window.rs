use std::time::Duration;

use rowl_frame::{DrawList, Viewport};
use rowl_platform::input::{Button, Gesture, Gestures, Settings};
use rowl_platform::window::{Key, Next, Window, WindowApp, WindowInput};
use rowl_render::{Gpu, GpuWish, Images, Painter, RenderError, Screen, Shown};

use rowl_stage::{Pace, Play, Spot, Talk, compose};

/// Pictures that are not shown may take so much memory of the graphics card.
const IMAGE_BUDGET: u64 = 256 << 20;
/// How long the system gets when it cannot take a picture.
const BUSY: Duration = Duration::from_millis(16);

/// How often in a row drawing may fail before the player gives up, and the time in between.
const TRIES: u32 = 10;
const AGAIN: Duration = Duration::from_millis(200);
/// The longest time the game is told at once; nothing moves while the player only reads.
const LONGEST: Duration = Duration::from_millis(100);

/// The slot of the quick save.
const QUICK: &str = "quick";

/// Everything that draws. It is made anew when the graphics card was lost.
struct Eyes {
    gpu: Gpu,
    painter: Painter,
    images: Images,
    /// `None` while the system has taken the window away.
    screen: Option<Screen>,
}

impl Eyes {
    fn open(window: &Window, wish: &GpuWish) -> Result<Self, RenderError> {
        let opening = Gpu::for_window(window.handle(), window.size(), wish);
        let (gpu, screen) = pollster::block_on(opening)?;
        tracing::info!("drawing with {}", gpu.name);
        Ok(Self {
            painter: Painter::new(&gpu)?,
            images: Images::new(IMAGE_BUDGET),
            screen: Some(screen),
            gpu,
        })
    }
}

/// A game in a window.
pub struct Player {
    play: Play,
    talk: Talk,
    wish: GpuWish,
    eyes: Option<Eyes>,
    gestures: Gestures,
    /// While the key that skips is held: how the story went before.
    held: Option<Pace>,
    /// How far the wheel was turned since the last step back, in lines.
    wheel: f32,
    /// When the game was last told the time.
    told: Duration,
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
    /// The graphics card or the surface of the window has to be opened again.
    broken: bool,
    over: bool,
    /// How many pictures were shown.
    pictures: u64,
}

impl Player {
    /// Shows a game that has started.
    pub fn new(play: Play, wish: GpuWish) -> Self {
        let mut talk = Talk::default();
        talk.refresh(&play, Duration::ZERO);
        Self {
            play,
            talk,
            wish,
            eyes: None,
            gestures: Gestures::new(Settings::default()),
            held: None,
            wheel: 0.0,
            told: Duration::ZERO,
            changed: false,
            ahead: Vec::new(),
            shown: None,
            scene: DrawList::default(),
            list: DrawList::default(),
            busy: None,
            rest: None,
            hidden: false,
            failed: 0,
            broken: false,
            over: false,
            pictures: 0,
        }
    }

    /// How many pictures were shown so far.
    pub(crate) fn pictures(&self) -> u64 {
        self.pictures
    }

    /// The graphics card in use.
    pub(crate) fn graphics(&self) -> &str {
        self.eyes.as_ref().map_or("", |eyes| &eyes.gpu.name)
    }

    /// Whether the window shows everything there is and nothing is left to do.
    pub(crate) fn idle(&self) -> bool {
        let done = self.shown.as_ref() == Some(&self.list) && self.ahead.is_empty();
        done && !self.changed && !self.broken && self.busy.is_none() && self.rest.is_none()
    }

    /// Marks an option if there are any.
    pub(crate) fn choose_any(&mut self) {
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

    /// All letters of the line, or the next line.
    fn advance(&mut self, now: Duration) {
        if self.talk.typing(now) {
            self.talk.finish(now);
        } else {
            self.play.advance();
        }
    }

    /// What there is at a place of the window.
    fn spot(&self, window: &Window, at: [f32; 2]) -> Spot {
        let size = self.play.size().map(|side| side as f32);
        let view = Viewport::fit(size, window.size().map(|side| side as f32));
        view.map_or(Spot::Empty, |view| self.talk.spot(view.to_picture(at)))
    }

    fn gesture(&mut self, window: &Window, now: Duration, gesture: Gesture) {
        match gesture {
            // Who skips wants to stop with it, not to go on.
            Gesture::Tap { .. } if self.stop_skipping(now) => return,
            Gesture::Tap {
                button: Button::Main,
                at,
                ..
            } => match self.spot(window, at) {
                Spot::Open(option) => self.play.choose(option),
                Spot::Locked => return,
                Spot::Empty => self.advance(now),
            },
            Gesture::Hover { at } => {
                return self.talk.select(match self.spot(window, at) {
                    Spot::Open(option) => Some(option),
                    Spot::Locked | Spot::Empty => None,
                });
            }
            Gesture::Scroll { lines: [_, y], .. } => {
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
        if let Some(before) = self.held.take() {
            self.stop_skipping(now);
            if before == Pace::Auto {
                self.talk.set_pace(before, now);
            }
        }
    }

    /// This way through the story, or the usual one if it is on already.
    fn toggle(&mut self, pace: Pace, now: Duration) {
        let on = self.talk.pace() == pace;
        self.talk.set_pace(if on { Pace::Own } else { pace }, now);
    }

    fn key(&mut self, window: &Window, now: Duration, key: &Key) {
        let hold = matches!(key.code.as_str(), "ControlLeft" | "ControlRight");
        if hold && !key.down {
            self.let_go(now);
        }
        if !key.down || key.repeat {
            return;
        }
        if hold {
            self.held.get_or_insert(self.talk.pace());
            return self.talk.set_pace(Pace::Skip, now);
        }
        if key.code != "Tab" && self.stop_skipping(now) {
            return;
        }
        match key.code.as_str() {
            "Enter" | "NumpadEnter" | "Space" => match self.talk.selected() {
                Some(option) => self.play.choose(option),
                None => self.advance(now),
            },
            "ArrowDown" | "ArrowUp" => {
                self.talk.select_next(key.code == "ArrowUp");
                return;
            }
            // The key of a phone that goes back.
            "Backspace" | "PageUp" | "BrowserBack" => self.play.back(),
            "KeyA" => return self.toggle(Pace::Auto, now),
            "Tab" => return self.toggle(Pace::Skip, now),
            "F5" => self.play.save(QUICK),
            "F9" => self.play.load(QUICK),
            "F11" => return window.set_fullscreen(!window.fullscreen()),
            code => {
                let digit = code
                    .strip_prefix("Digit")
                    .or_else(|| code.strip_prefix("Numpad"));
                match digit.and_then(|digit| digit.parse::<usize>().ok()) {
                    Some(number @ 1..=9) => self.play.choose(number - 1),
                    _ => return,
                }
            }
        }
        self.step(now);
    }

    /// Makes sure that the images of the scene are there, and one more.
    fn load(&mut self, more: Option<&str>) {
        let (Some(eyes), Some(view)) = (&mut self.eyes, self.play.view()) else {
            return;
        };
        let files = self.play.files();
        let read = |name: &str| files.asset(name).map_err(|error| error.to_string());
        let shown = view.images().into_iter();
        let shown = shown.chain(self.talk.images()).chain(more);
        let failed = eyes
            .images
            .prepare(&eyes.gpu, &mut eyes.painter, shown, read);
        for (name, why) in failed {
            tracing::warn!("{name} cannot be shown: {why}");
        }
    }

    /// Loads what the scene needs and makes the list to draw.
    fn look(&mut self) {
        self.load(None);
        if let (Some(eyes), Some(view)) = (&self.eyes, self.play.view()) {
            self.scene = view.draw_list(|name| eyes.images.get(name));
            let ahead = self.play.images_ahead().into_iter();
            let new = ahead.filter(|name| eyes.images.get(name).is_none());
            self.ahead = new.map(str::to_owned).collect();
        }
    }
}

impl WindowApp for Player {
    fn opened(&mut self, window: &Window) {
        let slop = Settings::default().slop * window.scale() as f32;
        self.gestures = Gestures::new(Settings {
            slop,
            ..Settings::default()
        });
        self.shown = None;
        self.hidden = false;
        (self.broken, self.busy, self.rest) = (false, None, None);
        if let Some(eyes) = &mut self.eyes {
            // A window has one surface at a time.
            eyes.screen = None;
            match eyes.gpu.screen(window.handle(), window.size()) {
                Ok(screen) => {
                    tracing::info!("the window is back");
                    eyes.screen = Some(screen);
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

    fn closed(&mut self) {
        self.play.flush();
        if let Some(eyes) = &mut self.eyes {
            eyes.screen = None;
        }
    }

    fn input(&mut self, window: &Window, now: Duration, input: WindowInput) {
        match input {
            WindowInput::Pointer(raw) => {
                let mut gestures = Vec::new();
                self.gestures.feed(now, raw, &mut gestures);
                for gesture in gestures {
                    self.gesture(window, now, gesture);
                }
            }
            WindowInput::Key(key) => self.key(window, now, &key),
            WindowInput::Resized => {
                let screen = self.eyes.as_mut().and_then(|eyes| {
                    let screen = eyes.screen.as_mut()?;
                    Some((&eyes.gpu, screen))
                });
                if let Some((gpu, screen)) = screen {
                    screen.resize(gpu, window.size());
                }
                self.shown = None;
                self.hidden = false;
            }
            WindowInput::Close => self.over = true,
            WindowInput::MouseLeft => self.talk.select(None),
            // The key that is held is let go elsewhere.
            WindowInput::Focused(false) => {
                self.let_go(now);
                self.stop_skipping(now);
            }
            WindowInput::Focused(true) => {}
        }
    }

    fn update(&mut self, window: &Window, now: Duration) -> Next {
        if self.over {
            return Next::End;
        }
        if self.pictures == 0 {
            // Nobody could see the first line so far.
            self.talk.begin(now);
        }
        // What nobody could see yet is not over.
        let seen = self.shown.as_ref() == Some(&self.list) && !self.hidden;
        if seen && self.talk.is_due(now) {
            self.play.advance();
            self.step(now);
        }
        if let Some(blip) = self.talk.blip(now)
            && !self.hidden
        {
            self.play.blip(blip);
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
        if let Some(eyes) = &mut self.eyes {
            let (scene, talk) = (&self.scene, &mut self.talk);
            self.list = compose(scene, talk, now, window.size(), &eyes.images);
            for part in self.talk.new_parts() {
                if let Err(error) = eyes.painter.set_part(&eyes.gpu, &part) {
                    tracing::warn!("letters cannot be shown: {error}");
                }
            }
        }
        if self.shown.as_ref() != Some(&self.list) {
            window.redraw();
        } else if let Some(name) = self.ahead.pop() {
            // One at a time while the player reads, so that a click never waits for long.
            self.load(Some(&name));
            return Next::After(Duration::ZERO);
        }
        match self.talk.wait(now) {
            // The system tells when the window can be seen again.
            Some(time) if !self.hidden => Next::After(time),
            _ => Next::Wait,
        }
    }

    fn draw(&mut self, window: &Window) {
        let Some(eyes) = &mut self.eyes else {
            return;
        };
        let Some(screen) = &mut eyes.screen else {
            return;
        };
        let before = || window.before_show();
        let done = eyes.painter.show(&eyes.gpu, screen, &self.list, before);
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
                eyes.screen = None;
                self.try_again();
            }
        }
    }
}
