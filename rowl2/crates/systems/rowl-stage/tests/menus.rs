//! From the title into the story, out of it and back, with the engine's own screens and others.
#![deny(unsafe_code)]

mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{Folder, id, line, object, project, scene};
use rowl_audio::Silence;
use rowl_game::Files;
use rowl_platform::{MemoryStorage, RelPath, Storage};
use rowl_schema::Value;
use rowl_stage::{Menus, Play, Setup, Wish};
use rowl_text::{Look, Markup, Typesetter};
use rowl_ui::{Kind, Way};
use serde_json::{Value as Json, json};

fn game(more: Json) -> Folder {
    let folder = project(
        "menus",
        vec![
            scene("a", &[line("a")], &["b"]),
            scene("b", &[line("b")], &[]),
        ],
    );
    let mut info = json!({"format": "rowl.project/1", "id": id("game").to_string(),
        "name": "Two words", "version": "1", "start_scene": id("a").to_string(),
        "resolution": [1280, 720], "revision": 0});
    let more = more.as_object().unwrap().clone();
    info.as_object_mut().unwrap().extend(more);
    folder.write("project.rowl.json", info);
    folder
}

fn open(folder: &Folder, saves: &Arc<MemoryStorage>) -> Play {
    open_for(folder, saves, &[])
}

/// On a device that is set to these languages.
fn open_for(folder: &Folder, saves: &Arc<MemoryStorage>, languages: &[&str]) -> Play {
    Play::open(Setup {
        languages: languages
            .iter()
            .map(|&language| language.to_owned())
            .collect(),
        files: Files::open(&folder.0).unwrap().with_own_mods().unwrap(),
        saves: Arc::clone(saves) as Arc<dyn Storage>,
        store: None,
        mods: None,
        device: id("device"),
        scene: None,
        speaker: Box::new(|_| Box::new(Silence)),
    })
    .unwrap()
}

/// Presses the button that does this with this value.
fn press_with(menus: &mut Menus, play: &mut Play, name: &str, with: (&str, Value)) -> Option<Wish> {
    for _ in 0..60 {
        menus.go(Way::Next);
        let action = menus.view().unwrap().choose().unwrap();
        if action.name == name && action.with.get(with.0) == Some(&with.1) {
            return menus.press(play);
        }
    }
    panic!("no button does {name} {with:?}");
}

