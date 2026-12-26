//! The ends and the chapters: what opens, where a game begins, and what is only seen again.
#![deny(unsafe_code)]

mod common;

use std::sync::Arc;

use common::{Folder, id, line, project, scene, start};
use rowl_platform::MemoryStorage;
use rowl_schema::Value;
use rowl_stage::{Menus, Play, Wish};
use rowl_ui::Action;
use serde_json::json;

/// Two chapters: `a` and `b`, then `c`, which is an end.
fn game(test: &str) -> Folder {
    let mut last = scene("c", &[line("c")], &[]);
    last.1["chapter"] = json!(id("second").to_string());
    let folder = project(
        test,
        vec![
            scene("a", &[line("a")], &["b"]),
            scene("b", &[line("b")], &["c"]),
            last,
        ],
    );
    let chapter = |name: &str, own: &str, start: &str, order: i64| {
        json!({"format": "rowl.chapter/1", "id": id(own).to_string(), "title": name,
            "start_scene": id(start).to_string(), "order": order, "selectable": true,
            "text": format!("About {name}."), "hint": "Play on.", "values": [{"var": id("coins").to_string(), "value": 7}]})
    };
    folder.write("chapters/c/chapter.json", chapter("One", "chapter", "a", 0));
    folder.write("chapters/d/chapter.json", chapter("Two", "second", "c", 1));
    folder.write(
        "variables.json",
        json!({"format": "rowl.variables/1", "variables": [
            {"id": id("coins").to_string(), "name": "coins", "type": "int", "default": 0},
            {"id": id("runs").to_string(), "name": "runs", "type": "int", "default": 0,
                "scope": "persistent"}]}),
    );
    folder.write(
        "extras/endings.json",
        json!({"format": "rowl.endings/1", "endings": [
            {"id": id("Home").to_string(), "name": "Home", "scene": id("c").to_string(),
                "hint": "Go on."},
            {"id": id("Rich").to_string(), "name": "Rich", "when": "coins > 5",
                "scene": id("b").to_string(), "replay": false},
            {"id": id("Odd").to_string(), "name": "Odd", "when": "coins > 99", "hidden": true}]}),
    );
    folder
}

fn words(play: &Play, screen: &str) -> String {
    let mut menus = Menus::default();
    assert!(menus.show(play, screen));
    menus.view().unwrap().lay_out([1280.0, 720.0], |_| None);
    menus.view().unwrap().texts().join("|")
}

/// Presses a button, and tells what the player is to do.
fn act(play: &mut Play, name: &str, with: &[(&str, Value)]) -> (Option<Wish>, bool) {
    let mut menus = Menus::default();
    assert!(menus.show(play, "chapters"));
    let with = with.iter();
    let with = with.map(|(name, value)| ((*name).to_owned(), value.clone()));
    let name = name.to_owned();
    let with = with.collect();
    let wish = menus.act(play, &Action { name, with });
    // The story goes on once no screen is open.
    (wish, menus.view().is_none())
}

fn of(what: &'static str, name: &str) -> (&'static str, Value) {
    (what, Value::Text(id(name).to_string()))
}

const AGAIN: (&str, Value) = ("replay", Value::Bool(true));

fn at(play: &Play) -> String {
    let scene = play.story().unwrap().scene().unwrap();
    scene.doc().title.clone()
}

fn number(play: &Play, name: &str) -> i64 {
    match play.story().unwrap().variable(name) {
        Some(Value::Int(number)) => *number,
        other => panic!("{other:?}"),
    }
}

fn next(play: &mut Play) {
    play.advance();
    play.step(0.0);
}

#[test]
fn places_open_when_the_story_comes_to_them() {
    let folder = game("places");
    let saves = Arc::<MemoryStorage>::default();
    let mut play = start(&folder, &saves, None).unwrap();
    let first = words(&play, "chapters");
    assert!(
        first.contains("1 / 2")
            && first.contains("One|About One.|See again|Play from here")
            && first.contains("Locked|Play on.")
            && !first.contains("Two"),
        "{first}"
    );
    let ends = words(&play, "endings");
    assert!(ends.contains("0 / 2|1|Locked|Go on.|2|Locked"), "{ends}");
    // What is closed does not begin.
    assert_eq!(
        act(&mut play, "start", &[of("chapter", "second")]),
        (None, false)
    );
    assert_eq!(at(&play), "a");

    next(&mut play);
    next(&mut play);
    assert_eq!(at(&play), "c");
    let ends = words(&play, "endings");
    assert!(ends.contains("1 / 2") && ends.contains("Home"), "{ends}");
    assert!(play.set_variable("coins", &Value::Int(6)));
    play.step(0.0);
    play.flush();
    drop(play);
    // It stays so for the next game. This end is not to be seen again.
    let play = start(&folder, &saves, None).unwrap();
    let ends = words(&play, "endings");
    assert!(ends.contains("2 / 2") && ends.contains("Rich"), "{ends}");
    assert_eq!(ends.matches("See again").count(), 1, "{ends}");
    assert!(words(&play, "chapters").contains("2 / 2"));
}

