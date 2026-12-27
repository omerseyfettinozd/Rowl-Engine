//! What moves in a scene, as lists to draw.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{Folder, line, object, project, scene, start};
use rowl_frame::{DrawList, Quad, TextureId};
use rowl_platform::MemoryStorage;
use rowl_schema::Value;
use rowl_stage::{Motion, Play};
use serde_json::{Value as Json, json};

fn at(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds)
}

fn image(name: &str) -> Option<(TextureId, [u32; 2])> {
    let number = match name {
        "asset:sky.png" => 1,
        "asset:face.png" => 2,
        _ => return None,
    };
    Some((TextureId(number), [100, 100]))
}

fn sky(scene: &str) -> Json {
    let place = json!({"size": [1280, 720]});
    let picture = json!({"image": "asset:sky.png", "fit": "stretch"});
    object(scene, "sky", &[("transform", place), ("sprite", picture)])
}

fn face(scene: &str, place: Json, more: &[(&str, Json)]) -> Json {
    let mut all = json!({"position": [100, 200], "size": [200, 100], "layer": 1});
    all.as_object_mut()
        .unwrap()
        .extend(place.as_object().unwrap().clone());
    let mut parts = vec![
        ("transform", all),
        (
            "sprite",
            json!({"image": "asset:face.png", "fit": "stretch"}),
        ),
    ];
    parts.extend_from_slice(more);
    object(scene, "face", &parts)
}

fn draw(motion: &mut Motion, now: f32) -> DrawList {
    motion.draw(at(now), image)
}

/// Left upper corner of the face, and how solid it is.
fn face_in(list: &DrawList) -> Vec<([f32; 2], f32)> {
    let faces = list
        .quads
        .iter()
        .filter(|quad| quad.texture == Some(TextureId(2)));
    faces
        .map(|quad| {
            (
                quad.transform.apply([quad.rect.x, quad.rect.y]),
                quad.color[3],
            )
        })
        .collect()
}

fn near(found: &[([f32; 2], f32)], expected: &[([f32; 2], f32)]) {
    let flat = |list: &[([f32; 2], f32)]| -> Vec<f32> {
        list.iter()
            .flat_map(|([x, y], solid)| [*x, *y, *solid])
            .collect()
    };
    let (one, other) = (flat(found), flat(expected));
    let close = one.iter().zip(&other).all(|(a, b)| (a - b).abs() < 0.02);
    assert!(
        one.len() == other.len() && close,
        "{found:?} is not {expected:?}"
    );
}

fn open(folder: &Folder) -> (Play, Motion) {
    let play = start(folder, &Arc::new(MemoryStorage::default()), None).unwrap();
    let mut motion = Motion::default();
    motion.refresh(&play, image);
    (play, motion)
}

fn next(play: &mut Play) {
    play.advance();
    play.step(0.0);
}

fn back(play: &mut Play) {
    play.back();
    play.step(0.0);
}

fn transition(scene: &str, data: Json) -> Json {
    object(scene, "change", &[("transition", data)])
}

