//! A project folder is opened and played as in the window, without one.
#![deny(unsafe_code)]

mod common;

use std::fs;
use std::sync::Arc;

use common::{Folder, id, line, object, project, scene, start};
use rowl_game::GameError;
use rowl_platform::{RelPath, Storage};
use rowl_render::{Camera, Fit};
use rowl_stage::Play;
use rowl_util::Id;
use serde_json::{Value as Json, json};

fn sprite(scene: &str, name: &str, layer: i64, data: Json) -> Json {
    let place = json!({"position": [10, 20], "size": [300, 200], "scale": 2, "rotation": 45,
        "layer": layer});
    object(scene, name, &[("transform", place), ("sprite", data)])
}

fn game(test: &str) -> Folder {
    let picture = |name: &str| json!({"image": format!("asset:images/{name}.png")});
    let hub = scene("hub", &[], &["c"]);
    let choice = json!({"options": [
        {"id": id("o1").to_string(), "text": "1", "to": id("b").to_string()},
        {"id": id("o2").to_string(), "text": "2", "to": id("hub").to_string()}]});
    let look = json!({"position": [5, 6], "zoom": 2, "rotation": 3});
    let mut hidden = sprite("a", "off", 9, picture("off"));
    hidden["active"] = json!(false);
    let odd = json!({"image": "asset:images/face.png", "fit": "contain", "tint": "#ff000080",
        "opacity": 0.5, "parallax": [0.5, 0]});
    let first = [
        sprite("a", "front", 2, odd),
        sprite(
            "a",
            "back",
            0,
            json!({"image": "asset:images/sky.png", "fit": "stretch"}),
        ),
        sprite("a", "middle", 0, picture("hill")),
        sprite(
            "a",
            "clear",
            5,
            json!({"image": "asset:images/clear.png", "opacity": 0}),
        ),
        sprite("a", "empty", 5, json!({})),
        hidden,
        object("a", "camera", &[("camera", look)]),
        line("a"),
        object("a", "choice", &[("choice", choice)]),
    ];
    project(
        test,
        vec![
            scene("a", &first, &[]),
            scene(
                "b",
                &[sprite("b", "s", 0, picture("room")), line("b")],
                &["c"],
            ),
            hub,
            scene(
                "c",
                &[sprite("c", "s", 0, picture("sea")), line("c")],
                &["d"],
            ),
            scene("d", &[sprite("d", "s", 0, picture("end")), line("d")], &[]),
        ],
    )
}

fn shown(play: &Play) -> Vec<String> {
    let sprites = play.view().unwrap().sprites.iter();
    let sprites = sprites.filter(|sprite| sprite.color[3] > 0.0);
    let name = |image: &str| image.trim_start_matches("asset:images/").to_owned();
    sprites.map(|sprite| name(&sprite.image)).collect()
}

fn at(play: &Play) -> Option<Id> {
    Some(play.story()?.scene()?.id)
}

#[test]
fn the_view_has_what_the_scene_says() {
    let folder = game("view");
    let play = start(&folder, &Arc::default(), None).unwrap();
    assert_eq!((play.title(), play.size()), ("Two words", [1280, 720]));
    assert_eq!(shown(&play), ["sky.png", "hill.png", "face.png"]);
    let view = play.view().unwrap();
    assert_eq!(view.size, [1280.0, 720.0]);
    let camera = Camera {
        position: [5.0, 6.0],
        zoom: 2.0,
        rotation: 3.0,
        shift: [0.0; 2],
    };
    assert_eq!(view.camera, camera);
    assert_eq!(view.sprites[1].fit, Fit::Cover);
    let (sky, face) = (&view.sprites[0], &view.sprites[2]);
    assert_eq!(
        (sky.fit, sky.color, sky.parallax),
        (Fit::Stretch, [1.0; 4], [1.0; 2])
    );
    assert_eq!((face.position, face.size), ([10.0, 20.0], [300.0, 200.0]));
    assert_eq!((face.scale, face.rotation), (2.0, 45.0));
    assert_eq!((face.fit, face.parallax), (Fit::Contain, [0.5, 0.0]));
    assert_eq!(face.color, [1.0, 0.0, 0.0, 128.0 / 255.0 / 2.0]);
}

#[test]
fn a_game_is_played_saved_and_gone_on_with() {
    let folder = game("play");
    let saves = Arc::default();
    let mut play = start(&folder, &saves, None).unwrap();
    let step = |play: &mut Play| play.step(0.1);
    // Behind the scene that shows nothing is `sea`.
    let ahead = ["asset:images/room.png", "asset:images/sea.png"];
    assert_eq!(play.images_ahead(), ahead.map(str::to_owned).into());
    play.choose(1);
    step(&mut play);
    assert_eq!(at(&play), Some(id("a")), "there is no menu yet");
    play.advance();
    step(&mut play);
    play.choose(2);
    step(&mut play);
    assert_eq!(at(&play), Some(id("a")), "there is no third option");
    play.choose(0);
    step(&mut play);
    assert_eq!(
        (at(&play), shown(&play)),
        (Some(id("b")), vec!["room.png".to_owned()])
    );
    // The camera of the last scene is gone with it.
    assert_eq!(play.view().unwrap().camera, Camera::default());
    play.save("quick");
    step(&mut play);
    play.advance();
    step(&mut play);
    assert_eq!(shown(&play), ["sea.png"]);
    play.back();
    step(&mut play);
    assert_eq!(shown(&play), ["room.png"]);
    // Lines that were seen are kept without a save.
    let profile = RelPath::new("player-profile.json").unwrap();
    let profile = || saves.read(&profile, 1 << 20).unwrap();
    let before = profile();
    play.flush();
    assert_ne!(profile(), before);
    drop(play);

    let mut play = start(&folder, &saves, None).unwrap();
    assert_eq!(at(&play), Some(id("a")));
    play.load("quick");
    step(&mut play);
    step(&mut play);
    assert_eq!(
        (at(&play), shown(&play)),
        (Some(id("b")), vec!["room.png".to_owned()])
    );
}

#[test]
fn a_game_starts_at_any_scene_and_only_with_one() {
    let folder = game("start");
    let play = start(&folder, &Arc::default(), Some(id("c"))).unwrap();
    assert_eq!(shown(&play), ["sea.png"]);
    let none = project("none", Vec::new());
    let none = start(&none, &Arc::default(), None);
    assert!(matches!(none, Err(GameError::NoStart)), "{none:?}");
    let nowhere = Folder(std::env::temp_dir().join("rowl-player-not-there"));
    let nowhere = start(&nowhere, &Arc::default(), None);
    assert!(matches!(nowhere, Err(GameError::Folder(_))), "{nowhere:?}");
}

#[test]
fn assets_are_read_from_their_folder_only() {
    let folder = game("assets");
    fs::create_dir_all(folder.0.join("assets/images")).unwrap();
    fs::write(folder.0.join("assets/images/sky.png"), b"sky").unwrap();
    let play = start(&folder, &Arc::default(), None).unwrap();
    let files = play.files();
    assert_eq!(files.asset("asset:images/sky.png").unwrap(), b"sky");
    for bad in [
        "asset:images/no.png",
        "asset:../project.rowl.json",
        "asset:",
        "",
    ] {
        assert!(files.asset(bad).is_err(), "{bad}");
    }
}
