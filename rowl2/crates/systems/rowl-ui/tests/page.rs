//! Screens as an author would write them: filled with values, laid out and gone through.
#![deny(unsafe_code)]

use rowl_frame::Rect;
use rowl_schema::{Document, Screen, Value};
use rowl_ui::{Data, Page, Piece, Sheet, Way};
use rowl_util::Id;
use serde_json::{Value as Json, json};

const SIZE: [f32; 2] = [1280.0, 720.0];

fn id(name: &str) -> Id {
    let space: Id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap();
    Id::v5(space, name)
}

/// Gives every part the id of its `name`.
fn named(mut node: Json) -> Json {
    let map = node.as_object_mut().unwrap();
    let name = map.remove("name").unwrap();
    map.insert("id".into(), json!(id(name.as_str().unwrap()).to_string()));
    if let Some(Json::Array(children)) = map.get_mut("children") {
        for child in children {
            *child = named(child.take());
        }
    }
    node
}

fn screen(root: Json) -> Screen {
    let file = json!({"format": "rowl.screen/1", "id": id("screen").to_string(), "name": "s",
        "root": named(root)});
    Screen::from_json(file.to_string().as_bytes()).unwrap()
}

fn sheet(root: Json) -> Sheet {
    let (sheet, complaints) = Sheet::new(&screen(root));
    assert_eq!(complaints, []);
    sheet
}

fn data(json: Json) -> Data {
    serde_json::from_value(json).unwrap()
}

/// Letters of 10 by 20 that never break.
fn letters(page: &Page, at: usize, _: Option<f32>) -> [f32; 2] {
    match page.pieces[at].text.len() {
        0 => [0.0; 2],
        count => [count as f32 * 10.0, 20.0],
    }
}

fn page(sheet: &Sheet, values: Json) -> Page {
    let mut page = sheet.page(data(values));
    page.lay_out(SIZE, letters);
    page
}

fn find(page: &Page, name: &str) -> usize {
    let mut all = (0..page.pieces.len()).filter(|at| page.pieces[*at].key.part == id(name));
    let found = all.next().unwrap();
    assert!(all.next().is_none(), "{name} is there more than once");
    found
}

fn area(page: &Page, name: &str) -> Rect {
    page.pieces[find(page, name)].area
}

fn button(name: &str, action: &str) -> Json {
    json!({"name": name, "type": "button", "do": action, "text": name})
}

fn title() -> Sheet {
    let mut go_on = button("continue", "continue");
    go_on["enabled"] = json!("saves > 0");
    sheet(
        json!({"name": "root", "type": "box", "layout": {"padding": [100, 50], "justify": "end"},
        "children": [
            {"name": "sky", "type": "image",
                "layout": {"left": 0, "top": 0, "width": "100%", "height": "100%"}},
            {"name": "game", "type": "text", "text": "{title}"},
            {"name": "menu", "type": "box", "layout": {"gap": 10, "width": "25%"}, "children": [
                button("start", "start"), go_on, button("quit", "quit")]},
            {"name": "note", "type": "text", "text": "beta", "when": "beta",
                "layout": {"right": 10, "bottom": 10}},
        ]}),
    )
}

#[test]
fn a_title_screen_is_laid_out() {
    let sheet = title();
    let page = page(
        &sheet,
        json!({"title": "Two words", "saves": 0, "beta": true}),
    );
    assert_eq!(area(&page, "root"), Rect::new(0.0, 0.0, 1280.0, 720.0));
    // Behind everything, and not in the way of the others.
    assert_eq!(area(&page, "sky"), Rect::new(0.0, 0.0, 1280.0, 720.0));
    // A quarter of the room between the paddings; as wide as the menu.
    assert_eq!(area(&page, "start"), Rect::new(100.0, 590.0, 270.0, 20.0));
    assert_eq!(
        area(&page, "continue"),
        Rect::new(100.0, 620.0, 270.0, 20.0)
    );
    assert_eq!(area(&page, "quit"), Rect::new(100.0, 650.0, 270.0, 20.0));
    assert_eq!(area(&page, "note"), Rect::new(1230.0, 690.0, 40.0, 20.0));
    let game = &page.pieces[find(&page, "game")];
    let name = Value::Text("Two words".to_owned());
    assert_eq!(page.value(game, "title"), Some(&name));
    assert!(page.value(game, "nothing").is_none());
}