#[test]
fn a_scene_fades_into_the_next() {
    let change = json!({"effect": "dissolve", "duration": 2});
    let folder = project(
        "dissolve",
        vec![
            scene("a", &[sky("a"), line("a")], &["b"]),
            scene("b", &[sky("b"), line("b"), transition("b", change)], &["c"]),
            scene("c", &[line("c")], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    let first = draw(&mut motion, 0.0);
    assert!(!motion.moves());
    next(&mut play);
    let before = motion.refresh(&play, image).expect("the scene before");
    assert_eq!(before, first);
    // It begins when it is seen, not when the story went on.
    let old = |list: &DrawList| {
        let mut quads = list.quads.iter();
        let old = quads.find(|quad| quad.texture == Some(Motion::BEFORE));
        old.map(|quad| quad.color[3])
    };
    for (now, solid) in [(5.0, 1.0), (5.5, 0.75), (6.5, 0.25)] {
        assert_eq!(old(&draw(&mut motion, now)), Some(solid));
        assert!(motion.moves() && motion.changes());
    }
    // The picture for a save shows none of it.
    assert_eq!(old(&motion.still(image)), None);
    assert_eq!(old(&draw(&mut motion, 7.0)), None);
    assert!(!motion.moves() && !motion.changes());
    // The same scene does not begin again.
    assert_eq!(motion.refresh(&play, image), None);
    assert_eq!(old(&draw(&mut motion, 7.1)), None);

    next(&mut play);
    assert_eq!(motion.refresh(&play, image), None);
    assert_eq!(draw(&mut motion, 8.0).quads, []);
    // What was gone back to has happened already.
    back(&mut play);
    assert_eq!(motion.refresh(&play, image), None);
    assert_eq!(old(&draw(&mut motion, 9.0)), None);
    assert!(!motion.moves());
}

#[test]
fn a_change_can_be_cut_short() {
    let change = json!({"effect": "wipe", "duration": 2, "flash": {"duration": 9, "intensity": 1}});
    let folder = project(
        "short",
        vec![scene(
            "a",
            &[sky("a"), line("a"), transition("a", change)],
            &[],
        )],
    );
    let (_, mut motion) = open(&folder);
    assert_eq!(draw(&mut motion, 0.0).quads.len(), 3);
    motion.finish();
    assert!(!motion.moves());
    assert_eq!(draw(&mut motion, 0.1).quads.len(), 1);
}

#[test]
fn objects_come_and_go() {
    let enter = json!({"enter": {"effect": "slide", "duration": 2, "direction": "left"},
        "exit": {"effect": "fade", "duration": 1}});
    let folder = project(
        "come",
        vec![
            scene("a", &[sky("a"), face("a", enter, &[]), line("a")], &["b"]),
            scene("b", &[sky("b"), line("b")], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    near(&face_in(&draw(&mut motion, 3.0)), &[([1280.0, 200.0], 1.0)]);
    near(&face_in(&draw(&mut motion, 4.0)), &[([690.0, 200.0], 1.0)]);
    assert!(motion.moves());
    near(&face_in(&draw(&mut motion, 5.0)), &[([100.0, 200.0], 1.0)]);
    assert!(!motion.moves());

    next(&mut play);
    motion.refresh(&play, image);
    // It is still in front of the new sky, and its image is still needed.
    assert_eq!(motion.images(at(6.0)), ["asset:face.png"]);
    let list = draw(&mut motion, 6.0);
    assert_eq!(list.quads.last().unwrap().texture, Some(TextureId(2)));
    near(&face_in(&list), &[([100.0, 200.0], 1.0)]);
    near(
        &face_in(&draw(&mut motion, 6.25)),
        &[([100.0, 200.0], 0.75)],
    );
    assert!(motion.moves());
    assert_eq!(face_in(&draw(&mut motion, 7.0)), []);
    assert!(!motion.moves());
    assert_eq!(motion.images(at(7.0)).len(), 0);

    back(&mut play);
    motion.refresh(&play, image);
    near(&face_in(&draw(&mut motion, 8.0)), &[([100.0, 200.0], 1.0)]);
    assert!(!motion.moves());
}

fn keys(channel: &str, keys: &[[f32; 2]]) -> Json {
    let keys = keys
        .iter()
        .map(|[at, value]| json!({"at": at, "value": value}));
    json!({"channel": channel, "keys": keys.collect::<Vec<_>>()})
}

#[test]
fn authors_animate_objects() {
    let tracks = json!([
        keys("x", &[[0.0, 0.0], [2.0, 100.0]]),
        keys("opacity", &[[0.0, 1.0], [2.0, 0.5]])
    ]);
    let once = ("animation", json!({"tracks": tracks}));
    let endless = (
        "animation",
        json!({"tracks": tracks, "repeat": "back_and_forth"}),
    );
    let folder = project(
        "animation",
        vec![
            scene("a", &[face("a", json!({}), &[once]), line("a")], &["b"]),
            scene("b", &[face("b", json!({}), &[endless]), line("b")], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    near(&face_in(&draw(&mut motion, 0.0)), &[([100.0, 200.0], 1.0)]);
    near(&face_in(&draw(&mut motion, 1.0)), &[([150.0, 200.0], 0.75)]);
    assert!(motion.moves());
    let end = [([200.0, 200.0], 0.5)];
    near(&face_in(&motion.still(image)), &end);
    near(&face_in(&draw(&mut motion, 2.0)), &end);
    assert!(!motion.moves());

    next(&mut play);
    motion.refresh(&play, image);
    draw(&mut motion, 3.0);
    near(&face_in(&draw(&mut motion, 6.0)), &[([150.0, 200.0], 0.75)]);
    motion.finish();
    assert!(motion.moves());
    near(&face_in(&motion.still(image)), &[([100.0, 200.0], 1.0)]);

    // What happens once has happened when the player comes back.
    back(&mut play);
    motion.refresh(&play, image);
    near(&face_in(&draw(&mut motion, 9.0)), &end);
    assert!(!motion.moves());

    play.set("reduced_motion", Some(Value::Bool(true)));
    let mut new = Motion::default();
    new.refresh(&play, image);
    near(&face_in(&draw(&mut new, 0.0)), &end);
    assert!(!new.moves());
    motion.refresh(&play, image);
    near(&face_in(&draw(&mut motion, 9.1)), &end);
    next(&mut play);
    motion.refresh(&play, image);
    draw(&mut motion, 10.0);
    near(&face_in(&draw(&mut motion, 11.0)), &[([100.0, 200.0], 1.0)]);
    assert!(!motion.moves());
}

#[test]
fn the_camera_takes_its_time() {
    let camera = |scene: &str, data: Json| object(scene, "camera", &[("camera", data)]);
    let far = json!({"position": [100, 0], "zoom": 2, "pan_duration": 2, "zoom_duration": 4,
        "easing": "linear"});
    let shaking = json!({"position": [100, 0], "zoom": 2,
        "shake": {"intensity": 20, "duration": 1, "frequency": 1, "direction": [0, 1]}});
    let folder = project(
        "camera",
        vec![
            scene("a", &[face("a", json!({}), &[]), line("a")], &["b"]),
            scene(
                "b",
                &[face("b", json!({}), &[]), line("b"), camera("b", far)],
                &["c"],
            ),
            scene(
                "c",
                &[face("c", json!({}), &[]), line("c"), camera("c", shaking)],
                &[],
            ),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    draw(&mut motion, 0.0);
    next(&mut play);
    motion.refresh(&play, image);
    // The corner is 540 to the left and 160 above the middle.
    let place =
        |moved: f32, zoom: f32| ([640.0 + (-540.0 - moved) * zoom, 360.0 - 160.0 * zoom], 1.0);
    for (now, moved, zoom) in [
        (1.0, 0.0, 1.0),
        (2.0, 50.0, 1.25),
        (3.0, 100.0, 1.5),
        (5.0, 100.0, 2.0),
    ] {
        near(&face_in(&draw(&mut motion, now)), &[place(moved, zoom)]);
        assert_eq!(motion.moves(), now < 5.0, "{now}");
    }

    next(&mut play);
    motion.refresh(&play, image);
    let (rest, solid) = place(100.0, 2.0);
    near(
        &face_in(&draw(&mut motion, 6.0)),
        &[([rest[0], rest[1] + 20.0], solid)],
    );
    assert!(motion.moves());
    near(&face_in(&motion.still(image)), &[(rest, solid)]);
    near(&face_in(&draw(&mut motion, 7.0)), &[(rest, solid)]);
    assert!(!motion.moves());
}

#[test]
fn who_does_not_want_movement_gets_none() {
    let wild = |scene: &str| {
        let slide = json!({"enter": {"effect": "slide", "duration": 2}});
        let camera = json!({"position": [50, 0], "pan_duration": 5,
            "shake": {"intensity": 90, "duration": 5}});
        let change = json!({"effect": "push", "duration": 1,
            "flash": {"duration": 5, "intensity": 1}});
        [
            face(scene, slide, &[]),
            line(scene),
            object(scene, "camera", &[("camera", camera)]),
            transition(scene, change),
        ]
    };
    let folder = project(
        "calm",
        vec![scene("a", &wild("a"), &["b"]), scene("b", &wild("b"), &[])],
    );
    let mut play = start(&folder, &Arc::new(MemoryStorage::default()), None).unwrap();
    play.set("reduced_motion", Some(Value::Bool(true)));
    let mut motion = Motion::default();
    motion.refresh(&play, image).unwrap();
    draw(&mut motion, 0.0);
    let list = draw(&mut motion, 0.5);
    near(&face_in(&list), &[([50.0, 200.0], 0.25)]);
    let [_, old]: &[Quad; 2] = list.quads[..].try_into().unwrap();
    assert_eq!(
        (old.texture, old.color[3], old.clip),
        (Some(Motion::BEFORE), 0.5, None)
    );
    draw(&mut motion, 2.0);
    assert!(!motion.moves());
}

#[test]
fn colours_lie_over_the_scene() {
    let looks = json!({"duration": 0, "tint": {"color": "#ff0000", "opacity": 0.25},
        "vignette": {"color": "#0000ff", "intensity": 0.5, "radius": 0.5},
        "flash": {"color": "#00ff00", "duration": 1, "intensity": 0.8}});
    let folder = project(
        "colours",
        vec![scene(
            "a",
            &[sky("a"), line("a"), transition("a", looks)],
            &[],
        )],
    );
    let (_, mut motion) = open(&folder);
    draw(&mut motion, 0.0);
    let list = draw(&mut motion, 0.5);
    let colors: Vec<_> = list.quads[1..].iter().map(|quad| quad.color).collect();
    let flash = [0.0, 1.0, 0.0, 0.8 * 0.25];
    assert_eq!(colors[..2], [[1.0, 0.0, 0.0, 0.25], [0.0, 0.0, 1.0, 0.5]]);
    assert!((colors[2][3] - flash[3]).abs() < 1e-4 && colors[2][..3] == flash[..3]);
    draw(&mut motion, 1.0);
    assert!(!motion.moves());

    // The picture of the vignette is clear in the middle and is made once.
    let part = motion.new_parts().pop().unwrap();
    assert_eq!(list.quads[2].texture, Some(part.image));
    let [wide, high] = part.image_size;
    let solid = |x: u32, y: u32| part.rgba[((y * wide + x) * 4) as usize];
    assert_eq!((solid(wide / 2, high / 2), solid(0, 0)), (0, 255));
    assert_eq!(solid(wide / 2, high / 4 + 2), 0);
    assert!(solid(wide / 2, high / 8) > 5 && solid(wide / 2, 0) < 255);
    assert!(motion.new_parts().is_empty());
    motion.forget();
    assert!(!motion.new_parts().is_empty());
}

/// One that left earlier from the front does not hide behind what left later from the back.
#[test]
fn what_leaves_stays_in_its_layer() {
    let exit = json!({"effect": "fade", "duration": 9});
    let at_layer = |scene: &str, name: &str, layer: i64| {
        let place = json!({"size": [10, 10], "layer": layer, "exit": exit});
        let picture = json!({"image": format!("asset:{name}.png")});
        object(scene, name, &[("transform", place), ("sprite", picture)])
    };
    let folder = project(
        "layers",
        vec![
            scene("a", &[at_layer("a", "front", 5), line("a")], &["b"]),
            scene("b", &[at_layer("b", "back", 1), line("b")], &["c"]),
            scene("c", &[at_layer("c", "middle", 2), line("c")], &[]),
        ],
    );
    let find = |name: &str| {
        let names = ["asset:back.png", "asset:middle.png", "asset:front.png"];
        let place = names.iter().position(|known| *known == name)?;
        Some((TextureId(place as u64), [10, 10]))
    };
    let (mut play, mut motion) = open(&folder);
    motion.draw(at(0.0), find);
    for now in [1.0, 2.0] {
        next(&mut play);
        motion.refresh(&play, find);
        motion.draw(at(now), find);
    }
    let list = motion.draw(at(2.5), find);
    let order: Vec<_> = list.quads.iter().filter_map(|quad| quad.texture).collect();
    assert_eq!(order, [0, 1, 2].map(TextureId));
}

/// A scene that is gone before it was drawn is seen as it would have become.
#[test]
fn an_unseen_scene_is_whole() {
    let enter = json!({"enter": {"effect": "fade", "duration": 2}});
    let change = json!({"effect": "dissolve", "duration": 1});
    let folder = project(
        "unseen",
        vec![
            scene("a", &[face("a", enter, &[]), line("a")], &["b"]),
            scene("b", &[line("b"), transition("b", change)], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    next(&mut play);
    let before = motion.refresh(&play, image).unwrap();
    near(&face_in(&before), &[([100.0, 200.0], 1.0)]);
}

/// The editor draws on another thread than the one that asked for it.
#[test]
fn a_studio_goes_to_other_threads() {
    fn sent<T: Send>() {}
    sent::<rowl_stage::Studio>();
}

fn weather(scene: &str, place: Json, picture: Json, data: Json) -> Json {
    let parts = [
        ("transform", place),
        ("sprite", picture),
        ("particles", data),
    ];
    object(scene, "weather", &parts)
}

#[test]
fn particles_move_by_themselves_and_rest_for_who_wants_it() {
    let rain = |scene: &str| weather(scene, json!({"layer": 5}), json!({}), json!({}));
    let folder = project(
        "weather",
        vec![
            scene("a", &[sky("a"), line("a"), rain("a")], &["b"]),
            scene("b", &[sky("b"), line("b"), rain("b")], &["c"]),
            scene("c", &[sky("c"), line("c")], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    assert!(motion.images(at(0.0)).is_empty());
    let first = draw(&mut motion, 7.0);
    assert!(first.quads.len() > 100, "{}", first.quads.len());
    assert!(motion.moves() && motion.wait().is_some());
    let shapes = motion.new_parts().pop().expect("the shapes");
    assert_eq!(first.quads[9].texture, Some(shapes.image));
    assert!(motion.new_parts().is_empty());
    assert_ne!(draw(&mut motion, 7.1), first);
    // The picture for a save does not depend on the time.
    let still = motion.still(image);
    draw(&mut motion, 9.0);
    assert_eq!(motion.still(image), still);

    // It goes on raining where it was, in the next scene and on the way back.
    next(&mut play);
    motion.refresh(&play, image);
    assert_eq!(draw(&mut motion, 7.0), first);
    back(&mut play);
    motion.refresh(&play, image);
    assert_eq!(draw(&mut motion, 7.0), first);

    play.set("reduced_motion", Some(Value::Bool(true)));
    motion.refresh(&play, image);
    let rest = draw(&mut motion, 7.0);
    assert_eq!(rest.quads.len(), still.quads.len());
    assert_eq!(draw(&mut motion, 8.0), rest);
    assert!(!motion.moves());
    next(&mut play);
    next(&mut play);
    motion.refresh(&play, image);
    assert_eq!(draw(&mut motion, 9.0).quads.len(), 1);
}

#[test]
fn particles_take_the_box_the_image_and_the_colour_of_their_object() {
    let place = json!({"position": [200, 100], "size": [400, 300]});
    let picture = json!({"image": "asset:face.png", "tint": "#0000ff", "opacity": 0.5});
    let data = json!({"kind": "own", "amount": 10, "reach": "within", "blend": "add"});
    let gone = json!({"position": [0, 0], "size": [9, 9]});
    let gone = weather("a", gone, json!({"image": "asset:none.png"}), json!({}));
    let folder = project(
        "faces",
        vec![
            scene(
                "a",
                &[line("a"), weather("a", place, picture, data)],
                &["b"],
            ),
            scene("b", &[line("b"), gone], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    let list = draw(&mut motion, 3.0);
    assert!(list.quads.len() > 40);
    for quad in &list.quads {
        assert_eq!(quad.texture, Some(TextureId(2)));
        assert_eq!(quad.color[..3], [0.0, 0.0, 1.0]);
        assert!(quad.color[3] <= 0.5 && quad.blend == rowl_frame::Blend::Add);
        let [x, y] = quad.transform.apply([0.0, 0.0]);
        assert!((200.0..=600.0).contains(&x) && (100.0..=400.0).contains(&y));
    }
    // An image that is not there is waited for.
    next(&mut play);
    motion.refresh(&play, image);
    assert!(draw(&mut motion, 3.0).quads.is_empty());
}

#[test]
fn a_filter_comes_with_the_change_of_the_scene() {
    let old = json!({"effect": "dissolve", "duration": 2, "filter": {"sepia": 1, "blur": 8}});
    let folder = project(
        "memory",
        vec![
            scene("a", &[sky("a"), line("a")], &["b"]),
            scene("b", &[sky("b"), line("b"), transition("b", old)], &["c"]),
            scene("c", &[sky("c"), line("c")], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    assert_eq!(draw(&mut motion, 0.0).filter, None);
    next(&mut play);
    assert_eq!(motion.refresh(&play, image).unwrap().filter, None);
    assert_eq!(draw(&mut motion, 1.0).filter, None);
    let (filter, quads) = draw(&mut motion, 2.0).filter.unwrap();
    assert_eq!((filter.sepia, filter.blur, quads), (0.5, 4.0, 2));
    let (filter, quads) = draw(&mut motion, 3.0).filter.unwrap();
    assert_eq!((filter.sepia, filter.blur, quads), (1.0, 8.0, 1));
    // Without a change it is gone at once.
    next(&mut play);
    motion.refresh(&play, image);
    assert_eq!(draw(&mut motion, 4.0).filter, None);
}