/// What the window does.
fn write_slot(menus: &mut Menus, play: &mut Play, wish: Option<Wish>) {
    let Some(Wish::Save(slot)) = wish else {
        panic!("{wish:?}");
    };
    let done = play.save_now(&slot, Some(b"png"));
    menus.saved(play, done);
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

/// What the buttons do that can be used, in their order.
fn buttons(menus: &mut Menus) -> Vec<String> {
    let mut found = Vec::new();
    loop {
        menus.go(Way::Next);
        let Some(action) = menus.view().and_then(|view| view.choose()) else {
            return found;
        };
        let name = match action.with.get("screen") {
            Some(Value::Text(screen)) => format!("{} {screen}", action.name),
            _ => action.name.clone(),
        };
        if found.contains(&name) {
            return found;
        }
        found.push(name);
    }
}

fn press(menus: &mut Menus, play: &mut Play, name: &str) -> Option<Wish> {
    for _ in 0..20 {
        menus.go(Way::Next);
        let action = menus.view().unwrap().choose().unwrap();
        if action.name == name {
            return menus.press(play);
        }
    }
    panic!("no button does {name}");
}

fn where_it_is(play: &Play) -> Option<String> {
    let scene = play.story()?.scene()?;
    Some(scene.doc().title.clone())
}

#[test]
fn from_the_title_into_the_story_and_back() {
    let folder = game(json!({}));
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    assert_eq!((menus.name(), play.playing()), (Some("title"), false));
    // Nothing to go on with, and nothing behind the title.
    assert_eq!(
        buttons(&mut menus),
        ["start", "open preferences", "open quit"]
    );
    menus.close(&mut play);
    assert_eq!(menus.name(), Some("title"));

    assert_eq!(press(&mut menus, &mut play, "start"), None);
    assert_eq!(
        (menus.name(), where_it_is(&play).as_deref()),
        (None, Some("a"))
    );
    play.advance();
    play.step(0.0);
    assert_eq!(where_it_is(&play).as_deref(), Some("b"));

    assert!(menus.show(&play, "pause"));
    assert_eq!(
        buttons(&mut menus),
        [
            "close",
            "back",
            "open history",
            "open saves",
            "open preferences",
            "open leave",
            "open quit"
        ]
    );
    press_with(&mut menus, &mut play, "open", ("screen", text("leave")));
    assert_eq!(menus.name(), Some("leave"));
    assert_eq!(press(&mut menus, &mut play, "close"), None);
    assert_eq!(menus.name(), Some("pause"));
    assert_eq!(press(&mut menus, &mut play, "back"), None);
    assert_eq!(
        (menus.name(), where_it_is(&play).as_deref()),
        (None, Some("a"))
    );

    menus.show(&play, "leave");
    assert_eq!(press(&mut menus, &mut play, "title"), Some(Wish::Title));
    menus.show(&play, "quit");
    assert_eq!(press(&mut menus, &mut play, "quit"), Some(Wish::Quit));
}

#[test]
fn who_leaves_goes_on_there() {
    let folder = game(json!({}));
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    // There is no place to keep before the story has begun.
    play.save_for_later(None);
    assert_eq!(play.saves().len(), 0);
    play.begin(None);
    play.save("1");
    play.step(0.0);
    play.advance();
    play.step(0.0);
    play.save_for_later(None);
    drop(play);

    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    assert_eq!(
        buttons(&mut menus),
        [
            "continue",
            "start",
            "open saves",
            "open preferences",
            "open quit"
        ]
    );
    press(&mut menus, &mut play, "continue");
    assert_eq!(
        (menus.name(), where_it_is(&play).as_deref()),
        (None, Some("b"))
    );
}

fn write(saves: &MemoryStorage, slot: &str, change: impl FnOnce(&mut Json)) {
    let name = RelPath::new(&format!("save-{slot}.json")).unwrap();
    let from = RelPath::new("save-1.json").unwrap();
    let mut json: Json = serde_json::from_slice(&saves.read(&from, 1 << 20).unwrap()).unwrap();
    change(&mut json);
    saves.write(&name, json.to_string().as_bytes()).unwrap();
}

#[test]
fn a_bad_save_is_passed_over() {
    let folder = game(json!({}));
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    play.begin(None);
    play.save("1");
    play.step(0.0);
    let time = |time: &'static str| move |save: &mut Json| save["saved_at"] = json!(time);
    write(&saves, "2", time("2099-01-01T00:00:00Z"));
    write(&saves, "3", time("2001-01-01T00:00:00Z"));
    // The newest one is of another game.
    write(&saves, "4", |save| {
        save["saved_at"] = json!("2100-01-01T00:00:00Z");
        save["game_id"] = json!(id("other").to_string());
    });
    saves
        .write(&RelPath::new("save-5.json").unwrap(), b"{")
        .unwrap();
    let slots = play.saves();
    let names: Vec<_> = slots.iter().map(|slot| &*slot.name).collect();
    assert_eq!(names[..3], ["2", "1", "3"]);
    assert_eq!(slots.iter().filter(|slot| slot.content.is_err()).count(), 2);
    assert!(play.resume_newest());
    assert!(!play.resume("4") && !play.resume("5") && !play.resume("nothing"));
    assert_eq!(where_it_is(&play).as_deref(), Some("a"));

    // With only bad ones the title stays.
    for slot in ["1", "2", "3"] {
        saves
            .remove(&RelPath::new(&format!("save-{slot}.json")).unwrap())
            .unwrap();
    }
    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    assert_eq!(
        buttons(&mut menus),
        ["start", "open saves", "open preferences", "open quit"]
    );
    assert!(!play.resume_newest() && !play.playing());
}

fn own(name: &str, actions: &[(&str, Json)]) -> Json {
    let buttons = actions.iter().map(|(action, with)| {
        json!({"id": id(&format!("{name}/{action}")).to_string(), "type": "button", "do": action,
            "text": "x", "with": with})
    });
    json!({"format": "rowl.screen/1", "id": id(name).to_string(), "name": name, "root":
        {"id": id(&format!("{name}/root")).to_string(), "type": "box",
            "children": buttons.collect::<Vec<_>>()}})
}

#[test]
fn an_author_decides_about_every_screen() {
    let saves = Arc::new(MemoryStorage::default());
    // No title at all: the story begins at once.
    let folder = game(json!({"screens": {"title": null}}));
    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    assert_eq!((menus.name(), play.playing()), (None, true));
    assert!(!menus.show(&play, "nothing"));
    assert!(menus.show(&play, "pause"));
    assert_eq!(
        buttons(&mut menus),
        [
            "close",
            "back",
            "open history",
            "open saves",
            "open preferences",
            "open quit"
        ]
    );

    // One of that name is found by itself, one of another name when the project says so.
    let folder = game(json!({"screens": {"title": id("Welcome").to_string()}}));
    folder.write(
        "ui/a.screen.json",
        own(
            "Welcome",
            &[
                ("open", json!({"screen": "gallery"})),
                ("set", json!({"name": "text_speed", "value": 2})),
                ("load", json!({"slot": "7"})),
                ("dance", json!({})),
                ("auto", json!({})),
                ("skip", json!({})),
            ],
        ),
    );
    folder.write("ui/b.screen.json", own("gallery", &[("close", json!({}))]));
    folder.write("ui/c.screen.json", own("pause", &[("quit", json!({}))]));
    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    press(&mut menus, &mut play, "open");
    assert_eq!(menus.name(), Some("gallery"));
    assert_eq!(buttons(&mut menus), ["close"]);
    press(&mut menus, &mut play, "close");
    press(&mut menus, &mut play, "set");
    assert_eq!(play.setting("text_speed"), Some(&Value::Int(2)));
    // What fails or means nothing leaves everything as it is.
    for name in ["load", "dance", "auto", "skip"] {
        assert_eq!(press(&mut menus, &mut play, name), None);
        assert_eq!((menus.name(), play.playing()), (Some("title"), false));
    }
    assert!(menus.show(&play, "pause"));
    assert_eq!(buttons(&mut menus), ["quit"]);
    menus.close(&mut play);
    play.begin(None);
    assert_eq!(press(&mut menus, &mut play, "auto"), Some(Wish::Auto));
    menus.show(&play, "title");
    assert_eq!(press(&mut menus, &mut play, "skip"), Some(Wish::Skip));

    // Screens that open each other without end come to one.
    for _ in 0..100 {
        menus.show(&play, "gallery");
    }
    play.begin(None);
    let mut count = 0;
    while menus.name().is_some() {
        menus.close(&mut play);
        count += 1;
    }
    assert_eq!(count, 16);
}

#[test]
fn a_game_without_a_beginning_does_not_open() {
    let folder = game(json!({"start_scene": null}));
    folder.write(
        "chapters/c/chapter.json",
        json!({"format": "rowl.chapter/1",
        "id": id("chapter").to_string(), "title": "c", "start_scene": null, "order": 0}),
    );
    let opened = Play::open(Setup {
        languages: Vec::new(),
        files: Files::open(&folder.0).unwrap().with_own_mods().unwrap(),
        saves: Arc::new(MemoryStorage::default()),
        store: None,
        mods: None,
        device: id("device"),
        scene: None,
        speaker: Box::new(|_| Box::new(Silence)),
    });
    assert!(opened.is_err());
}

#[test]
fn slots_are_written_read_and_emptied() {
    let folder = game(json!({}));
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    press(&mut menus, &mut play, "start");
    let slot = |number| ("slot", text(number));
    let to_save = |menus: &mut Menus, play: &mut Play| {
        menus.show(play, "pause");
        press_with(menus, play, "open", ("mode", text("save")));
        assert_eq!(menus.name(), Some("saves"));
    };
    let pictures = |menus: &mut Menus| {
        let images = menus.view().unwrap().images();
        images
            .iter()
            .filter(|name| name.starts_with("save:"))
            .count()
    };

    // An empty one is written at once, and the screen stays.
    to_save(&mut menus, &mut play);
    let wish = press_with(&mut menus, &mut play, "save", slot("2"));
    write_slot(&mut menus, &mut play, wish);
    assert_eq!(menus.name(), Some("saves"));
    assert_eq!(pictures(&mut menus), 1);
    // Slots of another page.
    press_with(&mut menus, &mut play, "turn", ("by", Value::Int(1)));
    let wish = press_with(&mut menus, &mut play, "save", slot("9"));
    write_slot(&mut menus, &mut play, wish);
    press_with(&mut menus, &mut play, "turn", ("by", Value::Int(-1)));
    let names = |play: &Play| {
        let mut names: Vec<_> = play.saves().into_iter().map(|slot| slot.name).collect();
        names.sort();
        names
    };
    assert_eq!(names(&play), ["2", "9"]);

    // One that is taken only after a question.
    let id_of = |play: &Play| {
        let slots = play.saves();
        let slot = slots.iter().find(|slot| slot.name == "2").unwrap();
        slot.content.as_ref().unwrap().save_id
    };
    let first = id_of(&play);
    assert_eq!(press_with(&mut menus, &mut play, "save", slot("2")), None);
    assert_eq!(menus.name(), Some("overwrite"));
    press(&mut menus, &mut play, "close");
    assert_eq!((menus.name(), id_of(&play)), (Some("saves"), first));
    press_with(&mut menus, &mut play, "save", slot("2"));
    let wish = press(&mut menus, &mut play, "save");
    write_slot(&mut menus, &mut play, wish);
    assert_eq!(menus.name(), Some("saves"));
    assert_ne!(id_of(&play), first);
    assert!(play.images()(&format!("save:{first}")).is_err());
    assert_eq!(
        play.images()(&format!("save:{}", id_of(&play))).unwrap(),
        b"png"
    );

    // Thrown away, also only after a question.
    press_with(&mut menus, &mut play, "open", slot("2"));
    assert_eq!(menus.name(), Some("delete"));
    press(&mut menus, &mut play, "delete");
    assert_eq!(menus.name(), Some("saves"));
    assert_eq!(pictures(&mut menus), 0);
    assert_eq!(names(&play), ["9"]);

    // From the title into a slot of the second page.
    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    press_with(&mut menus, &mut play, "open", ("mode", text("load")));
    press(&mut menus, &mut play, "turn");
    press_with(&mut menus, &mut play, "load", slot("9"));
    assert_eq!((menus.name(), play.playing()), (None, true));
}

#[test]
fn a_bad_slot_is_seen_and_harms_nobody() {
    let folder = game(json!({}));
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    play.begin(None);
    play.save_now("1", None);
    let path = |slot: &str| RelPath::new(&format!("save-{slot}.json")).unwrap();
    saves.write(&path("2"), b"{").unwrap();
    write(&saves, "3", |save| save["format"] = json!("rowl.save/99"));
    let mut menus = Menus::default();
    let loads = |menus: &mut Menus| {
        let mut slots = Vec::new();
        for _ in 0..30 {
            menus.go(Way::Next);
            let action = menus.view().unwrap().choose().unwrap();
            if action.name == "load" && !slots.contains(&action.with["slot"]) {
                slots.push(action.with["slot"].clone());
            }
        }
        slots
    };
    // Again and again: looking at it does not move it.
    for _ in 0..2 {
        menus.show(&play, "saves");
        assert_eq!(loads(&mut menus), [text("1")]);
        assert_eq!(play.saves().len(), 3);
    }
    // A damaged one is kept aside when it is written over; one of a newer version stays.
    menus.show(&play, "overwrite");
    assert!(play.save_now("2", None) && !play.save_now("3", None));
    menus.saved(&mut play, false);
    assert_eq!(menus.name(), Some("overwrite"));
    assert!(
        saves
            .read(&RelPath::new("save-2.json.broken-1").unwrap(), 9)
            .is_ok()
    );

    // It went bad while the screen was open.
    let mut menus = Menus::default();
    menus.show(&play, "saves");
    saves.write(&path("1"), b"{").unwrap();
    press_with(&mut menus, &mut play, "load", ("slot", text("1")));
    assert_eq!(menus.name(), Some("saves"));
    assert_eq!(loads(&mut menus), [text("2")]);
}

#[test]
fn a_screen_keeps_values_of_its_own() {
    let folder = game(json!({}));
    let mut screen = own(
        "tabs",
        &[
            ("change", json!({"name": "tab", "value": "sound"})),
            ("turn", json!({"by": 5})),
        ],
    );
    screen["values"] = json!({"tab": "text", "pages": 3});
    screen["root"]["children"][0]["enabled"] = json!("tab == \"text\"");
    screen["root"]["children"][1]["enabled"] = json!("page < pages");
    folder.write("ui/tabs.screen.json", screen);
    let mut play = open(&folder, &Arc::default());
    let mut menus = Menus::default();
    menus.show(&play, "tabs");
    assert_eq!(buttons(&mut menus), ["change", "turn"]);
    press(&mut menus, &mut play, "change");
    assert_eq!(buttons(&mut menus), ["turn"]);
    // Never past the last page.
    press(&mut menus, &mut play, "turn");
    assert!(buttons(&mut menus).is_empty());
}

/// Goes to the slider or check of a setting.
fn go_to(menus: &mut Menus, setting: &str) {
    for _ in 0..40 {
        menus.go(Way::Next);
        let action = menus.view().unwrap().choose().unwrap();
        if action.with.get("name") == Some(&text(setting)) {
            return;
        }
    }
    panic!("nothing changes {setting}");
}

#[test]
fn every_setting_can_be_changed() {
    let folder = game(json!({}));
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    press_with(
        &mut menus,
        &mut play,
        "open",
        ("screen", text("preferences")),
    );
    for name in ["text_at_once", "skip_unread"] {
        go_to(&mut menus, name);
        assert!(!menus.slide(&mut play, Way::Right));
        menus.press(&mut play);
        assert_eq!(play.setting(name), Some(&Value::Bool(true)));
        // The same button turns it off again.
        menus.press(&mut play);
        assert_eq!(play.setting(name), Some(&Value::Bool(false)));
        menus.press(&mut play);
    }
    let sliders = [
        ("text_speed", 1.25),
        ("auto_wait", 1.25),
        ("volume", 0.95),
        ("volume_music", 0.95),
        ("volume_sound", 0.95),
        ("volume_voice", 0.95),
        ("volume_ambience", 0.95),
        ("volume_ui", 0.95),
    ];
    for (name, value) in sliders {
        go_to(&mut menus, name);
        let way = if value > 1.0 { Way::Right } else { Way::Left };
        assert!(!menus.slide(&mut play, Way::Down) && menus.slide(&mut play, way));
        assert_eq!(play.setting(name), Some(&Value::Float(value)));
    }
    let settings = play.settings();
    assert_eq!((settings.text_speed, settings.auto_wait), (1.25, 1.25));
    assert!(settings.text_at_once && settings.skip_unread);
    // They are there for the next game.
    play.set("own", Some(Value::Int(3)));
    play.flush();
    let mut play = open(&folder, &saves);
    assert_eq!(play.settings(), settings);
    // All of the engine's own are as usual again; what the game keeps there stays.
    let mut menus = Menus::at_title(&mut play);
    menus.show(&play, "preferences");
    press(&mut menus, &mut play, "reset");
    assert_eq!(play.settings(), rowl_stage::Settings::default());
    assert_eq!(play.setting("volume"), None);
    assert_eq!(play.setting("own"), Some(&Value::Int(3)));
    assert_eq!(
        press(&mut menus, &mut play, "fullscreen"),
        Some(Wish::Fullscreen)
    );
}

/// A story whose only scene says so many lines.
fn talkative(test: &str, count: usize) -> Folder {
    let lines: Vec<Json> = (0..count)
        .map(|at| json!({"content_id": id(&format!("line/{at}")), "text": format!("<b>Line</b> {at}")}))
        .collect();
    let said = json!({"speaker": "Ada", "lines": lines});
    project(
        test,
        vec![scene(
            "a",
            &[object("a", "dialogue", &[("dialogue", said)])],
            &[],
        )],
    )
}

/// The first and the last text of the list that is seen, and how many texts there are.
fn told(menus: &mut Menus, play: &Play) -> (Option<String>, Option<String>, usize) {
    let view = menus.view().unwrap();
    view.lay_out(play.size().map(|side| side as f32), |_| None);
    let texts = view.texts();
    let lines: Vec<&String> = texts
        .iter()
        .filter(|text| text.starts_with("Line"))
        .collect();
    let count = lines.len();
    (
        lines.first().map(|it| (*it).clone()),
        lines.last().map(|it| (*it).clone()),
        count,
    )
}

#[test]
fn the_history_tells_what_was_said() {
    let folder = talkative("history", 300);
    let mut play = open(&folder, &Arc::new(MemoryStorage::default()));
    let mut menus = Menus::default();
    // Before the story there is nothing to tell, but a way back.
    menus.show(&play, "history");
    assert_eq!(told(&mut menus, &play).2, 0);
    assert_eq!(buttons(&mut menus), ["close"]);
    play.begin(None);
    let mut menus = Menus::default();
    let line = |at: usize| Some(format!("Line {at}"));
    menus.show(&play, "history");
    assert_eq!(told(&mut menus, &play), (line(0), line(0), 1));
    for _ in 0..250 {
        play.advance();
        play.step(0.0);
    }
    // The newest ones, as many as the screen asks for, and without their tags.
    menus.show(&play, "history");
    assert_eq!(told(&mut menus, &play), (line(51), line(250), 200));
    // Whoever goes back has not heard them yet.
    for _ in 0..3 {
        play.back();
        play.step(0.0);
    }
    menus.show(&play, "history");
    assert_eq!(told(&mut menus, &play), (line(48), line(247), 200));
}

#[test]
fn the_history_scrolls() {
    let folder = talkative("scroll", 60);
    let mut play = open(&folder, &Arc::new(MemoryStorage::default()));
    play.begin(None);
    for _ in 0..59 {
        play.advance();
        play.step(0.0);
    }
    let mut menus = Menus::default();
    menus.show(&play, "history");
    told(&mut menus, &play);
    let view = menus.view().unwrap();
    // Draws for a while, and tells how far it is scrolled.
    let mut time = Duration::ZERO;
    let mut look = |view: &mut rowl_stage::ScreenView| {
        for _ in 0..200 {
            time += Duration::from_millis(16);
            view.draw(time, 1.0, |_| None, &mut Vec::new());
        }
        assert!(!view.moves());
        view.scrolled().unwrap()
    };
    let end = look(view);
    assert!(end > 500.0);
    // There is no button in the list, so a key scrolls until the list ends.
    view.go(Way::Up);
    assert!(view.moves() && view.choose().is_none());
    let up = look(view);
    assert!(up < end - 50.0);
    view.go(Way::Down);
    assert_eq!((look(view), view.choose()), (end, None));
    view.go(Way::Down);
    assert_eq!(view.choose().unwrap().name, "close");
    // Two lines of the wheel at once go as far as one after the other.
    let on = [600.0, 300.0];
    view.wheel(on, 2.0);
    let two = look(view);
    view.wheel(on, -2.0);
    assert!((look(view) - end).abs() < 0.1);
    view.wheel(on, 1.0);
    view.wheel(on, 1.0);
    assert!((look(view) - two).abs() < 0.1);
    view.wheel(on, f32::NAN);
    assert!(!view.moves());
    // Not over the list.
    view.wheel([600.0, 10.0], 1.0);
    assert!((look(view) - two).abs() < 0.1);
    view.leap(f32::NEG_INFINITY);
    assert_eq!(look(view), 0.0);
    // A finger takes the content along, and it goes on for a while.
    assert!(!view.grab([600.0, 10.0]));
    assert!(view.grab(on));
    view.drag([600.0, 200.0]);
    let held = look(view);
    assert!((held - 150.0).abs() < 0.1, "{held}");
    view.drop(-400.0);
    assert!((look(view) - 300.0).abs() < 1.0);
    // The bar goes the other way, and farther.
    view.leap(f32::NEG_INFINITY);
    assert!(view.grab([1280.0 * 0.91 - 4.0, 200.0]));
    view.drag([1160.0, 250.0]);
    view.drop(0.0);
    assert!(look(view) > 150.0);
}

/// Prints how long a full history takes; `cargo test --release -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn how_long_a_history_takes() {
    let folder = talkative("time", 200);
    let mut play = open(&folder, &Arc::new(MemoryStorage::default()));
    play.begin(None);
    for _ in 0..199 {
        play.advance();
        play.step(0.0);
    }
    let mut menus = Menus::default();
    let began = Instant::now();
    menus.show(&play, "history");
    let shown = began.elapsed();
    told(&mut menus, &play);
    let laid_out = began.elapsed() - shown;
    let began = Instant::now();
    menus
        .view()
        .unwrap()
        .draw(Duration::ZERO, 1.0, |_| None, &mut Vec::new());
    println!(
        "filled {shown:?}, laid out {laid_out:?}, drawn {:?}",
        began.elapsed()
    );
}