#[test]
fn only_what_can_be_used_is_reached() {
    let sheet = title();
    let with = |saves: u32| page(&sheet, json!({"saves": saves}));
    let none = with(0);
    let [start, go_on, quit] = ["start", "continue", "quit"].map(|name| find(&none, name));
    // Without a value the note is not there.
    assert!(none.pieces.iter().all(|piece| piece.key.part != id("note")));
    assert_eq!(none.go(None, Way::Down), Some(start));
    assert_eq!(none.go(None, Way::Back), Some(quit));
    assert_eq!(none.go(Some(start), Way::Down), Some(quit));
    assert_eq!(none.go(Some(start), Way::Next), Some(quit));
    // From the last one around to the first.
    assert_eq!(none.go(Some(quit), Way::Down), Some(start));
    assert_eq!(none.go(Some(quit), Way::Next), Some(start));
    assert_eq!(none.go(Some(start), Way::Back), Some(quit));
    // Nothing is there, so nothing changes.
    assert_eq!(none.go(Some(start), Way::Left), Some(start));
    // It can be pointed at, and whoever asks sees that it is closed.
    assert_eq!(none.at([120.0, 625.0]), Some(go_on));
    assert!(!none.pieces[go_on].open() && none.pieces[start].open());
    assert_eq!(none.at([120.0, 615.0]), None);

    let some = with(1);
    assert_eq!(some.go(Some(start), Way::Down), Some(go_on));
    assert_eq!(some.go(Some(quit), Way::Up), Some(go_on));
    // The same button in another page.
    assert_eq!(some.find(&none.pieces[quit].key), Some(quit));
}

fn saves() -> Sheet {
    sheet(json!({"name": "root", "type": "box", "children": [
        {"name": "grid", "type": "box",
            "layout": {"direction": "row", "wrap": true, "gap": 20, "width": 620},
            "children": [
                {"name": "slot", "type": "button", "do": "load", "each": "slots",
                    "with": {"slot": "{name}", "from": "title", "missing": "{nothing}",
                        "both": "{name} {scene}", "none": "{}", "number": "{number}"},
                    "enabled": "not empty", "layout": {"width": 300, "height": 100},
                    "children": [
                        {"name": "scene", "type": "text", "text": "{scene}"},
                        {"name": "lost", "type": "text", "text": "!", "when": "broken"},
                        {"name": "tag", "type": "text", "text": "{value}", "each": "tags"},
                    ]},
            ]},
        button("close", "close"),
    ]}))
}

#[test]
fn a_list_repeats_a_part() {
    let slots = json!([
        {"name": "1", "scene": "Meadow", "tags": ["a", "b"], "empty": false},
        {"name": "2", "empty": true},
        {"name": "3", "scene": "Sea", "broken": true, "empty": false},
    ]);
    let page = page(&saves(), json!({"slots": slots, "name": "outside"}));
    let slots: Vec<_> = (0..page.pieces.len())
        .filter(|at| page.pieces[*at].key.part == id("slot"))
        .collect();
    let areas: Vec<_> = slots.iter().map(|at| page.pieces[*at].area).collect();
    let at = |x, y| Rect::new(x, y, 300.0, 100.0);
    assert_eq!(areas, [at(0.0, 0.0), at(320.0, 0.0), at(0.0, 120.0)]);
    let action = page.pieces[slots[2]].action.as_ref().unwrap();
    assert_eq!(action.name, "load");
    let with = json!({"slot": "3", "from": "title", "missing": null, "both": "{name} {scene}",
        "none": "{}", "number": 3});
    assert_eq!(action.with, data(with));

    // An entry hides what is around it, and what it does not say comes from there.
    let text = |piece: &Piece, name: &str| page.value(piece, name).cloned();
    let say = |text: &str| Some(Value::Text(text.to_owned()));
    let inside = |name: &str| {
        let pieces = page.pieces.iter();
        let mut pieces = pieces.filter(|piece| piece.key.part == id(name));
        pieces.next_back().unwrap()
    };
    assert_eq!(text(inside("scene"), "scene"), say("Sea"));
    assert_eq!(text(inside("scene"), "name"), say("3"));
    let tag = inside("tag");
    assert_eq!(tag.key.rows, [0, 1]);
    let read = ["value", "scene", "name"].map(|name| text(tag, name));
    assert_eq!(read, [say("b"), say("Meadow"), say("1")]);
    assert_eq!(text(&page.pieces[0], "name"), say("outside"));
    assert_eq!(inside("lost").key.rows, [2]);
    // What is in an empty slot cannot be used either.
    assert!(
        page.pieces
            .iter()
            .all(|piece| piece.enabled != (piece.key.rows.first() == Some(&1)))
    );

    // To the right there is only the empty one. Down from the first one is the third.
    let close = find(&page, "close");
    assert_eq!(page.go(Some(slots[0]), Way::Right), Some(slots[0]));
    assert_eq!(page.go(Some(slots[0]), Way::Down), Some(slots[2]));
    assert_eq!(page.go(Some(slots[2]), Way::Down), Some(close));
    assert_eq!(page.go(Some(close), Way::Up), Some(slots[2]));
    // Inside a button is the button.
    assert_eq!(page.at([5.0, 125.0]), Some(slots[2]));
}

