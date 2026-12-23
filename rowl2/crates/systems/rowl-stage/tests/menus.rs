//! From the title into the story, out of it and back, with the engine's own screens and others.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;

use common::{Folder, id, line, project, scene};
use rowl_audio::Silence;
use rowl_game::Files;
use rowl_platform::{MemoryStorage, RelPath, Storage};
use rowl_schema::Value;
use rowl_stage::{Menus, Play, Setup, Wish};
use rowl_ui::Way;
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
    Play::open(Setup {
        files: Files::open(&folder.0).unwrap(),
        saves: Arc::clone(saves) as Arc<dyn Storage>,
        device: id("device"),
        scene: None,
        speaker: Box::new(|_| Box::new(Silence)),
    })
    .unwrap()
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
    assert_eq!(buttons(&mut menus), ["start", "open quit"]);
    menus.close(&play);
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
        ["close", "back", "open leave", "open quit"]
    );
    assert_eq!(press(&mut menus, &mut play, "open"), None);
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
    play.save_for_later();
    assert_eq!(play.saves().len(), 0);
    play.begin(None);
    play.save("1");
    play.step(0.0);
    play.advance();
    play.step(0.0);
    play.save_for_later();
    drop(play);

    let mut play = open(&folder, &saves);
    let mut menus = Menus::at_title(&mut play);
    assert_eq!(buttons(&mut menus), ["continue", "start", "open quit"]);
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
    assert_eq!(buttons(&mut menus), ["start", "open quit"]);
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
    assert_eq!(buttons(&mut menus), ["close", "back", "open quit"]);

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
    menus.close(&play);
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
        menus.close(&play);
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
        files: Files::open(&folder.0).unwrap(),
        saves: Arc::new(MemoryStorage::default()),
        device: id("device"),
        scene: None,
        speaker: Box::new(|_| Box::new(Silence)),
    });
    assert!(opened.is_err());
}