/// A game in Turkish with some of it in German, and a screen of its own.
fn translated() -> Folder {
    let folder = game(json!({"languages": ["tr", "de"]}));
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [
            {"id": id("coins").to_string(), "name": "coins", "type": "int", "default": 1}]}),
    );
    let margot = id("Margot").to_string();
    folder.write(
        "characters/m.character.json",
        json!({"format": "rowl.character/1", "id": margot, "name": "Kaptan"}),
    );
    let says = json!({"speaker_character": margot, "lines": [
        {"content_id": id("one").to_string(), "text": "{ $coins -> [0] Param yok *[other] {$coins} liram var }"},
        {"content_id": id("two").to_string(), "text": "İki", "speaker": "Ada"},
    ]});
    let options = json!({"prompt": "Nereye?", "prompt_content_id": id("where").to_string(), "options": [
        {"content_id": id("left").to_string(), "text": "Sola", "target": id("b").to_string()},
        {"content_id": id("right").to_string(), "text": "Sağa", "target": id("b").to_string()},
    ]});
    let talk = common::object("a", "talk", &[("dialogue", says)]);
    let asks = common::object("a", "asks", &[("choice", options)]);
    let (path, scene) = scene("a", &[talk, asks], &["b"]);
    folder.write(&path, scene);
    let screen = json!({"format": "rowl.screen/1", "id": id("mine").to_string(), "name": "mine",
        "root": {"id": id("mine/root").to_string(), "type": "box", "children": [
            {"id": id("mine/text").to_string(), "type": "text", "text": "Merhaba"},
            {"id": id("mine/word").to_string(), "type": "text", "text": "{word_mine} {word_close}"}]}});
    folder.write("ui/mine.screen.json", screen);
    let entry = |name: &str, text: &str| (id(name).to_string(), json!({"text": text}));
    let entries: serde_json::Map<String, Json> = [
        entry(
            "one",
            "{ $coins -> [one] Eine Münze *[other] Münzen: {$coins} }",
        ),
        entry("Margot", "Kapitän"),
        entry("where", "Wohin?"),
        entry("right", "Rechts"),
        entry("mine/text", "Hallo"),
        entry("game", "Zwei Wörter"),
        entry("a", "Anfang"),
    ]
    .into_iter()
    .collect();
    folder.write(
        "locales/de.json",
        json!({"format": "rowl.locale/1", "locale": "de", "entries": entries,
            "words": {"close": "Zu", "mine": "Meins", "language": "Sprache"}}),
    );
    for (path, bytes) in [
        ("assets/images/sign.png", "dur"),
        ("assets/images/tree.png", "agac"),
        ("assets/locales/de/images/sign.png", "halt"),
    ] {
        let path = folder.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    folder.write(
        "locales/tr.json",
        json!({"format": "rowl.locale/1", "locale": "tr", "entries": {}, "words": {"mine": "Benim"}}),
    );
    folder
}