#[test]
fn what_is_seen_again_leaves_no_trace() {
    let folder = game("again");
    let saves = Arc::<MemoryStorage>::default();
    let mut play = start(&folder, &saves, None).unwrap();
    next(&mut play);
    assert!(play.set_variable("coins", &Value::Int(3)));
    assert!(play.set_variable("runs", &Value::Int(1)));
    play.step(0.0);

    let again = [of("chapter", "chapter"), AGAIN];
    assert_eq!(act(&mut play, "start", &again), (None, true));
    assert!(play.replays());
    assert_eq!((at(&play).as_str(), number(&play, "coins")), ("a", 7));
    assert!(words(&play, "pause").contains("Stop watching"));
    assert!(!words(&play, "pause").contains("Save"));
    assert!(play.set_variable("coins", &Value::Int(100)));
    assert!(play.set_variable("runs", &Value::Int(50)));
    play.step(0.0);
    next(&mut play);
    next(&mut play);
    // Neither the other chapter nor the end was reached, whatever was there to see.
    assert_eq!(at(&play), "c");
    assert!(words(&play, "chapters").contains("1 / 2"));
    assert!(!words(&play, "endings").contains("Home"));

    // A save is one of the game that waits.
    assert!(play.save_now("1", None));
    play.save_for_later(None);
    assert_eq!(act(&mut play, "return", &[]).0, Some(Wish::Return));
    assert!(play.leave_replay());
    let there = |play: &Play| {
        let numbers = (number(play, "coins"), number(play, "runs"));
        (at(play), numbers)
    };
    assert_eq!(there(&play), ("b".to_owned(), (3, 1)));
    play.back();
    play.step(0.0);
    assert_eq!(at(&play), "a");
    play.flush();
    drop(play);
    for slot in ["1", "auto"] {
        let mut play = start(&folder, &saves, None).unwrap();
        assert!(play.resume(slot));
        assert_eq!(there(&play), ("b".to_owned(), (3, 1)), "{slot}");
        play.back();
        play.step(0.0);
        assert_eq!(at(&play), "a", "{slot}");
    }
}

#[test]
fn another_game_takes_the_place_of_what_waited() {
    let folder = game("other");
    let saves = Arc::<MemoryStorage>::default();
    let mut play = start(&folder, &saves, None).unwrap();
    assert!(play.set_variable("runs", &Value::Int(2)));
    play.step(0.0);
    assert!(play.save_now("1", None));
    let again = [of("chapter", "chapter"), AGAIN];
    act(&mut play, "start", &again);
    assert!(play.set_variable("runs", &Value::Int(9)));
    // From a save that is read meanwhile.
    assert!(play.resume("1"));
    assert!(!play.replays());
    assert_eq!((at(&play).as_str(), number(&play, "runs")), ("a", 2));

    act(&mut play, "start", &again);
    assert!(play.set_variable("runs", &Value::Int(9)));
    // From the chapter, as a game like any other.
    assert_eq!(act(&mut play, "start", &again[..1]), (None, true));
    assert!(!play.replays());
    assert_eq!((number(&play, "coins"), number(&play, "runs")), (7, 2));
    next(&mut play);
    assert!(play.save_now("2", None) && play.resume("2"));
    assert_eq!(at(&play), "b");
}

#[test]
fn an_end_that_is_seen_from_the_title_is_no_game() {
    let folder = game("title");
    let saves = Arc::<MemoryStorage>::default();
    let mut play = start(&folder, &saves, None).unwrap();
    for _ in 0..4 {
        next(&mut play);
    }
    assert!(play.story().unwrap().is_over());
    act(&mut play, "start", &[of("ending", "Home"), AGAIN]);
    assert!(play.replays());
    assert_eq!(at(&play), "c");
    // Nothing waits, so there is nothing to save or to go on with.
    play.save_for_later(None);
    assert!(play.saves().is_empty());
    assert!(!play.leave_replay());
    // An end is no place to begin a game.
    assert_eq!(
        act(&mut play, "start", &[of("ending", "Home")]),
        (None, false)
    );
    assert!(play.replays());
}

#[test]
fn a_chapter_may_begin_in_a_scene_of_another() {
    let folder = game("elsewhere");
    folder.write(
        "chapters/d/chapter.json",
        json!({"format": "rowl.chapter/1", "id": id("second").to_string(), "title": "Two",
            "start_scene": id("b").to_string(), "order": 1, "selectable": true}),
    );
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    next(&mut play);
    assert_eq!(at(&play), "b");
    assert!(words(&play, "chapters").contains("2 / 2"));
    let again = [of("chapter", "second"), ("replay", Value::Bool(true))];
    assert_eq!(act(&mut play, "start", &again), (None, true));
    // It is not over before it has begun.
    play.step(0.0);
    assert_eq!((at(&play).as_str(), play.replays()), ("b", true));
}

#[test]
fn what_is_hidden_does_not_tell_that_it_is_there() {
    let folder = game("hidden");
    folder.write(
        "extras/endings.json",
        json!({"format": "rowl.endings/1", "endings": [{"id": id("Odd").to_string(),
            "name": "Odd", "scene": id("b").to_string(), "hidden": true}]}),
    );
    let mut play = start(&folder, &Arc::default(), None).unwrap();
    assert!(!words(&play, "extras").contains("Endings"));
    next(&mut play);
    assert!(words(&play, "extras").contains("Endings"));
}