#[test]
fn the_nearest_one_straight_ahead_is_next() {
    let at = |name: &str, left: i32, top: i32| {
        let mut button = button(name, "x");
        button["layout"] = json!({"left": left, "top": top, "width": 100, "height": 40});
        button
    };
    let buttons = [
        at("middle", 500, 300),
        at("right", 900, 310),
        at("nearer", 650, 400),
        at("below", 500, 600),
        at("aside", 380, 380),
        at("left", 0, 300),
    ];
    let page = page(
        &sheet(json!({"name": "root", "type": "box", "children": buttons})),
        json!({}),
    );
    let of = |name: &str| Some(find(&page, name));
    let go = |from: &str, way| page.go(of(from), way);
    assert_eq!(go("middle", Way::Right), of("right"));
    assert_eq!(go("middle", Way::Left), of("left"));
    assert_eq!(go("right", Way::Left), of("middle"));
    // Around the edge, to the far end of the same row.
    assert_eq!(go("right", Way::Right), of("left"));
    assert_eq!(go("left", Way::Left), of("right"));
    assert_eq!(go("below", Way::Up), of("middle"));
    // The way through the screen reaches all of them.
    let mut seen = vec![page.go(None, Way::Next)];
    while seen.last() != seen.first() || seen.len() == 1 {
        seen.push(page.go(*seen.last().unwrap(), Way::Next));
    }
    assert_eq!(seen.len(), 7);
}

#[test]
fn content_is_measured_in_the_room_it_has() {
    let text = json!({"name": "text", "type": "text", "text": "0123456789"});
    let root = json!({"name": "root", "type": "box", "layout": {"align": "start"}, "children": [
        {"name": "narrow", "type": "box", "layout": {"max_width": 60, "padding": 5},
            "children": [text]}]});
    let mut page = sheet(root).page(Data::new());
    page.lay_out(SIZE, |page, at, room| {
        let whole = page.pieces[at].text.len() as f32 * 10.0;
        if whole == 0.0 {
            return [0.0; 2];
        }
        // Breaks after any letter.
        let width = room.map_or(whole, |room| room.clamp(10.0, whole));
        let width = (width / 10.0).floor() * 10.0;
        [width, (whole / width).ceil() * 20.0]
    });
    assert_eq!(area(&page, "narrow"), Rect::new(0.0, 0.0, 60.0, 50.0));
    assert_eq!(area(&page, "text"), Rect::new(5.0, 5.0, 50.0, 40.0));
    let narrow = &page.pieces[find(&page, "narrow")];
    assert_eq!(narrow.inner, area(&page, "text"));
}

#[test]
fn an_author_is_told_what_cannot_work() {
    let root = json!({"name": "root", "type": "box", "each": "slots",
    "layout": {"gap": "wide", "colour": 1, "align": "middle", "padding": [1, 2, 3],
        "width": "50%", "height": "half%", "grow": 1},
    "children": [
        {"name": "odd", "type": "carousel", "children": [button("ok", "x")]},
        {"name": "idle", "type": "button", "when": "1 +"},
            {"name": "full", "type": "button", "do": "x", "text": "a", "children": [
                button("inner", "x")]},
        {"name": "shut", "type": "button", "do": "x", "enabled": "("},
        {"name": "compare", "type": "text", "text": "a", "when": "nothing > 1"},
    ]});
    let (sheet, complaints) = Sheet::new(&screen(root));
    let about = |name: &str| {
        let about = complaints.iter().filter(|it| it.part == id(name));
        about.map(|it| it.what.as_str()).collect::<Vec<_>>()
    };
    let senseless = |name: &str| format!("the layout `{name}` has a value that makes no sense");
    assert_eq!(
        about("root"),
        [
            &senseless("align"),
            "there is no layout `colour`",
            &senseless("gap"),
            &senseless("height"),
            &senseless("padding"),
            "the whole screen cannot be repeated",
        ]
    );
    assert_eq!(about("odd"), ["there is no part `carousel`"]);
    assert_eq!(about("idle")[0], "the button does nothing");
    assert!(about("idle")[1].starts_with("`when` cannot be read: "));
    assert!(about("shut")[0].starts_with("`enabled` cannot be read: "));
    assert_eq!(
        about("full"),
        ["a text next to other parts needs a part of its own"]
    );
    assert_eq!(
        about("inner"),
        ["a button in a button cannot be reached with every key"]
    );
    let told = complaints[0].to_string();
    assert!(told.starts_with(&id("root").to_string()) && told.ends_with("makes no sense"));
    assert_eq!(complaints.len(), 12);
    // The rest works.
    let page = page(&sheet, json!({"slots": [1, 2]}));
    assert_eq!(page.pieces.len(), 6);
    assert!(page.pieces[find(&page, "ok")].open());
    assert!(!page.pieces[find(&page, "shut")].open());
}

