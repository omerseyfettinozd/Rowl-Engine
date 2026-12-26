//! A game that is played by who does not see it: only with what is told to a screen reader, and with
//! what that can ask for.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{Folder, id, object, project, scene};
use rowl_audio::Silence;
use rowl_game::Files;
use rowl_platform::MemoryStorage;
use rowl_platform::reader::{Ask, Part, PartKind, Told, Wanted};
use rowl_platform::window::{Key, WindowInput};
use rowl_render::{Gpu, GpuWish, RenderError};
use rowl_stage::{Canvas, Play, Player, Setup, Sheet, Surface};
use serde_json::{Value as Json, json};

const SIZE: [u32; 2] = [640, 400];

#[derive(Default)]
struct Wall(Sheet);

impl Surface for Wall {
    fn size(&self) -> [u32; 2] {
        SIZE
    }
    fn scale(&self) -> f64 {
        1.0
    }
    fn redraw(&self) {}
    fn fullscreen(&self) -> bool {
        false
    }
    fn set_fullscreen(&self, _: bool) {}
    fn open(&self, _: &GpuWish) -> Result<(Gpu, Canvas), RenderError> {
        Canvas::open_memory(SIZE, self.0.clone())
    }
    fn again(&self, _: &Gpu) -> Result<Canvas, RenderError> {
        Ok(Canvas::memory(SIZE, self.0.clone()))
    }
}

struct Ears {
    player: Player,
    wall: Wall,
    now: Duration,
}

impl Ears {
    fn new(folder: &Folder) -> Self {
        let files = Files::open(&folder.0).unwrap();
        let saves: Arc<MemoryStorage> = Arc::default();
        let reopen = move || {
            Play::open(Setup {
                languages: vec!["en".to_owned()],
                files: files.clone(),
                saves: Arc::clone(&saves) as _,
                store: None,
                mods: None,
                device: id("device"),
                scene: None,
                speaker: Box::new(|_| Box::new(Silence)),
            })
        };
        let player = Player::with_title(Box::new(reopen), GpuWish::default()).unwrap();
        let mut ears = Self {
            player,
            wall: Wall::default(),
            now: Duration::ZERO,
        };
        ears.player.opened(&ears.wall);
        ears.go();
        ears
    }

    fn go(&mut self) {
        for _ in 0..2 {
            self.now += Duration::from_millis(20);
            self.player.update(&self.wall, self.now);
            self.player.draw(&self.wall);
        }
    }

    fn told(&mut self) -> Told {
        let told = self.player.told(&self.wall);
        // Every number once, and something to say for each.
        for (at, part) in told.parts.iter().enumerate() {
            assert!(!part.name.is_empty(), "{part:?}");
            assert!(!part.name.contains(['{', '<']), "{part:?}");
            assert!(
                told.parts[..at].iter().all(|own| own.id != part.id),
                "{part:?}"
            );
        }
        told
    }

    /// The one whose name begins so.
    fn part(&mut self, name: &str) -> Part {
        let told = self.told();
        let mut parts = told.parts.iter().filter(|own| own.kind != PartKind::Text);
        let found = parts.find(|own| own.name.starts_with(name));
        found
            .unwrap_or_else(|| panic!("no {name} in {told:#?}"))
            .clone()
    }

    fn ask(&mut self, name: &str, what: Wanted) {
        let part = self.part(name).id;
        let ask = WindowInput::Asked(Ask { part, what });
        self.player.input(&self.wall, self.now, ask);
        self.go();
    }

    /// What is read by itself.
    fn heard(&mut self) -> Vec<String> {
        let parts = self.told().parts.into_iter();
        parts.filter(|own| own.live).map(|own| own.name).collect()
    }

    fn press(&mut self, code: &str) {
        for down in [true, false] {
            let key = Key {
                code: code.to_owned(),
                down,
                repeat: false,
                text: None,
            };
            self.player
                .input(&self.wall, self.now, WindowInput::Key(key));
        }
        self.go();
    }
}

fn says(at: &str, speaker: &str, text: &str) -> (String, Json) {
    let line = json!({"content_id": id(&format!("{at}/line")).to_string(), "speaker": speaker, "text": text});
    (
        "dialogue".to_owned(),
        json!({"lines": [line], "text_speed": 1}),
    )
}

