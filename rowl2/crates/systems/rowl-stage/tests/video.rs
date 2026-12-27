//! Videos in a game: cutscenes that the story waits for, and pictures that move.
#![deny(unsafe_code)]

mod common;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use common::{Folder, Notes, id, line, object, project, scene, start, start_with};
use rowl_audio::{Channel, Order};
use rowl_platform::window::{Key, Next, WindowInput};
use rowl_render::{Gpu, GpuWish, RenderError};
use rowl_schema::Value;
use rowl_stage::{Canvas, Play, Player, Sheet, Studio, Surface};
use serde_json::{Value as Json, json};

/// One second; each of the ten pictures is brighter than the one before.
const STEPS: &[u8] = include_bytes!("../../rowl-video/tests/videos/steps.webm");
/// One second with a sound; red on the left, and clear on the right.
const CLEAR: &[u8] = include_bytes!("../../rowl-video/tests/videos/clear.webm");

#[derive(Default)]
struct Wall(Sheet);

impl Surface for Wall {
    fn size(&self) -> [u32; 2] {
        [320, 180]
    }
    fn scale(&self) -> f64 {
        1.0
    }
    fn held(&self) -> bool {
        false
    }
    fn redraw(&self) {}
    fn fullscreen(&self) -> bool {
        false
    }
    fn set_fullscreen(&self, _: bool) {}
    fn open(&self, _: &GpuWish) -> Result<(Gpu, Canvas), RenderError> {
        Canvas::open_memory(self.size(), self.0.clone())
    }
    fn again(&self, _: &Gpu) -> Result<Canvas, RenderError> {
        Ok(Canvas::memory(self.size(), self.0.clone()))
    }
}

struct Seat {
    player: Player,
    wall: Wall,
    now: Duration,
    notes: Notes,
}

impl Seat {
    fn new(folder: &Folder) -> Self {
        let notes = Notes::default();
        let play = start_with(folder, &Arc::default(), None, Box::new(notes.clone())).unwrap();
        let mut seat = Self {
            player: Player::new(play, GpuWish::default()),
            wall: Wall::default(),
            now: Duration::ZERO,
            notes,
        };
        seat.player.opened(&seat.wall);
        seat.go(0.02);
        seat
    }

    fn go(&mut self, seconds: f64) {
        let until = self.now + Duration::from_secs_f64(seconds);
        while self.now < until {
            self.now += Duration::from_millis(20);
            self.player.update(&self.wall, self.now);
            self.player.draw(&self.wall);
        }
    }

    /// Only looks at it when it wants to be looked at, until it wants nothing more.
    fn leave_alone(&mut self) {
        for _ in 0..2000 {
            let next = self.player.update(&self.wall, self.now);
            self.player.draw(&self.wall);
            match next {
                Next::After(time) => self.now += time,
                Next::Wait | Next::End => return,
            }
        }
    }

    fn press(&mut self, code: &str) {
        for down in [true, false] {
            let key = Key {
                code: code.to_owned(),
                down,
                repeat: false,
                text: None,
            };
            let input = WindowInput::Key(key);
            self.player.input(&self.wall, self.now, input);
        }
        self.go(0.04);
    }

    fn is_in(&self, scene: &str) -> bool {
        let story = self.player.play().story().unwrap();
        story.scene().unwrap().doc().id == id(scene)
    }

    /// What was ordered for videos: from where, and `None` for silence.
    fn heard(&self) -> Vec<Option<f64>> {
        let orders = self.notes.take().into_iter();
        let of_films = orders.filter_map(|order| match order {
            Order::Play(sound) if sound.asset.ends_with(".webm") => Some(Some(sound.from)),
            Order::Hush(Channel::Sound, _) => Some(None),
            _ => None,
        });
        of_films.collect()
    }

    /// How bright the middle is.
    fn bright(&self) -> u8 {
        self.wall.0.look(|frame| frame.rgba[(90 * 320 + 160) * 4])
    }
}

