use std::time::Duration;

use rowl_frame::DrawList;
use rowl_platform::input::{Button, Gesture, Gestures, Settings};
use rowl_platform::window::{Key, Next, Window, WindowApp, WindowInput};
use rowl_render::{Gpu, GpuWish, Images, Painter, RenderError, Screen, Shown};

use crate::play::Play;

/// Pictures that are not shown may take so much memory of the graphics card.
const IMAGE_BUDGET: u64 = 256 << 20;
/// How long the system gets when it cannot take a picture.
const BUSY: Duration = Duration::from_millis(16);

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
    wish: GpuWish,
    eyes: Option<Eyes>,
    gestures: Gestures,
    /// When the game was last told the time.
    told: Duration,
    /// Something happened that the game has not seen yet.
    waiting: bool,
    /// Images of the next scenes that are still to be loaded.
    ahead: Vec<String>,
    /// What the window shows.
    shown: Option<DrawList>,
    list: DrawList,
    busy: bool,
    over: bool,
    first: bool,
}

impl Player {
    /// Shows a game that has started.
    pub fn new(play: Play, wish: GpuWish) -> Self {
        Self {
            play,
            wish,
            eyes: None,
            gestures: Gestures::new(Settings::default()),
            told: Duration::ZERO,
            waiting: false,
            ahead: Vec::new(),
            shown: None,
            list: DrawList::default(),
            busy: false,
            over: false,
            first: true,
        }
    }

    fn gesture(&mut self, gesture: Gesture) {
        match gesture {
            Gesture::Tap {
                button: Button::Main,
                ..
            } => self.play.advance(),
            Gesture::Scroll { lines: [_, y], .. } if y > 0.0 => self.play.back(),
            _ => return,
        }
        self.waiting = true;
    }

    fn key(&mut self, window: &Window, key: &Key) {
        if !key.down || key.repeat {
            return;
        }
        match key.code.as_str() {
            "Enter" | "NumpadEnter" | "Space" => self.play.advance(),
            "Backspace" | "PageUp" => self.play.back(),
            "F5" => self.play.save(QUICK),
            "F9" => self.play.load(QUICK),
            "F11" => window.set_fullscreen(!window.fullscreen()),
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
        self.waiting = true;
    }

    /// Makes sure that the images of the scene are there, and one more.
    fn load(&mut self, more: Option<&str>) {
        let (Some(eyes), Some(view)) = (&mut self.eyes, self.play.view()) else {
            return;
        };
        let files = self.play.files();
        let read = |name: &str| files.asset(name).map_err(|error| error.to_string());
        let shown = view.images().into_iter().chain(more);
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
            self.list = view.draw_list(|name| eyes.images.get(name));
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
        if let Some(eyes) = &mut self.eyes {
            match eyes.gpu.screen(window.handle(), window.size()) {
                Ok(screen) => eyes.screen = Some(screen),
                Err(error) => {
                    tracing::warn!("{error}; starting anew");
                    self.eyes = None;
                }
            }
        }
        if self.eyes.is_none() {
            match Eyes::open(window, &self.wish) {
                Ok(eyes) => self.eyes = Some(eyes),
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
                    self.gesture(gesture);
                }
            }
            WindowInput::Key(key) => self.key(window, &key),
            WindowInput::Resized => {
                let screen = self.eyes.as_mut().and_then(|eyes| {
                    let screen = eyes.screen.as_mut()?;
                    Some((&eyes.gpu, screen))
                });
                if let Some((gpu, screen)) = screen {
                    screen.resize(gpu, window.size());
                }
                self.shown = None;
            }
            WindowInput::Close => self.over = true,
            WindowInput::MouseLeft | WindowInput::Focused(_) => {}
        }
    }

    fn update(&mut self, window: &Window, now: Duration) -> Next {
        if self.over {
            return Next::End;
        }
        if std::mem::take(&mut self.waiting) {
            let passed = now.saturating_sub(self.told);
            self.told = now;
            self.play.step(passed.as_secs_f64());
            self.look();
        }
        if std::mem::take(&mut self.busy) {
            return Next::After(BUSY);
        }
        if self.shown.as_ref() != Some(&self.list) {
            window.redraw();
        } else if let Some(name) = self.ahead.pop() {
            // One at a time while the player reads, so that a click never waits for long.
            self.load(Some(&name));
            return Next::After(Duration::ZERO);
        }
        Next::Wait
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
                self.opened(window);
            }
            // The system tells when the window can be seen again.
            Ok(Shown::Now(_) | Shown::Hidden) => {
                self.shown = Some(self.list.clone());
                if std::mem::take(&mut self.first) {
                    tracing::info!("the first picture is there");
                }
            }
            Ok(Shown::Later) => self.busy = true,
            Err(error) => {
                tracing::warn!("{error}");
                eyes.screen = None;
                self.opened(window);
            }
        }
    }
}
