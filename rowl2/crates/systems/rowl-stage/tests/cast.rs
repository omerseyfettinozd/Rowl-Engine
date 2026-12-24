//! Characters with layers and expressions, and images that follow each other.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{Folder, id, object, project, scene, start};
use rowl_frame::TextureId;
use rowl_platform::MemoryStorage;
use rowl_schema::Value;
use rowl_stage::{Motion, Play};
use serde_json::{Value as Json, json};

/// What is drawn: the image, its left upper corner, and how solid it is.
type Seen = Vec<(String, [f32; 2], f32)>;

const FILES: &str = "body face-calm face-happy mouth1 mouth2 shut hat coat walk0009 walk0010 \
    walk0011 sheet other";

fn image(name: &str) -> Option<(TextureId, [u32; 2])> {
    let name = name.strip_prefix("asset:")?.strip_suffix(".png")?;
    let place = FILES.split_whitespace().position(|file| file == name)?;
    Some((TextureId(place as u64), [100, 100]))
}

fn seen(motion: &mut Motion, now: f32) -> Seen {
    let list = motion.draw(Duration::from_secs_f32(now), image);
    let quads = list.quads.iter().map(|quad| {
        let file = FILES
            .split_whitespace()
            .nth(quad.texture.unwrap().0 as usize);
        let corner = quad.transform.apply([quad.rect.x, quad.rect.y]);
        (
            file.unwrap().to_owned(),
            corner.map(f32::round),
            quad.color[3],
        )
    });
    quads.collect()
}

fn names(motion: &mut Motion, now: f32) -> Vec<String> {
    seen(motion, now)
        .into_iter()
        .map(|(file, ..)| file)
        .collect()
}

fn character(name: &str, more: Json) -> (String, Json) {
    let mut doc = json!({"format": "rowl.character/1", "id": id(name).to_string(), "name": name});
    let more = more.as_object().unwrap().clone();
    doc.as_object_mut().unwrap().extend(more);
    (format!("characters/{name}.character.json"), doc)
}

fn place() -> (&'static str, Json) {
    (
        "transform",
        json!({"position": [100, 200], "size": [100, 100]}),
    )
}

fn stands(scene: &str, name: &str, expression: &str) -> Json {
    let role = json!({"definition": id(name).to_string(), "expression": expression});
    object(
        scene,
        name,
        &[place(), ("sprite", json!({})), ("character", role)],
    )
}

fn says(scene: &str, name: &str, who: Json, lines: &[(&str, &str)]) -> Json {
    let lines = lines.iter().enumerate().map(|(at, (text, expression))| {
        let id = id(&format!("{scene}/{name}/{at}")).to_string();
        json!({"content_id": id, "text": text, "expression": expression})
    });
    let mut data = json!({"lines": lines.collect::<Vec<_>>()});
    data.as_object_mut()
        .unwrap()
        .extend(who.as_object().unwrap().clone());
    object(scene, name, &[("dialogue", data)])
}

fn open(folder: &Folder) -> (Play, Motion) {
    let play = start(folder, &Arc::new(MemoryStorage::default()), None).unwrap();
    let mut motion = Motion::default();
    motion.refresh(&play, image);
    (play, motion)
}

fn next(play: &mut Play, motion: &mut Motion) {
    play.advance();
    play.step(0.0);
    motion.refresh(play, image);
}

fn margot() -> Json {
    json!({
        "layers": [
            {"name": "body", "image": "asset:body.png"},
            {"name": "face", "image": "asset:face-calm.png", "shift": [10, 5],
             "talk": ["asset:mouth1.png", "asset:mouth2.png"], "talk_fps": 5},
            {"name": "over it"},
        ],
        "expressions": {
            "happy": {"face": "asset:face-happy.png"},
            "for the winter": {"over it": {"image": "asset:coat.png", "opacity": 0.5}},
            "bare": {"over it": "", "face": null},
        },
        "speaking": {"shift": [0, -20]},
        "quiet": {"opacity": 0.4, "tint": "#808080"},
        "turn": 1,
        "blend": 2,
    })
}