fn story() -> Folder {
    let (name, line) = says("a", "Ada", "A <b>red</b> door.");
    let sprite = json!({"image": "asset:images/hall.png", "about": "A long corridor.",
        "about_content_id": id("corridor").to_string()});
    let door = json!({"text": "", "to": id("c").to_string(), "show": "never",
        "content_id": id("door").to_string()});
    let place = json!({"position": [100, 50], "size": [200, 100]});
    let option = |text: &str, to: &str| json!({"text": text, "to": id(to).to_string(), "content_id": id(text).to_string()});
    let mut shut = option("Break it", "c");
    shut["when"] = json!("1 == 2");
    shut["if_false"] = json!("locked");
    shut["locked_hint"] = json!("too strong");
    let asks = json!({"prompt": "What now?", "options": [option("Knock", "b"), shut]});
    let (last, end) = says("b", "", "Nobody is there.");
    project(
        "aloud",
        vec![
            scene(
                "a",
                &[
                    object(
                        "a",
                        "hall",
                        &[("transform", place.clone()), ("sprite", sprite)],
                    ),
                    object("a", "ada", &[(&name, line)]),
                ],
                &["q"],
            ),
            scene(
                "q",
                &[
                    object("q", "the door", &[("transform", place), ("hotspot", door)]),
                    object("q", "ask", &[("choice", asks)]),
                ],
                &[],
            ),
            scene("b", &[object("b", "who", &[(&last, end)])], &[]),
            scene("c", &[object("c", "who", &[])], &[]),
        ],
    )
}

#[test]
fn a_game_can_be_played_by_ear() {
    let folder = story();
    let mut ears = Ears::new(&folder);
    let title = ears.told();
    assert_eq!((title.title.as_str(), title.at), ("Two words", None));
    assert!(!ears.heard().is_empty());
    ears.ask("New game", Wanted::Go);
    let start = ears.part("New game");
    assert_eq!(ears.told().at, Some(start.id));
    ears.ask("New game", Wanted::Press);
    assert_eq!(ears.player.screen(), None);

    // The whole line at once, however slowly its letters come, and what its picture shows.
    assert_eq!(ears.heard(), ["A long corridor.", "Ada: A red door."]);
    let line = ears.part("Ada");
    assert_eq!((line.kind, line.enabled), (PartKind::Page, true));
    let [_, top, wide, high] = line.area;
    assert!(
        top > 200.0 && top + high <= 400.0 && wide > 300.0,
        "{line:?}"
    );
    // It was heard already, so one press is enough.
    ears.ask("Ada", Wanted::Press);

    assert_eq!(
        ears.heard(),
        ["What now?\n1. Knock\nBreak it (too strong), Locked\n2. the door"]
    );
    let shut = ears.part("Break it");
    assert_eq!((shut.enabled, shut.about.as_str()), (false, "Locked"));
    let door = ears.part("the door");
    assert!(door.enabled);
    // The picture is half as large in the window.
    let [left, ..] = door.area;
    assert!((left - 50.0).abs() < 1.0, "{door:?}");
    ears.press("ArrowDown");
    let knock = ears.part("Knock");
    assert_eq!(ears.told().at, Some(knock.id));
    ears.ask("the door", Wanted::Go);
    assert_eq!(ears.told().at, Some(door.id));
    ears.ask("Break it", Wanted::Press);
    assert!(ears.heard()[0].starts_with("What now?"));
    ears.ask("Knock", Wanted::Press);
    assert_eq!(ears.heard(), ["Nobody is there."]);
    // Something that is gone does nothing.
    let gone = Ask {
        part: knock.id,
        what: Wanted::Press,
    };
    let input = WindowInput::Asked(gone);
    ears.player.input(&ears.wall, ears.now, input);
    ears.go();
    assert_eq!(ears.heard(), ["Nobody is there."]);
}

#[test]
fn settings_can_be_changed_by_ear() {
    let folder = story();
    let mut ears = Ears::new(&folder);
    ears.ask("Settings", Wanted::Press);
    assert_eq!(ears.player.screen(), Some("preferences"));
    let slider = |ears: &mut Ears| {
        let own = ears.told().parts.into_iter();
        let mut own = own.filter(|own| own.name == "Letter size");
        let own = own.find(|own| matches!(own.kind, PartKind::Slider(_)));
        own.unwrap()
    };
    let ask = |ears: &mut Ears, what| {
        let part = slider(ears).id;
        let input = WindowInput::Asked(Ask { part, what });
        ears.player.input(&ears.wall, ears.now, input);
        ears.go();
        ears.player.play().settings().text_scale
    };
    let usual = ears.player.play().settings().text_scale;
    let more = ask(&mut ears, Wanted::More);
    assert!(more > usual);
    assert_eq!(ask(&mut ears, Wanted::Less), usual);
    assert_eq!(ask(&mut ears, Wanted::Put(1.0)), 2.0);
    assert_eq!(slider(&mut ears).kind, PartKind::Slider(1.0));
    // It is brought into sight.
    ask(&mut ears, Wanted::Show);
    let [_, top, _, high] = slider(&mut ears).area;
    assert!(top >= 0.0 && top + high <= 400.0, "{top} {high}");
    ears.ask("High contrast", Wanted::Press);
    assert!(ears.player.play().settings().high_contrast);
    assert_eq!(ears.part("High contrast").kind, PartKind::Check(true));
}