#[test]
fn whatever_a_screen_says_it_comes_to_an_end() {
    // Lists in lists would be a million parts.
    let mut part = json!({"name": "last", "type": "text", "text": "x", "each": "many"});
    for level in 0..5 {
        part =
            json!({"name": level.to_string(), "type": "box", "each": "many", "children": [part]});
    }
    let root = json!({"name": "root", "type": "box", "children": [part]});
    let many: Vec<_> = (0..10).collect();
    let crowd = sheet(root).page(data(json!({"many": many})));
    assert_eq!(crowd.pieces.len(), 10_000);

    // Nor do lists that are never shown.
    let many: Vec<_> = (0..5000).collect();
    let hidden =
        json!({"name": "in", "type": "text", "text": "x", "each": "many", "when": "false"});
    let outer = json!({"name": "out", "type": "box", "each": "many", "children": [hidden]});
    let hidden = sheet(json!({"name": "root", "type": "box", "children": [outer]}));
    assert!(hidden.page(data(json!({"many": many}))).pieces.len() < 10);

    let odd = json!({"left": -1e300, "width": 1e300, "min_width": "1e30%", "padding": -5,
        "grow": -1, "gap": 1e300});
    let root = json!({"name": "root", "type": "box", "layout": odd,
        "children": [{"name": "in", "type": "button", "do": "x", "layout": odd}]});
    let page = page(&sheet(root), json!({}));
    for piece in &page.pieces {
        let Rect { x, y, w, h } = piece.area;
        assert!([x, y, w, h].into_iter().all(f32::is_finite) && w >= 0.0 && h >= 0.0);
    }
    let (empty, _) = Sheet::new(&Screen {
        root: None,
        ..screen(json!({"name": "root", "type": "box"}))
    });
    let mut empty = empty.page(Data::new());
    empty.lay_out(SIZE, letters);
    assert!(empty.pieces.is_empty() && empty.go(None, Way::Next).is_none());
}

#[test]
fn rows_that_touch_are_not_one() {
    let mut cells = Vec::new();
    for (name, left, top, width) in [
        ("a", 0, 0, 100),
        ("b", 300, 0, 100),
        ("c", 100, 40, 100),
        ("d", 400, 40, 300),
        ("under", 0, 80, 900),
    ] {
        let mut cell = button(name, "x");
        cell["layout"] = json!({"left": left, "top": top, "width": width, "height": 40});
        cells.push(cell);
    }
    let page = page(
        &sheet(json!({"name": "root", "type": "box", "children": cells})),
        json!({}),
    );
    let go = |from: &str, way| page.go(Some(find(&page, from)), way);
    let of = |name: &str| Some(find(&page, name));
    assert_eq!(go("a", Way::Right), of("b"));
    // Around in its own row, not on in the next one.
    assert_eq!(go("b", Way::Right), of("a"));
    assert_eq!(go("a", Way::Left), of("b"));
    // Below it only the wide one is in the same column.
    assert_eq!(go("a", Way::Down), of("under"));
    assert_eq!(go("under", Way::Up), of("d"));
}

/// Where three parts of 100 by 20 are in one of 600 by 100, and how large they are.
fn three(layout: Json, own: Json) -> Vec<[f32; 4]> {
    let part = |name: &str| {
        let text = "0123456789";
        json!({"name": name, "type": "text", "text": text, "layout": own})
    };
    let mut outer = json!({"width": 600, "height": 100});
    let outer_map = outer.as_object_mut().unwrap();
    outer_map.extend(layout.as_object().unwrap().clone());
    let root = json!({"name": "root", "type": "box", "layout": {"align": "start"}, "children": [
        {"name": "in", "type": "box", "layout": outer,
            "children": [part("1"), part("2"), part("3")]}]});
    let page = page(&sheet(root), json!({}));
    let areas = ["1", "2", "3"].map(|name| area(&page, name));
    areas.map(|it| [it.x, it.y, it.w, it.h]).to_vec()
}

