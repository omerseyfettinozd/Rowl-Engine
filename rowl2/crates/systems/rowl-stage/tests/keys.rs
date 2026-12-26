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
use rowl_platform::reader::{Ask, PartKind, Wanted};
use rowl_platform::window::{Key, WindowInput};
use rowl_platform::{MemoryStorage, RelPath, Storage};
use rowl_render::{Gpu, GpuWish, RenderError};
use rowl_schema::Value;
use rowl_stage::{Canvas, Play, Player, Setup, Sheet, Surface};
use rowl_util::Id;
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

/// Whether something that is seen begins so.
fn told(seat: &mut Seat, text: &str) -> bool {
    let told = seat.player.told(&seat.wall);
    told.parts.iter().any(|own| own.name.starts_with(text))
}

/// Presses the button whose name begins so.
fn choose(seat: &mut Seat, text: &str) {
    let told = seat.player.told(&seat.wall);
    let mut parts = told.parts.iter().filter(|own| own.kind != PartKind::Text);
    let own = parts.find(|own| own.name.starts_with(text));
    let part = own.unwrap_or_else(|| panic!("no {text} in {told:#?}")).id;
    let ask = Ask {
        part,
        what: Wanted::Press,
    };
    let input = WindowInput::Asked(ask);
    seat.player.input(&seat.wall, seat.now, input);
    seat.go(1);
}

#[test]
fn a_player_has_keys_of_their_own() {
    let folder = game();
    let saves = Arc::default();
    let mut seat = Seat::new(&folder, &saves);
    seat.press("GamepadSouth");
    assert_eq!(seat.press("GamepadSouth"), None);
    seat.go(40);
    let first = seat.scene();
    assert_eq!(seat.press("KeyP"), Some("pause"));
    choose(&mut seat, "Settings");
    assert_eq!(seat.player.screen(), Some("preferences"));
    choose(&mut seat, "Keys");
    assert_eq!(seat.player.screen(), Some("keys"));

    // What goes on is a key that opened the history until now.
    choose(&mut seat, "Go on, Keyboard");
    assert!(told(&mut seat, "Go on, Keyboard: Press a key"));
    // A key of the wrong kind, and one that always does the same, are not taken.
    seat.press("GamepadWest");
    seat.press("ArrowUp");
    assert!(told(&mut seat, "Go on, Keyboard: Press a key"));
    assert_eq!(seat.press("KeyH"), Some("keys"));
    assert!(told(&mut seat, "Go on, Keyboard: H"));
    assert!(told(&mut seat, "History, Keyboard: —"));
    // Nobody is asked any more after Escape, and the screen stays.
    choose(&mut seat, "One step back, Controller");
    assert_eq!(seat.press("Escape"), Some("keys"));
    assert!(!told(&mut seat, "One step back, Controller: Press a key"));
    choose(&mut seat, "One step back, Controller");
    seat.press("GamepadWest");
    for _ in 0..3 {
        seat.press("Escape");
    }
    assert_eq!(seat.player.screen(), None);

    seat.press("Enter");
    seat.go(40);
    assert_eq!(seat.scene(), first);
    assert_eq!(seat.press("KeyH"), None);
    seat.go(40);
    let second = seat.scene();
    assert_ne!(second, first);
    seat.press("GamepadLeftShoulder");
    assert_eq!(seat.scene(), second);
    seat.press("GamepadWest");
    assert_eq!(seat.scene(), first);

    // It is so the next time as well, until everything is as usual again.
    seat.player.closed();
    drop(seat);
    let mut seat = Seat::new(&folder, &saves);
    assert_eq!(seat.press("Escape"), Some("quit"));
    assert_eq!(seat.press("Escape"), Some("title"));
    choose(&mut seat, "Settings");
    choose(&mut seat, "Keys");
    assert!(told(&mut seat, "Go on, Keyboard: H"));
    choose(&mut seat, "Defaults");
    assert!(told(&mut seat, "Go on, Keyboard: Enter, Space"));
    assert!(told(&mut seat, "History, Keyboard: H"));
}

