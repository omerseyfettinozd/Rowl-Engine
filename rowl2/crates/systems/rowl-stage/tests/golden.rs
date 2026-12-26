//! What a player sees is compared with pictures that somebody has looked at.
//!
//! When a picture has to change, `ROWL_BLESS=1 cargo test -p rowl-stage --test golden` writes the
//! new ones. Look at them before they are committed.
#![deny(unsafe_code)]

mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::{Folder, id, object, project, scene, start};
use rowl_platform::{MemoryStorage, RelPath, Storage};
use rowl_schema::{Document, Screen, Value};
use rowl_stage::{Fonts, Menus, ScreenView, Studio, preview, ready_screens};
use rowl_ui::{Action, Data, Way};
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

/// Compares a picture with the one that is kept.
fn compare(name: &str, now: &[u8]) {
    let file = here().join(format!("{name}.png"));
    if std::env::var_os("ROWL_BLESS").is_some() {
        fs::write(&file, now).unwrap();
        return;
    }
    let kept = rowl_basis::pixels(&fs::read(&file).unwrap()).unwrap();
    let shown = rowl_basis::pixels(now).unwrap();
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
        fs::write(&new, now).unwrap();
        panic!(
            "{name} looks different (at most {most}, {seen} of {all} pixels): see {}",
            new.display()
        );
    }
}

#[test]
fn scenes_look_as_they_did() {
    let folder = game();
    let mut studio = Studio::open().unwrap();
    for name in ["a", "b"] {
        let play = start(&folder, &Arc::new(MemoryStorage::default()), Some(id(name))).unwrap();
        let now = studio.png(&play, None, play.size()).unwrap();
        compare(name, &now);
    }
}

/// A screen whose parts have a `name` instead of an id.
fn screen(mut root: Json) -> ScreenView {
    fn give_ids(node: &mut Json) {
        let name = node["name"].take();
        let map = node.as_object_mut().unwrap();
        map.remove("name");
        map.insert("id".into(), json!(id(name.as_str().unwrap()).to_string()));
        for child in map
            .get_mut("children")
            .into_iter()
            .flat_map(|it| it.as_array_mut().unwrap())
        {
            give_ids(child);
        }
    }
    give_ids(&mut root);
    let file = json!({"format": "rowl.screen/1", "id": id("s").to_string(), "name": "s",
        "root": root});
    let (screen, complaints) = ScreenView::new(&from(file), &Fonts::default());
    assert_eq!(complaints, []);
    screen
}

fn from(file: Json) -> Screen {
    Screen::from_json(file.to_string().as_bytes()).unwrap()
}

fn title() -> ScreenView {
    let button = |name: &str, text: &str| {
        json!({"name": name, "type": "button", "do": name, "text": text, "enabled":
            if name == "continue" { "saves > 0" } else { "true" },
            "layout": {"padding": [28, 14]},
            "look": {"background": "#1e293bd9", "border": "#38bdf8", "radius": 14, "align": "left",
                "size": 26, "hover": {"background": "#f59e0b", "color": "#1c1917"}}})
    };
    screen(json!({"name": "root", "type": "box",
    "layout": {"padding": [90, 70], "justify": "end", "gap": 36},
    "look": {"background": "#0b1020a0"},
    "children": [
        {"name": "face", "type": "image", "look": {"image": "asset:images/face.png",
            "fit": "contain", "opacity": 0.9},
            "layout": {"right": 90, "top": 160, "width": 400, "height": 400}},
        {"name": "game", "type": "text", "text": "{title}<br><size=34>bir görsel roman</size>",
            "look": {"size": 76, "color": "#fde68a", "line_height": 1.1}},
        {"name": "menu", "type": "box", "layout": {"gap": 14, "width": 320}, "children": [
            button("start", "Başla"), button("continue", "Devam et"),
            button("quit", "Çıkış")]},
        {"name": "version", "type": "text", "text": "0.2", "look": {"size": 18, "opacity": 0.6},
            "layout": {"right": 24, "bottom": 18}},
    ]}))
}