fn shown(menus: &mut Menus, play: &Play, name: &str) -> Vec<String> {
    assert!(menus.show(play, name));
    menus.view().unwrap().texts()
}

#[test]
fn a_player_chooses_the_language() {
    let folder = translated();
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    let mut menus = Menus::default();
    assert_eq!(
        (play.catalog().language(), play.title()),
        ("tr", "Two words")
    );
    assert_eq!(shown(&mut menus, &play, "mine"), ["Merhaba", "Benim Kapat"]);
    assert!(shown(&mut menus, &play, "preferences").contains(&"Dil: Türkçe".to_owned()));
    let open_language = ("screen", text("language"));
    press_with(&mut menus, &mut play, "open", open_language.clone());
    let texts = menus.view().unwrap().texts();
    assert_eq!(texts, ["Dil", "Türkçe", "●", "Deutsch", "Kapat"]);

    // Everything that is open changes at once, and the button stays chosen.
    press_with(&mut menus, &mut play, "set", ("value", text("de")));
    let texts = menus.view().unwrap().texts();
    assert_eq!(texts, ["Sprache", "Türkçe", "Deutsch", "●", "Zu"]);
    let chosen = menus.view().unwrap().choose().unwrap();
    assert_eq!(chosen.with.get("value"), Some(&text("de")));
    assert_eq!(
        (play.catalog().language(), play.title()),
        ("de", "Zwei Wörter")
    );
    menus.close(&mut play);
    menus.close(&mut play);
    assert_eq!(menus.view().unwrap().texts(), ["Hallo", "Meins Zu"]);
    let signs = ["asset:images/sign.png", "asset:images/tree.png"].map(play.images());
    assert_eq!(signs, [Ok(b"halt".to_vec()), Ok(b"agac".to_vec())]);
    let before = open(&folder, &Arc::default());
    let sign = before.images()("asset:images/sign.png");
    assert_eq!(sign, Ok(b"dur".to_vec()));
    // `Defaults` is not about the language.
    menus.show(&play, "preferences");
    press(&mut menus, &mut play, "reset");
    assert_eq!(play.catalog().language(), "de");

    // It is kept, whatever the device says.
    play.flush();
    let play = open_for(&folder, &saves, &["tr"]);
    assert_eq!(play.catalog().language(), "de");
    let device = open_for(&folder, &Arc::default(), &["fr_FR", "de_AT.UTF-8", "tr"]);
    assert_eq!(device.catalog().language(), "de");
}

