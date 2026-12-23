//! A project brings its own fonts, for all of its texts or for a single word.
#![deny(unsafe_code)]

mod common;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use common::{Folder, id, object, project, scene, start};
use rowl_frame::Quad;
use rowl_platform::MemoryStorage;
use rowl_schema::{Document, Screen};
use rowl_stage::{Play, ScreenView, Talk};
use rowl_ui::Data;
use serde_json::{Value as Json, json};

/// Its digits are not as wide as those of the engine's own font.
const FONT: &[u8] = include_bytes!("../../rowl-text/fonts/NotoSansArabic-Bold.ttf");

/// A game that says something, with these files in `assets/fonts`.
fn game(text: &str, style: Json, default: Option<&str>, fonts: &[(&str, &[u8])]) -> (Folder, Play) {
    let place = json!({"position": [100, 400], "size": [1000, 200]});
    let line = json!({"content_id": id("line").to_string(), "text": text});
    let said = json!({"text_speed": 0, "box_style": id("look").to_string(), "lines": [line]});
    let said = object("a", "box", &[("transform", place), ("dialogue", said)]);
    let folder = project("fonts", vec![scene("a", &[said], &[])]);
    let mut look = json!({"format": "rowl.style/1", "id": id("look").to_string(), "name": "look", "font_size": 90});
    let more = style.as_object().unwrap().clone();
    look.as_object_mut().unwrap().extend(more);
    folder.write("styles/look.style.json", look);
    let mut info = json!({"format": "rowl.project/1", "id": id("game").to_string(), "name": "f",
        "version": "1", "start_scene": id("a").to_string(), "resolution": [1280, 720],
        "revision": 0});
    if let Some(default) = default {
        info["font"] = json!(default);
    }
    folder.write("project.rowl.json", info);
    let place = folder.0.join("assets/fonts");
    fs::create_dir_all(&place).unwrap();
    for (name, file) in fonts {
        let path = place.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file).unwrap();
    }
    let play = start(&folder, &Arc::new(MemoryStorage::default()), None).unwrap();
    (folder, play)
}

/// Where the last letter ends.
fn end(quads: &[Quad]) -> f32 {
    let letters = quads.iter().filter(|quad| quad.texture.is_some());
    letters
        .map(|quad| quad.rect.x + quad.rect.w)
        .fold(0.0, f32::max)
}

fn said(talk: &mut Talk, play: &Play) -> f32 {
    talk.refresh(play, Duration::ZERO);
    let mut quads = Vec::new();
    talk.draw(Duration::from_secs(1), 1.0, |_| None, &mut quads);
    end(&quads)
}

fn says(text: &str, style: Json, default: Option<&str>, fonts: &[(&str, &[u8])]) -> f32 {
    let (_folder, play) = game(text, style, default, fonts);
    said(&mut Talk::default(), &play)
}

#[test]
fn a_font_is_for_all_or_for_one_word() {
    let mine: &[(&str, &[u8])] = &[("El yazısı.TTF", FONT)];
    let plain = says("1234512345", json!({}), None, &[]);
    // It is there, but nobody asked for it.
    assert_eq!(says("1234512345", json!({}), None, mine), plain);
    let word = says("12345<font=El yazısı>12345</font>", json!({}), None, mine);
    let all = says("1234512345", json!({}), Some("El yazısı"), mine);
    let look = says(
        "1234512345",
        json!({"font_family": "El yazısı"}),
        None,
        mine,
    );
    assert!((word - plain).abs() > 1.0, "{word} {plain}");
    assert!(
        (all - plain).abs() > (word - plain).abs() + 1.0,
        "{all} {word}"
    );
    assert_eq!(look, all);
}

#[test]
fn what_is_no_font_does_no_harm() {
    let plain = says("12345", json!({}), None, &[]);
    let bad: &[(&str, &[u8])] = &[("a.ttf", b"no font"), ("OFL.txt", b"text"), ("b.otf", FONT)];
    assert_eq!(says("12345", json!({}), Some("a"), bad), plain);
    assert_eq!(says("12345", json!({}), Some("OFL"), bad), plain);
    assert_ne!(says("12345", json!({}), Some("b"), bad), plain);
}

#[test]
fn another_game_brings_other_fonts() {
    let (_one, first) = game("12345", json!({}), None, &[]);
    let (_two, second) = game("12345", json!({}), Some("b"), &[("b.ttf", FONT)]);
    let mut talk = Talk::default();
    let plain = said(&mut talk, &first);
    assert_ne!(said(&mut talk, &second), plain);
    assert_eq!(said(&mut talk, &first), plain);
}

#[test]
fn a_screen_has_them_too() {
    let (_folder, play) = game("1", json!({}), None, &[("b.ttf", FONT)]);
    let width = |font: &str| {
        let file = json!({"format": "rowl.screen/1", "id": id("s").to_string(), "name": "s",
            "root": {"id": id("t").to_string(), "type": "text", "text": "12345",
                "look": {"font": font}}});
        let file = Screen::from_json(file.to_string().as_bytes()).unwrap();
        let (mut screen, _) = ScreenView::new(&file, play.fonts());
        screen.fill(Data::new());
        screen.lay_out([1280.0, 720.0], |_| None);
        let mut quads = Vec::new();
        screen.draw(Duration::ZERO, 1.0, |_| None, &mut quads);
        end(&quads)
    };
    assert_ne!(width("b"), width("nothing"));
}

#[test]
fn a_name_means_one_font() {
    let own = says("12345", json!({}), Some("b"), &[("b.ttf", FONT)]);
    let plain = says("12345", json!({}), None, &[]);
    let of =
        |default: &str, fonts: &[(&str, &[u8])]| says("12345", json!({}), Some(default), fonts);
    // The folder is a part of the name.
    let two: &[(&str, &[u8])] = &[("x/b.ttf", FONT), ("y/b.ttf", b"no font")];
    assert_eq!(
        [of("x/b", two), of("y/b", two), of("b", two)],
        [own, plain, plain]
    );
    // Of two files with one name the first counts.
    let twins: &[(&str, &[u8])] = &[("b.otf", FONT), ("b.ttf", b"no font")];
    assert_eq!(of("b", twins), own);
    // The name that the font has itself.
    assert_eq!(of("Noto Sans Arabic", &[("b.ttf", FONT)]), own);
    assert_eq!(of("", &[(".ttf", FONT)]), plain);
}