#[test]
fn an_author_chooses_the_keys_of_a_game() {
    let folder = game();
    folder.write(
        "project.rowl.json",
        json!({"format": "rowl.project/1", "id": id("game").to_string(), "name": "Keys",
            "version": "1", "start_scene": id("a").to_string(), "resolution": [1280, 720],
            "revision": 0, "settings": {"key_history": "KeyL F1", "pad_auto": ""}}),
    );
    let mut seat = Seat::new(&folder, &Arc::default());
    seat.press("GamepadSouth");
    assert_eq!(seat.press("GamepadSouth"), None);
    seat.go(40);
    assert_eq!(seat.press("KeyH"), None);
    assert_eq!(seat.press("F1"), Some("history"));
    assert_eq!(seat.press("KeyL"), None);
    let first = seat.scene();
    seat.press("GamepadWest");
    seat.go(200);
    assert_eq!(seat.scene(), first);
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

/// A carpet with a key under it, a door that it opens, and a window that is always open.
fn game_with_a_key() -> Folder {
    let spot = |name: &str, x: i32, more: Json| {
        let place = json!({"position": [x, 300], "size": [200, 300]});
        let mut data = json!({"text": name});
        let more = more.as_object().unwrap().clone();
        data.as_object_mut().unwrap().extend(more);
        object("a", name, &[("transform", place), ("hotspot", data)])
    };
    let [b, c] = ["b", "c"].map(|scene| id(scene).to_string());
    let parts = [
        spot(
            "carpet",
            100,
            json!({"gives": id("key").to_string(), "stays": true}),
        ),
        spot("window", 500, json!({"to": c})),
        spot(
            "door",
            900,
            json!({"to": b, "item": id("key").to_string(), "takes": true, "locked_hint": "It is shut."}),
        ),
    ];
    let folder = project(
        "bag",
        vec![
            scene("a", &parts, &[]),
            scene("b", &[line("b")], &[]),
            scene("c", &[line("c")], &[]),
        ],
    );
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [{"id": id("bag").to_string(),
            "name": "inventory", "type": "list<string>", "default": []}]}),
    );
    folder.write(
        "extras/items.json",
        json!({"format": "rowl.items/1", "items": [
            {"id": id("key").to_string(), "key": "key", "name": "Key", "text": "Old."}]}),
    );
    folder
}

/// Places in the window: the parts of [`game_with_a_key`], the button for the bag, and the first
/// thing in it.
const CARPET: [f32; 2] = [50.0, 110.0];
const DOOR: [f32; 2] = [250.0, 110.0];
const BAG: [f32; 2] = [300.0, 10.0];
const FIRST: [f32; 2] = [87.0, 42.0];

impl Seat {
    fn tap(&mut self, at: [f32; 2]) {
        self.swipe(PointerKind::Mouse, at, at);
    }

    fn at(&self) -> Id {
        self.player.play().story().unwrap().scene().unwrap().id
    }

    fn holds(&self) -> bool {
        self.player.play().story().unwrap().carries("key")
    }

    /// In the first scene, with the key in the bag.
    fn with_key(folder: &Folder) -> Self {
        let mut seat = Self::new(folder, &Arc::default());
        seat.press("Enter");
        seat.press("Enter");
        assert_eq!((seat.player.screen(), seat.holds()), (None, false));
        // It is shut, and there is nothing to open it with.
        seat.tap(DOOR);
        assert_eq!(seat.at(), id("a"));
        seat.tap(CARPET);
        assert!(seat.holds());
        assert_eq!(seat.at(), id("a"));
        seat
    }
}

#[test]
fn a_key_is_taken_out_of_the_bag_and_used() {
    let folder = game_with_a_key();
    let mut seat = Seat::with_key(&folder);
    // Having it is not enough, the player has to think of it.
    seat.tap(DOOR);
    seat.press("Digit2");
    assert_eq!(seat.at(), id("a"));
    seat.tap(BAG);
    assert_eq!(seat.player.screen(), Some("bag"));
    seat.tap(FIRST);
    assert_eq!(seat.player.screen(), None);
    // Beside everything it goes back into the bag.
    seat.tap([160.0, 40.0]);
    seat.tap(DOOR);
    assert_eq!((seat.at(), seat.holds()), (id("a"), true));
    seat.tap(BAG);
    seat.tap(FIRST);
    seat.tap(DOOR);
    assert_eq!((seat.at(), seat.holds()), (id("b"), false));
}

#[test]
fn a_key_is_dragged_to_the_door() {
    let folder = game_with_a_key();
    for kind in [PointerKind::Mouse, PointerKind::Touch] {
        let mut seat = Seat::with_key(&folder);
        seat.tap(BAG);
        // Let go beside the door, it is in the bag as before.
        seat.swipe(kind, FIRST, [200.0, 60.0]);
        assert_eq!(seat.player.screen(), None);
        seat.tap(DOOR);
        assert_eq!((seat.at(), seat.holds()), (id("a"), true));
        // The window has no use for it, neither dragged there nor held.
        for wrong in [[150.0, 110.0], BAG] {
            seat.tap(BAG);
            seat.swipe(kind, FIRST, wrong);
            assert_eq!((seat.at(), seat.holds()), (id("a"), true));
            assert_eq!(seat.player.screen(), None);
        }
        seat.tap(BAG);
        seat.tap(FIRST);
        seat.tap([150.0, 110.0]);
        assert_eq!(seat.at(), id("a"));
        seat.tap(BAG);
        seat.swipe(kind, FIRST, DOOR);
        assert_eq!((seat.at(), seat.holds()), (id("b"), false));
    }
}

