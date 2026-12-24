//! The whole player, played with keys and with the buttons of a game controller.
#![deny(unsafe_code)]

mod common;

use std::cell::Cell;
use std::sync::Arc;
use std::time::Duration;

use common::{Folder, id, line, project, scene};
use rowl_audio::Silence;
use rowl_game::Files;
use rowl_platform::window::{Key, WindowInput};
use rowl_platform::{MemoryStorage, Storage};
use rowl_render::{Gpu, GpuWish, RenderError};
use rowl_stage::{Canvas, Play, Player, Setup, Sheet, Surface};

#[derive(Default)]
struct Wall {
    full: Cell<bool>,
    sheet: Sheet,
}

impl Surface for Wall {
    fn size(&self) -> [u32; 2] {
        [320, 180]
    }
    fn scale(&self) -> f64 {
        1.0
    }
    fn redraw(&self) {}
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

struct Seat {
    player: Player,
    wall: Wall,
    now: Duration,
}

impl Seat {
    fn new(folder: &Folder, saves: &Arc<MemoryStorage>) -> Self {
        let files = Files::open(&folder.0).unwrap();
        let saves = Arc::clone(saves);
        let reopen = move || {
            Play::open(Setup {
                languages: vec!["en".to_owned()],
                files: files.clone(),
                saves: Arc::clone(&saves) as Arc<dyn Storage>,
                device: id("device"),
                scene: None,
                speaker: Box::new(|_| Box::new(Silence)),
            })
        };
        let player = Player::with_title(Box::new(reopen), GpuWish::default()).unwrap();
        let mut seat = Self {
            player,
            wall: Wall::default(),
            now: Duration::ZERO,
        };
        seat.player.opened(&seat.wall);
        seat.go(1);
        seat
    }

    /// Time goes on, in so many steps.
    fn go(&mut self, steps: u32) {
        for _ in 0..steps {
            self.now += Duration::from_millis(50);
            self.player.update(&self.wall, self.now);
            self.player.draw(&self.wall);
        }
    }

    fn turn(&mut self, code: &str, down: bool) {
        let key = Key {
            code: code.to_owned(),
            down,
            repeat: false,
            text: None,
        };
        let input = WindowInput::Key(key);
        self.player.input(&self.wall, self.now, input);
        self.go(1);
    }

    fn press(&mut self, code: &str) -> Option<&str> {
        self.turn(code, true);
        self.turn(code, false);
        self.player.screen()
    }

    fn scene(&self) -> String {
        format!("{:?}", self.player.play().story().unwrap().scene())
    }
}

fn game() -> Folder {
    let scenes = ["a", "b", "c", "d"];
    let next = [&["b"][..], &["c"], &["d"], &[]];
    let scenes = scenes.iter().zip(next);
    let scenes = scenes.map(|(name, next)| scene(name, &[line(name)], next));
    project("keys", scenes.collect())
}

#[test]
fn a_game_is_played_with_a_controller_alone() {
    let folder = game();
    let mut seat = Seat::new(&folder, &Arc::default());
    assert_eq!(seat.player.screen(), Some("title"));
    // The first one only takes the first button.
    assert_eq!(seat.press("GamepadSouth"), Some("title"));
    assert_eq!(seat.press("GamepadSouth"), None);
    seat.go(40);
    let first = seat.scene();
    seat.press("GamepadSouth");
    seat.go(40);
    let second = seat.scene();
    assert_ne!(first, second);
    // Back by a line, and on again.
    seat.press("GamepadLeftShoulder");
    assert_eq!(seat.scene(), first);

    assert_eq!(seat.press("GamepadStart"), Some("pause"));
    assert_eq!(seat.press("GamepadEast"), None);
    assert_eq!(seat.press("GamepadEast"), Some("pause"));
    assert_eq!(seat.press("GamepadStart"), None);
    assert_eq!(seat.press("GamepadSelect"), Some("history"));
    // What is for the story does nothing here.
    assert_eq!(seat.press("GamepadWest"), Some("history"));
    assert_eq!(seat.press("GamepadNorth"), Some("history"));
    assert_eq!(seat.press("GamepadSelect"), None);
    assert_eq!(seat.press("GamepadNothing"), None);
    assert_eq!(seat.scene(), first);

    // It goes on by itself.
    seat.press("GamepadWest");
    seat.go(200);
    assert_ne!(seat.scene(), first);
}

#[test]
fn a_window_is_as_it_was_the_last_time() {
    let folder = game();
    let saves = Arc::default();
    let mut seat = Seat::new(&folder, &saves);
    assert!(seat.player.fullscreen());
    seat.wall.full.set(true);
    seat.press("F11");
    assert!(!seat.wall.full.get());
    seat.player.closed();
    drop(seat);
    let mut seat = Seat::new(&folder, &saves);
    assert!(!seat.player.fullscreen());
    seat.press("F11");
    assert!(seat.wall.full.get() && seat.player.fullscreen());
}

#[test]
fn a_shoulder_skips_as_long_as_it_is_held() {
    let folder = game();
    let mut seat = Seat::new(&folder, &Arc::default());
    seat.press("GamepadSouth");
    seat.press("GamepadSouth");
    seat.go(2);
    let first = seat.scene();
    // Lines that were never read stop it, so they are read once.
    for _ in 0..4 {
        seat.press("GamepadSouth");
        seat.go(4);
    }
    while seat.scene() != first {
        assert_eq!(seat.press("GamepadLeftShoulder"), None);
    }
    seat.turn("GamepadRightShoulder", true);
    seat.go(40);
    let far = seat.scene();
    assert_ne!(far, first);
    // It ends when a screen is open as well.
    seat.press("GamepadStart");
    seat.turn("GamepadRightShoulder", false);
    seat.press("GamepadStart");
    while seat.scene() != first {
        seat.press("GamepadLeftShoulder");
    }
    seat.go(40);
    assert_eq!(seat.scene(), first);
}