#[test]
fn the_story_is_told_in_the_language() {
    let folder = translated();
    // A screen of the author tells what there is to see.
    let part = |name: &str, more: Json| {
        let mut part = json!({"id": id(name).to_string(), "type": "text"});
        part.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        part
    };
    let children = [
        part("t1", json!({"text": "{speaker}"})),
        part("t2", json!({"text": "{text}"})),
        part("t3", json!({"text": "{text}", "each": "options"})),
        part(
            "t4",
            json!({"text": "{ $has_line -> [true] line *[other] none }"}),
        ),
        part(
            "t5",
            json!({"text": "{speaker}/{text}/{scene}", "each": "history"}),
        ),
    ];
    folder.write(
        "ui/history.screen.json",
        json!({"format": "rowl.screen/1", "id": id("h").to_string(), "name": "history",
            "values": {"history_length": 9},
            "root": {"id": id("h/root").to_string(), "type": "box", "children": children}}),
    );
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open_for(&folder, &saves, &["de"]);
    play.begin(None);
    let mut menus = Menus::default();
    let history = |menus: &mut Menus, play: &Play| shown(menus, play, "history").pop().unwrap();
    assert_eq!(history(&mut menus, &play), "Kapitän/Eine Münze/Anfang");
    play.set("language", Some(text("tr")));
    assert_eq!(history(&mut menus, &play), "Kaptan/1 liram var/a");
    play.set("language", Some(text("de")));
    play.advance();
    play.step(0.0);
    // Not translated.
    assert_eq!(history(&mut menus, &play), "Ada/İki/Anfang");
    play.set("language", None);
    assert_eq!(play.catalog().language(), "de");
}