fn saves() -> ScreenView {
    screen(
        json!({"name": "root", "type": "box", "layout": {"padding": 60, "gap": 24},
        "look": {"background": "#020617e6", "size": 22},
        "children": [
            {"name": "head", "type": "text", "text": "Kayıtlar", "look": {"size": 44}},
            {"name": "grid", "type": "box", "layout": {"direction": "row", "wrap": true, "gap": 20},
                "children": [
                {"name": "slot", "type": "button", "do": "load", "with": {"slot": "{number}"},
                    "each": "slots", "enabled": "not empty",
                    "layout": {"width": 373, "padding": 14, "gap": 10},
                    "look": {"background": "#1e293b", "radius": 12, "border": "#334155",
                        "hover": {"border": "#fbbf24", "border_width": 4, "color": "#fbbf24"},
                        "disabled": {"background": "#0f172a", "color": "#64748b"}},
                    "children": [
                        {"name": "picture", "type": "image", "when": "not empty",
                            "layout": {"height": 170}, "look": {"image": "{picture}", "radius": 8}},
                        {"name": "scene", "type": "text", "text": "{number}. {scene}",
                            "when": "not empty"},
                        {"name": "none", "type": "text", "text": "Boş", "when": "empty",
                            "layout": {"grow": 1}, "look": {"align": "center", "vertical": "center"}},
                    ]},
            ]},
        ]}),
    )
}

fn values(json: Json) -> Data {
    serde_json::from_value(json).unwrap()
}

#[test]
fn screens_look_as_they_did() {
    let folder = game();
    let play = start(&folder, &Arc::new(MemoryStorage::default()), Some(id("a"))).unwrap();
    let mut studio = Studio::open().unwrap();

    let mut title = title();
    title.fill(values(json!({"title": "Iğdır'da Işık", "saves": 0})));
    title.go(Way::Down);
    compare(
        "title",
        &studio.png(&play, Some(&mut title), play.size()).unwrap(),
    );

    let mut saves = saves();
    let slots = json!([
        {"empty": false, "scene": "Çayır", "picture": "asset:images/sky.png"},
        {"empty": true},
        {"empty": false, "scene": "Uzun bir adı olan sahne, iki satıra taşar",
            "picture": "asset:images/face.png"},
    ]);
    saves.fill(values(json!({"slots": slots})));
    // On the third one.
    studio.shot_of(&play, &mut saves, play.size()).unwrap();
    assert!(!saves.point([600.0, 250.0]));
    assert!(saves.point([1000.0, 250.0]));
    assert_eq!(saves.choose().unwrap().with, values(json!({"slot": 3})));
    compare(
        "saves",
        &studio.png(&play, Some(&mut saves), play.size()).unwrap(),
    );
}

/// What is said and asked, in a screen of the author instead of the usual boxes.
#[test]
fn an_own_talk_screen_looks_as_it_did() {
    let part = |name: &str, kind: &str, more: Json| {
        let mut part = json!({"id": id(name).to_string(), "type": kind});
        let more = more.as_object().unwrap().clone();
        part.as_object_mut().unwrap().extend(more);
        part
    };
    let small = |name: &str, does: Json, text: &str| {
        let mut button = part(
            name,
            "button",
            json!({"text": text, "layout": {"padding": [14, 6]},
            "look": {"size": 16, "radius": 14, "background": "#00000080"}}),
        );
        button
            .as_object_mut()
            .unwrap()
            .extend(does.as_object().unwrap().clone());
        button
    };
    let options = part(
        "options",
        "box",
        json!({"when": "has_options",
        "layout": {"left": "25%", "right": "25%", "top": "30%", "gap": 14}, "children": [
        part("option", "button", json!({"each": "options", "enabled": "open", "do": "choose",
            "with": {"option": "{option}"}, "text": "{text}", "layout": {"padding": 18},
            "look": {"background": "#fff7ed", "color": "#7c2d12", "radius": 30, "size": 24,
                "hover": {"background": "#fb923c"}}}))]}),
    );
    let said = part(
        "said",
        "box",
        json!({"when": "has_line",
        "layout": {"left": 0, "right": 0, "bottom": 0, "padding": [160, 24, 160, 60], "gap": 6},
        "look": {"background": "#1c1917e6"}, "children": [
        part("speaker", "text", json!({"text": "{speaker}", "when": "has_speaker",
            "look": {"color": "#fdba74", "size": 30}})),
        part("text", "text", json!({"text": "{text}", "look": {"size": 24, "typed": true}})),
        part("end", "text", json!({"text": "...", "layout": {"align_self": "end"},
            "look": {"waits": true}}))]}),
    );
    let quick = part(
        "quick",
        "box",
        json!({"layout": {"direction": "row", "gap": 10,
        "right": 20, "top": 20}, "children": [
        small("auto", json!({"do": "auto"}), "{word_play_auto}"),
        small("history", json!({"do": "open", "with": {"screen": "history"}}), "{word_history}"),
        small("menu", json!({"do": "open", "with": {"screen": "pause"}}), "Menü")]}),
    );
    let root = part("root", "box", json!({"children": [said, options, quick]}));
    let folder = game();
    folder.write(
        "ui/talk.screen.json",
        json!({"format": "rowl.screen/1", "name": "talk",
        "id": id("talk").to_string(), "root": root}),
    );
    let saves = Arc::new(MemoryStorage::default());
    let mut studio = Studio::open().unwrap();
    for scene in ["a", "b"] {
        let play = start(&folder, &saves, Some(id(scene))).unwrap();
        let picture = studio.png(&play, None, play.size()).unwrap();
        compare(&format!("own-talk-{scene}"), &picture);
    }
}

