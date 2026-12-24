//! What a screen of the player shows and what its buttons do, without a graphics card.
#![deny(unsafe_code)]

use std::collections::BTreeSet;
use std::time::Duration;

use rowl_frame::{Quad, Rect, TextureId, color};
use rowl_schema::{Document, Screen, Value};
use rowl_stage::{Fonts, SCREEN_PARTS, ScreenView};
use rowl_ui::{Complaint, Data, Way};
use rowl_util::Id;
use serde_json::{Value as Json, json};

fn id(number: u8) -> String {
    format!("3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a{number:02x}")
}

fn read(children: Json, look: Json) -> (ScreenView, Vec<Complaint>) {
    let file = json!({"format": "rowl.screen/1", "id": id(0), "name": "s", "root":
        {"id": id(1), "type": "box", "layout": {"align": "start"}, "look": look,
            "children": children}});
    ScreenView::new(
        &Screen::from_json(file.to_string().as_bytes()).unwrap(),
        &Fonts::default(),
    )
}

fn screen(children: Json, look: Json) -> ScreenView {
    let (mut screen, complaints) = read(children, look);
    assert_eq!(complaints, []);
    screen.lay_out([400.0, 300.0], sizes);
    screen
}

fn sizes(name: &str) -> Option<[u32; 2]> {
    (name == "a.png").then_some([800, 200])
}

fn draw(screen: &mut ScreenView) -> Vec<Quad> {
    screen.lay_out([400.0, 300.0], sizes);
    let mut quads = Vec::new();
    let picture = |name: &str| Some((TextureId(7), sizes(name)?));
    screen.draw(Duration::ZERO, 1.0, picture, &mut quads);
    quads
}

fn data(json: Json) -> Data {
    serde_json::from_value(json).unwrap()
}

fn button(number: u8, look: Json) -> Json {
    json!({"id": id(number), "type": "button", "do": "x", "with": {"n": number}, "look": look,
        "layout": {"width": 100, "height": 40}})
}

