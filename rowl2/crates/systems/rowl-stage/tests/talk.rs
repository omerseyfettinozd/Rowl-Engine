//! What the story says is shown in boxes, letter by letter, with options to choose from.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{Folder, Notes, id, line, object, project, scene, start, start_with};
use rowl_audio::{Channel, Duck, Order};
use rowl_frame::{Quad, TextureId};
use rowl_schema::Value;
use rowl_stage::{Motion, Pace, Play, STYLE_PARTS, Settings, Spot, Talk};
use rowl_util::Id;
use serde_json::{Value as Json, json};

const LETTERS: u64 = 1 << 32;

fn at(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds)
}

fn say(scene: &str, mut data: Json) -> Json {
    let place = json!({"position": [100, 400], "size": [1000, 200]});
    let lines = data["lines"].as_array_mut().unwrap();
    for (index, line) in lines.iter_mut().enumerate() {
        let id = id(&format!("{scene}/{index}")).to_string();
        *line = json!({"content_id": id, "text": line.clone()});
    }
    object(scene, "box", &[("transform", place), ("dialogue", data)])
}

fn game(test: &str) -> Folder {
    let first = say(
        "a",
        json!({"speaker": "Ayşe", "text_speed": 10, "box_style": id("look").to_string(),
            "lines": ["Merhaba", "<speed=0.5>{ad}</speed>"]}),
    );
    let option = |name: &str, data: Json| {
        let mut option =
            json!({"id": id(name).to_string(), "text": name, "to": id("b").to_string()});
        option
            .as_object_mut()
            .unwrap()
            .extend(data.as_object().unwrap().clone());
        option
    };
    let options = json!({"box_style": id("menu").to_string(), "options": [
        option("one", json!({})),
        option("two", json!({"when": "1 > 2", "if_false": "hidden"})),
        option("three", json!({"when": "1 > 2", "if_false": "locked", "locked_hint": "no"})),
        option("four", json!({}))]});
    let ask = object("a", "ask", &[("choice", options)]);
    let auto = json!({"text_speed": 10, "auto_advance": true, "auto_advance_delay": 1,
        "lines": ["ab", "<shake intensity=2>c</shake>"]});
    let prompt = json!({"prompt": "Well?", "options": [option("five", json!({}))]});
    let folder = project(
        test,
        vec![
            scene("a", &[first, ask], &[]),
            scene("b", &[say("b", auto)], &["c"]),
            scene(
                "c",
                &[line("c"), object("c", "ask", &[("choice", prompt)])],
                &[],
            ),
        ],
    );
    let looks = [
        (
            "look",
            json!({"box_color": "#ff0000", "box_opacity": 0.5, "corner_radius": 7,
            "border_thickness": 3, "border_color": "#00ff00", "speaker_color": "#ffffff"}),
        ),
        (
            "menu",
            json!({"buttons": [
            {"x": 10, "y": 20, "width": 300, "height": 50, "background_color": "#0000ff",
                "hover_color": "#00ffff", "normal_image": "asset:images/button.png"},
            {},
            {"x": 10, "y": 80, "width": 300, "height": 50, "disabled_color": "#111111"},
            {"x": 10, "y": 140, "width": 300, "height": 50, "background_color": "#0000ff",
                "hover_color": "#00ffff"}]}),
        ),
    ];
    for (name, mut look) in looks {
        look["format"] = json!("rowl.style/1");
        look["id"] = json!(id(name).to_string());
        look["name"] = json!(name);
        folder.write(&format!("styles/{name}.style.json"), look);
    }
    let name = json!({"format": "rowl.variables/1", "variables": [
        {"id": id("ad").to_string(), "name": "ad", "type": "string", "scope": "game",
            "default": "Ay<b>"}]});
    folder.write("variables.json", name);
    folder
}

fn quads(talk: &mut Talk, now: f32) -> Vec<Quad> {
    let mut quads = Vec::new();
    let picture =
        |name: &str| (name == "asset:images/button.png").then_some((TextureId(3), [10, 10]));
    talk.draw(at(now), 1.0, picture, &mut quads);
    quads
}

fn letters(quads: &[Quad]) -> usize {
    let letter = |quad: &&Quad| quad.texture.is_some_and(|texture| texture.0 >= LETTERS);
    quads.iter().filter(letter).count()
}

fn next(play: &mut Play, talk: &mut Talk, now: f32) {
    play.advance();
    play.step(0.0);
    talk.refresh(play, at(now));
}

#[test]
fn a_line_appears_letter_by_letter_in_its_box() {
    let folder = game("line");
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(5.0));
    let shown = quads(&mut talk, 5.0);
    let (panel, edge) = (&shown[0], &shown[1]);
    assert_eq!((panel.rect.x, panel.rect.y), (100.0, 400.0));
    assert_eq!((panel.rect.w, panel.rect.h), (1000.0, 200.0));
    assert_eq!((panel.color, panel.radius), ([1.0, 0.0, 0.0, 0.5], 7.0));
    assert_eq!((edge.color, edge.ring), ([0.0, 1.0, 0.0, 1.0], 3.0));
    // One letter of the line and the four of the name, dark on a light badge.
    assert_eq!(letters(&shown), 1 + 4);
    let badge = &shown[3];
    assert_eq!((badge.color, badge.texture), ([1.0; 4], None));
    assert!(badge.rect.y < 400.0 && badge.rect.w < 200.0, "{badge:?}");
    assert!(shown[4].color[0] < 0.2);
    assert!(!talk.new_parts().is_empty());

    assert!(talk.typing(at(5.0)));
    let wait = talk.wait(at(5.05)).unwrap().as_secs_f32();
    assert!((wait - 0.051).abs() < 1e-3, "{wait}");
    assert_eq!(letters(&quads(&mut talk, 5.35)), 4 + 4);
    talk.finish(at(5.4));
    assert_eq!(letters(&quads(&mut talk, 5.4)), 7 + 4);
    assert!(!talk.typing(at(5.4)));
    assert_eq!(talk.wait(at(5.4)), None);
    assert!(!talk.is_due(at(99.0)));

    // The next one is typed again; the value of a variable is no tag.
    next(&mut play, &mut talk, 6.0);
    assert!(talk.typing(at(6.0)));
    assert_eq!(letters(&quads(&mut talk, 6.3)), 2 + 4);
    assert_eq!(letters(&quads(&mut talk, 9.0)), 5 + 4);
    assert!(talk.missing().is_empty());
    // Back to the first line it is typed once more.
    play.back();
    play.step(0.0);
    talk.refresh(&play, at(20.0));
    assert!(talk.typing(at(20.0)));
    talk.begin(at(30.0));
    assert_eq!(letters(&quads(&mut talk, 30.0)), 1 + 4);
}

