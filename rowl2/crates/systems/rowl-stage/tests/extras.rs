//! The gallery and the music room: what opens, what stays closed, and what is heard.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;

use common::{Folder, Notes, id, line, object, project, scene, start_with};
use rowl_audio::{Bed, Change, Filter, Music, Order, Playhead};
use rowl_platform::MemoryStorage;
use rowl_schema::Value;
use rowl_stage::{Menus, Play};
use rowl_ui::Action;
use serde_json::{Value as Json, json};

fn shows(scene: &str, image: &str) -> Json {
    let place = json!({"position": [0, 0], "size": [1280, 720]});
    let sprite = json!({"image": image});
    object(scene, image, &[("transform", place), ("sprite", sprite)])
}

fn plays(scene: &str, track: &str) -> Json {
    object(scene, "music", &[("music", json!({"track": track}))])
}

fn game(test: &str) -> Folder {
    let rain = object(
        "a",
        "rain",
        &[(
            "ambience",
            json!({"track": "asset:rain.ogg", "bed": "rain"}),
        )],
    );
    let folder = project(
        test,
        vec![
            scene(
                "a",
                &[
                    shows("a", "asset:day.png"),
                    plays("a", "asset:dawn.ogg"),
                    rain,
                    line("a"),
                ],
                &["b"],
            ),
            scene(
                "b",
                &[
                    shows("b", "asset:night.png"),
                    plays("b", "asset:dusk.ogg"),
                    line("b"),
                ],
                &[],
            ),
        ],
    );
    let entry = |name: &str, more: Json| {
        let mut own = json!({"id": id(name).to_string(), "name": name});
        let more = more.as_object().unwrap().clone();
        own.as_object_mut().unwrap().extend(more);
        own
    };
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [
            {"id": id("won").to_string(), "name": "won", "type": "bool", "default": false}]}),
    );
    folder.write(
        "extras/gallery.json",
        json!({"format": "rowl.gallery/1", "pictures": [
            entry("Beach", json!({"images": ["asset:day.png", "asset:night.png", "asset:storm.png"],
                "text": "By the sea.", "hint": "Go to the beach."})),
            entry("Prize", json!({"images": ["asset:cup.png", "asset:cup2.png"], "when": "won"})),
            entry("Cover", json!({"images": ["asset:cover.png"], "always": true})),
            entry("Surprise", json!({"images": ["asset:odd.png"], "hidden": true})),
            entry("Broken", json!({"images": ["asset:day.png"], "when": "nobody_knows"}))]}),
    );
    folder.write(
        "extras/music-room.json",
        json!({"format": "rowl.music-room/1", "tracks": [
            entry("Dawn", json!({"track": "asset:dawn.ogg", "artist": "Ada"})),
            entry("Dusk", json!({"track": "asset:dusk.ogg"})),
            entry("Theme", json!({"track": "asset:theme.ogg", "always": true}))]}),
    );
    folder
}

fn open(folder: &Folder, saves: &Arc<MemoryStorage>) -> (Play, Notes) {
    let notes = Notes::default();
    let play = start_with(folder, saves, None, Box::new(notes.clone())).unwrap();
    (play, notes)
}

/// What stands on a screen that is opened for a moment.
fn words(play: &Play, screen: &str) -> String {
    let mut menus = Menus::default();
    assert!(menus.show(play, screen));
    seen(&mut menus)
}

fn seen(menus: &mut Menus) -> String {
    menus.view().unwrap().lay_out([1280.0, 720.0], |_| None);
    menus.view().unwrap().texts().join("|")
}

