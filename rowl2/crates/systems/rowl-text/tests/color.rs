//! Letters with their own colors, as emoji have, look as the font says. `tests/color/make.py`
//! makes the font and the expected colors.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_frame::{ImagePart, Quad};
use rowl_text::{Look, Markup, Show, Typesetter};
use serde_json::Value;

const FONT: &[u8] = include_bytes!("color/color.ttf");
/// Pixels of a letter, which is 1000 units wide and high.
const SIZE: f32 = 100.0;

fn setter() -> Typesetter {
    let mut setter = Typesetter::new(0);
    assert_eq!(setter.add_font(FONT.to_vec()).unwrap(), ["Rowl Color Test"]);
    setter.name_font("color", "Rowl Color Test");
    setter
}

fn draw(setter: &mut Typesetter, text: &str, color: [f32; 4]) -> (Vec<Quad>, Vec<ImagePart>) {
    let look = Look {
        size: SIZE,
        color,
        ..Look::default()
    };
    let block = setter.lay_out(&Markup::new(text), &look, 5000.0);
    assert!(block.missing.is_empty(), "{text}");
    let show = Show {
        at: [0.0; 2],
        scale: 1.0,
        letters: usize::MAX,
        time: 0.0,
        opacity: 1.0,
    };
    let mut quads = Vec::new();
    setter.draw(&block, show, &mut quads);
    (quads, setter.new_parts())
}

/// The color at a place of the picture, multiplied with its alpha, from 0 to 255.
fn pixel(quads: &[Quad], parts: &[ImagePart], [x, y]: [f32; 2]) -> [i32; 4] {
    let mut found = [0.0; 4];
    for quad in quads {
        let (dx, dy) = (x - quad.rect.x, y - quad.rect.y);
        if dx < 0.0 || dy < 0.0 || dx >= quad.rect.w || dy >= quad.rect.h {
            continue;
        }
        let part = &parts[0];
        let [u, v] = [quad.uv.x, quad.uv.y].map(|at| (at * part.image_size[0] as f32) as u32);
        let part = parts.iter().find(|part| part.at == [u, v]).unwrap();
        let at = (dy as usize * part.size[0] as usize + dx as usize) * 4;
        let [r, g, b, a] = quad.color;
        for (index, tint) in [r * a, g * a, b * a, a].into_iter().enumerate() {
            found[index] += f32::from(part.rgba[at + index]) * tint;
        }
    }
    found.map(|part| part.round() as i32)
}

fn near(a: [i32; 4], b: [i32; 4], by: i32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by)
}