/// A bright scene takes the place of another, seen when so much of the time is over.
fn change(data: Json, times: &[f32]) -> Vec<Vec<u8>> {
    let folder = game();
    let doc = folder.0.join("chapters/c/b.scene.json");
    let mut doc: Json = serde_json::from_slice(&fs::read(&doc).unwrap()).unwrap();
    let objects = doc["objects"].as_array_mut().unwrap();
    objects.push(object("b", "change", &[("transition", data)]));
    folder.write("chapters/c/b.scene.json", doc);
    let mut studio = Studio::open().unwrap();
    let mut play = start(&folder, &Arc::new(MemoryStorage::default()), None).unwrap();
    let small = [320, 180];
    let ms = std::time::Duration::from_millis;
    studio.moment(&play, ms(0), small).unwrap();
    play.advance();
    play.step(0.0);
    studio.moment(&play, ms(1000), small).unwrap();
    let times = times.iter().map(|part| {
        let shot = studio.moment(&play, ms(1000 + (part * 1000.0) as u64), small);
        shot.unwrap().rgba
    });
    times.collect()
}

/// Every way from one scene to the next, one below the other, from left to right in time.
#[test]
fn scenes_change_as_they_did() {
    let kinds = [
        json!({"effect": "fade"}),
        json!({"effect": "fade", "color": "#ffffff"}),
        json!({"effect": "dissolve"}),
        json!({"effect": "wipe", "direction": "left"}),
        json!({"effect": "wipe", "direction": "up"}),
        json!({"effect": "iris"}),
        json!({"effect": "slide", "direction": "right"}),
        json!({"effect": "push", "direction": "left"}),
        json!({"effect": "push", "direction": "down"}),
        json!({"effect": "uncover", "direction": "up"}),
        json!({"effect": "blocks"}),
        json!({"effect": "shrink"}),
        json!({"effect": "flash"}),
        json!({"duration": 0, "tint": {"color": "#203080", "opacity": 0.4},
            "vignette": {"intensity": 0.9, "radius": 0.5},
            "flash": {"duration": 1, "intensity": 0.7}}),
    ];
    let times = [0.0, 0.25, 0.6, 0.9];
    let (wide, high) = (320 * times.len(), 180 * kinds.len());
    let mut all = vec![0; wide * high * 4];
    for (row, kind) in kinds.into_iter().enumerate() {
        let mut data = json!({"duration": 1});
        data.as_object_mut()
            .unwrap()
            .extend(kind.as_object().unwrap().clone());
        for (column, shot) in change(data, &times).iter().enumerate() {
            for (line, pixels) in shot.as_chunks::<{ 320 * 4 }>().0.iter().enumerate() {
                let start = ((row * 180 + line) * wide + column * 320) * 4;
                all[start..start + pixels.len()].copy_from_slice(pixels);
            }
        }
    }
    let (wide, high) = (wide as u32, high as u32);
    let mut png = std::io::Cursor::new(Vec::new());
    let (kind, form) = (image::ExtendedColorType::Rgba8, image::ImageFormat::Png);
    image::write_buffer_with_format(&mut png, &all, wide, high, kind, form).unwrap();
    compare("changes", png.get_ref());
}