/// A picture over all of the scene.
fn film(scene: &str, image: &str, video: Option<Json>) -> Json {
    let place = json!({"position": [0, 0], "size": [1280, 720]});
    let picture = json!({"image": format!("asset:{image}"), "fit": "stretch"});
    let mut parts = vec![("transform", place), ("sprite", picture)];
    parts.extend(video.map(|video| ("video", video)));
    object(scene, "film", &parts)
}

fn game(test: &str, first: &[Json]) -> Folder {
    let scenes = vec![
        scene("a", first, &["b"]),
        scene("b", &[line("b")], &["c"]),
        scene("c", &[line("c")], &[]),
    ];
    let folder = project(test, scenes);
    fs::create_dir_all(folder.0.join("assets")).unwrap();
    for (name, file) in [
        ("steps.webm", STEPS),
        ("clear.webm", CLEAR),
        ("bad.webm", b"no"),
    ] {
        fs::write(folder.0.join("assets").join(name), file).unwrap();
    }
    folder
}

#[test]
fn the_story_goes_on_after_a_cutscene() {
    let folder = game("cutscene", &[film("a", "clear.webm", Some(json!({})))]);
    let mut seat = Seat::new(&folder);
    seat.go(0.5);
    assert!(seat.is_in("a"));
    let heard = seat.heard();
    assert!(
        matches!(heard[..], [Some(from)] if from < 0.05),
        "{heard:?}"
    );
    seat.go(0.7);
    assert!(seat.is_in("b"), "the cutscene never ends");
    assert_eq!(seat.heard(), [None]);
    // It goes on only once, and waits for the player as ever.
    seat.go(3.0);
    assert!(seat.is_in("b"));
}

/// Nobody wakes the game but itself.
#[test]
fn the_end_of_a_cutscene_is_not_slept_through() {
    for file in ["clear.webm", "steps.webm"] {
        let folder = game("alone", &[film("a", file, Some(json!({})))]);
        let mut seat = Seat::new(&folder);
        seat.leave_alone();
        assert!(seat.is_in("b"), "{file} {:?}", seat.now);
        assert!(seat.now > Duration::from_millis(950));
    }
}

#[test]
fn a_screen_stops_picture_and_sound() {
    let folder = game("paused", &[film("a", "clear.webm", Some(json!({})))]);
    let mut seat = Seat::new(&folder);
    seat.go(0.4);
    seat.heard();
    seat.press("Escape");
    assert_eq!(seat.player.screen(), Some("pause"));
    assert_eq!(seat.heard(), [None]);
    seat.go(5.0);
    assert!(seat.is_in("a"));
    seat.press("Escape");
    let heard = seat.heard();
    assert!(
        matches!(heard[..], [Some(from)] if (0.35..0.55).contains(&from)),
        "{heard:?}"
    );
    seat.go(0.8);
    assert!(seat.is_in("b"));
}

#[test]
fn the_author_says_whether_a_cutscene_can_be_skipped() {
    let folder = game("skipped", &[film("a", "steps.webm", Some(json!({})))]);
    let mut seat = Seat::new(&folder);
    seat.go(0.2);
    seat.press("Enter");
    assert!(seat.is_in("b"));
    let whole = json!({"skip": false});
    let folder = game("whole", &[film("a", "steps.webm", Some(whole))]);
    let mut seat = Seat::new(&folder);
    seat.go(0.2);
    seat.press("Enter");
    assert!(seat.is_in("a"));
    seat.go(1.0);
    assert!(seat.is_in("b"));
}

/// Nobody is stuck in front of a video that cannot be shown.
#[test]
fn a_broken_cutscene_is_left_out() {
    let whole = json!({"skip": false});
    let folder = game("broken", &[film("a", "bad.webm", Some(whole))]);
    let mut seat = Seat::new(&folder);
    seat.go(0.1);
    assert!(seat.is_in("b"));
}

