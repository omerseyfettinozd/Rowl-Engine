//! What the player reached is kept while the game runs, not only when it ends as it should.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{Wall, id, line, object, project, scene, start};
use rowl_platform::MemoryStorage;
use rowl_platform::window::{Key, WindowInput};
use rowl_render::GpuWish;
use rowl_stage::Player;
use rowl_util::Id;
use serde_json::json;

struct Seat {
    player: Player,
    wall: Wall,
    now: Duration,
}

impl Seat {
    fn go(&mut self, seconds: u64) {
        let until = self.now + Duration::from_secs(seconds);
        while self.now < until {
            self.now += Duration::from_millis(500);
            self.player.update(&self.wall, self.now);
            self.player.draw(&self.wall);
        }
    }

    fn next(&mut self) {
        for down in [true, false] {
            let key = Key {
                code: "Enter".to_owned(),
                down,
                repeat: false,
                text: None,
            };
            let input = WindowInput::Key(key);
            self.player.input(&self.wall, self.now, input);
        }
        self.go(1);
    }

    /// The scene of the only save, and which save it is.
    fn kept(&self) -> Option<(String, Id)> {
        let saves = self.player.play().saves();
        assert!(saves.len() < 2);
        let save = saves.first()?;
        assert_eq!(save.name, "auto");
        let save = save.content.as_ref().unwrap();
        Some((save.label.scene.clone(), save.save_id))
    }
}

#[test]
fn little_is_lost_when_the_game_breaks() {
    let options = ["a", "b"].map(|to| json!({"id": Id::new_v7(), "text": to, "to": id(to)}));
    let ask = object("c", "ask", &[("choice", json!({"options": options}))]);
    let scenes = vec![
        scene("a", &[line("a")], &["b"]),
        scene("b", &[line("b")], &["c"]),
        scene("c", &[line("c"), ask], &[]),
    ];
    let folder = project("keep", scenes);
    let play = start(&folder, &Arc::<MemoryStorage>::default(), None).unwrap();
    let mut seat = Seat {
        player: Player::new(play, GpuWish::default()),
        wall: Wall::default(),
        now: Duration::ZERO,
    };
    seat.player.opened(&seat.wall);
    seat.go(5);
    assert_eq!(seat.kept(), None);
    seat.next();
    seat.go(60);
    let first = seat.kept().unwrap();
    assert!(first.0.contains('b'), "{first:?}");
    // Nothing new happens, so nothing is written.
    seat.go(200);
    assert_eq!(seat.kept(), Some(first.clone()));
    // Whoever has to choose need not wait for the minute.
    seat.next();
    seat.next();
    assert!(seat.player.play().story().unwrap().menu().is_some());
    seat.go(12);
    let choice = seat.kept().unwrap();
    assert!(choice.0 != first.0 && choice.0.contains('c'), "{choice:?}");
    seat.go(100);
    assert_eq!(seat.kept(), Some(choice));
}