/// Halfway down: cut off above and below, with its bar, and under what comes after it.
#[test]
fn what_scrolls_looks_as_it_did() {
    let part = |name: &str, kind: &str, more: Json| {
        let mut part = json!({"id": id(name).to_string(), "type": kind});
        let more = more.as_object().unwrap().clone();
        part.as_object_mut().unwrap().extend(more);
        part
    };
    let row = part(
        "row",
        "button",
        json!({"do": "go", "text": "{number}. satır", "each": "rows",
        "layout": {"padding": 16},
        "look": {"background": "#1e293b", "radius": 14, "border": "#38bdf8"}}),
    );
    let list = part(
        "list",
        "box",
        json!({"children": [row],
        "layout": {"scroll": true, "gap": 12, "padding": [20, 20, 44, 20], "height": 400},
        "look": {"background": "#0f172a", "track": "#ffffff1a", "thickness": 12}}),
    );
    let over = part(
        "over",
        "box",
        json!({"look": {"background": "#f59e0b"},
        "layout": {"right": 90, "top": "50%", "width": 100, "height": 60}}),
    );
    let root = part(
        "root",
        "box",
        json!({"children": [list, over],
        "layout": {"padding": 120}, "look": {"size": 26}}),
    );
    let file = json!({"format": "rowl.screen/1", "id": id("scrolled").to_string(),
        "name": "scrolled", "root": root});
    let screen = Screen::from_json(file.to_string().as_bytes()).unwrap();
    let folder = game();
    let play = start(&folder, &Arc::new(MemoryStorage::default()), Some(id("a"))).unwrap();
    let (mut view, complaints) = ScreenView::new(&screen, play.fonts());
    assert_eq!(complaints, []);
    view.fill(values(json!({"rows": vec![1; 14]})));
    let mut studio = Studio::open().unwrap();
    studio.shot_of(&play, &mut view, play.size()).unwrap();
    view.leap(0.8);
    let picture = studio.png(&play, Some(&mut view), play.size()).unwrap();
    compare("scrolled", &picture);
}

/// The engine's own screens, in a picture that is not as high as the one they were made for.
#[test]
fn the_own_screens_look_as_they_did() {
    let folder = game();
    let saves = Arc::new(MemoryStorage::default());
    let mut play = start(&folder, &saves, Some(id("a"))).unwrap();
    let mut studio = Studio::open().unwrap();
    let small = studio.png(&play, None, [480, 270]).unwrap();
    assert!(play.save_now("1", Some(&small)) && play.save_now("auto", None));
    for slot in ["1", "auto"] {
        // Not a time that would be another one in another country.
        let path = RelPath::new(&format!("save-{slot}.json")).unwrap();
        let mut save: Json = serde_json::from_slice(&saves.read(&path, 1 << 20).unwrap()).unwrap();
        save["saved_at"] = json!("2026-12-24 18:04");
        saves.write(&path, save.to_string().as_bytes()).unwrap();
    }
    let broken = RelPath::new("save-3.json").unwrap();
    saves.write(&broken, b"{").unwrap();
    play.set("skip_unread", Some(Value::Bool(true)));
    play.set("volume_music", Some(Value::Float(0.35)));
    let mut menus = Menus::default();
    for name in [
        "title",
        "pause",
        "quit",
        "saves",
        "delete",
        "preferences",
        "history",
    ] {
        assert!(menus.show(&play, name));
        menus.go(Way::Next);
        let picture = studio.png(&play, menus.view(), play.size()).unwrap();
        compare(&format!("own-{name}"), &picture);
    }
    // One is asked for, and one has none.
    play.set("key_bag", Some(Value::Text(String::new())));
    assert!(menus.show(&play, "keys"));
    let ask = Action {
        name: "ask_key".to_owned(),
        with: Data::from([("for".to_owned(), Value::Text("back".to_owned()))]),
    };
    assert_eq!(menus.act(&mut play, &ask), None);
    menus.go(Way::Next);
    let picture = studio.png(&play, menus.view(), play.size()).unwrap();
    compare("own-keys", &picture);
    let said = |voice: bool| {
        let text = |text: &str| Value::Text(text.to_owned());
        let own = [
            ("speaker", text("Ada")),
            (
                "text",
                text(
                    "Gemi sabah erkenden kalkıyor; o saatte rıhtımda kimse olmaz, yanına kalın bir şey al ve kimseye bir şey söyleme, çünkü burada duvarların bile kulağı vardır.",
                ),
            ),
            ("has_voice", Value::Bool(voice)),
        ];
        Value::Map(own.map(|(name, value)| (name.to_owned(), value)).into())
    };
    let heard = Data::from([
        ("has_history".to_owned(), Value::Bool(true)),
        (
            "history".to_owned(),
            Value::List(vec![said(true), said(false)]),
        ),
    ]);
    let (_, file) = ready_screens().find(|(own, _)| *own == "history").unwrap();
    let screen = Screen::from_json(file.as_bytes()).unwrap();
    let (mut view, complaints, _) = preview(&play, &screen, &Data::new(), &heard);
    assert!(complaints.is_empty(), "{complaints:?}");
    let picture = studio.png(&play, Some(&mut view), play.size()).unwrap();
    compare("own-history-voice", &picture);

    // Large letters, black and white.
    let line = studio.png(&play, None, play.size()).unwrap();
    play.set("text_scale", Some(Value::Float(1.5)));
    play.set("high_contrast", Some(Value::Bool(true)));
    let clear = studio.png(&play, None, play.size()).unwrap();
    assert_ne!(line, clear);
    compare("clear-line", &clear);
    for name in ["title", "saves", "preferences", "keys"] {
        assert!(menus.show(&play, name));
        menus.go(Way::Next);
        let picture = studio.png(&play, menus.view(), play.size()).unwrap();
        compare(&format!("clear-{name}"), &picture);
    }
}