#[test]
fn expressions_change_layers() {
    let folder = project(
        "expressions",
        vec![
            character("Margot", margot()),
            scene(
                "a",
                &[
                    stands("a", "Margot", ""),
                    says("a", "talk", json!({}), &[("x", "")]),
                ],
                &["b"],
            ),
            scene(
                "b",
                &[
                    stands("b", "Margot", "happy, for the winter"),
                    says("b", "talk", json!({}), &[("x", "")]),
                ],
                &["c"],
            ),
            scene(
                "c",
                &[
                    stands("c", "Margot", "for the winter,happy,nothing,bare"),
                    says("c", "talk", json!({}), &[("x", "")]),
                ],
                &[],
            ),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    let part = |file: &str, corner: [f32; 2], solid: f32| (file.to_owned(), corner, solid);
    let body = part("body", [100.0, 200.0], 1.0);
    assert_eq!(
        seen(&mut motion, 0.0),
        [body.clone(), part("face-calm", [110.0, 205.0], 1.0)]
    );
    assert!(motion.wait().is_none());
    let ahead = play.images_ahead();
    assert!(ahead.contains("asset:face-happy.png") && ahead.contains("asset:coat.png"));

    next(&mut play, &mut motion);
    let coat = part("coat", [100.0, 200.0], 0.5);
    // Another scene does not blend, and an expression without a `shift` has none.
    assert_eq!(
        seen(&mut motion, 1.0),
        [body.clone(), part("face-happy", [100.0, 200.0], 1.0), coat]
    );
    next(&mut play, &mut motion);
    assert_eq!(seen(&mut motion, 2.0), [body]);
}

#[test]
fn who_speaks_is_seen() {
    let margot_says = json!({"speaker_character": id("Margot").to_string()});
    let folder = project(
        "voices",
        vec![
            character("Margot", margot()),
            scene(
                "a",
                &[
                    stands("a", "Margot", ""),
                    says("a", "first", json!({}), &[("told", "")]),
                    says(
                        "a",
                        "second",
                        margot_says,
                        &[("one", ""), ("two", "happy"), ("three", "")],
                    ),
                    says(
                        "a",
                        "third",
                        json!({"speaker": "Evelyn"}),
                        &[("four", "bare")],
                    ),
                    // The name of a character is enough.
                    says("a", "fourth", json!({"speaker": "Margot"}), &[("five", "")]),
                ],
                &[],
            ),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    assert!(
        play.images_here()
            .contains(&"asset:face-happy.png".to_owned())
    );
    motion.set_talking(true);
    assert_eq!(names(&mut motion, 0.0), ["body", "face-calm"]);
    assert!(!motion.moves());

    // She steps forward, and her mouth moves.
    next(&mut play, &mut motion);
    motion.set_talking(true);
    assert_eq!(seen(&mut motion, 1.0)[0].1, [100.0, 200.0]);
    assert!(motion.moves());
    assert_eq!(seen(&mut motion, 1.5)[0].1, [100.0, 190.0]);
    assert_eq!(seen(&mut motion, 2.0)[0].1, [100.0, 180.0]);
    assert!(!motion.moves());
    assert_eq!(names(&mut motion, 2.0), ["body", "mouth1"]);
    let wait = motion.wait().unwrap().as_secs_f32();
    assert!((wait - 0.2).abs() < 0.01, "{wait}");
    assert_eq!(names(&mut motion, 2.21), ["body", "mouth2"]);
    motion.set_talking(false);
    assert_eq!(names(&mut motion, 2.3), ["body", "face-calm"]);
    assert_eq!(motion.wait(), None);

    // The face before goes slowly, and the expression stays until another one comes.
    next(&mut play, &mut motion);
    assert_eq!(names(&mut motion, 3.0), ["body", "face-happy", "face-calm"]);
    let halfway = seen(&mut motion, 4.0);
    assert_eq!([halfway[1].2, halfway[2].2], [1.0, 0.5]);
    assert_eq!(names(&mut motion, 5.0), ["body", "face-happy"]);
    assert!(!motion.moves());
    next(&mut play, &mut motion);
    assert_eq!(names(&mut motion, 6.0), ["body", "face-happy"]);

    // Somebody else speaks; the expression of that line is not hers.
    next(&mut play, &mut motion);
    seen(&mut motion, 7.0);
    let quiet = seen(&mut motion, 8.0);
    assert_eq!((quiet[0].1, quiet[0].2), ([100.0, 200.0], 0.4));
    assert_eq!(quiet.len(), 2);
    next(&mut play, &mut motion);
    seen(&mut motion, 9.0);
    assert_eq!(seen(&mut motion, 10.0)[0].1, [100.0, 180.0]);

    // A player who goes back sees at once how it was.
    play.back();
    play.step(0.0);
    motion.refresh(&play, image);
    assert_eq!(seen(&mut motion, 11.0)[0].2, 0.4);
    assert!(!motion.moves());
}

#[test]
fn people_talk_in_one_box() {
    let line = |name: &str, who: Json| {
        let mut line = json!({"content_id": id(name).to_string(), "text": name});
        line.as_object_mut()
            .unwrap()
            .extend(who.as_object().unwrap().clone());
        line
    };
    let margot_says = json!({"speaker_character": id("Margot").to_string()});
    let lines = [
        line("told", json!({})),
        line("one", margot_says.clone()),
        line("two", json!({"speaker": "Evelyn"})),
        line("three", json!({"speaker": "Margot"})),
    ];
    let folder = project(
        "talk-together",
        vec![
            character("Margot", margot()),
            scene(
                "a",
                &[
                    stands("a", "Margot", ""),
                    object("a", "box", &[("dialogue", json!({"lines": lines}))]),
                    // Whoever says most of the lines may stand at the box.
                    object(
                        "a",
                        "other",
                        &[(
                            "dialogue",
                            json!({"speaker": "Evelyn",
                            "lines": [line("four", json!({})), line("five", margot_says)]}),
                        )],
                    ),
                ],
                &[],
            ),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    let mut heard = Vec::new();
    for time in 0..6 {
        motion.set_talking(true);
        seen(&mut motion, time as f32 * 2.0);
        let look = seen(&mut motion, time as f32 * 2.0 + 1.0)[0].clone();
        heard.push((look.1[1], look.2));
        next(&mut play, &mut motion);
    }
    let (nobody, hers, other) = ((200.0, 1.0), (180.0, 1.0), (200.0, 0.4));
    assert_eq!(heard, [nobody, hers, other, hers, other, hers]);
}

#[test]
fn a_character_can_be_hidden() {
    let role = json!({"definition": id("Margot").to_string(), "visible": false});
    let hidden = object(
        "a",
        "Margot",
        &[place(), ("sprite", json!({})), ("character", role)],
    );
    let unknown = json!({"definition": id("nobody").to_string()});
    let picture = json!({"image": "asset:other.png"});
    let unknown = object(
        "a",
        "x",
        &[place(), ("sprite", picture), ("character", unknown)],
    );
    let folder = project(
        "hidden",
        vec![
            character("Margot", margot()),
            scene(
                "a",
                &[hidden, unknown, says("a", "talk", json!({}), &[("x", "")])],
                &[],
            ),
        ],
    );
    let (_, mut motion) = open(&folder);
    assert_eq!(names(&mut motion, 0.0), ["other"]);
}

#[test]
fn eyes_close_now_and_then() {
    let eyes = json!({"layers": [{"name": "body", "image": "asset:body.png",
        "blink": ["asset:shut.png"], "blink_fps": 10, "blink_every": 1}]});
    let talk = says("a", "talk", json!({}), &[("x", "")]);
    let folder = project(
        "blink",
        vec![
            character("Margot", eyes),
            scene("a", &[stands("a", "Margot", ""), talk], &[]),
        ],
    );
    let (_, mut motion) = open(&folder);
    assert!(
        motion
            .images(Duration::ZERO)
            .contains(&"asset:shut.png".to_owned())
    );
    let (mut now, mut shut, mut drawn) = (0.0, 0, 0);
    while now < 20.0 {
        shut += usize::from(names(&mut motion, now) == ["shut"]);
        assert!(!motion.moves());
        now += motion.wait().unwrap().as_secs_f32();
        drawn += 1;
    }
    assert!(
        (19..=20).contains(&shut) && drawn <= 2 * shut + 2,
        "{shut} of {drawn}"
    );
}

#[test]
fn pictures_follow_each_other() {
    let moving = |scene: &str, name: &str, sprite: Json, place: Json| {
        object(scene, name, &[("transform", place), ("sprite", sprite)])
    };
    let walk = json!({"image": "asset:walk0009.png", "flipbook": {"count": 3, "fps": 10}});
    let here = json!({"position": [100, 200], "size": [100, 100]});
    let away = json!({"position": [5000, 200], "size": [100, 100]});
    let sheet = json!({"image": "asset:sheet.png", "fit": "stretch",
        "flipbook": {"columns": 2, "rows": 2, "fps": 1, "repeat": "once"}});
    let talk = |scene: &str| says(scene, "talk", json!({}), &[("x", "")]);
    let folder = project(
        "sequence",
        vec![
            scene(
                "a",
                &[moving("a", "walk", walk.clone(), here.clone()), talk("a")],
                &["b"],
            ),
            scene("b", &[moving("b", "sheet", sheet, here), talk("b")], &["c"]),
            scene("c", &[moving("c", "walk", walk, away), talk("c")], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    let files = motion.images(Duration::ZERO);
    assert!(
        ["walk0009", "walk0010", "walk0011"]
            .iter()
            .all(|name| { files.contains(&format!("asset:{name}.png")) })
    );
    assert!(motion.lacks(Duration::ZERO, |name| name != "asset:walk0010.png"));
    assert!(!motion.lacks(Duration::ZERO, |_| true));
    for (now, file) in [
        (5.0, "walk0009"),
        (5.1, "walk0010"),
        (5.25, "walk0011"),
        (5.3, "walk0009"),
    ] {
        assert_eq!(names(&mut motion, now), [file]);
        assert!(!motion.moves() && motion.wait().is_some());
    }

    next(&mut play, &mut motion);
    let mut cells = Vec::new();
    for now in [6.0, 7.0, 8.0, 9.0, 99.0] {
        let list = motion.draw(Duration::from_secs_f32(now), image);
        let uv = list.quads[0].uv;
        assert!((uv.w - 0.49).abs() < 1e-4);
        cells.push([uv.x, uv.y].map(|part| (part * 2.0) as u32));
    }
    assert_eq!(cells, [[0, 0], [1, 0], [0, 1], [1, 1], [1, 1]]);
    assert_eq!(motion.wait(), None);

    // Outside of the picture there is nothing to draw again for.
    next(&mut play, &mut motion);
    names(&mut motion, 100.0);
    assert_eq!(motion.wait(), None);

    // What was over stays over for somebody who comes back.
    play.back();
    play.step(0.0);
    motion.refresh(&play, image);
    let list = motion.draw(Duration::from_secs(101), image);
    assert!(list.quads[0].uv.x > 0.5 && list.quads[0].uv.y > 0.5);

    play.set("reduced_motion", Some(Value::Bool(true)));
    next(&mut play, &mut motion);
    play.back();
    play.back();
    play.step(0.0);
    motion.refresh(&play, image);
    for now in [102.0, 102.15] {
        assert_eq!(names(&mut motion, now), ["walk0009"]);
    }
    assert_eq!(motion.wait(), None);
}

/// A layer that goes away stays behind those that were before it, and all of them are one body.
#[test]
fn layers_stay_together() {
    let doc = json!({
        "layers": [
            {"name": "body", "image": "asset:body.png"},
            {"name": "coat", "image": "asset:coat.png"},
            {"name": "face", "image": "asset:face-calm.png", "shift": [0, -10]},
        ],
        "expressions": {"warm": {"coat": ""}},
        "speaking": {"scale": 2},
        "blend": 1, "turn": 0,
    });
    let who = json!({"speaker_character": id("Margot").to_string()});
    let place = json!({"position": [100, 200], "size": [100, 100], "rotation": 90});
    let role = json!({"definition": id("Margot").to_string()});
    let stands = object(
        "a",
        "Margot",
        &[
            ("transform", place),
            ("sprite", json!({})),
            ("character", role),
        ],
    );
    let folder = project(
        "together",
        vec![
            character("Margot", doc),
            scene(
                "a",
                &[
                    stands,
                    says("a", "talk", who, &[("one", ""), ("two", "warm")]),
                ],
                &[],
            ),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    let first = seen(&mut motion, 0.0);
    let away = [0, 1].map(|axis| first[2].1[axis] - first[0].1[axis]);
    // Turned to the right, what was above is to the right, and twice as far.
    assert_eq!(away, [20.0, 0.0]);
    next(&mut play, &mut motion);
    assert_eq!(names(&mut motion, 1.0), ["body", "coat", "face-calm"]);
    assert_eq!(seen(&mut motion, 1.5)[1].2, 0.5);
    assert_eq!(names(&mut motion, 2.0), ["body", "face-calm"]);
}

/// Who leaves is seen as they were.
#[test]
fn a_sequence_leaves_where_it_was() {
    let sprite = json!({"image": "asset:walk0009.png",
        "flipbook": {"count": 3, "fps": 1, "repeat": "once"}});
    let place = json!({"position": [100, 200], "size": [100, 100],
        "exit": {"effect": "fade", "duration": 1}});
    let talk = |scene: &str| says(scene, "talk", json!({}), &[("x", "")]);
    let folder = project(
        "leaves",
        vec![
            scene(
                "a",
                &[
                    object("a", "walk", &[("transform", place), ("sprite", sprite)]),
                    talk("a"),
                ],
                &["b"],
            ),
            scene("b", &[talk("b")], &[]),
        ],
    );
    let (mut play, mut motion) = open(&folder);
    assert!(
        motion
            .images(Duration::ZERO)
            .contains(&"asset:walk0011.png".to_owned())
    );
    names(&mut motion, 0.0);
    assert_eq!(names(&mut motion, 1.0), ["walk0010"]);
    next(&mut play, &mut motion);
    assert_eq!(names(&mut motion, 1.0), ["walk0010"]);
    assert_eq!(names(&mut motion, 2.5), [""; 0]);
}