#[test]
fn every_word_of_a_layout_does_something() {
    let left = |mut layout: Json| {
        layout["direction"] = json!("row");
        let areas = three(layout, json!({}));
        areas.iter().map(|it| it[0]).collect::<Vec<_>>()
    };
    assert_eq!(left(json!({})), [0.0, 100.0, 200.0]);
    assert_eq!(left(json!({"justify": "start"})), [0.0, 100.0, 200.0]);
    assert_eq!(left(json!({"justify": "center"})), [150.0, 250.0, 350.0]);
    assert_eq!(left(json!({"justify": "end"})), [300.0, 400.0, 500.0]);
    assert_eq!(left(json!({"justify": "between"})), [0.0, 250.0, 500.0]);
    assert_eq!(left(json!({"justify": "around"})), [50.0, 250.0, 450.0]);
    assert_eq!(left(json!({"justify": "evenly"})), [75.0, 250.0, 425.0]);
    assert_eq!(left(json!({"gap": "10%"})), [0.0, 160.0, 320.0]);
    assert_eq!(left(json!({"padding": [30, 5, 0, 0]}))[0], 30.0);

    let first = |layout: Json, own: Json| three(layout, own)[0];
    let column = |align: &str| first(json!({"align": align, "direction": "column"}), json!({}));
    assert_eq!(column("start"), [0.0, 0.0, 100.0, 20.0]);
    assert_eq!(column("center"), [250.0, 0.0, 100.0, 20.0]);
    assert_eq!(column("end"), [500.0, 0.0, 100.0, 20.0]);
    assert_eq!(column("stretch"), [0.0, 0.0, 600.0, 20.0]);
    let own = |own: Json| first(json!({"align": "start"}), own);
    assert_eq!(own(json!({"align_self": "end"})), [500.0, 0.0, 100.0, 20.0]);
    assert_eq!(
        own(json!({"min_height": 30, "max_width": "10%"})),
        [0.0, 0.0, 60.0, 30.0]
    );
    assert_eq!(
        own(json!({"min_width": 150, "max_height": 15})),
        [0.0, 0.0, 150.0, 15.0]
    );
    assert_eq!(
        own(json!({"right": 40, "top": 30})),
        [460.0, 30.0, 100.0, 20.0]
    );
    assert_eq!(
        own(json!({"left": 40, "bottom": 30})),
        [40.0, 50.0, 100.0, 20.0]
    );
    assert!((own(json!({"grow": 1}))[3] - 100.0 / 3.0).abs() < 0.01);
    // Too much for a row: smaller, over the edge, or on to the next line.
    let row = |wrap: bool, own: Json| {
        let layout = json!({"direction": "row", "width": 210, "wrap": wrap, "align": "start"});
        three(layout, own)
    };
    assert_eq!(
        row(false, json!({"width": 100, "min_width": 0}))[2][2],
        70.0
    );
    assert_eq!(
        row(false, json!({"width": 100, "shrink": 0}))[2],
        [200.0, 0.0, 100.0, 20.0]
    );
    assert_eq!(row(true, json!({"width": 100, "shrink": 0}))[2][0], 0.0);
}

#[test]
fn the_whole_screen_stays_where_it_is() {
    let layout = json!({"left": 50, "bottom": 9, "width": 5});
    let root = json!({"name": "root", "type": "box", "layout": layout});
    let page = page(&sheet(root), json!({}));
    assert_eq!(page.pieces[0].area, Rect::new(0.0, 0.0, 1280.0, 720.0));
}

/// Buttons of 100 by 40 at these places; which one a key leads to from the first.
fn lead(places: &[[i32; 2]], way: Way) -> Option<usize> {
    let cells = places.iter().enumerate().map(|(at, [left, top])| {
        let mut cell = button(&at.to_string(), "x");
        cell["layout"] = json!({"left": left, "top": top, "width": 100, "height": 40});
        cell
    });
    let root = json!({"name": "root", "type": "box", "children": cells.collect::<Vec<_>>()});
    let page = page(&sheet(root), json!({}));
    let there = page.go(Some(find(&page, "0")), way)?;
    (0..places.len()).find(|at| there == find(&page, &at.to_string()))
}