#[test]
fn achievements_look_as_they_did() {
    let folder = game();
    let own = |name: &str, title: &str, text: &str, more: Json| {
        let mut own = json!({"id": id(name).to_string(), "name": title, "text": text});
        let more = more.as_object().unwrap().clone();
        own.as_object_mut().unwrap().extend(more);
        own
    };
    let icon = "asset:images/face.png";
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [
            {"id": id("coins").to_string(), "name": "coins", "type": "int", "default": 4}]}),
    );
    folder.write(
        "extras/achievements.json",
        json!({"format": "rowl.achievements/1", "achievements": [
            own("one", "İlk adım", "Yola çık.", json!({"when": "coins > 0", "icon": icon})),
            own("two", "Kumbara", "On altın topla; hepsini tek bir oyunda bulman gerekmez.",
                json!({"progress": "coins", "target": 10, "icon": icon})),
            own("three", "Başka", "Bir şey.", json!({"when": "coins > 5", "secret": true})),
            own("four", "Resimsiz", "", json!({"when": "coins > 5"}))]}),
    );
    let mut play = start(&folder, &Arc::default(), Some(id("a"))).unwrap();
    assert_eq!(play.take_unlocked(), [id("one")]);
    let mut studio = Studio::open().unwrap();
    let picture = without_time(&play, &mut studio, "achievements");
    compare("own-achievements", &picture);

    let card = ready_screens().find(|(name, _)| *name == "unlocked");
    let card = Screen::from_json(card.unwrap().1.as_bytes()).unwrap();
    let new = values(
        json!({"name": "İlk adım", "text": "Yola çık.", "has_icon": true,
        "icon": icon}),
    );
    let nothing = Data::new();
    let (mut view, complaints, _) = preview(&play, &card, &nothing, &new);
    assert!(complaints.is_empty(), "{complaints:?}");
    let picture = studio.png(&play, Some(&mut view), play.size()).unwrap();
    compare("own-unlocked", &picture);
}

#[test]
fn what_the_player_comes_back_to_looks_as_it_did() {
    let folder = game();
    let own = |name: &str, title: &str, more: Json| {
        let mut own = json!({"id": id(name).to_string(), "name": title});
        let more = more.as_object().unwrap().clone();
        own.as_object_mut().unwrap().extend(more);
        own
    };
    let (sky, face) = ("asset:images/sky.png", "asset:images/face.png");
    folder.write(
        "extras/gallery.json",
        json!({"format": "rowl.gallery/1", "pictures": [
            own("p1", "Gökyüzü", json!({"images": [sky, face], "always": true,
                "text": "İlk sabah. Rüzgâr daha yeni diniyordu."})),
            own("p2", "Yüz", json!({"images": [face], "always": true})),
            own("p3", "Son", json!({"images": ["asset:images/none.png"], "hint": "Sona ulaş."})),
            own("p4", "Başka", json!({"images": ["asset:images/other.png"]}))]}),
    );
    folder.write(
        "extras/music-room.json",
        json!({"format": "rowl.music-room/1", "tracks": [
            own("t1", "Sabah", json!({"track": "asset:a.ogg", "artist": "Ada", "icon": sky,
                "always": true})),
            own("t2", "Akşam", json!({"track": "asset:b.ogg", "always": true,
                "text": "Akşam sahnelerinde çalar."})),
            own("t3", "Gece", json!({"track": "asset:c.ogg", "hint": "Gece dışarı çık."}))]}),
    );
    let there = id("a").to_string();
    let chapter = |name: &str, order: i64, more: Json| {
        let mut own = own(name, name, more);
        let title = own["name"].take();
        own.as_object_mut().unwrap().remove("name");
        own["title"] = title;
        own["format"] = json!("rowl.chapter/1");
        own["order"] = json!(order);
        own["selectable"] = json!(true);
        own["start_scene"] = json!(there);
        folder.write(&format!("chapters/more{order}/chapter.json"), own);
    };
    chapter(
        "Liman",
        5,
        json!({"always": true, "image": sky, "text": "Gemi sabah kalkar."}),
    );
    chapter("Ada", 6, json!({"always": true}));
    chapter(
        "Dönüş",
        7,
        json!({"when": "false", "hint": "Adadan ayrıl."}),
    );
    folder.write(
        "extras/endings.json",
        json!({"format": "rowl.endings/1", "endings": [
            own("e1", "Eve dönüş", json!({"scene": there, "hint": "Eve dön."})),
            own("e2", "Fırtına", json!({"when": "false", "hint": "Fırtınada denize açıl."}))]}),
    );
    let mut play = start(&folder, &Arc::default(), Some(id("a"))).unwrap();
    let mut studio = Studio::open().unwrap();
    let mut menus = Menus::default();
    for name in ["gallery", "picture", "music_room", "extras", "chapters"] {
        assert!(menus.show(&play, name));
        if name == "music_room" {
            let with = Data::from([("by".to_owned(), Value::Int(1))]);
            let listen = Action {
                name: "listen".to_owned(),
                with,
            };
            assert_eq!(menus.act(&mut play, &listen), None);
        }
        menus.go(Way::Next);
        let picture = studio.png(&play, menus.view(), play.size()).unwrap();
        compare(&format!("own-{name}"), &picture);
    }
    let picture = without_time(&play, &mut studio, "endings");
    compare("own-endings", &picture);
}