#[test]
fn every_paint_of_a_font_is_drawn() {
    let expected: BTreeMap<char, Value> =
        serde_json::from_str(include_str!("color/expected.json")).unwrap();
    let mut wrong = Vec::new();
    let mut setter = setter();
    // The base line, from a letter that fills its square.
    let (quads, _) = draw(&mut setter, "<font=color>\u{2764}</font>", [1.0; 4]);
    let (left, top) = (quads[0].rect.x + 1.0, quads[0].rect.y + 1.0);
    for (letter, expected) in &expected {
        setter.forget();
        let text = format!("<font=color>{letter}</font>");
        let (quads, parts) = draw(&mut setter, &text, [1.0; 4]);
        for (place, color) in expected["at"].as_object().unwrap() {
            let (x, y) = place.split_once(',').unwrap();
            let [x, y] = [x, y].map(|at| at.parse::<f32>().unwrap() * SIZE / 1000.0);
            let color: Vec<i32> = serde_json::from_value(color.clone()).unwrap();
            let color = color.try_into().unwrap();
            let seen = pixel(&quads, &parts, [left + x + 0.1, top + SIZE - y + 0.1]);
            // Gradients change by about 5 from one pixel to the next.
            let by = if *letter < '\u{e000}' { 6 } else { 2 };
            if !near(seen, color, by) {
                wrong.push(format!(
                    "{} {place}: {seen:?}, not {color:?}",
                    expected["name"]
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(expected.len(), 28 + 6);
}

#[test]
fn a_letter_takes_the_color_of_the_text_where_it_wants_to() {
    let mut setter = setter();
    let ink = |setter: &mut Typesetter, text: &str, color| {
        let (quads, parts) = draw(setter, &format!("<font=color>{text}</font>"), color);
        let rect = quads[0].rect;
        let at = |x| [rect.x + x, rect.y + rect.h / 2.0];
        [20.0, 45.0].map(|x| pixel(&quads, &parts, at(x)))
    };
    let green = [0.0, 1.0, 0.0, 1.0];
    let (quads, parts) = draw(&mut setter, "<font=color>g</font>", green);
    let rect = quads[0].rect;
    let at = |x| pixel(&quads, &parts, [rect.x + x, rect.y + 50.0]);
    assert_eq!((at(20.0), at(80.0)), ([255, 0, 0, 255], [0, 255, 0, 255]));
    // The same letter in another color, and fading out.
    let (quads, parts) = draw(&mut setter, "<font=color>g</font>", [0.0, 0.0, 1.0, 0.5]);
    let at = |x| pixel(&quads, &parts, [rect.x + x, rect.y + 50.0]);
    assert!(near(at(20.0), [128, 0, 0, 128], 1), "{:?}", at(20.0));
    assert!(near(at(80.0), [0, 0, 128, 128], 1), "{:?}", at(80.0));
    // All of it in the color of the text.
    assert_eq!(ink(&mut setter, "h", green), [[0, 255, 0, 255]; 2]);
    // Other letters are not drawn anew for another color.
    draw(&mut setter, "<font=color>a</font>x", green);
    let (_, parts) = draw(&mut setter, "<font=color>a</font>x", [0.0, 0.0, 1.0, 1.0]);
    assert!(parts.is_empty());
}

#[test]
fn emoji_belong_together() {
    let mut setter = setter();
    let mut seen = |text: &str| {
        // Without its name: the font only helps out where others have no letters.
        setter.forget();
        let (quads, parts) = draw(&mut setter, text, [1.0; 4]);
        let middle = |quad: &Quad| [quad.rect.x + 20.0, quad.rect.y + 50.0];
        let colors: Vec<_> = quads
            .iter()
            .map(|quad| pixel(&quads, &parts, middle(quad)))
            .collect();
        let block = setter.lay_out(&Markup::new(text), &Look::default(), 500.0);
        (block.count(), colors)
    };
    let (face, heart, blue) = ([200, 100, 50, 255], [255, 0, 0, 255], [0, 0, 255, 255]);
    assert_eq!(seen("\u{1f469}"), (1, vec![face]));
    assert_eq!(seen("\u{2764}\u{fe0f}"), (1, vec![heart]));
    assert_eq!(seen("\u{1f469}\u{1f3fd}"), (1, vec![blue]));
    assert_eq!(seen("\u{1f469}\u{200d}\u{2764}\u{fe0f}"), (1, vec![blue]));
    assert_eq!(seen("\u{1f469}\u{2764}"), (2, vec![face, heart]));
}

/// Changes a table of the font.
fn broken(table: &[u8; 4], change: impl Fn(&mut [u8])) -> Vec<u8> {
    let mut font = FONT.to_vec();
    let entry = font[12..]
        .chunks(16)
        .position(|entry| entry[..4] == *table)
        .unwrap()
        * 16
        + 12;
    let number = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().unwrap()) as usize;
    let (start, length) = (number(entry + 8), number(entry + 12));
    change(&mut font[start..start + length]);
    font
}

#[test]
fn a_broken_font_does_not_stop_the_game() {
    // Three colors less than the letters use, and then all kinds of nonsense in the paints.
    let mut fonts = vec![broken(b"CPAL", |table| table[7] = 1)];
    let tables = [
        b"COLR", b"COLR", b"COLR", b"glyf", b"loca", b"cmap", b"GSUB", b"hmtx", b"maxp",
    ];
    for (seed, table) in (0..90_usize).zip(tables.iter().cycle()) {
        fonts.push(broken(table, |table| {
            for step in 0..4 {
                let at = (seed * 7919 + step * 104_729) % table.len();
                table[at] = table[at].wrapping_add((seed * 31 + step) as u8 | 1);
            }
        }));
    }
    for font in fonts {
        let mut setter = Typesetter::new(0);
        if setter.add_font(font).is_err() {
            continue;
        }
        setter.name_font("color", "Rowl Color Test");
        let all: String = ('\u{e000}'..='\u{e01b}').chain('a'..='h').collect();
        let look = Look::default();
        let text = Markup::new(&format!("<font=color>{all}</font>"));
        let block = setter.lay_out(&text, &look, 500.0);
        let show = Show {
            at: [0.0; 2],
            scale: 1.0,
            letters: usize::MAX,
            time: 0.0,
            opacity: 1.0,
        };
        setter.draw(&block, show, &mut Vec::new());
        // Letters of other fonts are still there.
        assert_eq!(draw(&mut setter, "x", [1.0; 4]).0.len(), 1);
    }
}

/// Quads of a text that begins at a place, some seconds after its beginning.
fn placed(text: &str, at: [f32; 2], scale: f32, time: f32) -> Vec<Quad> {
    let mut setter = setter();
    let look = Look {
        size: SIZE,
        ..Look::default()
    };
    let text = Markup::new(&format!("<font=color>{text}</font>"));
    let block = setter.lay_out(&text, &look, 5000.0);
    let show = Show {
        at,
        scale,
        letters: usize::MAX,
        time,
        opacity: 1.0,
    };
    let mut quads = Vec::new();
    setter.draw(&block, show, &mut quads);
    quads
}

#[test]
fn letters_are_where_they_belong() {
    let first = placed("\u{2764}\u{2764}", [0.0; 2], 1.0, 0.0);
    let top = first[0].rect.y + 1.0;
    for (at, scale) in [
        ([0.0; 2], 1.0),
        ([13.0, 7.0], 2.0),
        ([40.0, -30.0], 0.5),
        ([0.25, 9.0], 1.0),
        ([5.0, 5.0], 4.0),
    ] {
        let quads = placed("\u{2764}\u{2764}", at, scale, 0.0);
        assert_eq!(quads.len(), 2);
        for (index, quad) in quads.iter().enumerate() {
            // Without the empty pixel around it; pictures end at 256 pixels and are scaled up.
            let edge = (SIZE * scale / 256.0).max(1.0) / scale;
            let left = at[0] + index as f32 * SIZE;
            let near = |a: f32, b: f32| (a - b).abs() <= 1.1 * edge;
            let rect = quad.rect;
            assert!(near(rect.x + edge, left), "{at:?} {scale} {rect:?}");
            // In whole pixels the base line of the first text is up to half of one away.
            let high = (rect.y + edge - at[1] - top).abs();
            assert!(high <= 1.1 * edge + 0.5, "{at:?} {scale} {rect:?}");
            assert!(near(rect.w - 2.0 * edge, SIZE) && near(rect.h - 2.0 * edge, SIZE));
        }
    }
    // The line below runs from edge to edge, in whole pixels.
    let quads = placed("<u>\u{2764}\u{2764}</u>", [13.0, 7.0], 2.0, 0.0);
    let (left, right) = (quads[0].rect, quads[quads.len() - 3].rect);
    assert_eq!((left.x, right.x + right.w), (13.0, 13.0 + 2.0 * SIZE));
    assert!((left.y * 2.0).fract() == 0.0 && left.h >= 0.5 && left.h < SIZE / 5.0);
    assert!(
        left.y > 7.0 + top + SIZE / 2.0 && left.y < 7.0 + top + SIZE * 1.5,
        "{left:?}"
    );
}

#[test]
fn waves_and_shaking_move_letters() {
    let text = "<wave speed=0.5 amplitude=20>\u{2764}\u{2764}</wave>";
    let still = placed("\u{2764}\u{2764}", [0.0; 2], 1.0, 0.0);
    for time in [0.0, 0.3, 1.0, 1.7] {
        for (index, quad) in placed(text, [0.0; 2], 1.0, time).iter().enumerate() {
            let turn = std::f32::consts::TAU * time * 0.5 + index as f32 * 0.5;
            let moved = quad.rect.y - still[index].rect.y;
            assert!(
                (moved - 20.0 * turn.sin()).abs() <= 1.0,
                "{time} {index}: {moved}"
            );
            assert_eq!(quad.rect.x, still[index].rect.x);
        }
    }
    let text = "<shake intensity=10>\u{2764}\u{2764}</shake>";
    let mut moves = Vec::new();
    for step in 0..200 {
        // It jumps 20 times in a second and stands still in between.
        let time = step as f32 / 20.0 + 0.01;
        let quads = placed(text, [0.0; 2], 1.0, time);
        assert_eq!(quads, placed(text, [0.0; 2], 1.0, time + 0.03));
        for (quad, still) in quads.iter().zip(&still) {
            moves.push([quad.rect.x - still.rect.x, quad.rect.y - still.rect.y]);
        }
    }
    for axis in 0..2 {
        let all = || moves.iter().map(|moved| moved[axis]);
        assert!(all().all(|by| by.abs() <= 11.0));
        // Everywhere, and about as often on one side as on the other.
        assert!(all().any(|by| by >= 9.0) && all().any(|by| by <= -9.0));
        assert!((all().sum::<f32>() / 400.0).abs() < 1.5);
        let small = all().filter(|by| by.abs() < 5.0).count();
        assert!((150..250).contains(&small), "{small}");
    }
    // Two letters, and both directions, do not move together.
    let same = moves
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|[a, b]| (a[0] - b[0]).abs() < 2.0);
    assert!(same.count() < 60);
    let same = moves.iter().filter(|[x, y]| (x - y).abs() < 2.0);
    assert!(same.count() < 120);
}