#[test]
fn a_game_that_stopped_has_a_report_to_show() {
    let folder = translated();
    let mut play = open(&folder, &Arc::new(MemoryStorage::default()));
    let mut menus = Menus::at_title(&mut play);
    assert!(menus.show(&play, "stopped"));
    assert_eq!(buttons(&mut menus), ["report", "close"]);
    assert_eq!(press(&mut menus, &mut play, "report"), Some(Wish::Report));
    // It can be shown again until the player goes on.
    assert_eq!(menus.name(), Some("stopped"));
    press(&mut menus, &mut play, "close");
    assert_eq!(menus.name(), Some("title"));
}

const SCREENS: [&str; 11] = [
    "title",
    "pause",
    "history",
    "language",
    "quit",
    "leave",
    "saves",
    "preferences",
    "overwrite",
    "delete",
    "stopped",
];

/// Every screen of the engine, for a player who reads large letters or none.
#[test]
fn every_screen_can_be_read_by_everybody() {
    let folder = translated();
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    play.begin(None);
    for slot in ["1", "2", "auto"] {
        assert!(play.save_now(slot, None));
    }
    let picture = |_: &str| None;
    let mut crowded = Vec::new();
    for scale in [1.0, 1.5, 2.0, 0.75] {
        play.set("text_scale", Some(Value::Float(scale)));
        for language in ["tr", "de"] {
            play.set("language", Some(text(language)));
            for size in [[1920.0, 1080.0], [1280.0, 720.0], [1080.0, 1920.0]] {
                for name in SCREENS {
                    let mut menus = Menus::default();
                    assert!(menus.show(&play, name), "{name}");
                    let view = menus.view().unwrap();
                    view.lay_out(size, picture);
                    let at = format!("{name} {scale} {language} {size:?}");
                    let texts = view.crowded().into_iter();
                    crowded.extend(texts.map(|text| format!("{at}: {text}")));
                    let parts = view.parts();
                    assert!(!parts.is_empty());
                    for part in parts {
                        assert!(!part.name.is_empty(), "{at}: {part:?}");
                        assert!(!part.name.contains(['{', '}']), "{at}: {part:?}");
                    }
                }
            }
        }
    }
    assert!(crowded.is_empty(), "{crowded:#?}");
}