/// A screen of the engine that tells when something was reached.
fn without_time(play: &rowl_stage::Play, studio: &mut Studio, name: &str) -> Vec<u8> {
    // Nobody can write down the time of today.
    let screen = ready_screens().find(|(own, _)| *own == name);
    let file = screen.unwrap().1.replace("\"{time}\"", "\"24.12.2026\"");
    let screen = Screen::from_json(file.as_bytes()).unwrap();
    let nothing = Data::new();
    let (mut view, complaints, _) = preview(play, &screen, &nothing, &nothing);
    assert!(complaints.is_empty(), "{complaints:?}");
    studio.png(play, Some(&mut view), play.size()).unwrap()
}

#[test]
fn mods_look_as_they_did() {
    let play = start(&game(), &Arc::default(), Some(id("a"))).unwrap();
    let mut studio = Studio::open().unwrap();
    let one = |id: &str, name: &str, more: Json| {
        let mut all = json!({"mod": id, "name": name, "version": "1.2.0", "from": "Ada",
            "about": "", "mod_problem": "", "on": true, "works": true, "own": false,
            "first": false, "last": false});
        let more = more.as_object().unwrap().clone();
        all.as_object_mut().unwrap().extend(more);
        all
    };
    let about = "Bütün gece sahnelerini yeniden boyar; yağmur sesi de ekler.";
    let about_long = "Oyunun sonundan sonra geçen yeni bir bölüm: iki yeni karakter, beş sahne ve \
        kendi müziği.";
    let with = values(json!({"mods": [
            one("a", "Gece paketi", json!({"first": true, "about": about})),
            one("b", "Ek bölüm", json!({"about": about_long, "from": "Oyunla geldi", "own": true})),
            one("c", "Eski mod", json!({"works": false, "on": false})),
            one("d", "Yeni son", json!({"last": true, "works": false,
                "mod_problem": "Şu mod da gerekli: ada.more ^2"}))],
        "has_mods": true, "fell": true, "mods_how": "Eklemek için dosyayı bırak.",
        "name": "Gece paketi", "from": "Ada", "key": "8a88e3dd7409f195", "lasting": true}));
    for name in ["mods", "mod_ask", "mod_remove", "warning"] {
        let screen = ready_screens().find(|(own, _)| *own == name).unwrap().1;
        let screen = Screen::from_json(screen.as_bytes()).unwrap();
        let (mut view, complaints, _) = preview(&play, &screen, &Data::new(), &with);
        assert!(complaints.is_empty(), "{complaints:?}");
        view.go(Way::Next);
        let picture = studio.png(&play, Some(&mut view), play.size()).unwrap();
        compare(&format!("own-{name}"), &picture);
    }
}