#[test]
fn among_several_the_better_one_is_next() {
    // Neither is in the same row. The way aside counts three times.
    assert_eq!(
        lead(&[[0, 300], [100, 440], [320, 345]], Way::Right),
        Some(2)
    );
    assert_eq!(
        lead(&[[0, 300], [100, 160], [320, 255]], Way::Right),
        Some(2)
    );
    assert_eq!(
        lead(&[[0, 300], [250, 345], [320, 345]], Way::Right),
        Some(1)
    );
    // Both are, as near as each other: the one less aside. Also on the way around.
    assert_eq!(
        lead(&[[0, 300], [200, 320], [200, 305]], Way::Right),
        Some(2)
    );
    assert_eq!(
        lead(&[[500, 300], [200, 320], [200, 305]], Way::Right),
        Some(2)
    );
    // A little of the same column is enough, however near another one is.
    assert_eq!(
        lead(&[[200, 300], [310, 345], [250, 500]], Way::Down),
        Some(2)
    );
    assert_eq!(
        lead(&[[200, 300], [310, 255], [250, 100]], Way::Up),
        Some(2)
    );
    assert_eq!(
        lead(&[[200, 300], [90, 345], [150, 500]], Way::Down),
        Some(2)
    );
    // One after the other.
    let three = [[300, 0], [0, 0], [100, 0]];
    assert_eq!(lead(&three, Way::Next), Some(1));
    assert_eq!(lead(&three, Way::Back), Some(2));
    let page = page(&title(), json!({"saves": 1}));
    let of = |name: &str| Some(find(&page, name));
    assert_eq!(page.go(of("quit"), Way::Back), of("continue"));
    assert_eq!(page.go(of("continue"), Way::Back), of("start"));
}

fn slider(name: &str, with: Json) -> Json {
    json!({"name": name, "type": "slider", "do": "set", "with": with,
        "layout": {"width": 220, "height": 40, "padding": 10}})
}

fn value_of(action: Option<rowl_ui::Action>) -> Value {
    action.unwrap().with["value"].clone()
}

#[test]
fn a_slider_goes_by_steps() {
    let with = json!({"name": "volume", "value": "{volume}", "step": 0.1});
    let root = json!({"name": "root", "type": "box", "layout": {"align": "start"},
        "children": [slider("volume", with)]});
    let sheet = sheet(root);
    let at = |volume: Json| {
        let page = page(&sheet, json!({"volume": volume}));
        let slider = find(&page, "volume");
        (page, slider)
    };
    let key = |volume: Json, way| {
        let (page, slider) = at(volume);
        value_of(page.slide(Some(slider), way))
    };
    // Written as short as a person would.
    assert_eq!(key(json!(0.2), Way::Right), Value::Float(0.3));
    assert_eq!(key(json!(0.3), Way::Left), Value::Float(0.2));
    assert_eq!(key(json!(0.95), Way::Right), Value::Float(1.0));
    assert_eq!(key(json!(1), Way::Right), Value::Float(1.0));
    // One without a value, or with one of no sense, is at its beginning.
    for odd in [json!(null), json!("loud"), json!(-7)] {
        assert_eq!(key(odd, Way::Left), Value::Float(0.0));
    }
    let (page, slider) = at(json!(0.5));
    assert_eq!(page.slide(Some(slider), Way::Down), None);
    assert_eq!(page.slide(None, Way::Left), None);
    assert!((page.pieces[slider].part() - 0.5).abs() < 1e-6);

    // The knob is 20 wide, so its middle goes from 20 to 200.
    assert_eq!(
        page.pieces[slider].track(),
        Rect::new(20.0, 10.0, 180.0, 20.0)
    );
    for (x, value) in [
        (-50.0, 0.0),
        (20.0, 0.0),
        (112.0, 0.5),
        (200.0, 1.0),
        (900.0, 1.0),
    ] {
        assert_eq!(
            value_of(page.slide_to(Some(slider), x)),
            Value::Float(value)
        );
    }
    assert_eq!(page.slide_to(Some(0), 50.0), None);
    // It has no place yet.
    let fresh = sheet.page(data(json!({"volume": 0.5})));
    assert_eq!(fresh.slide_to(Some(slider), 50.0), None);
    let pressed = page.pieces[slider].press().unwrap();
    assert_eq!(pressed.with["name"], Value::Text("volume".into()));
}

#[test]
fn the_last_step_may_be_shorter() {
    let odd = [
        (
            json!({"from": 1, "to": 2, "step": 0.4, "value": 1.8}),
            2.0,
            1.4,
        ),
        // A range or steps of no sense are as usual.
        (json!({"from": 5, "to": 5, "value": 0.5}), 0.55, 0.45),
        (
            json!({"from": -1e308, "to": 1e308, "value": 0.5}),
            0.55,
            0.45,
        ),
        // Steps too fine to be written short.
        (json!({"to": 1e-6, "step": 4e-7, "value": 4e-7}), 8e-7, 0.0),
        (json!({"step": -1, "value": 0.5}), 0.55, 0.45),
        (json!({"step": 9, "value": 0.5}), 0.55, 0.45),
    ];
    for (with, more, less) in odd {
        let page = page(&sheet(slider("one", with)), json!({}));
        assert_eq!(
            value_of(page.slide(Some(0), Way::Right)),
            Value::Float(more)
        );
        assert_eq!(value_of(page.slide(Some(0), Way::Left)), Value::Float(less));
    }
}