#[test]
fn a_key_is_used_with_keys_alone() {
    let folder = game_with_a_key();
    let codes = [
        ["KeyI", "Escape", "Enter", "ArrowRight"],
        [
            "GamepadLeftTrigger",
            "GamepadEast",
            "GamepadSouth",
            "ArrowRight",
        ],
    ];
    for [bag, back, enter, right] in codes {
        let mut seat = Seat::with_key(&folder);
        seat.press(bag);
        assert_eq!(seat.player.screen(), Some("bag"));
        seat.press(back);
        assert_eq!(seat.player.screen(), None);
        seat.press(bag);
        // The first one marks it, the second one takes it.
        seat.press(enter);
        seat.press(enter);
        assert_eq!(seat.player.screen(), None);
        // The way back leaves the hand empty before it opens a menu.
        seat.press(back);
        assert_eq!(seat.player.screen(), None);
        seat.press(bag);
        seat.press(enter);
        seat.press(enter);
        // The window comes first; the door is the next one.
        seat.press(right);
        seat.press(enter);
        assert_eq!((seat.at(), seat.holds()), (id("b"), false));
    }
}

#[test]
fn the_letters_of_a_card_stay() {
    let named = |name: &str| {
        let folder = game_with_achievement(json!({}));
        folder.write(
            "extras/achievements.json",
            json!({"format": "rowl.achievements/1", "achievements": [
                {"id": id("cup").to_string(), "name": name, "text": "", "when": "found"}]}),
        );
        let mut seat = Seat::new(&folder, &Arc::default());
        for _ in 0..3 {
            seat.press("Enter");
        }
        seat.go(20);
        assert_eq!(seat.player.play().unlocked().len(), 1);
        seat.wall.sheet.look(|frame| frame.rgba.clone())
    };
    assert_ne!(named("WWWW"), named("...."));
}

#[test]
fn the_player_comes_back_from_what_was_seen_again() {
    let folder = game();
    folder.write(
        "chapters/c/chapter.json",
        json!({"format": "rowl.chapter/1", "id": id("chapter").to_string(), "title": "One",
            "start_scene": id("c").to_string(), "order": 0, "selectable": true}),
    );
    let saves = Arc::default();
    let mut seat = Seat::new(&folder, &saves);
    let choose = |seat: &mut Seat, at: usize| {
        for _ in 0..at {
            seat.press("ArrowDown");
        }
        seat.press("GamepadSouth").map(str::to_owned)
    };
    let picture = |seat: &Seat| seat.wall.sheet.look(|frame| frame.rgba.clone());
    assert_eq!(choose(&mut seat, 1), None);
    seat.go(40);
    seat.press("GamepadSouth");
    seat.go(40);
    let (second, looks) = (seat.scene(), picture(&seat));

    // Once it is seen to its end, and once the player has had enough of it.
    for to_the_end in [true, false] {
        assert_eq!(seat.press("GamepadStart"), Some("pause"));
        assert_eq!(choose(&mut seat, 5).as_deref(), Some("extras"));
        assert_eq!(choose(&mut seat, 1).as_deref(), Some("chapters"));
        assert_eq!(choose(&mut seat, 1), None);
        seat.go(40);
        assert!(seat.player.play().replays());
        assert_ne!(
            (seat.scene(), picture(&seat)),
            (second.clone(), looks.clone())
        );
        if to_the_end {
            // The line of the last scene, the end, and what is behind it.
            for _ in 0..3 {
                seat.press("GamepadSouth");
                seat.go(40);
            }
        } else {
            assert_eq!(seat.press("GamepadStart"), Some("pause"));
            assert_eq!(choose(&mut seat, 2), None);
        }
        assert!(!seat.player.play().replays());
        // The line is there as it was, down to its last letter.
        seat.go(40);
        assert_eq!(seat.scene(), second);
        assert!(picture(&seat) == looks);
    }

    // From the title there is nothing to come back to but the list.
    seat.player.closed();
    drop(seat);
    let mut seat = Seat::new(&folder, &saves);
    assert_eq!(choose(&mut seat, 4).as_deref(), Some("extras"));
    assert_eq!(choose(&mut seat, 1).as_deref(), Some("chapters"));
    assert_eq!(choose(&mut seat, 1), None);
    seat.go(40);
    for _ in 0..2 {
        seat.press("GamepadSouth");
        seat.go(40);
    }
    assert_eq!(seat.press("GamepadSouth"), Some("chapters"));
    assert!(!seat.player.play().replays());
    assert_eq!(seat.press("GamepadEast"), Some("title"));
    // The game of before is still there.
    assert_eq!(choose(&mut seat, 1), None);
    assert_eq!(seat.scene(), second);
}