/// Somebody looks at any moment of two games in turn, and neither leaves anything in the other.
#[test]
fn any_moment_is_its_own() {
    let one = |radius: f32, tint: &str| {
        let place = json!({"position": [0, 0], "size": [1280, 720]});
        let sky = json!({"image": "asset:images/sky.png", "fit": "stretch", "tint": tint});
        let look = json!({"duration": 1, "effect": "dissolve",
            "vignette": {"intensity": 1, "radius": radius}});
        let objects = [
            sprite("a", "sky", place, sky),
            object("a", "change", &[("transition", look)]),
        ];
        let folder = game();
        folder.write("chapters/c/a.scene.json", scene("a", &objects, &[]).1);
        let play = start(&folder, &Arc::new(MemoryStorage::default()), None).unwrap();
        (folder, play)
    };
    let ((_a, near), (_b, far)) = (one(0.1, "#ff4040ff"), one(0.9, "#40ff40ff"));
    let mut studio = Studio::open().unwrap();
    let ms = std::time::Duration::from_millis;
    let mut at = |play, before, time| studio.at(play, before, ms(time), [320, 180]).unwrap().rgba;
    let (first, second) = (at(&near, None, 5000), at(&far, None, 5000));
    assert_ne!(first, second);
    assert_eq!(at(&near, None, 5000), first);
    // Both have only just begun, and one still comes out of the other.
    let begins = at(&far, Some(&near), 0);
    assert_ne!(begins, second);
    assert_ne!(begins, at(&far, None, 0));
    assert_eq!(at(&far, Some(&near), 1000), second);
    // A game that goes on meanwhile has its own shadows again.
    let live = |studio: &mut Studio| studio.moment(&near, ms(9000), [320, 180]).unwrap().rgba;
    studio.moment(&near, ms(0), [320, 180]).unwrap();
    let goes_on = live(&mut studio);
    assert_eq!(goes_on, first);
    studio.at(&far, None, ms(0), [320, 180]).unwrap();
    assert_eq!(live(&mut studio), goes_on);
}

/// A question that does not wait forever, in the usual boxes and in the ready screen.
#[test]
fn a_question_with_a_time_looks_as_it_did() {
    let folder = game();
    let path = folder.0.join("chapters/c/b.scene.json");
    let written = fs::read_to_string(&path).unwrap();
    let timed = written.replace("\"options\":", "\"seconds\":8,\"options\":");
    assert_ne!(timed, written);
    fs::write(&path, timed).unwrap();
    let mut studio = Studio::open().unwrap();
    let mut picture = || {
        let play = start(&folder, &Arc::default(), Some(id("b"))).unwrap();
        studio.png(&play, None, play.size()).unwrap()
    };
    compare("timed", &picture());
    let ready = include_str!("../screens/talk.screen.json");
    folder.write("ui/talk.screen.json", serde_json::from_str(ready).unwrap());
    compare("timed-screen", &picture());
}

/// Places in a scene that can be chosen: one always seen, one turned and locked, one hidden.
#[test]
fn places_to_choose_look_as_they_did() {
    let folder = game();
    let path = folder.0.join("chapters/c/b.scene.json");
    let mut written: Json = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let spot = |name: &str, place: Json, look: Json| {
        let mut data = json!({"text": name});
        let look = look.as_object().unwrap().clone();
        data.as_object_mut().unwrap().extend(look);
        object("b", name, &[("transform", place), ("hotspot", data)])
    };
    let spots = [
        spot(
            "The lighthouse",
            json!({"position": [270, 160], "size": [180, 300]}),
            json!({"show": "always"}),
        ),
        spot(
            "chest",
            json!({"position": [860, 330], "size": [200, 120], "rotation": 20}),
            json!({"when": "1 > 2", "if_false": "locked", "locked_hint": "It is shut.", "color": "#ffb020"}),
        ),
        spot(
            "A shell",
            json!({"position": [560, 480], "size": [90, 70], "scale": 0.8}),
            json!({"show": "never", "radius": 60}),
        ),
    ];
    written["objects"].as_array_mut().unwrap().extend(spots);
    folder.write("chapters/c/b.scene.json", written);
    let mut studio = Studio::open().unwrap();
    let mut picture = |all: bool| {
        let mut play = start(&folder, &Arc::default(), Some(id("b"))).unwrap();
        play.set("show_spots", Some(rowl_schema::Value::Bool(all)));
        studio.png(&play, None, play.size()).unwrap()
    };
    compare("spots", &picture(false));
    compare("spots-all", &picture(true));
}