#[test]
fn a_check_turns_around() {
    let root = json!({"name": "one", "type": "check", "do": "set",
        "with": {"name": "skip", "value": "{skip}"}});
    let sheet = sheet(root);
    for (now, on, next) in [
        (json!(true), true, false),
        (json!(false), false, true),
        (json!(null), false, true),
        (json!(1), false, true),
    ] {
        let page = page(&sheet, json!({"skip": now}));
        assert_eq!(page.pieces[0].is_on(), on);
        assert_eq!(value_of(page.pieces[0].press()), Value::Bool(next));
        assert_eq!(page.go(None, Way::Next), Some(0));
    }
}

#[test]
fn a_slider_that_cannot_be_used_stays() {
    let mut root = slider("one", json!({"value": 0.5}));
    root["enabled"] = json!("false");
    let page = page(&sheet(root), json!({}));
    assert_eq!(page.slide(Some(0), Way::Left), None);
    assert_eq!(page.slide_to(Some(0), 50.0), None);
}

/// A list of `count` rows, each 50 high, in a box that is 200 high and begins at 100.
fn scrolled(count: usize, scroll: Json, row: &str) -> Page {
    let root = json!({"name": "root", "type": "box", "layout": {"padding": [0, 100]}, "children": [
        {"name": "list", "type": "box", "layout": {"scroll": scroll, "height": 200, "shrink": 0},
            "children": [{"name": "row", "type": row, "each": "rows", "do": "go",
                "layout": {"height": 50}}]},
        {"name": "close", "type": "button", "do": "close", "layout": {"height": 50}}]});
    page(&sheet(root), json!({"rows": vec![1; count]}))
}

/// Where the first row begins.
fn top(page: &Page) -> f32 {
    page.pieces[find(page, "list") + 1].area.y
}

#[test]
fn content_without_room_scrolls() {
    let mut page = scrolled(10, json!(true), "box");
    let list = find(&page, "list");
    let state = |page: &Page| {
        page.pieces[list]
            .scroll
            .map(|scroll| (scroll.at, scroll.most))
    };
    // The rows keep their height, and what comes after the list its place.
    assert_eq!((state(&page), top(&page)), (Some((0.0, 300.0)), 100.0));
    assert_eq!(page.pieces[find(&page, "close")].area.y, 300.0);
    assert_eq!(page.scroll(list, 120.0), 120.0);
    assert_eq!((state(&page), top(&page)), (Some((120.0, 300.0)), -20.0));
    let row = |page: &Page, at: usize| page.pieces[list + 1 + at].seen();
    assert_eq!(row(&page, 1), None);
    assert_eq!(row(&page, 2), Some(Rect::new(0.0, 100.0, 1280.0, 30.0)));
    assert_eq!(row(&page, 6), Some(Rect::new(0.0, 280.0, 1280.0, 20.0)));
    assert_eq!(row(&page, 7), None);
    // Not farther than there is something.
    assert_eq!(page.scroll(list, f32::INFINITY), 180.0);
    assert_eq!(page.scroll(list, 1.0), 0.0);
    assert_eq!(page.scroll(list, f32::NAN), 0.0);
    assert_eq!(page.scroll(list, -1e9), -300.0);
    assert_eq!(page.scroll(0, 10.0), 0.0);
    assert_eq!(top(&page), 100.0);

    let end = scrolled(10, json!("end"), "box");
    assert_eq!((state(&end), top(&end)), (Some((300.0, 300.0)), -200.0));
    let short = scrolled(3, json!("end"), "box");
    assert_eq!((state(&short), top(&short)), (Some((0.0, 0.0)), 100.0));
}

#[test]
fn only_what_can_go_that_way_scrolls() {
    let mut page = scrolled(10, json!(true), "box");
    let list = find(&page, "list");
    let on = [600.0, 150.0];
    assert_eq!(page.scrolls_at(on, 1.0), Some(list));
    assert_eq!(page.scrolls_at(on, -1.0), None);
    assert_eq!(page.scrolls_at([600.0, 90.0], 1.0), None);
    page.scroll(list, 300.0);
    assert_eq!(page.scrolls_at(on, 1.0), None);
    assert_eq!(page.scrolls_at(on, -1.0), Some(list));
    // From a button elsewhere, from one of its own, and from nothing.
    for chosen in [Some(find(&page, "close")), Some(list + 1), None] {
        assert_eq!(page.scrolls_for(chosen), Some(list));
    }
    assert!(!page.holds_buttons(list) && page.holds_buttons(0));
    assert_eq!(scrolled(3, json!(true), "box").scrolls_for(None), None);
}