fn act(menus: &mut Menus, play: &mut Play, name: &str, with: &[(&str, Value)]) {
    let with = with.iter();
    let action = Action {
        name: name.to_owned(),
        with: with
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    };
    assert_eq!(menus.act(play, &action), None);
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

#[test]
fn pictures_open_once_they_were_seen() {
    let folder = game("gallery");
    let saves = Arc::default();
    let (mut play, _) = open(&folder, &saves);
    // The first scene is there already.
    let first = words(&play, "gallery");
    assert!(first.contains("2 / 4"), "{first}");
    assert!(first.contains("Beach|Locked"), "{first}");
    assert!(
        first.contains("Cover") && !first.contains("Prize") && !first.contains("Surprise"),
        "{first}"
    );
    // One of three forms was seen, and the cover.
    let mut menus = Menus::default();
    assert!(menus.show(&play, "picture"));
    let one = seen(&mut menus);
    assert!(
        one.contains("Beach|By the sea.") && one.contains("1 / 2"),
        "{one}"
    );
    let images = |menus: &mut Menus| {
        let view = menus.view().unwrap();
        view.images()
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(images(&mut menus), ["asset:day.png"]);
    act(&mut menus, &mut play, "turn", &[("by", Value::Int(1))]);
    assert_eq!(images(&mut menus), ["asset:cover.png"]);
    act(&mut menus, &mut play, "turn", &[("by", Value::Int(1))]);
    assert_eq!(images(&mut menus), ["asset:cover.png"]);
    drop(menus);

    play.advance();
    play.step(0.0);
    assert!(words(&play, "gallery").contains("Beach|× 2"));
    assert!(play.set_variable("won", &Value::Bool(true)));
    play.step(0.0);
    let now = words(&play, "gallery");
    assert!(now.contains("3 / 4") && now.contains("Prize|× 2"), "{now}");
    assert_eq!(play.take_unlocked(), []);

    // It stays so in the next game.
    play.flush();
    drop(play);
    let (play, _) = open(&folder, &saves);
    let later = words(&play, "gallery");
    assert!(
        later.contains("3 / 4") && later.contains("Beach|× 2") && later.contains("Prize|× 2"),
        "{later}"
    );
}

#[test]
fn a_mod_brings_pictures_and_music_of_its_own() {
    let folder = game("extra-mod");
    folder.write(
        "project.rowl.json",
        json!({"format": "rowl.project/1", "id": id("game").to_string(), "name": "Two words",
            "version": "1", "start_scene": id("a").to_string(), "resolution": [1280, 720],
            "revision": 0, "mods": ["ada.more"]}),
    );
    folder.write(
        "mods/ada.more/mod.rowl.json",
        json!({"id": "ada.more", "version": "1.0.0", "rowl_api": "^1"}),
    );
    folder.write(
        "mods/ada.more/extras/gallery.json",
        json!({"format": "rowl.gallery/1", "pictures": [
            {"id": id("more").to_string(), "name": "More", "images": ["asset:more.png"],
                "always": true},
            {"id": id("Cover").to_string(), "name": "Other cover",
                "images": ["asset:cover.png"], "always": true}]}),
    );
    folder.write(
        "mods/ada.more/extras/music-room.json",
        json!({"format": "rowl.music-room/1", "tracks": [{"id": id("song").to_string(),
            "name": "Song", "track": "asset:song.ogg", "always": true}]}),
    );
    let (play, _) = open(&folder, &Arc::default());
    let pictures = words(&play, "gallery");
    assert!(pictures.contains("Other cover"), "{pictures}");
    assert!(
        pictures.contains("Beach") && pictures.contains("More"),
        "{pictures}"
    );
    let tracks = words(&play, "music_room");
    assert!(
        tracks.contains("Dawn") && tracks.contains("Song"),
        "{tracks}"
    );
}

fn music(asset: &str, from: f64, looped: bool) -> Music {
    Music {
        asset: asset.to_owned(),
        from,
        gain: 1.0,
        looped,
        filter: Filter::None,
    }
}

const SOFT: Change = Change::Cross(0.3);

#[test]
fn the_story_waits_while_the_music_room_is_heard() {
    let folder = game("room");
    let (mut play, notes) = open(&folder, &Arc::default());
    let at = |asset: &str, seconds, over| {
        notes.put(Some(Playhead {
            asset: asset.to_owned(),
            seconds,
            over,
        }));
    };
    at("asset:dawn.ogg", 12.5, false);
    let mut menus = Menus::default();
    assert!(menus.show(&play, "music_room"));
    let first = seen(&mut menus);
    assert!(
        first.contains("2 / 3") && first.contains("Dawn|Ada|Listen|Locked|Theme|Listen"),
        "{first}"
    );
    // What is closed cannot be heard either.
    notes.take();
    let track = |name: &str| ("track", text(&id(name).to_string()));
    act(&mut menus, &mut play, "listen", &[track("Dusk")]);
    assert_eq!(notes.take(), []);

    act(&mut menus, &mut play, "listen", &[track("Theme")]);
    let theme = || Order::Music(Some(music("asset:theme.ogg", 0.0, false)), SOFT);
    let rain = |bed| Order::Bed("rain".to_owned(), bed, 0.3);
    assert_eq!(notes.take(), [rain(None), theme()]);
    assert!(seen(&mut menus).contains("Theme|Stop"));
    // The speaker does not know of it yet.
    at("asset:theme.ogg", 180.0, true);
    assert!(!menus.tend(&mut play));
    at("asset:theme.ogg", 61.0, false);
    assert!(!menus.tend(&mut play));
    assert!(seen(&mut menus).contains("Theme · 1:01"));

    // After the last one comes the first one, without the closed ones.
    at("asset:theme.ogg", 180.0, true);
    assert!(menus.tend(&mut play));
    let dawn = || Order::Music(Some(music("asset:dawn.ogg", 0.0, false)), SOFT);
    assert_eq!(notes.take(), [dawn()]);
    // This is the music of the story too, whose place stays what it was.
    at("asset:dawn.ogg", 3.0, false);
    menus.tend(&mut play);
    play.step(0.0);
    act(&mut menus, &mut play, "listen", &[("by", Value::Int(-1))]);
    assert_eq!(notes.take(), [theme()]);

    // It is over with the screen, not with one above it.
    assert!(menus.show(&play, "preferences"));
    menus.tend(&mut play);
    menus.close(&mut play);
    menus.tend(&mut play);
    assert_eq!(notes.take(), []);
    menus.close(&mut play);
    assert!(menus.tend(&mut play));
    let bed = Bed {
        asset: "asset:rain.ogg".to_owned(),
        gain: 1.0,
        filter: Filter::None,
    };
    let back = Order::Music(Some(music("asset:dawn.ogg", 12.5, true)), SOFT);
    assert_eq!(notes.take(), [rain(Some(bed)), back]);
    assert!(!menus.tend(&mut play));
}

#[test]
fn a_new_game_from_the_music_room_has_its_own_music() {
    let folder = game("room-start");
    let (mut play, notes) = open(&folder, &Arc::default());
    let mut menus = Menus::default();
    assert!(menus.show(&play, "music_room"));
    play.advance();
    play.step(0.0);
    act(&mut menus, &mut play, "listen", &[("by", Value::Int(1))]);
    notes.take();
    act(&mut menus, &mut play, "start", &[]);
    menus.tend(&mut play);
    let orders = notes.take();
    let heard = orders.iter().rev().find_map(|order| match order {
        Order::Music(music, _) => Some(music.clone()),
        _ => None,
    });
    assert_eq!(heard, Some(Some(music("asset:dawn.ogg", 0.0, true))));
}

#[test]
fn music_that_cannot_be_read_does_not_keep_the_room() {
    let folder = game("room-broken");
    let (mut play, notes) = open(&folder, &Arc::default());
    let mut menus = Menus::default();
    let theme = [("track", text(&id("Theme").to_string()))];
    notes.take();
    // Without a screen nobody could stop it.
    act(&mut menus, &mut play, "listen", &theme);
    assert_eq!(notes.take(), []);

    assert!(menus.show(&play, "music_room"));
    act(&mut menus, &mut play, "listen", &theme);
    assert!(!menus.tend(&mut play));
    std::thread::sleep(std::time::Duration::from_millis(3_100));
    assert!(menus.tend(&mut play));
    assert!(seen(&mut menus).contains("Dawn|Ada|Stop"));
}