#[test]
fn a_bag_looks_as_it_did() {
    let folder = game();
    let icon = "asset:images/face.png";
    let own = |name: &str, title: &str, text: &str, icon: Option<&str>| {
        json!({"id": id(name).to_string(), "key": name, "name": title, "text": text,
            "icon": icon})
    };
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [{"id": id("bag").to_string(),
            "name": "inventory", "type": "list<string>",
            "default": ["coin", "key", "note", "coin"]}]}),
    );
    folder.write(
        "extras/items.json",
        json!({"format": "rowl.items/1", "items": [
            own("key", "Paslı anahtar", "Halının altından çıktı. Eski bir kapıyı açıyor olmalı.",
                Some(icon)),
            own("note", "Yarım kalmış mektup", "", None),
            own("coin", "Altın", "Üzerinde bir kuş var.", Some(icon))]}),
    );
    let place = json!({"position": [900, 200], "size": [200, 300]});
    let door = json!({"text": "Kapı", "item": id("key").to_string(), "show": "always"});
    let parts = [object(
        "a",
        "door",
        &[("transform", place), ("hotspot", door)],
    )];
    let (path, room) = scene("a", &parts, &[]);
    folder.write(&path, room);
    let play = start(&folder, &Arc::default(), Some(id("a"))).unwrap();
    let mut studio = Studio::open().unwrap();
    let nothing = Data::new();
    for name in ["bag", "hud"] {
        let screen = ready_screens().find(|(own, _)| *own == name).unwrap().1;
        let screen = Screen::from_json(screen.as_bytes()).unwrap();
        let (mut view, complaints, _) = preview(&play, &screen, &nothing, &nothing);
        assert!(complaints.is_empty(), "{complaints:?}");
        let picture = studio.png(&play, Some(&mut view), play.size()).unwrap();
        compare(&format!("own-{name}"), &picture);
    }
}

#[test]
fn a_phone_looks_as_it_did() {
    let folder = game();
    let face = "asset:images/face.png";
    let person = |name: &str, color: &str| {
        json!({"format": "rowl.character/1", "id": id(name).to_string(), "name": name,
            "color": color})
    };
    folder.write("characters/ada.character.json", person("Ada", "#fda4af"));
    folder.write(
        "characters/deniz.character.json",
        person("Deniz", "#a5f3fc"),
    );
    let (ada, deniz) = (id("Ada").to_string(), id("Deniz").to_string());
    let chat = id("chat").to_string();
    folder.write(
        "extras/chats.json",
        json!({"format": "rowl.chats/1", "chats": [
            {"id": chat, "name": "Ada ve balık", "icon": face, "me": deniz}]}),
    );
    let says = |scene: &str, lines: &[(&str, &str, Option<&str>)]| {
        let lines = lines.iter().enumerate().map(|(at, (who, text, picture))| {
            let mut line = json!({"content_id": id(&format!("{scene}{at}")).to_string(),
                "text": text, "picture": picture});
            if !who.is_empty() {
                line["speaker_character"] = json!(who);
            }
            line
        });
        let lines: Vec<Json> = lines.collect();
        let data = json!({"chat": chat, "lines": lines});
        object(scene, "chat", &[("dialogue", data)])
    };
    let ask = json!({"prompt": "Ne yazacaksın?", "options": [
        {"id": id("yes").to_string(), "text": "Geliyorum, kapıyı aç.", "to": id("b").to_string()},
        {"id": id("no").to_string(), "text": "Bu gece olmaz.", "to": id("b").to_string()}]});
    let first = [
        says(
            "a",
            &[
                ("", "Bugün 21:43", None),
                (&ada, "Uyudun mu?", None),
                (
                    &ada,
                    "Şuna bak, limanda buldum. Bence bu balığın adı [b]Şefika[/b] olmalı.",
                    Some(face),
                ),
                (&deniz, "Bu bir balık mı?", None),
                (&ada, "", Some(face)),
            ],
        ),
        object("a", "ask", &[("choice", ask)]),
    ];
    let second = [says(
        "b",
        &[(&ada, "Açtım. Çabuk ol, su yükseliyor!", None)],
    )];
    for (path, room) in [scene("a", &first, &["b"]), scene("b", &second, &[])] {
        folder.write(&path, room);
    }
    let mut play = start(&folder, &Arc::default(), Some(id("a"))).unwrap();
    let mut studio = Studio::open().unwrap();
    for _ in 0..5 {
        play.advance();
        play.step(0.0);
    }
    let now = studio.png(&play, None, play.size()).unwrap();
    compare("phone-asks", &now);
    // The answer is there, what was written before too, and somebody writes.
    play.choose(0);
    play.step(0.0);
    let mut writes = |time| {
        let time = Duration::from_millis(time);
        studio.moment(&play, time, play.size()).unwrap().rgba
    };
    let writing = writes(0);
    assert!(
        writes(500) == writing,
        "nothing moves while somebody writes"
    );
    assert!(writes(3000) != writing, "the message never came");
    if let Some(folder) = std::env::var_os("ROWL_LOOK") {
        fs::write(Path::new(&folder).join("phone-writes.rgba"), writing).unwrap();
    }
    let now = studio.png(&play, None, play.size()).unwrap();
    compare("phone-wrote", &now);
}