#[test]
fn keys_bring_buttons_into_sight() {
    let mut page = scrolled(10, json!(true), "button");
    let list = find(&page, "list");
    assert!(page.holds_buttons(list));
    // The last one is there, but hidden, so nobody can click on it.
    let last = list + 10;
    let hidden = page.pieces[last].area;
    assert_eq!(page.at([600.0, hidden.y + 10.0]), None);
    page.reveal(last);
    assert_eq!(page.pieces[last].area.y, 250.0);
    assert_eq!(page.at([600.0, 260.0]), Some(last));
    page.reveal(list + 1);
    assert_eq!(top(&page), 100.0);
    page.reveal(list + 2);
    assert_eq!(top(&page), 100.0);
}

#[test]
fn the_place_stays_when_values_change() {
    let root = json!({"name": "list", "type": "box", "layout": {"scroll": "end"}, "children": [
        {"name": "row", "type": "box", "each": "rows", "layout": {"height": 100}}]});
    let sheet = sheet(root);
    let mut old = page(&sheet, json!({"rows": vec![1; 20]}));
    let next = |old: &Page, count: usize| {
        let mut page = sheet.page(data(json!({"rows": vec![1; count]})));
        page.keep_scrolled(old);
        page.lay_out(SIZE, letters);
        (page.pieces[0].scroll.unwrap().at, page)
    };
    // Who reads the end sees what is new; who does not is left alone.
    let (at, _) = next(&old, 21);
    assert_eq!(at, 2100.0 - 720.0);
    old.scroll(0, -500.0);
    assert_eq!(next(&old, 21).0, 780.0);
    let (at, fewer) = next(&old, 10);
    assert_eq!((at, fewer.pieces[1].area.y), (280.0, -280.0));
    assert_eq!(next(&old, 2).0, 0.0);
}

#[test]
fn what_scrolls_in_something_that_scrolls() {
    let row = |name: &str| json!({"name": name, "type": "box", "layout": {"height": 300}});
    let root = json!({"name": "outer", "type": "box", "layout": {"scroll": true}, "children": [
        row("a"), row("b"),
        {"name": "inner", "type": "box", "children": [row("c"), row("d")],
            "layout": {"scroll": true, "height": 400, "justify": "end"}}]});
    let mut page = page(&sheet(root), json!({}));
    let [outer, inner, d] = ["outer", "inner", "d"].map(|name| find(&page, name));
    let most = |at: usize, page: &Page| page.pieces[at].scroll.unwrap().most;
    // What the inner one hides does not make the outer one longer.
    assert_eq!((most(outer, &page), most(inner, &page)), (280.0, 200.0));
    // Content that is put at the end can be reached from its beginning on.
    assert_eq!(page.pieces[find(&page, "c")].area.y, 600.0);
    assert_eq!(page.pieces[d].seen(), None);
    assert_eq!(page.scrolls_at([10.0, 650.0], 1.0), Some(inner));
    page.reveal(d);
    assert_eq!(
        page.pieces[d].seen(),
        Some(Rect::new(0.0, 420.0, 1280.0, 300.0))
    );
    assert_eq!(page.scrolls_at([10.0, 650.0], -1.0), Some(inner));
    page.scroll(inner, -200.0);
    assert_eq!(page.scrolls_at([10.0, 650.0], -1.0), Some(outer));
}

#[test]
fn wrong_scrolling_is_told() {
    let root = json!({"name": "root", "type": "box", "children": [
        {"name": "odd", "type": "box", "layout": {"scroll": "sideways"}},
        {"name": "empty", "type": "box", "layout": {"scroll": true}}]});
    let (_, complaints) = Sheet::new(&screen(root));
    let parts: Vec<Id> = complaints.iter().map(|complaint| complaint.part).collect();
    assert_eq!(parts, [id("odd"), id("empty")]);
}

#[test]
fn a_meter_only_shows() {
    let meter = json!({"name": "love", "type": "meter", "with": {"value": "{love}", "to": 50},
        "layout": {"width": 200, "height": 10}});
    let sheet = sheet(json!({"name": "root", "type": "box", "children": [meter]}));
    for (love, part) in [(json!(10), 0.2), (json!(99), 1.0), (json!(null), 0.0)] {
        let page = page(&sheet, json!({"love": love}));
        let own = find(&page, "love");
        assert!((page.pieces[own].part() - part).abs() < 1e-6);
        assert_eq!(page.go(None, Way::Next), None);
        assert_eq!(page.slide(Some(own), Way::Right), None);
    }
}