#[test]
fn a_video_is_a_picture_that_moves() {
    let folder = game("moves", &[film("a", "steps.webm", None), line("a")]);
    let mut seat = Seat::new(&folder);
    let mut seen = Vec::new();
    for _ in 0..12 {
        seat.go(0.1);
        seen.push(seat.bright());
    }
    let darker = seen.windows(2).filter(|pair| pair[1] < pair[0]).count();
    assert_eq!(darker, 1, "it begins again once: {seen:?}");
    seen.sort_unstable();
    seen.dedup();
    assert!(seen.len() >= 9, "{seen:?}");
    // It has no sound, and nobody waits for it.
    assert_eq!(seat.heard(), []);
    seat.go(2.0);
    assert!(seat.is_in("a"));
}

#[test]
fn a_video_can_stay_at_its_last_picture() {
    let stays = json!({"end": "stay"});
    let folder = game("stays", &[film("a", "steps.webm", Some(stays)), line("a")]);
    let mut seat = Seat::new(&folder);
    seat.go(1.5);
    let last = seat.bright();
    assert!(last > 200, "{last}");
    seat.go(1.0);
    assert!(seat.is_in("a") && seat.bright() == last);
    // Whoever comes back to it does not see it again.
    seat.press("Enter");
    seat.go(0.2);
    assert!(seat.is_in("b"));
    seat.press("PageUp");
    seat.go(0.1);
    assert!(seat.is_in("a"));
    assert_eq!(seat.bright(), last);
}

#[test]
fn it_stands_still_for_those_who_want_that() {
    let folder = game("still", &[film("a", "steps.webm", None), line("a")]);
    let mut seat = Seat::new(&folder);
    let play = seat.player.play_mut();
    play.set("reduced_motion", Some(Value::Bool(true)));
    seat.player.look_again(seat.now);
    seat.go(0.1);
    let first = seat.bright();
    seat.go(0.5);
    assert_eq!(seat.bright(), first);
}

fn pixel(studio: &mut Studio, play: &Play, time: u64, at: [usize; 2]) -> [u8; 4] {
    let shot = studio.at(play, None, Duration::from_millis(time), [320, 180]);
    let shot = shot.unwrap();
    assert_eq!(shot.problems, [""; 0]);
    let from = (at[1] * 320 + at[0]) * 4;
    shot.rgba[from..from + 4].try_into().unwrap()
}

/// The same moment has the same picture, whichever was asked for before.
#[test]
fn every_moment_can_be_looked_at() {
    let folder = game("moments", &[film("a", "steps.webm", None)]);
    let play = start(&folder, &Arc::default(), None).unwrap();
    let mut studio = Studio::open().unwrap();
    for (time, step) in [(750, 7), (250, 2), (1350, 3), (50, 0)] {
        let [bright, ..] = pixel(&mut studio, &play, time, [160, 90]);
        let wanted = f32::from(step as u8) * 20.0 * 255.0 / 219.0;
        assert!((f32::from(bright) - wanted).abs() < 4.0, "{time}: {bright}");
    }
}

#[test]
fn what_is_behind_a_clear_video_is_seen() {
    let front = film("a", "clear.webm", None);
    let mut back = film("a", "steps.webm", Some(json!({"end": "stay"})));
    back["id"] = json!(id("back").to_string());
    for part in back["components"].as_array_mut().unwrap() {
        let kind = part["type"].as_str().unwrap().to_owned();
        part["id"] = json!(id(&format!("back/{kind}")).to_string());
    }
    let folder = game("clear", &[back, front]);
    let play = start(&folder, &Arc::default(), None).unwrap();
    let mut studio = Studio::open().unwrap();
    let [red, green, ..] = pixel(&mut studio, &play, 950, [80, 90]);
    assert!(red > 240 && green < 12, "{red} {green}");
    let [red, green, ..] = pixel(&mut studio, &play, 950, [260, 90]);
    assert!(red > 200 && green > 200, "{red} {green}");
}