/// The colors of the boxes without letters, with how solid they are in percent.
fn colors(quads: &[Quad]) -> Vec<(String, u32)> {
    let plain = quads.iter().filter(|quad| quad.texture.is_none());
    let byte = |part: f32| (part * 255.0).round() as u8;
    plain
        .map(|quad| {
            let [r, g, b, a] = quad.color;
            let name = format!("{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b));
            (name, (a * 100.0).round() as u32)
        })
        .collect()
}

fn of(all: &[(&str, u32)]) -> Vec<(String, u32)> {
    all.iter()
        .map(|(name, part)| ((*name).to_owned(), *part))
        .collect()
}

#[test]
fn the_chosen_one_looks_different() {
    let look = json!({"background": "#112233", "hover": {"background": "#445566"}});
    let mut screen = screen(json!([button(2, look), button(3, json!({}))]), json!({}));
    assert_eq!(colors(&draw(&mut screen)), of(&[("112233", 100)]));
    assert!(screen.choose().is_none());
    screen.go(Way::Next);
    assert_eq!(colors(&draw(&mut screen)), of(&[("445566", 100)]));
    // One without a look for it can be told apart all the same.
    screen.go(Way::Next);
    let seen = colors(&draw(&mut screen));
    assert_eq!(seen, of(&[("112233", 100), ("ffffff", 18)]));
    assert_eq!(screen.choose().unwrap().with, data(json!({"n": 3})));
    // Beside the buttons the choice stays, but nothing is pressed.
    assert!(!screen.point([300.0, 20.0]));
    assert_eq!(screen.choose().unwrap().with, data(json!({"n": 3})));
    assert!(screen.point([50.0, 20.0]));
    assert_eq!(screen.choose().unwrap().with, data(json!({"n": 2})));
}

#[test]
fn a_choice_stays_while_it_can_be_used() {
    let mut second = button(3, json!({"background": "#112233"}));
    second["enabled"] = json!("open");
    let mut screen = screen(json!([button(2, json!({})), second]), json!({}));
    screen.fill(data(json!({"open": true})));
    screen.go(Way::Back);
    screen.fill(data(json!({"open": true, "more": 1})));
    assert_eq!(screen.choose().unwrap().with, data(json!({"n": 3})));
    screen.fill(data(json!({"open": false})));
    assert!(screen.choose().is_none());
    // It is half as solid, and it cannot be pressed.
    assert_eq!(colors(&draw(&mut screen)), of(&[("112233", 50)]));
    assert!(!screen.point([50.0, 60.0]));
}

#[test]
fn a_part_takes_over_what_is_around_it() {
    let text = |number: u8, look: Json| json!({"id": id(number), "type": "text", "text": "aa", "look": look});
    let inside = json!([
        text(3, json!({"background": "#010203"})),
        text(
            4,
            json!({"background": "#040506", "size": 10, "opacity": 0.5})
        )
    ]);
    let around = json!({"id": id(2), "type": "box", "look": {"opacity": 0.5, "size": 20},
        "layout": {"align": "start"}, "children": inside});
    let after = text(5, json!({"background": "#070809"}));
    let mut screen = screen(json!([around, after]), json!({"size": 40}));
    let quads = draw(&mut screen);
    let seen = colors(&quads);
    assert_eq!(seen, of(&[("010203", 50), ("040506", 25), ("070809", 100)]));
    let plain = quads.iter().filter(|quad| quad.texture.is_none());
    let high: Vec<f32> = plain.map(|quad| quad.rect.h).collect();
    assert_eq!(high, [27.0, 14.0, 54.0]);
}

#[test]
fn letters_change_their_color_with_the_button() {
    let mut pressed = button(
        2,
        json!({"color": "#ff0000", "hover": {"color": "#00ff00"}}),
    );
    pressed["children"] = json!([{"id": id(3), "type": "text", "text": "a"}]);
    let mut screen = screen(json!([pressed]), json!({}));
    let letters = |quads: &[Quad]| {
        let letters = quads.iter().filter(|quad| quad.texture.is_some());
        letters.map(|quad| quad.color).collect::<Vec<_>>()
    };
    let before = draw(&mut screen);
    assert_eq!(letters(&before), [color("#ff0000").unwrap()]);
    screen.go(Way::Next);
    assert_eq!(letters(&draw(&mut screen)), [color("#00ff00").unwrap()]);
    // A letter in the middle of the button is chosen like the button.
    assert!(screen.point([50.0, 20.0]));
}

#[test]
fn a_picture_keeps_its_shape() {
    let image = |number: u8, layout: Json, fit: &str| {
        json!({"id": id(number), "type": "image", "layout": layout,
            "look": {"image": "a.png", "fit": fit}})
    };
    let parts = json!([
        image(2, json!({}), "cover"),
        image(3, json!({"width": 100, "height": 100}), "contain"),
        image(4, json!({"width": 80, "height": 40}), "stretch"),
        image(5, json!({"width": 100, "height": 100}), "cover"),
    ]);
    // Too much for the height; nothing gets smaller here.
    let mut parts = parts;
    for part in parts.as_array_mut().unwrap() {
        part["layout"]["shrink"] = json!(0);
    }
    let mut screen = screen(parts, json!({}));
    assert_eq!(screen.images().into_iter().collect::<Vec<_>>(), ["a.png"]);
    let quads = draw(&mut screen);
    let places: Vec<_> = quads.iter().map(|quad| (quad.rect, quad.uv)).collect();
    assert_eq!(
        places,
        [
            // As wide as the screen, not as wide as the file.
            (Rect::new(0.0, 0.0, 400.0, 100.0), Rect::FULL),
            (Rect::new(0.0, 137.5, 100.0, 25.0), Rect::FULL),
            (Rect::new(0.0, 200.0, 80.0, 40.0), Rect::FULL),
            (
                Rect::new(0.0, 240.0, 100.0, 100.0),
                Rect::new(0.375, 0.0, 0.25, 1.0)
            ),
        ]
    );
}

#[test]
fn borders_and_corners() {
    let look = json!({"border": "#112233", "border_width": 5, "radius": 9});
    let thin = json!({"border": "#445566"});
    let none = json!({"border": "#445566", "border_width": 0, "background": "#00000000"});
    let parts = json!([button(2, look), button(3, thin), button(4, none)]);
    let quads = draw(&mut screen(parts, json!({})));
    let edges: Vec<_> = quads.iter().map(|quad| [quad.ring, quad.radius]).collect();
    assert_eq!(edges, [[5.0, 9.0], [2.0, 0.0]]);
}

#[test]
fn an_author_is_told_what_makes_no_sense() {
    let look = json!({"background": "reddish", "radius": "big", "glow": 1, "align": "middle",
        "fit": "cover", "image": "{picture}", "tint": "#ffffff", "vertical": "end", "font": "Sans",
        "hover": {"size": 3, "background": "#000000", "hover": {}, "disabled": "{a}", "color": 5},
        "disabled": "grey", "color": "{a} {b}", "opacity": "{}"});
    let (_, complaints) = read(json!([]), look);
    let part: Id = id(1).parse().unwrap();
    assert!(complaints.iter().all(|complaint| complaint.part == part));
    let what: Vec<_> = complaints.iter().map(|it| it.what.as_str()).collect();
    let senseless = |name: &str| format!("the look `{name}` has a value that makes no sense");
    assert_eq!(
        what,
        [
            &senseless("align"),
            &senseless("background"),
            &senseless("color"),
            &senseless("disabled"),
            "there is no look `glow`",
            &senseless("hover.color"),
            &senseless("hover.disabled"),
            &senseless("hover.hover"),
            "the look `hover.size` cannot change",
            &senseless("opacity"),
            &senseless("radius"),
        ]
    );
}

#[test]
fn a_picture_can_come_from_the_values() {
    let part = json!({"id": id(2), "type": "image", "look": {"image": "{picture}",
        "hover": {"image": "{other}"}}});
    let mut screen = screen(json!([part]), json!({}));
    assert_eq!(screen.images().len(), 0);
    screen.fill(data(json!({"picture": "a.png", "other": "b.png"})));
    assert_eq!(
        screen.images().into_iter().collect::<Vec<_>>(),
        ["a.png", "b.png"]
    );
    assert_eq!(draw(&mut screen)[0].rect, Rect::new(0.0, 0.0, 400.0, 100.0));
    screen.fill(data(json!({"picture": Value::Int(3)})));
    assert_eq!(draw(&mut screen).len(), 0);
}

#[test]
fn values_that_are_not_there_change_nothing() {
    let look = json!({"background": "#112233", "hover": {"background": "{colour}"}});
    let whole = json!({"background": "#445566", "hover": "{look}", "disabled": "{look}"});
    let (mut screen, _) = read(json!([button(2, look), button(3, whole)]), json!({}));
    screen.go(Way::Next);
    assert_eq!(
        colors(&draw(&mut screen)),
        of(&[("112233", 100), ("445566", 100)])
    );
    // The second one can still be told apart.
    screen.go(Way::Next);
    let seen = colors(&draw(&mut screen));
    assert_eq!(
        seen,
        of(&[("112233", 100), ("445566", 100), ("ffffff", 18)])
    );
}

/// An editor offers exactly what a screen understands.
#[test]
fn authors_are_told_what_a_part_can_have() {
    let all: Json = serde_json::from_str(SCREEN_PARTS).unwrap();
    let complaints = |place: &str, name: &str, value: Json| {
        let mut own = json!({name: value});
        for name in place.split('/').rev() {
            own = json!({name: own});
        }
        let root = json!({"id": id(1), "type": "button", "do": "close", "children": [
            {"id": id(2), "type": "text"}]});
        let mut root = root.as_object().unwrap().clone();
        root.extend(own.as_object().unwrap().clone());
        let screen = json!({"format": "rowl.screen/1", "id": id(0), "name": "s",
            "root": root});
        let screen = Screen::from_json(screen.to_string().as_bytes()).unwrap();
        let (_, complaints) = ScreenView::new(&screen, &Fonts::default());
        complaints.len()
    };
    let mut names = BTreeSet::new();
    for group in all["groups"].as_array().unwrap() {
        let place = group["in"].as_str().unwrap();
        for field in group["fields"].as_array().unwrap() {
            let name = field["name"].as_str().unwrap();
            let values = match field["type"].as_str().unwrap() {
                "size" => vec![json!(12), json!("50%")],
                "sides" => vec![json!(1), json!([1, "2%"]), json!([1, 2, 3, 4])],
                "float" => vec![json!(1)],
                "bool" => vec![json!(true), json!(false)],
                "color" => vec![json!("#ff0000")],
                "string" | "font" | "asset:image" => vec![json!("x")],
                "enum" => field["values"].as_array().unwrap().clone(),
                other => panic!("{other}"),
            };
            for value in values {
                assert_eq!(complaints(place, name, value.clone()), 0, "{name} {value}");
            }
            assert_ne!(complaints(place, name, json!([[]])), 0, "{name}");
            names.insert((place.split('/').next().unwrap(), name));
        }
    }
    // Whoever teaches a screen something new tells it here as well.
    let of = |place| names.iter().filter(|(own, _)| *own == place).count();
    assert_eq!((of("layout"), of("look")), (20, 20));
}

#[test]
fn a_part_is_chosen_from_outside() {
    let look = json!({"background": "#0000ff", "hover": {"background": "#ff0000"}});
    let mut screen = screen(json!([button(2, look.clone()), button(3, look)]), json!({}));
    let seen = |screen: &mut ScreenView| -> Vec<String> {
        let all = colors(&draw(screen)).into_iter();
        all.map(|(color, _)| color).collect()
    };
    let part = |number| -> Id { id(number).parse().unwrap() };
    assert_eq!(seen(&mut screen), ["0000ff", "0000ff"]);
    screen.choose_part(part(3), Vec::new());
    assert_eq!(seen(&mut screen), ["0000ff", "ff0000"]);
    // Nobody is at what is not there.
    screen.choose_part(part(9), Vec::new());
    assert_eq!(seen(&mut screen), ["0000ff", "0000ff"]);
}