#[test]
fn options_are_pointed_at_and_chosen() {
    let folder = game("menu");
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    assert_eq!(talk.spot([20.0, 30.0]), Spot::Empty);
    assert!(!talk.select_next(false));
    next(&mut play, &mut talk, 0.0);
    talk.finish(at(1.0));
    let before = quads(&mut talk, 1.0).len();
    next(&mut play, &mut talk, 1.0);
    // The last line stays, and is not typed again.
    assert!(!talk.typing(at(1.0)));
    let shown = quads(&mut talk, 1.0);
    let boxes: Vec<_> = shown[before..]
        .iter()
        .filter(|quad| quad.rect.w == 300.0 && quad.ring == 0.0)
        .collect();
    assert_eq!(boxes.len(), 3);
    // The first has an image, the second one cannot be chosen.
    assert_eq!(
        (boxes[0].texture, boxes[0].color),
        (Some(TextureId(3)), [1.0; 4])
    );
    let gray = 17.0 / 255.0;
    assert_eq!(boxes[1].color, [gray, gray, gray, 1.0]);
    assert_eq!(boxes[2].color, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(letters(&shown[before..]), 3 + "three(no)".len() + 4);
    let images: Vec<_> = talk.images().collect();
    assert_eq!(images, ["asset:images/button.png"]);

    let options = [[20.0, 30.0], [20.0, 90.0], [20.0, 150.0], [20.0, 300.0]];
    let options = options.map(|place| talk.spot(place));
    assert_eq!(
        options,
        [Spot::Open(0), Spot::Locked, Spot::Open(1), Spot::Empty]
    );
    talk.select(Some(1));
    let shown = quads(&mut talk, 1.0);
    let hovered = |quad: &&Quad| quad.color == [0.0, 1.0, 1.0, 1.0];
    let hovered: Vec<_> = shown.iter().filter(hovered).collect();
    assert_eq!((hovered.len(), hovered[0].rect.y), (1, 140.0));
    let mut go = |back| {
        assert!(talk.select_next(back));
        talk.selected()
    };
    assert_eq!(
        [go(false), go(false), go(true), go(true)],
        [0, 1, 0, 1].map(Some)
    );
    talk.select(None);
    assert!(talk.select_next(true));
    assert_eq!(talk.selected(), Some(1));
    play.choose(1);
    play.step(0.0);
    talk.refresh(&play, at(2.0));
    assert_eq!(
        (talk.selected(), talk.spot([20.0, 30.0])),
        (None, Spot::Empty)
    );
}

#[test]
fn some_lines_go_on_by_themselves() {
    let folder = game("auto");
    let mut play = start(&folder, &Arc::default(), Some(id("b"))).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    // Two letters at ten a second, and one second of rest.
    assert!(!talk.is_due(at(1.19)));
    let wait = talk.wait(at(0.7)).unwrap().as_secs_f32();
    assert!((wait - 0.501).abs() < 1e-3, "{wait}");
    // Who does not wait for the letters still has the time to read.
    talk.finish(at(0.1));
    assert!(!talk.is_due(at(1.05)) && talk.is_due(at(1.1)));
    // Told once, it waits for the next line, even when there is none.
    assert!(!talk.is_due(at(9.0)) && talk.wait(at(9.0)).is_none());
    // Letters that shake need one picture after the other.
    next(&mut play, &mut talk, 2.0);
    assert!(talk.wait(at(2.2)).unwrap() <= Duration::from_millis(16));
}

#[test]
fn a_question_takes_the_place_of_the_line() {
    let folder = game("prompt");
    let mut play = start(&folder, &Arc::default(), Some(id("c"))).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    assert_eq!(letters(&quads(&mut talk, 9.0)), 1);
    next(&mut play, &mut talk, 9.0);
    // `Well?` and the option, both at once and in boxes that nobody described.
    let shown = quads(&mut talk, 9.0);
    assert_eq!(letters(&shown), 5 + 4);
    let picture = |quad: &Quad| {
        let rect = &quad.rect;
        rect.x >= 0.0 && rect.y >= 0.0 && rect.x + rect.w <= 1280.0 && rect.y + rect.h <= 720.0
    };
    assert!(shown.iter().all(picture));
    assert_eq!(talk.spot([640.0, 370.0]), Spot::Open(0));
}

#[test]
fn a_long_line_shrinks_to_stay_in_its_box() {
    let text = "uzun bir satır ".repeat(60);
    let long = say("a", json!({"typewriter_enabled": false, "lines": [text]}));
    let folder = project("long", vec![scene("a", &[long], &[])]);
    let play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    let shown = quads(&mut talk, 0.0);
    assert_eq!(letters(&shown), "uzunbirsatır".chars().count() * 60);
    let lowest = shown[2..].iter().map(|quad| quad.rect.y + quad.rect.h);
    assert!(lowest.fold(0.0, f32::max) <= 600.0);
}

#[test]
fn a_box_grows_with_its_object_and_its_text_is_aligned() {
    let left = |align: &str, name: &str| {
        let place = json!({"position": [100.5, 400.5], "size": [400, 100], "scale": 2.0});
        let data = json!({"speaker": name, "typewriter_enabled": false,
            "box_style": id("look").to_string(), "lines": [
                {"content_id": id("a/0").to_string(), "text": "ab"}]});
        let talk = object("a", "box", &[("transform", place), ("dialogue", data)]);
        let folder = project("align", vec![scene("a", &[talk], &[])]);
        let look = json!({"format": "rowl.style/1", "id": id("look").to_string(), "name": "look",
            "text_alignment": align, "border_thickness": 0});
        folder.write("styles/look.style.json", look);
        let play = start(&folder, &Arc::default(), None).unwrap();
        let mut talk = Talk::default();
        talk.refresh(&play, at(0.0));
        let shown = quads(&mut talk, 1.0);
        // Twice as large around its middle.
        let area = shown[0].rect;
        assert_eq!(
            (area.x, area.y, area.w, area.h),
            (-99.5, 350.5, 800.0, 200.0)
        );
        // The box, two letters, the badge and the letters of the name on it.
        let badge = shown[3].rect;
        for letter in &shown[4..] {
            let x = letter.rect.x;
            assert!(
                x > badge.x && x + letter.rect.w < badge.x + badge.w,
                "{name}"
            );
        }
        shown[1].rect.x
    };
    let [start, center, right] = ["left", "center", "Right"].map(|align| left(align, "Ayşe"));
    assert!(start < 0.0, "{start}");
    assert!((270.0..330.0).contains(&center), "{center}");
    assert!(right > 600.0, "{right}");
    // A name from right to left stays on its badge as well.
    left("start", "ليلى");
}

/// Where the boxes of two options are, and that of the line at `y`.
fn options_at(y: f32, scale: f64, look: &Json) -> Vec<[f32; 4]> {
    let said = json!({"typewriter_enabled": false, "lines": [
        {"content_id": id("a/0").to_string(), "text": "H"}]});
    let option =
        |name: &str| json!({"id": id(name).to_string(), "text": "H", "to": id("b").to_string()});
    let options =
        json!({"box_style": id("look").to_string(), "options": [option("1"), option("2")]});
    let place = json!({"position": [0, y], "size": [1280, 100]});
    let folder = project(
        "room",
        vec![
            scene(
                "a",
                &[
                    object("a", "box", &[("transform", place), ("dialogue", said)]),
                    object("a", "ask", &[("choice", options)]),
                ],
                &[],
            ),
            scene("b", &[line("b")], &[]),
        ],
    );
    folder.write(
        "styles/look.style.json",
        json!({"format": "rowl.style/1", "id": id("look").to_string(), "name": "look",
            "option": look}),
    );
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    play.set("text_scale", Some(Value::Float(scale)));
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    next(&mut play, &mut talk, 0.0);
    let all = round(&quads(&mut talk, 0.0));
    all.into_iter()
        .filter(|area| area[2] == 373.3)
        .step_by(2)
        .collect()
}

#[test]
fn larger_letters_get_higher_buttons() {
    let none = json!({});
    let heights = |y, scale, look: &Json| -> Vec<_> {
        let areas = options_at(y, scale, look).into_iter();
        areas.map(|area| (area[1], area[3])).collect()
    };
    assert_eq!(heights(560.0, 1.0, &none), [(346.7, 42.7), (400.0, 42.7)]);
    assert_eq!(heights(560.0, 0.8, &none), [(346.7, 42.7), (400.0, 42.7)]);
    // The middle of both stays.
    assert_eq!(heights(560.0, 1.5, &none), [(322.7, 64.0), (402.7, 64.0)]);
    // What is said stays free.
    assert_eq!(heights(460.0, 2.0, &none), [(253.6, 85.3), (360.3, 85.3)]);
    // A picture is not stretched.
    let drawn = json!({"normal_image": format!("asset:{}", id("wood"))});
    assert_eq!(heights(560.0, 1.5, &drawn)[0], (346.7, 42.7));
}

/// Numbers with a decimal digit, to compare.
fn round(quads: &[Quad]) -> Vec<[f32; 4]> {
    let short = |side: f32| (side * 10.0).round() / 10.0;
    let rects = quads.iter().map(|quad| quad.rect);
    let rects = rects.map(|rect| [rect.x, rect.y, rect.w, rect.h].map(short));
    rects.collect()
}

#[test]
fn a_game_without_styles_has_the_usual_look() {
    // In 1280 × 720 the usual measures, made for 1080 lines, are two thirds.
    let said = json!({"speaker": "H", "typewriter_enabled": false, "lines": [
        {"content_id": id("a/0").to_string(), "text": "H"}]});
    let option = |name: &str, when: &str| {
        json!({"id": id(name).to_string(), "text": "H", "to": id("b").to_string(), "when": when,
            "if_false": "locked"})
    };
    let options = json!({"options": [option("one", ""), option("two", "1 > 2")]});
    let small = json!({"position": [0, 0], "size": [0, 100]});
    let folder = project(
        "usual",
        vec![
            scene(
                "a",
                &[
                    object("a", "box", &[("transform", small), ("dialogue", said)]),
                    object("a", "ask", &[("choice", options)]),
                ],
                &[],
            ),
            scene("b", &[line("b")], &[]),
        ],
    );
    let play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    let shown = quads(&mut talk, 0.0);
    let looks = |shown: &[Quad]| -> Vec<_> {
        let look = |quad: &Quad| (quad.color.map(|part| (part * 255.0).round()), quad.radius);
        shown.iter().map(look).collect()
    };
    assert_eq!(
        round(&shown),
        [
            [64.0, 550.7, 1152.0, 133.3],
            [64.0, 550.7, 1152.0, 133.3],
            [80.0, 573.0, 12.0, 14.0],
            [77.3, 534.7, 31.0, 26.7],
            [88.0, 542.0, 10.0, 12.0],
        ]
    );
    assert_eq!(
        looks(&shown),
        [
            ([15.0, 15.0, 26.0, 224.0], 8.0),
            ([0.0, 240.0, 255.0, 255.0], 8.0),
            ([241.0, 245.0, 249.0, 255.0], 0.0),
            ([56.0, 189.0, 248.0, 255.0], 8.0),
            ([20.0, 20.0, 20.0, 255.0], 0.0),
        ]
    );
    assert_eq!(shown[1].ring, 2.0);

    let mut play = play;
    next(&mut play, &mut talk, 0.0);
    let shown = quads(&mut talk, 0.0);
    // The last line stays, with the options in rows below each other.
    assert_eq!(
        round(&shown)[5..],
        [
            [453.3, 346.7, 373.3, 42.7],
            [453.3, 346.7, 373.3, 42.7],
            [634.0, 361.0, 12.0, 13.0],
            [453.3, 400.0, 373.3, 42.7],
            [453.3, 400.0, 373.3, 42.7],
            [634.0, 414.0, 12.0, 13.0],
        ]
    );
    // The second one is locked, and pale.
    assert_eq!(
        looks(&shown)[5..],
        [
            ([30.0, 41.0, 59.0, 255.0], 8.0),
            ([56.0, 189.0, 248.0, 255.0], 8.0),
            ([255.0, 255.0, 255.0, 255.0], 0.0),
            ([30.0, 41.0, 59.0, 255.0], 8.0),
            ([56.0, 189.0, 248.0, 102.0], 8.0),
            ([255.0, 255.0, 255.0, 128.0], 0.0),
        ]
    );
}

#[test]
fn a_button_follows_its_style() {
    let option = json!({"id": id("one").to_string(), "text": "HH", "to": id("b").to_string()});
    let ask = json!({"box_style": id("menu").to_string(), "options": [option]});
    let folder = project(
        "button",
        vec![
            scene(
                "a",
                &[line("a"), object("a", "ask", &[("choice", ask)])],
                &[],
            ),
            scene("b", &[line("b")], &[]),
        ],
    );
    let look = json!({"format": "rowl.style/1", "id": id("menu").to_string(), "name": "menu",
        "buttons": [{"x": 30, "y": 40, "width": 400, "height": 100, "opacity": 0.5,
            "text_alignment": "left", "font_size": 60, "border_thickness": 0, "corner_radius": 0,
            "text_color": "#ff0000", "background_color": "#ffffff"}]});
    folder.write("styles/menu.style.json", look);
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    next(&mut play, &mut talk, 0.0);
    let shown = quads(&mut talk, 0.0);
    let [button, first, _] = &shown[shown.len() - 3..] else {
        panic!("a button with two letters");
    };
    assert_eq!(
        round(&shown[shown.len() - 3..])[0],
        [30.0, 40.0, 400.0, 100.0]
    );
    assert_eq!((button.color, button.radius), ([1.0, 1.0, 1.0, 0.5], 0.0));
    assert_eq!(first.color, [1.0, 0.0, 0.0, 1.0]);
    assert!((38.0..52.0).contains(&first.rect.x), "{first:?}");
    // A capital letter is a bit lower than three quarters of its size.
    assert!((40.0..47.0).contains(&first.rect.h), "{first:?}");
}

/// Two lines, two more in the next scene, and then a menu.
fn long_game(test: &str) -> Folder {
    let lines = |scene: &str| say(scene, json!({"text_speed": 10, "lines": ["ab", "cdef"]}));
    let id_of = |name: &str| id(name).to_string();
    let option = json!({"id": id_of("back"), "text": "Again", "to": id_of("a")});
    let ask = object("c", "ask", &[("choice", json!({"options": [option]}))]);
    project(
        test,
        vec![
            scene("a", &[lines("a")], &["b"]),
            scene("b", &[lines("b")], &["c"]),
            scene("c", &[line("c"), ask], &[]),
        ],
    )
}

/// Lets the story go on by itself for a while; the times at which it did.
fn watch(play: &mut Play, talk: &mut Talk, from: f32, to: f32) -> Vec<f32> {
    let (mut now, mut times) = (from, Vec::new());
    while now < to {
        if talk.is_due(at(now)) {
            next(play, talk, now);
            times.push((now * 100.0).round() / 100.0);
        }
        now += 0.01;
    }
    times
}

#[test]
fn the_player_can_let_the_story_go_on_by_itself() {
    let folder = long_game("pace-auto");
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    assert!(talk.pace() == Pace::Own && !talk.is_due(at(60.0)));
    talk.set_pace(Pace::Auto, at(0.0));
    // The letters come as always. Then there is time to read them, more for a longer line.
    assert!(talk.typing(at(0.05)));
    let first = 0.2 + 1.5 + 2.0 * 0.04;
    let second = first + 0.4 + 1.5 + 4.0 * 0.04;
    let times = watch(&mut play, &mut talk, 0.0, second + 0.5);
    assert_eq!(times.len(), 2, "{times:?}");
    assert!((times[0] - first).abs() < 0.03 && (times[1] - second).abs() < 0.05);
    // A menu waits, and the way through the story stays as it was chosen.
    watch(&mut play, &mut talk, second + 0.5, 60.0);
    assert!(play.story().unwrap().menu().is_some() && talk.pace() == Pace::Auto);
    assert!(talk.wait(at(61.0)).is_none());

    // A line that was there for long gets its whole time when this is turned on.
    play.choose(0);
    play.step(0.0);
    talk.refresh(&play, at(100.0));
    talk.set_pace(Pace::Own, at(100.0));
    talk.set_pace(Pace::Auto, at(130.0));
    assert!(!talk.is_due(at(131.5)) && talk.is_due(at(131.6)));
}

#[test]
fn only_what_was_read_is_skipped() {
    let folder = long_game("pace-skip");
    let saves = Arc::default();
    let mut play = start(&folder, &saves, None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    // New lines cannot be skipped like this, not even the one that is already there.
    talk.set_pace(Pace::Skip, at(0.05));
    assert!(!play.known() && talk.pace() == Pace::Own && talk.typing(at(0.05)));
    for now in [1.0, 2.0] {
        next(&mut play, &mut talk, now);
    }
    // The first line of the second scene was seen, the second one was not.
    play.flush();
    drop(play);

    let mut play = start(&folder, &saves, None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    assert!(play.known());
    talk.set_pace(Pace::Skip, at(0.05));
    assert!(!talk.typing(at(0.05)) && talk.blip(at(0.05)).is_none());
    // It can be seen for a moment, counted from now.
    assert!(!talk.is_due(at(0.09)));
    let times = watch(&mut play, &mut talk, 0.05, 3.0);
    assert_eq!(times.len(), 3, "{times:?}");
    assert!(times[2] < 0.25, "{times:?}");
    // There it stops, and the new line appears as it always does.
    assert!(!play.known() && talk.pace() == Pace::Own && talk.typing(at(times[2])));

    // Whoever wants to skips that too, up to the menu.
    talk.set_pace(Pace::SkipAll, at(4.0));
    assert_eq!(watch(&mut play, &mut talk, 4.0, 5.0).len(), 2);
    assert!(play.story().unwrap().menu().is_some() && talk.pace() == Pace::Own);
}

#[test]
fn skipping_ends_with_the_story() {
    let lines = say("a", json!({"text_speed": 10, "lines": ["ab", "cd"]}));
    let folder = project("pace-end", vec![scene("a", &[lines], &[])]);
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    talk.set_pace(Pace::SkipAll, at(0.0));
    watch(&mut play, &mut talk, 0.0, 1.0);
    assert!(play.story().unwrap().is_over() && talk.pace() == Pace::Own);
}

#[test]
fn a_loaded_line_is_known_only_if_it_was_read() {
    let folder = long_game("pace-load");
    let saves = Arc::default();
    let mut play = start(&folder, &saves, None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    play.save("one");
    next(&mut play, &mut talk, 1.0);
    assert!(!play.known());
    // Whoever goes back or loads sees a line again.
    play.back();
    play.step(0.0);
    assert!(play.known());
    next(&mut play, &mut talk, 2.0);
    assert!(play.known());
    next(&mut play, &mut talk, 3.0);
    assert!(!play.known());
    play.load("one");
    play.step(0.0);
    assert!(play.known());
}

#[test]
fn the_player_sets_how_fast_it_goes() {
    let folder = long_game("settings");
    let saves = Arc::default();
    let mut play = start(&folder, &saves, None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    assert_eq!(play.settings(), Settings::default());
    assert_eq!(talk.skipping(), Pace::Skip);
    let set = |play: &mut Play, name: &str, value: Value| play.set(name, Some(value));
    set(&mut play, "text_speed", Value::Float(0.5));
    set(&mut play, "auto_wait", Value::Int(2));
    set(&mut play, "skip_unread", Value::Bool(true));
    set(&mut play, "of_the_game", Value::Text("kept".to_owned()));
    // The line that is there stays as it is; the next one has five letters a second.
    talk.refresh(&play, at(0.0));
    assert!(!talk.typing(at(0.15)));
    next(&mut play, &mut talk, 1.0);
    assert!(talk.typing(at(1.55)) && !talk.typing(at(1.65)));
    talk.set_pace(Pace::Auto, at(1.0));
    let due = 1.0 + 0.8 + 2.0 * (1.5 + 4.0 * 0.04);
    assert!(!talk.is_due(at(due - 0.05)) && talk.is_due(at(due + 0.05)));
    assert_eq!(talk.skipping(), Pace::SkipAll);
    play.flush();
    drop(play);

    // They hold for the next game too, whatever is wrong with some of them.
    let mut play = start(&folder, &saves, None).unwrap();
    let half = Settings {
        text_speed: 0.5,
        auto_wait: 2.0,
        skip_unread: true,
        ..Settings::default()
    };
    assert_eq!(play.settings(), half);
    let own = Value::Text("kept".to_owned());
    assert_eq!(play.setting("of_the_game"), Some(&own));
    set(&mut play, "text_speed", Value::Float(f64::NAN));
    assert_eq!(play.settings(), half);
    set(&mut play, "text_speed", Value::Float(1e300));
    set(&mut play, "auto_wait", Value::Text("long".to_owned()));
    play.set("skip_unread", None);
    set(&mut play, "text_at_once", Value::Bool(true));
    let odd = Settings {
        text_speed: 8.0,
        text_at_once: true,
        ..Settings::default()
    };
    assert!(play.settings() == odd && play.setting("skip_unread").is_none());
    talk.refresh(&play, at(9.0));
    next(&mut play, &mut talk, 10.0);
    assert!(!talk.typing(at(10.0)));
}

#[test]
fn the_player_sets_how_loud_it_is() {
    let folder = long_game("volumes");
    let saves = Arc::default();
    let begin = || {
        let notes = Notes::default();
        let play = start_with(&folder, &saves, None, Box::new(notes.clone())).unwrap();
        (notes, play)
    };
    let volumes = |notes: &Notes| {
        let mut orders = notes.take();
        orders.retain(|order| matches!(order, Order::Volume(..)));
        orders
    };
    let (notes, mut play) = begin();
    assert_eq!(volumes(&notes), []);
    play.set("volume", Some(Value::Float(0.5)));
    assert_eq!(volumes(&notes), [Order::Volume(None, 0.5)]);
    play.set("volume_music", Some(Value::Int(-3)));
    let music = Order::Volume(Some(Channel::Music), 0.0);
    assert_eq!(volumes(&notes), std::slice::from_ref(&music));
    play.set("text_speed", Some(Value::Int(2)));
    assert_eq!(volumes(&notes), []);
    play.flush();
    drop(play);
    // Before anything else is heard.
    let (notes, mut play) = begin();
    assert_eq!(notes.take()[..2], [Order::Volume(None, 0.5), music]);
    play.set("volume", None);
    assert_eq!(volumes(&notes), [Order::Volume(None, 1.0)]);
}

#[test]
fn the_author_sets_how_it_is_at_first() {
    let folder = long_game("defaults");
    let file = folder.0.join("project.rowl.json");
    let mut info: Json = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    info["settings"] = json!({"volume_music": 0.4, "text_speed": 2, "duck": 0.25, "own": "yes"});
    std::fs::write(&file, info.to_string()).unwrap();
    let saves = Arc::default();
    let begin = || {
        let notes = Notes::default();
        let play = start_with(&folder, &saves, None, Box::new(notes.clone())).unwrap();
        (notes, play)
    };
    let duck = |to| {
        Order::Duck(Duck {
            to,
            ..Duck::default()
        })
    };
    let music = |to| Order::Volume(Some(Channel::Music), to);
    let (notes, mut play) = begin();
    let first = notes.take();
    assert!(first[..2].contains(&duck(0.25)) && first[..2].contains(&music(0.4)));
    assert_eq!(play.settings().text_speed, 2.0);
    assert_eq!(play.setting("own"), Some(&Value::Text("yes".to_owned())));
    // Whoever sets it knows better, now and the next time, until it is as the author wants again.
    play.set("volume_music", Some(Value::Float(0.9)));
    play.set("duck", Some(Value::Float(1.0)));
    assert_eq!(notes.take(), [music(0.9), duck(1.0)]);
    play.flush();
    drop(play);
    let (notes, mut play) = begin();
    assert!(notes.take()[..2].contains(&music(0.9)));
    play.set("volume_music", None);
    assert_eq!(notes.take(), [music(0.4)]);
}

#[test]
fn nobody_is_cut_off() {
    let folder = long_game("voice");
    let notes = Notes::default();
    let mut play = start_with(&folder, &Arc::default(), None, Box::new(notes.clone())).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    talk.set_pace(Pace::Auto, at(0.0));
    notes.speak(true);
    for now in 0..50 {
        let now = at(now as f32 / 10.0);
        talk.listen(play.speaks(), now);
        assert!(!talk.is_due(now));
        assert!(talk.wait(now).unwrap() <= Duration::from_millis(1800));
    }
    notes.speak(false);
    talk.listen(play.speaks(), at(5.0));
    assert!(!talk.is_due(at(5.35)) && talk.is_due(at(5.45)));
    // The next line has a time of its own, and whoever skips waits for nobody.
    next(&mut play, &mut talk, 6.0);
    talk.listen(play.speaks(), at(6.0));
    assert!(!talk.is_due(at(8.0)) && talk.is_due(at(8.1)));
    next(&mut play, &mut talk, 9.0);
    notes.speak(true);
    talk.listen(play.speaks(), at(9.0));
    talk.set_pace(Pace::SkipAll, at(9.0));
    assert!(talk.is_due(at(9.06)));
}

#[test]
fn a_pause_does_not_count() {
    let folder = long_game("pause");
    let notes = Notes::default();
    let mut play = start_with(&folder, &Arc::default(), None, Box::new(notes.clone())).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    talk.set_pace(Pace::Auto, at(0.0));
    // The line would have been due after 1.78 seconds.
    talk.resume(at(1.0), at(61.0));
    assert!(!talk.is_due(at(61.7)) && talk.is_due(at(61.8)));
    // A voice that ends in the pause keeps nobody waiting for as long again.
    next(&mut play, &mut talk, 100.0);
    notes.speak(true);
    talk.listen(play.speaks(), at(150.0));
    notes.speak(false);
    talk.resume(at(101.0), at(160.0));
    assert!(!talk.is_due(at(161.0)) && talk.is_due(at(161.1)));
}

/// The author's own screen: a box that types, a mark that waits for the end of the line, the
/// options and a button to skip.
fn own_screen(folder: &Folder) {
    let part = |name: &str, more: Json| {
        let mut part = json!({"id": id(name).to_string(), "type": "text"});
        let more = more.as_object().unwrap().clone();
        part.as_object_mut().unwrap().extend(more);
        part
    };
    let children = [
        part(
            "text",
            json!({"text": "{text}", "when": "has_line",
            "layout": {"left": 100, "top": 400}, "look": {"typed": true, "size": 20}}),
        ),
        part(
            "done",
            json!({"text": "#", "when": "has_line",
            "layout": {"left": 100, "top": 500}, "look": {"waits": true}}),
        ),
        part(
            "option",
            json!({"type": "button", "each": "options", "enabled": "open",
            "do": "choose", "with": {"option": "{option}"}, "text": "{text}",
            "layout": {"height": 50, "width": 200},
            "look": {"background": "#0000ff", "hover": {"background": "#ff0000"}}}),
        ),
        part(
            "skip",
            json!({"type": "button", "do": "skip",
            "layout": {"left": 1000, "top": 0, "width": 100, "height": 50},
            "look": {"background": "{style_border_color}", "hover": {"background": "#ffffff"}}}),
        ),
    ];
    let root = part(
        "root",
        json!({"type": "box", "children": children,
        "layout": {"align": "start"}}),
    );
    let screen = json!({"format": "rowl.screen/1", "id": id("talk").to_string(), "name": "talk",
        "root": root});
    folder.write("ui/talk.screen.json", screen);
}

#[test]
fn the_author_draws_what_is_said() {
    let folder = game("own");
    own_screen(&folder);
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    let see = |talk: &mut Talk, now: f32| {
        talk.lay_out([1280.0, 720.0], |_| Some([10, 10]));
        quads(talk, now)
    };
    talk.refresh(&play, at(0.0));
    let plain = |quads: &[Quad], color: [f32; 4]| {
        quads
            .iter()
            .filter(|quad| quad.texture.is_none() && quad.color == color)
            .count()
    };
    // Only the line itself comes letter by letter, and only it is waited for.
    assert!(talk.typing(at(0.0)));
    let first = letters(&see(&mut talk, 0.0));
    assert_eq!(first, 1);
    let some = letters(&see(&mut talk, 0.3));
    talk.finish(at(1.0));
    let shown = see(&mut talk, 1.0);
    let all = letters(&shown);
    assert!(0 < some && some < all - 1, "{some} of {all}");
    // The style of the line is there for whoever wants it; its box is not.
    assert_eq!(plain(&shown, [0.0, 1.0, 0.0, 1.0]), 1);
    assert_eq!(plain(&shown, [1.0, 0.0, 0.0, 0.5]), 0);

    // Another button than an option.
    let skip = [1050.0, 25.0];
    let Spot::Does(action) = talk.spot(skip) else {
        panic!("{:?}", talk.spot(skip));
    };
    assert_eq!(action.name, "skip");
    assert_eq!(talk.spot([600.0, 600.0]), Spot::Empty);
    talk.hover(Some(skip));
    assert_eq!(plain(&see(&mut talk, 1.0), [1.0; 4]), 1);
    assert_eq!(talk.selected(), None);
    talk.hover(None);
    assert_eq!(plain(&see(&mut talk, 1.0), [1.0; 4]), 0);

    for _ in 0..3 {
        play.advance();
        play.step(0.0);
    }
    talk.refresh(&play, at(2.0));
    see(&mut talk, 2.0);
    let options = [[20.0, 25.0], [20.0, 75.0], [20.0, 125.0], [20.0, 175.0]];
    let options = options.map(|place| talk.spot(place));
    assert_eq!(
        options,
        [Spot::Open(0), Spot::Locked, Spot::Open(1), Spot::Empty]
    );
    talk.hover(Some([20.0, 125.0]));
    assert_eq!(talk.selected(), Some(1));
    assert!(talk.select_next(false));
    assert_eq!(talk.selected(), Some(0));
    let shown = see(&mut talk, 2.0);
    let red: Vec<_> = shown
        .iter()
        .filter(|quad| quad.color == [1.0, 0.0, 0.0, 1.0])
        .collect();
    assert_eq!((red.len(), red[0].rect.y), (1, 0.0));
}

#[test]
fn one_look_is_that_of_all_options() {
    let id_of = |name: &str| id(name).to_string();
    let options = ["o1", "o2", "o3"].map(|name| json!({"id": id_of(name), "text": ""}));
    let ask = json!({"options": options, "box_style": id_of("menu")});
    let folder = project(
        "all-options",
        vec![scene(
            "a",
            &[line("a"), object("a", "ask", &[("choice", ask)])],
            &[],
        )],
    );
    let look = json!({"format": "rowl.style/1", "id": id_of("menu"), "name": "menu",
        "option": {"x": 30, "y": 40, "width": 400, "height": 50, "gap": 10,
            "background_color": "#ffffff", "border_thickness": 0},
        "buttons": [{}, {"width": 100, "background_color": "#ff0000"}]});
    folder.write("styles/menu.style.json", look);
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    next(&mut play, &mut talk, 0.0);
    let shown = quads(&mut talk, 0.0);
    let shown = &shown[shown.len() - 3..];
    assert_eq!(
        round(shown),
        [
            [30.0, 40.0, 400.0, 50.0],
            [30.0, 100.0, 100.0, 50.0],
            [30.0, 160.0, 400.0, 50.0]
        ]
    );
    let colors: Vec<[f32; 4]> = shown.iter().map(|quad| quad.color).collect();
    let (white, red) = ([1.0; 4], [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(colors, [white, red, white]);
}

/// An editor offers only what is drawn. What each of them does is in the other tests.
#[test]
fn authors_are_told_what_a_style_can_have() {
    let drawn = include_str!("../src/talk.rs");
    let parts: serde_json::Value = serde_json::from_str(STYLE_PARTS).unwrap();
    let groups = parts["groups"].as_array().unwrap();
    let fields = groups
        .iter()
        .flat_map(|group| group["fields"].as_array().unwrap());
    let inside = |field: &serde_json::Value| field["fields"].as_array().cloned();
    let mut names = Vec::new();
    for field in fields {
        let inner = inside(field).unwrap_or_default();
        for field in inner.iter().chain([field]) {
            names.push(field["name"].as_str().unwrap().to_owned());
        }
    }
    assert!(names.len() > 40);
    for name in names {
        assert!(drawn.contains(&format!("\"{name}\"")), "{name}");
    }
}

/// A question that waits four seconds. `screen` shows it in one of the author's own.
fn hurry(test: &str, screen: bool) -> Folder {
    let option = |name: &str, late: &str| {
        json!({"id": id(name).to_string(), "text": name, "late": late,
        "to": id(name).to_string()})
    };
    let options = [option("b", "no"), option("c", "only")];
    let data = json!({"seconds": 4, "options": options});
    let ask = object("a", "ask", &[("choice", data)]);
    let folder = project(
        test,
        vec![
            scene("a", &[line("a"), ask], &[]),
            scene("b", &[line("b")], &[]),
            scene("c", &[line("c")], &[]),
        ],
    );
    if screen {
        let ready = include_str!("../screens/talk.screen.json");
        folder.write("ui/talk.screen.json", serde_json::from_str(ready).unwrap());
    }
    folder
}

fn scene_now(play: &Play) -> Id {
    play.story().unwrap().scene().unwrap().id
}

#[test]
fn a_question_does_not_wait_forever() {
    let folder = hurry("hurry", false);
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    talk.finish(at(1.0));
    assert!(talk.time_left(at(1.0)).is_none() && !talk.is_late(at(90.0)));
    next(&mut play, &mut talk, 10.0);
    // Being too slow is nothing that a player sees.
    let open = |talk: &mut Talk| {
        talk.select(None);
        assert!(talk.select_next(true));
        talk.selected().unwrap() + 1
    };
    assert_eq!(open(&mut talk), 1);
    assert_eq!(talk.time_left(at(11.0)), Some(0.75));
    assert!(talk.wait(at(11.0)).unwrap() <= Duration::from_millis(101));
    let bar = |quads: &[Quad]| {
        let bars = quads.windows(2).filter(|two| {
            let same = |a: f32, b: f32| (a - b).abs() < 0.01;
            let [a, b] = [two[0].rect, two[1].rect];
            two[0].texture.is_none() && a.y == b.y && a.h == b.h && same(b.w, a.w * 0.75)
        });
        bars.count()
    };
    assert_eq!(bar(&quads(&mut talk, 11.0)), 1);
    // A new look at the same question gives no new time, and a pause takes none.
    talk.count(true, at(10.0));
    talk.refresh(&play, at(11.5));
    talk.count(true, at(12.0));
    talk.count(false, at(12.0));
    talk.count(false, at(30.0));
    talk.resume(at(12.0), at(40.0));
    talk.count(true, at(40.0));
    assert_eq!(talk.time_left(at(40.0)), Some(0.5));
    // Neither does a window that nobody sees, and that is told of only afterwards.
    talk.count(false, at(60.0));
    talk.count(true, at(60.0));
    talk.count(true, at(60.5));
    assert_eq!(talk.time_left(at(61.0)), Some(0.25));
    assert!(!talk.is_late(at(61.9)));
    assert!(talk.is_late(at(62.0)) && !talk.is_late(at(62.1)));
    assert!(talk.wait(at(62.1)).is_none());
    play.be_late();
    play.step(0.0);
    assert_eq!(scene_now(&play), id("c"));
    // The same question again has all of its time again.
    play.back();
    play.step(0.0);
    talk.refresh(&play, at(70.0));
    if play.story().unwrap().menu().is_none() {
        next(&mut play, &mut talk, 70.0);
    }
    assert_eq!(talk.time_left(at(71.0)), Some(0.75));
}

#[test]
fn players_choose_how_long_a_question_waits() {
    let folder = hurry("patience", false);
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    next(&mut play, &mut talk, 0.0);
    play.set("choice_time", Some(Value::Float(10.0)));
    talk.refresh(&play, at(20.0));
    // All of the new time is theirs, however long they looked at it before.
    assert_eq!(talk.time_left(at(20.0)), Some(1.0));
    talk.refresh(&play, at(30.0));
    assert_eq!(talk.time_left(at(40.0)), Some(0.5));
    // More than that is not a matter of patience any more.
    play.set("choice_time", Some(Value::Float(0.1)));
    assert_eq!(play.settings().choice_time, Some(1.0));
    play.set("choice_forever", Some(Value::Bool(true)));
    talk.refresh(&play, at(30.0));
    assert!(talk.time_left(at(30.0)).is_none() && !talk.is_late(at(9999.0)));
    play.set("choice_forever", None);
    talk.refresh(&play, at(9999.0));
    assert!(!talk.is_late(at(10_002.0)) && talk.is_late(at(10_004.0)));
    play.set("choice_forever", Some(Value::Bool(true)));
    talk.refresh(&play, at(10_005.0));
    // What only happens to the slow can be chosen now, else it would be lost.
    assert!(talk.select_next(true));
    assert_eq!(talk.selected(), Some(1));
    play.choose(1);
    play.step(0.0);
    assert_eq!(scene_now(&play), id("c"));
}

#[test]
fn an_own_screen_shows_how_much_time_is_left() {
    let folder = hurry("meter", true);
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    let fill = |talk: &mut Talk, now: f32| {
        talk.tick(at(now));
        talk.lay_out([1920.0, 1080.0], |_| None);
        let all = quads(talk, now);
        let [r, g, b] = [56.0, 189.0, 248.0].map(|part: f32| part / 255.0);
        let own = |quad: &&Quad| quad.color == [r, g, b, 1.0] && quad.rect.h == 8.0;
        all.iter().find(own).map(|quad| quad.rect.w)
    };
    assert_eq!(fill(&mut talk, 0.0), None);
    next(&mut play, &mut talk, 5.0);
    assert_eq!(fill(&mut talk, 5.0), Some(560.0));
    assert_eq!(fill(&mut talk, 6.0), Some(420.0));
    // Nothing starts anew because something else changed.
    talk.refresh(&play, at(7.0));
    assert_eq!(fill(&mut talk, 7.0), Some(280.0));
}

/// A door, a locked chest that is turned, and an egg that is hard to find.
fn room(test: &str) -> Folder {
    let spot = |name: &str, place: Json, more: Json| {
        let mut data = json!({"text": name, "to": id("b").to_string()});
        let more = more.as_object().unwrap().clone();
        data.as_object_mut().unwrap().extend(more);
        object("a", name, &[("transform", place), ("hotspot", data)])
    };
    let parts = [
        line("a"),
        spot(
            "door",
            json!({"position": [100, 100], "size": [200, 300]}),
            json!({"show": "always", "color": "#ff0000"}),
        ),
        spot(
            "chest",
            json!({"position": [600, 100], "size": [200, 100], "rotation": 90, "layer": 2}),
            json!({"when": "1 > 2", "if_false": "locked", "locked_hint": "It is shut."}),
        ),
        spot(
            "egg",
            json!({"position": [660, 80], "size": [400, 60]}),
            json!({"show": "never"}),
        ),
        spot(
            "ghost",
            json!({"position": [0, 0], "size": [1280, 720], "layer": 9}),
            json!({"when": "1 > 2"}),
        ),
    ];
    let end = scene("b", &[line("b")], &[]);
    project(test, vec![scene("a", &parts, &[]), end])
}

#[test]
fn places_in_a_scene_are_chosen_where_they_are() {
    let folder = room("room");
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    let mut motion = Motion::default();
    let mut look = |play: &Play, talk: &mut Talk| {
        motion.refresh(play, |_| None);
        motion.draw(at(0.0), |_| None);
        talk.find_places(&motion, |_| None);
    };
    talk.refresh(&play, at(0.0));
    talk.finish(at(0.0));
    look(&play, &mut talk);
    // While somebody speaks there is nothing to choose.
    assert_eq!(talk.spot([200.0, 200.0]), Spot::Empty);
    assert!(!talk.select_next(false));
    next(&mut play, &mut talk, 1.0);
    look(&play, &mut talk);
    let there = |talk: &Talk, x: f32, y: f32| talk.spot([x, y]);
    assert_eq!(there(&talk, 200.0, 200.0), Spot::Open(0));
    assert_eq!(there(&talk, 320.0, 200.0), Spot::Empty);
    // It is turned, so it stands from 650 to 750, and from 50 to 250.
    assert_eq!(there(&talk, 620.0, 150.0), Spot::Empty);
    assert_eq!(there(&talk, 700.0, 230.0), Spot::Locked);
    // It is before the other one.
    assert_eq!(there(&talk, 700.0, 100.0), Spot::Locked);
    assert_eq!(there(&talk, 900.0, 100.0), Spot::Open(1));
    let rings = |talk: &mut Talk| {
        let all = quads(talk, 1.0);
        let rings = all
            .iter()
            .filter(|quad| quad.ring > 0.0 && quad.rect.w >= 200.0 && quad.color[..3] != [0.0; 3]);
        let rings = rings
            .map(|quad| quad.rect.x)
            .filter(|x| [100.0, 600.0, 660.0].contains(x));
        rings.collect::<Vec<_>>()
    };
    let before = letters(&quads(&mut talk, 1.0));
    assert_eq!(rings(&mut talk), [100.0]);
    // One that cannot be chosen tells why.
    talk.hover(Some([700.0, 230.0]));
    assert_eq!(
        (talk.selected(), rings(&mut talk)),
        (None, vec![100.0, 600.0])
    );
    let told = letters(&quads(&mut talk, 1.0)) - before;
    assert_eq!(told, "Itisshut.".len());
    // Who finds a hidden one with the mouse sees nothing, who uses keys has to.
    talk.hover(Some([900.0, 100.0]));
    assert_eq!((talk.selected(), rings(&mut talk)), (Some(1), vec![100.0]));
    talk.hover(None);
    assert_eq!(talk.selected(), None);
    assert!(talk.select_next(true));
    assert_eq!(
        (talk.selected(), rings(&mut talk)),
        (Some(1), vec![100.0, 660.0])
    );
    talk.hover(None);
    play.set("show_spots", Some(Value::Bool(true)));
    talk.refresh(&play, at(1.0));
    assert_eq!(rings(&mut talk), [100.0, 600.0, 660.0]);
    play.choose(1);
    play.step(0.0);
    assert_eq!(scene_now(&play), id("b"));
}

#[test]
fn an_own_screen_is_told_what_is_pointed_at() {
    let folder = room("room-screen");
    let ready = include_str!("../screens/talk.screen.json");
    folder.write("ui/talk.screen.json", serde_json::from_str(ready).unwrap());
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let (mut talk, mut motion) = (Talk::default(), Motion::default());
    talk.refresh(&play, at(0.0));
    talk.finish(at(0.0));
    next(&mut play, &mut talk, 1.0);
    motion.refresh(&play, |_| None);
    motion.draw(at(0.0), |_| None);
    let told = |talk: &mut Talk, place: Option<[f32; 2]>| {
        talk.hover(place);
        talk.lay_out([1280.0, 720.0], |_| None);
        talk.find_places(&motion, |_| None);
        letters(&quads(talk, 1.0))
    };
    let before = told(&mut talk, None);
    assert_eq!(told(&mut talk, Some([200.0, 200.0])) - before, "door".len());
    let shut = "Itisshut.".len();
    assert_eq!(told(&mut talk, Some([700.0, 230.0])) - before, shut);
    // Who found the hidden one with the mouse is not told, who came with a key is.
    assert_eq!(told(&mut talk, Some([900.0, 100.0])), before);
    assert_eq!(talk.selected(), Some(1));
    talk.hover(None);
    talk.select_next(true);
    talk.lay_out([1280.0, 720.0], |_| None);
    assert_eq!(letters(&quads(&mut talk, 1.0)) - before, "egg".len());
}

#[test]
fn older_messages_are_looked_at_without_going_back() {
    let lines: Vec<String> = (0..30).map(|at| format!("Message {at}")).collect();
    let said = json!({"speaker": "Ada", "chat": id("ada").to_string(), "lines": lines});
    let folder = project("messages", vec![scene("a", &[say("a", said)], &[])]);
    let chats = json!({"format": "rowl.chats/1",
        "chats": [{"id": id("ada").to_string(), "name": "Ada"}]});
    folder.write("extras/chats.json", chats);
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let mut talk = Talk::default();
    let size = play.size().map(|side| side as f32);
    let place = [size[0] / 2.0, size[1] / 2.0];
    let seen = |talk: &mut Talk, now: f32| {
        talk.tick(at(now));
        talk.lay_out(size, |_| None);
        // Whoever looks there sees where it is after some pictures.
        (0..200).for_each(|step| drop(quads(talk, now + step as f32 / 60.0)));
        let quads = quads(talk, now + 4.0);
        quads.iter().map(|quad| quad.rect).collect::<Vec<_>>()
    };
    talk.refresh(&play, at(0.0));
    seen(&mut talk, 5.0);
    assert!(!talk.wheel(place, 1.0), "there is nothing above yet");
    for _ in 0..28 {
        next(&mut play, &mut talk, 10.0);
    }
    let newest = seen(&mut talk, 20.0);
    // Beside the phone it is for the story.
    assert!(!talk.wheel([10.0, 10.0], 1.0));
    assert!(talk.wheel(place, 3.0));
    assert_ne!(seen(&mut talk, 30.0), newest);
    assert!(talk.wheel(place, 99.0) && talk.wheel(place, 99.0));
    seen(&mut talk, 40.0);
    assert!(talk.wheel(place, 1.0), "at the first one it stays there");
    // A finger does the same.
    let first = seen(&mut talk, 50.0);
    assert!(talk.grab(place));
    talk.drag([place[0], place[1] - 100.0]);
    talk.drop(0.0);
    assert_ne!(seen(&mut talk, 60.0), first);
    // Whoever still writes is not heard, and what comes then is seen.
    next(&mut play, &mut talk, 70.0);
    assert!(talk.typing(at(70.1)) && talk.blip(at(70.1)).is_none());
    let came = seen(&mut talk, 80.0);
    let mut other = Talk::default();
    other.refresh(&play, at(70.0));
    assert_eq!(came, seen(&mut other, 80.0));
}

#[test]
fn players_can_have_the_text_at_the_top() {
    let said = json!({"speaker": "H", "typewriter_enabled": false, "lines": [
        {"content_id": id("a/0").to_string(), "text": "H"}]});
    let option =
        |name: &str| json!({"id": id(name).to_string(), "text": "H", "to": id("a").to_string()});
    let options = json!({"options": [option("one"), option("two")]});
    let folder = project(
        "top",
        vec![scene(
            "a",
            &[
                object("a", "box", &[("dialogue", said)]),
                object("a", "ask", &[("choice", options)]),
            ],
            &[],
        )],
    );
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    let areas = |play: &Play, asks: bool| {
        let mut talk = Talk::default();
        talk.refresh(play, at(0.0));
        let all = round(&quads(&mut talk, 0.0));
        assert!(asks || all[0][2] > 600.0, "{all:?}");
        all
    };
    let below = areas(&play, false);
    play.set("text_on_top", Some(Value::Bool(true)));
    let above = areas(&play, false);
    let first = |all: &[[f32; 4]]| all.iter().map(|area| area[1]).fold(f32::INFINITY, f32::min);
    assert_eq!(first(&above), 21.6, "{above:?}");
    // It is the same box in another place.
    let up = first(&below) - first(&above);
    for (one, other) in below.iter().zip(&above) {
        assert!((one[1] - other[1] - up).abs() < 0.2, "{one:?} {other:?}");
        assert_eq!((one[0], one[2], one[3]), (other[0], other[2], other[3]));
    }

    // The options do not come under it.
    let mut talk = Talk::default();
    talk.refresh(&play, at(0.0));
    next(&mut play, &mut talk, 0.0);
    let all = round(&quads(&mut talk, 0.0));
    let end = all[0][1] + all[0][3];
    let below = all.iter().filter(|area| area[1] >= end).count();
    assert!(below >= 2, "{all:?}");
    for one in &all {
        assert!(one[1] >= 0.0 && one[1] + one[3] <= 720.0, "{one:?}");
        assert!(one[1] >= end || one[1] + one[3] <= end + 0.2, "{one:?}");
    }
}