#[test]
fn parts_tell_what_they_are() {
    let folder = translated();
    let mut play = open(&folder, &Arc::default());
    let mut menus = Menus::default();
    play.set("text_scale", Some(Value::Float(2.0)));
    menus.show(&play, "preferences");
    let parts = |menus: &mut Menus| menus.view().unwrap().parts();
    let named = |parts: &[rowl_stage::ScreenPart], name: &str, kind: Kind| {
        let mut parts = parts.iter();
        let found = parts.find(|part| part.name == name && part.kind == kind);
        found.unwrap_or_else(|| panic!("{name}")).clone()
    };
    let all = parts(&mut menus);
    assert_eq!(
        named(&all, "Yazı boyu", Kind::Slider).value,
        Some(Value::Float(1.0))
    );
    let check = named(&all, "Yüksek karşıtlık", Kind::Check);
    assert_eq!(
        (check.value, check.enabled),
        (Some(Value::Bool(false)), true)
    );
    assert_eq!(named(&all, "Kapat", Kind::Button).value, None);
    named(&all, "Metin", Kind::Text);
    press_with(
        &mut menus,
        &mut play,
        "set",
        ("name", text("high_contrast")),
    );
    let check = named(&parts(&mut menus), "Yüksek karşıtlık", Kind::Check);
    assert_eq!((check.value, check.chosen), (Some(Value::Bool(true)), true));
    assert!(play.settings().high_contrast);
}

/// How much brighter one color is than another, as the web guidelines count it.
fn contrast(one: [f32; 4], other: [f32; 4]) -> f32 {
    let light = |[r, g, b, _]: [f32; 4]| {
        let [r, g, b] = [r, g, b].map(|part| match part <= 0.040_45 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (one, other) = (light(one), light(other));
    one.max(other) / one.min(other)
}

#[test]
fn high_contrast_can_be_read() {
    let folder = translated();
    let mut play = open(&folder, &Arc::default());
    play.set("high_contrast", Some(Value::Bool(true)));
    let mut menus = Menus::default();
    for name in SCREENS {
        assert!(menus.show(&play, name));
        menus.go(Way::Next);
        let view = menus.view().unwrap();
        view.lay_out([1920.0, 1080.0], |_| None);
        let mut quads = Vec::new();
        view.draw(Duration::ZERO, 1.0, |_| None, &mut quads);
        // Letters have a texture, and what is behind them was drawn before.
        for (at, letter) in quads
            .iter()
            .enumerate()
            .filter(|(_, quad)| quad.texture.is_some())
        {
            let middle = [
                letter.rect.x + letter.rect.w / 2.0,
                letter.rect.y + letter.rect.h / 2.0,
            ];
            let behind = quads[..at].iter().rev().find(|quad| {
                let rect = quad.rect;
                quad.texture.is_none()
                    && quad.ring == 0.0
                    && (rect.x..=rect.x + rect.w).contains(&middle[0])
                    && (rect.y..=rect.y + rect.h).contains(&middle[1])
            });
            let behind = behind.unwrap_or_else(|| panic!("{name}: nothing behind {letter:?}"));
            assert_eq!(behind.color[3], 1.0, "{name}: {behind:?}");
            let contrast = contrast(letter.color, behind.color);
            assert!(
                contrast >= 4.5,
                "{name}: {contrast} for {letter:?} on {behind:?}"
            );
        }
    }
}

#[test]
fn the_fonts_have_every_letter_of_the_screens() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut setter = Typesetter::new(0);
    for part in ["screens", "../rowl-l10n/words"] {
        for file in fs::read_dir(folder.join(part)).unwrap() {
            let path = file.unwrap().path();
            // The names in these files are read, too; that does no harm.
            let text = Markup {
                text: fs::read_to_string(&path).unwrap().replace('\n', " "),
                ..Markup::default()
            };
            let block = setter.lay_out(&text, &Look::default(), 1e6);
            assert!(
                block.missing.is_empty(),
                "{}: {:?}",
                path.display(),
                block.missing
            );
        }
    }
}

#[test]
fn a_player_sees_what_there_is_to_achieve() {
    let folder = game(json!({"languages": ["en", "tr"]}));
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [
            {"id": id("coins").to_string(), "name": "coins", "type": "int", "default": 1}]}),
    );
    folder.write(
        "extras/achievements.json",
        json!({"format": "rowl.achievements/1", "achievements": [
            {"id": id("first").to_string(), "name": "First", "text": "Begin.",
                "done_text": "You began.", "done_text_content_id": id("began").to_string(),
                "when": "coins == 1"},
            {"id": id("rich").to_string(), "name": "Rich", "text": "Get 10 coins.",
                "progress": "coins", "target": 10},
            {"id": id("odd").to_string(), "name": "Odd", "text": "Nobody knows.", "secret": true,
                "progress": "coins", "target": 3}]}),
    );
    let word = |text: &str| json!({"text": text});
    let mut entries = serde_json::Map::new();
    entries.insert(id("first").to_string(), word("İlk"));
    entries.insert(id("began").to_string(), word("Başladın."));
    folder.write(
        "locales/tr.json",
        json!({"format": "rowl.locale/1", "locale": "tr", "entries": entries}),
    );
    let mut play = open(&folder, &Arc::default());
    let mut menus = Menus::at_title(&mut play);
    let words = |menus: &mut Menus, play: &mut Play| {
        assert!(menus.show(play, "achievements"));
        menus.view().unwrap().lay_out([1280.0, 720.0], |_| None);
        let texts = menus.view().unwrap().texts();
        menus.close(play);
        texts.join("|")
    };
    let before = words(&mut menus, &mut play);
    let secret = "Secret achievement|You will see what it is once you have it.";
    assert!(
        before.contains("0 / 3") && !before.contains("Odd"),
        "{before}"
    );
    assert!(
        before.contains("First|Begin.|Rich|Get 10 coins."),
        "{before}"
    );
    assert!(before.contains(secret), "{before}");
    assert!(buttons(&mut menus).contains(&"open extras".to_owned()));

    press(&mut menus, &mut play, "start");
    play.set("language", Some(text("tr")));
    let now = words(&mut menus, &mut play);
    assert!(
        now.contains("1 / 3") && now.contains("İlk|Başladın."),
        "{now}"
    );
    assert!(now.contains("Rich|Get 10 coins.|1 / 10"), "{now}");
    // How far it is would tell the secret.
    assert!(
        now.contains("Gizli başarım") && !now.contains("1 / 3|1 / 3"),
        "{now}"
    );
    assert!(play.set_variable("coins", &Value::Int(3)));
    play.step(0.0);
    let now = words(&mut menus, &mut play);
    assert!(
        now.contains("2 / 3") && now.contains("Odd|Nobody knows."),
        "{now}"
    );
}

