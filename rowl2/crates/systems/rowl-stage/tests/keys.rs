//! The whole player, played with keys and with the buttons of a game controller.
#![deny(unsafe_code)]

mod common;

use std::cell::Cell;
use std::sync::Arc;
use std::time::Duration;

use common::{Folder, id, line, object, project, scene};
use rowl_audio::Silence;
use rowl_game::{Files, Shelf, ShelfRules};
use rowl_platform::input::{Button, Pointer, PointerKind, Raw};
use rowl_platform::window::{Key, WindowInput};
use rowl_platform::{MemoryStorage, RelPath, Storage};
use rowl_render::{Gpu, GpuWish, RenderError};
use rowl_schema::Value;
use rowl_stage::{Canvas, Play, Player, Setup, Sheet, Surface};
use rowl_vfs::{Content, SigningKey, write_package};
use serde_json::{Value as Json, json};

#[derive(Default)]
struct Wall {
    full: Cell<bool>,
    held: Cell<bool>,
    sheet: Sheet,
}

impl Surface for Wall {
    fn size(&self) -> [u32; 2] {
        [320, 180]
    }
    fn scale(&self) -> f64 {
        if self.held.get() { 0.5 } else { 1.0 }
    }
    fn held(&self) -> bool {
        self.held.get()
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
        let shelf = Shelf::open(Arc::clone(&saves) as _, &files, ShelfRules::default());
        let shelf = Arc::new(shelf.unwrap());
        let reopen = move || {
            Play::open(Setup {
                languages: vec!["en".to_owned()],
                files: files.clone(),
                saves: Arc::clone(&saves) as Arc<dyn Storage>,
                store: None,
                mods: Some(Arc::clone(&shelf)),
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

    fn swipe(&mut self, kind: PointerKind, from: [f32; 2], to: [f32; 2]) {
        let (pointer, button) = (Pointer { id: 1, kind }, Button::Main);
        let half = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        for raw in [
            Raw::Down {
                pointer,
                button,
                at: from,
            },
            Raw::Move { pointer, at: half },
            Raw::Move { pointer, at: to },
            Raw::Up {
                pointer,
                button,
                at: to,
            },
        ] {
            let input = WindowInput::Pointer(raw);
            self.player.input(&self.wall, self.now, input);
            self.go(1);
        }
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
fn a_finger_turns_the_pages() {
    let folder = game();
    let mut seat = Seat::new(&folder, &Arc::default());
    seat.press("GamepadSouth");
    assert_eq!(seat.press("GamepadSouth"), None);
    seat.go(40);
    let first = seat.scene();
    seat.swipe(PointerKind::Touch, [400.0, 300.0], [250.0, 320.0]);
    seat.go(40);
    let second = seat.scene();
    assert_ne!(second, first);
    // Neither far enough, nor to a side, nor with a finger.
    seat.swipe(PointerKind::Touch, [400.0, 300.0], [440.0, 300.0]);
    seat.swipe(PointerKind::Touch, [400.0, 100.0], [500.0, 300.0]);
    seat.swipe(PointerKind::Mouse, [250.0, 300.0], [400.0, 300.0]);
    assert_eq!(seat.scene(), second);
    seat.swipe(PointerKind::Touch, [250.0, 300.0], [400.0, 300.0]);
    assert_eq!(seat.scene(), first);
    // On a screen it means nothing for the story behind it.
    assert_eq!(seat.press("GamepadStart"), Some("pause"));
    seat.swipe(PointerKind::Touch, [400.0, 300.0], [250.0, 300.0]);
    assert_eq!(seat.press("GamepadStart"), None);
    assert_eq!(seat.scene(), first);
}

#[test]
fn letters_can_be_read_on_a_phone() {
    let folder = game();
    let mut seat = Seat::new(&folder, &Arc::default());
    let scale = |seat: &Seat| seat.player.play().settings().text_scale;
    let picture = |seat: &Seat| seat.wall.sheet.look(|frame| frame.rgba.clone());
    let small = picture(&seat);
    assert_eq!(scale(&seat), 1.0);
    // 360 points are three fifths of a small tablet. The title that is open shows it at once.
    seat.wall.held.set(true);
    seat.go(2);
    assert_eq!(scale(&seat), 1.65);
    assert_ne!(picture(&seat), small);
    // The player knows better, and may want it as usual again.
    seat.player
        .play_mut()
        .set("text_scale", Some(Value::Float(1.2)));
    seat.go(2);
    assert_eq!(scale(&seat), 1.2);
    seat.player.play_mut().set("text_scale", None);
    assert_eq!(scale(&seat), 1.65);
    seat.wall.held.set(false);
    seat.go(2);
    assert_eq!(scale(&seat), 1.0);
    assert_eq!(picture(&seat), small);

    // So does the author.
    folder.write(
        "project.rowl.json",
        json!({"format": "rowl.project/1", "id": id("game").to_string(), "name": "Two words",
            "version": "1", "start_scene": id("a").to_string(), "resolution": [1280, 720],
            "revision": 0, "settings": {"text_scale": 1.1}}),
    );
    let mut seat = Seat::new(&folder, &Arc::default());
    seat.wall.held.set(true);
    seat.go(2);
    assert_eq!(scale(&seat), 1.1);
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

/// Achieved in scene `b`; its card is seen for a second.
fn game_with_achievement(info: Json) -> Folder {
    let op = json!({"var": id("found").to_string(), "op": "set", "value": true});
    let set = object("b", "set", &[("set_variables", json!({"ops": [op]}))]);
    let folder = project(
        "card",
        vec![
            scene("a", &[line("a")], &["b"]),
            scene("b", &[set, line("b")], &["c"]),
            scene("c", &[line("c")], &[]),
        ],
    );
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [
            {"id": id("found").to_string(), "name": "found", "type": "bool", "default": false}]}),
    );
    folder.write(
        "extras/achievements.json",
        json!({"format": "rowl.achievements/1", "achievements": [
            {"id": id("cup").to_string(), "name": "Finder", "text": "Find it.", "when": "found"}]}),
    );
    let mut all = json!({"format": "rowl.project/1", "id": id("game").to_string(), "name": "g",
        "version": "1", "start_scene": id("a").to_string(), "resolution": [1280, 720],
        "revision": 0});
    let info = info.as_object().unwrap().clone();
    all.as_object_mut().unwrap().extend(info);
    folder.write("project.rowl.json", all);
    folder
}

#[test]
fn a_new_achievement_is_shown_for_a_while() {
    let folder = game_with_achievement(json!({}));
    // The same game whose author wants no card.
    let plain = game_with_achievement(json!({"screens": {"unlocked": null}}));
    let mut seats = [&folder, &plain].map(|folder| Seat::new(folder, &Arc::default()));
    let picture = |seat: &Seat| seat.wall.sheet.look(|frame| frame.rgba.clone());
    let same = |[a, b]: &[Seat; 2]| picture(a) == picture(b);
    for seat in &mut seats {
        seat.press("Enter");
        seat.press("Enter");
        seat.go(20);
    }
    assert!(same(&seats));
    for seat in &mut seats {
        assert!(seat.player.play().unlocked().is_empty());
        seat.press("Enter");
        // It is noted at once, not with the next line.
        assert_eq!(seat.player.play().unlocked().len(), 1);
        seat.go(20);
    }
    assert!(!same(&seats), "there is no card");
    // It takes nothing from the player.
    for seat in &mut seats {
        assert_eq!(seat.player.screen(), None);
        let before = seat.scene();
        seat.press("Enter");
        seat.press("Enter");
        assert_ne!(seat.scene(), before);
        seat.go(120);
    }
    assert!(same(&seats), "the card is still there");
}

#[test]
fn a_mod_is_dropped_on_the_window() {
    let folder = game();
    let file = folder.0.join("night.rowlmod");
    let mut out = Vec::new();
    let paths = vec![RelPath::new("mod.rowl.json").unwrap()];
    let about = json!({"id": "ada.night", "version": "1.0.0", "rowl_api": "^1"}).to_string();
    let load = |_: &RelPath| {
        Ok(Content {
            data: about.clone().into_bytes(),
            zstd: None,
        })
    };
    write_package(&mut out, &SigningKey::from_bytes(&[7; 32]), paths, load).unwrap();
    std::fs::write(&file, out).unwrap();

    let saves: Arc<MemoryStorage> = Arc::default();
    let mut seat = Seat::new(&folder, &saves);
    let drop = |seat: &mut Seat, file: std::path::PathBuf| {
        let input = WindowInput::Dropped(file);
        seat.player.input(&seat.wall, seat.now, input);
        seat.go(1);
    };
    let loaded = |seat: &Seat| seat.player.play().files().mods().saved().len();
    // A file that is not there is nothing to talk about.
    drop(&mut seat, folder.0.join("nothing.rowlmod"));
    assert_eq!(seat.player.screen(), Some("title"));

    seat.press("Enter");
    assert_eq!(seat.press("Enter"), None);
    seat.go(40);
    drop(&mut seat, file);
    assert_eq!(seat.player.screen(), Some("mod_ask"));
    // The first key finds the first button, and the second one says yes.
    seat.press("ArrowRight");
    seat.press("ArrowRight");
    assert_eq!(seat.press("Enter"), Some("mods"));
    // The story does not go away below the screen.
    seat.go(5);
    assert_eq!(seat.player.screen(), Some("mods"));
    assert_eq!(loaded(&seat), 0);
    seat.press("Escape");
    assert_eq!(seat.player.screen(), Some("title"));
    assert_eq!(loaded(&seat), 1);
    let trying = RelPath::new("mods/trying").unwrap();
    assert!(saves.read(&trying, 16).is_ok());
    seat.go(70);
    assert!(saves.read(&trying, 16).is_err());
}
