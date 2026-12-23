//! What a player sees is compared with pictures that somebody has looked at.
//!
//! When a picture has to change, `ROWL_BLESS=1 cargo test -p rowl-stage --test golden` writes the
//! new ones. Look at them before they are committed.
#![deny(unsafe_code)]

mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use common::{Folder, id, object, project, scene, start};
use rowl_platform::MemoryStorage;
use rowl_stage::Studio;
use serde_json::{Value as Json, json};

/// Other graphics cards round otherwise. What is less than this nobody can see.
const MOST: u8 = 8;
/// A pixel that differs by more than this counts, and of a thousand only one may.
const SEEN: u8 = 2;

fn sprite(scene: &str, name: &str, place: Json, picture: Json) -> Json {
    object(scene, name, &[("transform", place), ("sprite", picture)])
}

fn says(scene: &str, who: &str, text: &str) -> Json {
    let line = json!({"content_id": id(&format!("{scene}/line")).to_string(), "text": text});
    let place = json!({"position": [60, 520], "size": [1160, 170], "layer": 5});
    let said = json!({"speaker": who, "lines": [line]});
    object(scene, "says", &[("transform", place), ("dialogue", said)])
}

fn game() -> Folder {
    let sky = |scene| {
        let place = json!({"position": [0, 0], "size": [1280, 720]});
        let picture = json!({"image": "asset:images/sky.png", "fit": "stretch"});
        sprite(scene, "sky", place, picture)
    };
    let face = |more: Json| {
        let mut picture = json!({"image": "asset:images/face.png"});
        let more = more.as_object().unwrap().clone();
        picture.as_object_mut().unwrap().extend(more);
        picture
    };
    let first = [
        sky("a"),
        // Larger, smaller, turned, coloured, and partly to be seen through.
        sprite(
            "a",
            "large",
            json!({"position": [80, 60], "size": [300, 300], "layer": 1}),
            face(json!({})),
        ),
        sprite(
            "a",
            "small",
            json!({"position": [420, 80], "size": [40, 40], "layer": 1}),
            face(json!({})),
        ),
        sprite(
            "a",
            "turned",
            json!({"position": [520, 90], "size": [200, 200], "rotation": 30, "layer": 1}),
            face(json!({"tint": "#80c0ffff"})),
        ),
        sprite(
            "a",
            "faint",
            json!({"position": [600, 200], "size": [260, 160], "layer": 2}),
            face(json!({"opacity": 0.4, "fit": "contain"})),
        ),
        says(
            "a",
            "Şefika",
            "Iğdır'ın çöğüründe ışıl ışıl bir gün — “öyle mi?” مرحبا بالعالم 1914",
        ),
    ];
    let options = json!({"options": [
        {"id": id("o1").to_string(), "text": "Çayıra yürü", "to": id("a").to_string()},
        {"id": id("o2").to_string(), "text": "Tepeye tırman", "to": id("a").to_string()}]});
    let look = json!({"position": [40, -20], "zoom": 1.5, "rotation": 5});
    let second = [
        sky("b"),
        object("b", "camera", &[("camera", look)]),
        object("b", "choice", &[("choice", options)]),
    ];
    let folder = project(
        "golden",
        vec![scene("a", &first, &["b"]), scene("b", &second, &[])],
    );
    let images = folder.0.join("assets/images");
    fs::create_dir_all(&images).unwrap();
    for entry in fs::read_dir(here().join("images")).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), images.join(entry.file_name())).unwrap();
    }
    folder
}

fn here() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden"))
}

#[test]
fn scenes_look_as_they_did() {
    let folder = game();
    let mut studio = Studio::open().unwrap();
    for name in ["a", "b"] {
        let play = start(&folder, &Arc::new(MemoryStorage::default()), Some(id(name))).unwrap();
        let now = studio.png(&play, play.size()).unwrap();
        let file = here().join(format!("{name}.png"));
        if std::env::var_os("ROWL_BLESS").is_some() {
            fs::write(&file, &now).unwrap();
            continue;
        }
        let kept = rowl_basis::pixels(&fs::read(&file).unwrap()).unwrap();
        let shown = rowl_basis::pixels(&now).unwrap();
        assert_eq!(shown.0, kept.0, "{name}");
        let (mut most, mut seen) = (0, 0);
        let pairs = shown
            .1
            .as_chunks::<4>()
            .0
            .iter()
            .zip(kept.1.as_chunks::<4>().0);
        for (one, other) in pairs {
            let apart = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b)).max();
            let apart = apart.unwrap_or_default();
            most = most.max(apart);
            seen += usize::from(apart > SEEN);
        }
        let all = kept.1.len() / 4;
        println!("{name}: at most {most} apart, {seen} of {all} pixels by more than {SEEN}");
        if most > MOST || seen * 1000 > all {
            let new = std::env::temp_dir().join(format!("rowl-golden-{name}.png"));
            fs::write(&new, &now).unwrap();
            panic!(
                "{name} looks different (at most {most}, {seen} of {all} pixels): see {}",
                new.display()
            );
        }
    }
}