#[test]
fn the_title_offers_an_additional_package() {
    let saves = Arc::new(MemoryStorage::default());
    let folder = game(json!({"mods": ["ada.more"]}));
    let mut title = own("title", &[("start", json!({})), ("dance", json!({}))]);
    title["root"]["children"][1]["when"] = json!("has(installed_mods, 'ada.more')");
    folder.write("ui/title.screen.json", title);
    let seen = || {
        let mut play = open(&folder, &saves);
        let mut menus = Menus::at_title(&mut play);
        assert!(!play.playing());
        buttons(&mut menus)
    };
    assert_eq!(seen(), ["start"]);
    let manifest = json!({"id": "ada.more", "version": "1.0.0", "rowl_api": "^1"});
    folder.write("mods/ada.more/mod.rowl.json", manifest);
    assert_eq!(seen(), ["start", "dance"]);
}

#[test]
fn timed_choices_have_a_setting_where_there_are_some() {
    let names = |seconds: Json, forever: bool| {
        let option = json!({"id": id("yes").to_string(), "text": "yes", "late": "too"});
        let asks = json!({"seconds": seconds, "options": [option]});
        let folder = project(
            "timed",
            vec![scene(
                "a",
                &[line("a"), object("a", "ask", &[("choice", asks)])],
                &[],
            )],
        );
        let mut play = open(&folder, &Arc::default());
        play.set("choice_forever", Some(Value::Bool(forever)));
        let mut menus = Menus::default();
        menus.show(&play, "preferences");
        let parts = menus.view().unwrap().parts().into_iter();
        let own =
            parts.filter(|part| ["Time for choices", "Choices wait for me"].contains(&&*part.name));
        own.filter(|part| part.kind != Kind::Text)
            .map(|part| (part.kind, part.value))
            .collect::<Vec<_>>()
    };
    assert_eq!(names(json!(0), false), []);
    let check = |on| (Kind::Check, Some(Value::Bool(on)));
    let slider = (Kind::Slider, Some(Value::Float(0.0)));
    assert_eq!(names(json!(5), false), [check(false), slider]);
    assert_eq!(names(json!(5), true), [check(true)]);
}

#[test]
fn a_warning_of_the_game_is_shown_until_it_was_read_once() {
    let folder = game(json!({}));
    let ready = rowl_stage::ready_screens().find(|(name, _)| *name == "warning");
    let saves = Arc::new(MemoryStorage::default());
    let mut play = open(&folder, &saves);
    // Not every game flashes.
    assert_eq!(Menus::at_title(&mut play).name(), Some("title"));

    let screen: Json = serde_json::from_str(ready.unwrap().1).unwrap();
    folder.write("ui/warning.screen.json", screen);
    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    assert_eq!(menus.name(), Some("warning"));
    assert!(!play.settings().reduced_motion);
    press(&mut menus, &mut play, "set");
    assert_eq!(menus.name(), Some("warning"));
    assert!(play.settings().reduced_motion);
    press(&mut menus, &mut play, "close");
    assert_eq!(menus.name(), Some("title"));
    play.flush();
    drop(play);

    let mut play = open(&folder, &saves);
    assert_eq!(Menus::at_title(&mut play).name(), Some("title"));
}
