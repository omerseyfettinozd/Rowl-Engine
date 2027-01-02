//! The story by itself: lines, choices, variables, silent scenes and going on from a save.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_schema::{
    ComponentSchema, Document, HistoryEntry, IfFalse, ProjectSet, SchemaRegistry, Scope, Value,
};
use rowl_story::{
    Pace, Past, SceneScript, ScriptHost, ScriptMoment, Shown, Story, StoryBook, StoryError,
    StoryEvent, StoryProblem, StoryScripts,
};
use rowl_util::{Coded, Id, Severity};
use serde_json::{Value as Json, json};

/// A readable name for an id: scenes, options, lines and variables are all made this way.
fn id(name: &str) -> Id {
    Id::v5(
        Id::from_bytes([7; 16]).unwrap_or_else(|_| Id::new_v7()),
        name,
    )
}

fn component(kind: &str, name: &str, data: Json) -> Json {
    json!({"id": id(name).to_string(), "type": kind, "data": data})
}

fn lines(name: &str, texts: &[&str]) -> Json {
    let lines: Vec<Json> = texts
        .iter()
        .map(|text| json!({"content_id": id(text).to_string(), "text": text}))
        .collect();
    component("rowl.dialogue", name, json!({"lines": lines}))
}

fn set(name: &str, var: &str, op: &str, value: Json) -> Json {
    let op = json!({"var": id(var).to_string(), "op": op, "value": value});
    component("rowl.set_variables", name, json!({"ops": [op]}))
}

fn option(name: &str, to: &str, when: &str) -> Json {
    json!({"id": id(name).to_string(), "to": id(to).to_string(), "when": when, "text": name})
}

fn edge(to: &str, when: Option<&str>) -> Json {
    json!({"to": id(to).to_string(), "when": when})
}

/// One object per component.
fn scene(name: &str, components: &[Json], next: &[Json]) -> (String, Json) {
    let objects: Vec<Json> = (0..)
        .zip(components)
        .map(|(n, component)| {
            let id = id(&format!("{name}/{n}")).to_string();
            json!({"id": id, "name": "o", "components": [component]})
        })
        .collect();
    let next: Vec<Json> = (0..)
        .zip(next)
        .map(|(n, edge)| {
            let mut edge = edge.clone();
            edge["id"] = id(&format!("{name}/exit/{n}")).to_string().into();
            edge
        })
        .collect();
    let scene = json!({
        "format": "rowl.scene/1", "id": id(name).to_string(), "title": name,
        "chapter": id("chapter").to_string(), "objects": objects, "flow": {"next": next},
    });
    (format!("chapters/c/{name}.scene.json"), scene)
}

fn project(scenes: Vec<(String, Json)>) -> ProjectSet {
    let variable = |name: &str, kind: &str, default: Json, scope: &str| json!({"id": id(name).to_string(), "name": name, "type": kind, "default": default, "scope": scope});
    let mut files: BTreeMap<String, Json> = scenes.into_iter().collect();
    files.insert(
        "project.rowl.json".into(),
        json!({"format": "rowl.project/1", "id": id("game").to_string(), "name": "g",
            "version": "1", "start_scene": id("a").to_string(), "resolution": [1920, 1080],
            "revision": 0, "if_false": "locked"}),
    );
    files.insert(
        "variables.json".into(),
        json!({"format": "rowl.variables/1", "variables": [
            variable("gold", "int", json!(0), "game"),
            variable("ends", "int", json!(0), "persistent"),
            variable("text", "string", json!(""), "game"),
            variable("half", "float", json!(0.0), "game"),
            variable("love", "map<string,int>", json!({}), "game"),
            variable("inventory", "list<string>", json!([]), "game"),
        ]}),
    );
    files.insert(
        "chapters/c/chapter.json".into(),
        json!({"format": "rowl.chapter/1", "id": id("chapter").to_string(), "title": "c",
            "start_scene": id("a").to_string(), "order": 0}),
    );
    let files: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .map(|(path, json)| (path, serde_json::to_vec(&json).unwrap()))
        .collect();
    let set = ProjectSet::load(files.iter().map(|(path, bytes)| (&**path, &**bytes)));
    let bad = |p: &&rowl_schema::Problem| p.code().as_str() != "schema.missing_target";
    assert_eq!(
        set.problems().iter().filter(bad).count(),
        0,
        "{:?}",
        set.problems()
    );
    set
}

fn schemas() -> SchemaRegistry {
    let mut registry = SchemaRegistry::default();
    for text in [
        include_str!("../../../../schemas/rowl.dialogue.json"),
        include_str!("../../../../schemas/rowl.choice.json"),
        include_str!("../../../../schemas/rowl.hotspot.json"),
        include_str!("../../../../schemas/rowl.set_variables.json"),
        include_str!("../../../../schemas/rowl.script.json"),
        include_str!("../../../../schemas/rowl.sprite.json"),
        include_str!("../../../../schemas/rowl.transform.json"),
        include_str!("../../../../schemas/rowl.music.json"),
    ] {
        let schema = ComponentSchema::from_json(text.as_bytes()).unwrap();
        registry.register(schema).unwrap();
    }
    registry
}

fn book(scenes: Vec<(String, Json)>) -> Arc<StoryBook> {
    Arc::new(StoryBook::new(&project(scenes), &schemas()))
}

fn story(scenes: Vec<(String, Json)>) -> Story {
    Story::new(book(scenes), None)
}

fn names() -> BTreeMap<Id, String> {
    let names = "a b c d e menu left right locked free one two three four x y gone gold broken \
                 script calls";
    names
        .split_whitespace()
        .map(|n| (id(n), n.to_owned()))
        .collect()
}

/// The events since the last call as words.
fn log(story: &mut Story) -> String {
    let names = names();
    let name = |id: Id| names.get(&id).cloned().unwrap_or_else(|| "?".into());
    let events = story.take_events();
    let words = events.into_iter().map(|event| match event {
        StoryEvent::Exit { scene, by } => {
            // Only the exits of scenes have ids that are not in the list.
            let by = by.map_or("*", |by| if names.contains_key(&by) { "!" } else { "" });
            format!("-{by}{}", name(scene))
        }
        StoryEvent::Enter(scene) => format!("+{}", name(scene)),
        StoryEvent::Resume { scene, .. } => format!("={}", name(scene)),
        StoryEvent::Line { line, again, .. } => {
            let word = line.id.map_or_else(|| format!("#{}", line.index), name);
            if again { format!("({word})") } else { word }
        }
        StoryEvent::Menu(_) => "?".into(),
        StoryEvent::Chosen { option, .. } => format!("!{}", name(option)),
        StoryEvent::Change { field, value, .. } => {
            format!("{field}={}", serde_json::to_string(&value).unwrap())
        }
        StoryEvent::Sound { sound, .. } => format!("sound{}", sound.len()),
        StoryEvent::End(_) => ".".into(),
        StoryEvent::Problem(problem) => problem.error.code().to_string(),
    });
    words.collect::<Vec<_>>().join(" ")
}

fn menu(story: &Story) -> Vec<(Id, Shown)> {
    let menu = story.menu().into_iter().flatten();
    menu.map(|(option, shown)| (option.id, shown)).collect()
}

fn gold(story: &Story) -> Value {
    story.variable("gold").unwrap().clone()
}

#[test]
fn a_story_plays_from_start_to_end() {
    let choice = component(
        "rowl.choice",
        "menu",
        json!({"options": [option("left", "b", ""), option("right", "c", "gold >= 10")]}),
    );
    let mut story = story(vec![
        scene(
            "a",
            &[
                set("s", "gold", "add", json!(5)),
                lines("d1", &["one", "two"]),
                choice,
            ],
            &[],
        ),
        scene(
            "b",
            &[lines("d2", &["three"]), lines("d3", &["four"])],
            &[edge("a", None)],
        ),
        scene("c", &[lines("d4", &["x"])], &[]),
    ]);
    assert!(story.book().problems().is_empty());
    assert!(story.scene().is_none() && story.position().is_none() && !story.is_over());
    story.advance();
    assert_eq!(log(&mut story), "");

    assert!(story.start());
    assert_eq!(log(&mut story), "+a one");
    assert_eq!(gold(&story), Value::Int(5));
    story.advance();
    assert_eq!(log(&mut story), "two");
    assert!(!story.choose(id("left")), "there is no menu yet");
    story.advance();
    assert_eq!(log(&mut story), "?");
    let expected = [(id("left"), Shown::Open), (id("right"), Shown::Locked)];
    assert_eq!(menu(&story), expected);
    let position = story.position().unwrap();
    assert_eq!((position.line, position.line_index), (Some(id("two")), 1));
    assert_eq!(position.chapter, Some(id("chapter")));

    // Neither clicking nor a hidden or foreign option gets past a menu.
    story.advance();
    assert!(!story.choose(id("right")) && !story.choose(id("x")));
    assert_eq!(log(&mut story), "");
    assert!(story.choose(id("left")));
    assert_eq!(log(&mut story), "!left -!a +b three");
    story.advance();
    assert_eq!(log(&mut story), "four");
    let line = *story.line().unwrap();
    assert_eq!((line.component, line.index), (id("d3"), 0));
    story.advance();
    story.advance();
    story.advance();
    assert_eq!(log(&mut story), "-b +a one two ?");
    assert!(story.choose(id("right")), "10 gold on the second visit");
    story.advance();
    assert_eq!(log(&mut story), "!right -!a +c x .");
    assert!(story.is_over());
    story.advance();
    assert_eq!(log(&mut story), "");
    assert_eq!(story.trail(), ["a", "b", "a", "c"].map(id));
    let seen: Vec<Id> = story.history().iter().map(|entry| entry.line).collect();
    assert_eq!(
        seen,
        ["one", "two", "three", "four", "one", "two", "x"].map(id)
    );

    // A new game forgets the last one, but not what is persistent.
    story.set_persistent(&BTreeMap::from([(id("ends"), Value::Int(3))]));
    assert!(story.start());
    assert_eq!(gold(&story), Value::Int(5));
    assert_eq!(story.variable("ends"), Some(&Value::Int(3)));
    assert_eq!(story.trail(), [id("a")]);
    assert_eq!(story.history().len(), 1);
}

#[test]
fn ways_on_are_tried_in_order_when_the_scene_ends() {
    let start = |gold: i64| {
        let next = [
            edge("b", Some("gold > 5")),
            edge("c", Some("gold > 1")),
            edge("d", None),
        ];
        let first = [set("s", "gold", "set", json!(gold)), lines("d1", &["one"])];
        let mut story = story(vec![
            scene("a", &first, &next),
            scene("b", &[lines("d2", &["two"])], &[]),
            scene("c", &[lines("d3", &["three"])], &[]),
            scene("d", &[lines("d4", &["four"])], &[]),
        ]);
        assert!(story.start());
        log(&mut story);
        story
    };
    for (gold, expected) in [(9, "-a +b two"), (3, "-a +c three"), (0, "-a +d four")] {
        let mut story = start(gold);
        story.advance();
        assert_eq!(log(&mut story), expected);
    }
    // Only the value at the moment of leaving counts.
    let mut story = start(0);
    assert!(story.set_variable("gold", &Value::Int(6)));
    assert!(!story.set_variable("gold", &Value::Text("6".into())));
    assert!(!story.set_variable("golld", &Value::Int(6)));
    story.advance();
    assert_eq!(log(&mut story), "-a +b two");
}

#[test]
fn scenes_that_show_nothing_are_passed_by() {
    let sprite = || component("rowl.sprite", "picture", json!({}));
    let music = component("rowl.music", "music", json!({}));
    let count = |next: &[Json]| {
        scene(
            "b",
            &[set("s", "gold", "add", json!(1)), music.clone()],
            next,
        )
    };
    let mut story = story(vec![
        scene("a", &[lines("d1", &["one"])], &[edge("b", None)]),
        // Runs in a circle until the condition holds.
        count(&[edge("c", Some("gold >= 100")), edge("b", None)]),
        // A picture alone waits for a click.
        scene("c", &[sprite()], &[edge("d", None)]),
        scene("d", &[], &[]),
    ]);
    story.start();
    story.advance();
    let passed = log(&mut story);
    assert!(passed.starts_with("+a one -a +b -b +b "), "{passed}");
    assert!(passed.ends_with("-b +c"), "{passed}");
    assert_eq!(gold(&story), Value::Int(100));
    assert_eq!(story.position().unwrap().line, None);
    story.advance();
    assert_eq!(log(&mut story), "-c +d .");

    let mut endless = self::story(vec![scene("a", &[], &[edge("a", None)])]);
    endless.start();
    let passed = log(&mut endless);
    assert!(passed.ends_with("-a +a story.endless"));
    assert!(!endless.is_over(), "the author can still change something");
}

#[test]
fn a_menu_never_leaves_the_player_stuck() {
    let first = option("left", "b", "false");
    let mut hidden = option("right", "b", "false");
    hidden["if_false"] = "hidden".into();
    let choice = |options: &[&Json]| component("rowl.choice", "menu", json!({"options": options}));
    let end = || scene("b", &[lines("d", &["one"])], &[]);
    let play = |choice: Json, next: &[Json]| {
        let mut story = story(vec![scene("a", &[choice], next), end()]);
        story.start();
        story
    };
    // The first one opens although it does not hold.
    let mut story = play(choice(&[&first, &hidden]), &[]);
    assert_eq!(log(&mut story), "+a story.all_false ?");
    let expected = [(id("left"), Shown::Open), (id("right"), Shown::Hidden)];
    assert_eq!(menu(&story), expected);
    assert!(!story.choose(id("right")));
    let mut locked = first.clone();
    locked["if_false"] = "locked".into();
    let both = play(choice(&[&locked, &hidden]), &[]);
    let asked = both
        .scene()
        .unwrap()
        .choice
        .as_ref()
        .unwrap()
        .options
        .iter();
    let own: Vec<_> = asked.map(|option| option.if_false).collect();
    assert_eq!(own, [Some(IfFalse::Locked), Some(IfFalse::Hidden)]);
    // With a way on, that is taken at once.
    let mut story = play(choice(&[&first, &hidden]), &[edge("b", None)]);
    assert_eq!(log(&mut story), "+a story.all_false -a +b one");
    // An option without a target goes the way of the scene.
    let mut free = option("free", "b", "");
    free["to"] = Json::Null;
    let mut story = play(choice(&[&free]), &[edge("b", None)]);
    log(&mut story);
    assert!(story.choose(id("free")));
    assert_eq!(log(&mut story), "!free -a +b one");
    // Without an id an option can still be chosen, by one that stays the same.
    free["id"] = Json::Null;
    let mut story = play(choice(&[&free]), &[]);
    let made = menu(&story)[0].0;
    assert_eq!(made, Id::v5(id("menu"), "option:0"));
    assert!(story.choose(made) && story.is_over());
}

#[test]
fn a_loaded_game_goes_on_without_enter_effects() {
    let free = component(
        "rowl.choice",
        "menu",
        json!({"options": [option("left", "b", "")]}),
    );
    let mut story = story(vec![
        scene(
            "a",
            &[
                set("s", "gold", "add", json!(5)),
                lines("d", &["one", "two"]),
            ],
            &[],
        ),
        scene("b", &[free], &[]),
    ]);
    story.start();
    story.advance();
    log(&mut story);
    let variables = BTreeMap::from([(id("gold"), Value::Int(42)), (id("gone"), Value::Int(1))]);
    let entry = HistoryEntry {
        scene: id("a"),
        line: id("one"),
        extra: BTreeMap::new(),
    };
    let state = BTreeMap::from([(id("d"), BTreeMap::new())]);
    let past = Past {
        variables,
        trail: vec![id("b"), id("a")],
        history: vec![entry.clone()],
        state: state.clone(),
    };
    assert!(!story.resume(id("gone"), 0, Past::default()));
    assert_eq!(gold(&story), Value::Int(5));
    assert!(story.resume(id("a"), 0, past.clone()));
    let events = story.take_events();
    let scene = id("a");
    assert_eq!(events[0], StoryEvent::Resume { scene, state });
    assert!(matches!(events[1], StoryEvent::Line { again: true, .. }));
    assert_eq!(events.len(), 2);
    assert_eq!(gold(&story), Value::Int(42));
    let values = story.values(Scope::Game);
    assert_eq!(values.get(&id("gold")), Some(&Value::Int(42)));
    assert_eq!((values.len(), values.get(&id("gone"))), (5, None));
    assert_eq!(story.values(Scope::Persistent).len(), 1);
    assert_eq!((story.trail().len(), story.history()), (2, &[entry][..]));
    story.advance();
    assert_eq!(log(&mut story), "two");
    // The scene has become shorter since.
    assert!(story.resume(id("a"), 9, Past::default()));
    assert_eq!(log(&mut story), "=a (two)");
    assert_eq!(gold(&story), Value::Int(0));
    assert!(story.resume(id("b"), 0, Past::default()));
    assert_eq!(log(&mut story), "=b ?");
}

#[test]
fn long_games_keep_only_the_recent_past() {
    let mut story = story(vec![scene(
        "a",
        &[lines("d", &["one"])],
        &[edge("a", None)],
    )]);
    story.start();
    for _ in 0..2_500 {
        story.advance();
    }
    assert_eq!((story.trail().len(), story.history().len()), (1_000, 1_000));
}

struct Fake;

impl StoryScripts for Fake {
    fn holds(&self, source: &str, get: &dyn Fn(&str) -> Option<Value>) -> Result<bool, String> {
        assert_eq!(get("golld"), None);
        match source {
            "math.max(gold, 1) > 2" => Ok(get("gold") == Some(Value::Int(3))),
            _ => Err("no such function".into()),
        }
    }

    /// The code is words: `enter`, `line` and `exit` choose the moment of the words after them,
    /// `+x` adds to the text, `fail` fails, `name=json` sets a variable, `object:field=json` a
    /// field, `sound` asks for one, and `dice` throws them into `gold`.
    fn run(
        &self,
        script: &SceneScript,
        moment: ScriptMoment,
        host: &mut dyn ScriptHost,
    ) -> Result<(), String> {
        let (name, line) = match moment {
            ScriptMoment::Enter => ("enter", String::new()),
            ScriptMoment::Line(line) => ("line", line.to_string()),
            ScriptMoment::Choice(number, _) => ("choice", number.to_string()),
            ScriptMoment::Exit => ("exit", String::new()),
        };
        let mut now = false;
        for word in script.code.split(' ') {
            if ["enter", "line", "choice", "exit"].contains(&word) {
                now = word == name;
            } else if now && word == "fail" {
                return Err("as asked".into());
            } else if now && word == "sound" {
                host.sound(BTreeMap::new());
            } else if now && word == "dice" {
                let dice = i64::try_from(host.dice() >> 1).unwrap();
                host.set("gold", &Value::Int(dice))?;
            } else if let Some(more) = word.strip_prefix('+').filter(|_| now) {
                let Some(Value::Text(old)) = host.get("text") else {
                    return Err("no text".into());
                };
                let new = Value::Text(format!("{old}{more}{line}"));
                host.set("text", &new)?;
            } else if let Some((name, value)) = word.split_once('=').filter(|_| now) {
                let value = serde_json::from_str(value).map_err(|e| e.to_string())?;
                match name.split_once(':') {
                    Some((object, field)) => {
                        host.change(object, field, &value, Pace::default())?;
                        assert_eq!(host.look(object, field), Ok(value));
                    }
                    None => host.set(name, &value)?,
                }
            }
        }
        Ok(())
    }
}

fn script(name: &str, code: &str) -> Json {
    component("rowl.script", name, json!({"code": code}))
}

fn text(story: &Story) -> String {
    match story.variable("text") {
        Some(Value::Text(text)) => text.clone(),
        other => panic!("{other:?}"),
    }
}

fn scripted(scenes: Vec<(String, Json)>) -> Story {
    Story::new(book(scenes), Some(Arc::new(Fake)))
}

#[test]
fn scripts_run_on_entering_on_every_line_and_on_leaving() {
    let one = "enter +e line +l exit +x";
    let two = "enter +E line +L exit +X";
    let scenes = || {
        let a = [
            script("s", one),
            lines("d", &["one", "two"]),
            script("t", two),
        ];
        vec![
            scene("a", &a, &[edge("b", None)]),
            scene(
                "b",
                &[lines("e", &["three"]), script("u", "enter +b exit +never")],
                &[],
            ),
        ]
    };
    let mut story = scripted(scenes());
    story.start();
    assert_eq!(text(&story), "eEl1L1");
    story.advance();
    assert_eq!(text(&story), "eEl1L1l2L2");
    story.advance();
    // The last script leaves first.
    assert_eq!(text(&story), "eEl1L1l2L2Xxb");
    story.advance();
    assert!(story.is_over());
    assert_eq!(text(&story), "eEl1L1l2L2Xxb", "the end is no way out");
    // A new game begins with its own values, untouched by the last one.
    story.start();
    assert_eq!(text(&story), "eEl1L1");

    // Loading runs nothing again; the next line does.
    let past = Past {
        variables: BTreeMap::from([(id("text"), Value::Text("saved".into()))]),
        ..Past::default()
    };
    assert!(story.resume(id("a"), 0, past));
    assert_eq!(text(&story), "saved");
    story.advance();
    assert_eq!(text(&story), "savedl2L2");
}

#[test]
fn a_script_decides_the_way_out_of_its_scene() {
    let next = [edge("c", Some("gold == 6")), edge("b", None)];
    let a = [
        script("s", "enter gold=6 exit gold=0"),
        set("v", "gold", "set", json!(1)),
    ];
    // The scene shows nothing, so the story asks for the way at once.
    let mut story = scripted(vec![
        scene("a", &a, &next),
        scene("b", &[], &[]),
        scene("c", &[], &[]),
    ]);
    story.start();
    assert_eq!(log(&mut story), "+a -a +c .");
    // Leaving comes after the way was chosen.
    assert_eq!(gold(&story), Value::Int(0));
}

#[test]
fn a_failed_script_changes_nothing() {
    let a = [
        script("bad", "enter gold=5 fail"),
        script("good", "enter +ok"),
        script("typo", "enter +no golld=1"),
        lines("d", &["one"]),
    ];
    let mut story = scripted(vec![scene("a", &a, &[])]);
    story.start();
    assert_eq!((gold(&story), text(&story)), (Value::Int(0), "ok".into()));
    let problems: Vec<_> = story
        .take_events()
        .into_iter()
        .filter_map(|event| match event {
            StoryEvent::Problem(problem) => Some((problem.place, problem.error.to_string())),
            _ => None,
        })
        .collect();
    let expected = [
        (id("bad"), "the script failed: as asked".to_owned()),
        (
            id("typo"),
            "the script failed: no variable is named `golld`".to_owned(),
        ),
    ];
    assert_eq!(problems, expected);
    // Without a script engine the author is told.
    let mut story = self::story(vec![scene("a", &a[..1], &[])]);
    story.start();
    assert_eq!(log(&mut story), "story.needs_script +a .");
}

#[test]
fn what_scripts_set_becomes_the_type_of_the_variable() {
    let after = |set: &str, name: &str| {
        let code = format!("enter {set}");
        let mut story = scripted(vec![scene("a", &[script("s", &code)], &[])]);
        story.start();
        let failed = log(&mut story).contains("story.script_failed");
        (!failed).then(|| story.variable(name).cloned().unwrap())
    };
    let int = |n| Some(Value::Int(n));
    let text = |text: &str| Some(Value::Text(text.into()));
    assert_eq!(after("gold=3", "gold"), int(3));
    assert_eq!(after("gold=3.0", "gold"), int(3));
    assert_eq!(after("gold=\"4\"", "gold"), int(4));
    assert_eq!(after("gold=\"1.000000\"", "gold"), int(1));
    assert_eq!(after("gold=true", "gold"), int(1));
    assert_eq!(after("half=1", "half"), Some(Value::Float(1.0)));
    assert_eq!(after("half=2.5", "half"), Some(Value::Float(2.5)));
    assert_eq!(after("text=5", "text"), text("5"));
    assert_eq!(after("love={\"leyla\":2}", "love"), {
        Some(Value::Map(BTreeMap::from([(
            "leyla".into(),
            Value::Int(2),
        )])))
    });
    assert_eq!(after("love=[]", "love"), Some(Value::Map(BTreeMap::new())));
    for lost in [
        "gold=2.5",
        "gold=\"2.5\"",
        "gold=\"many\"",
        "gold=null",
        "gold=1e300",
        "text=null",
        "love=[1]",
        "love=5",
        "half=\"NaN\"",
    ] {
        assert_eq!(after(lost, "gold"), None, "{lost}");
    }
}

#[test]
fn a_script_without_text_is_no_script() {
    let data = json!({"code": " \n", "file": null});
    let file = json!({"file": "asset:scripts/a.luau", "on_line": " mine "});
    let a = [
        component("rowl.script", "empty", data),
        component("rowl.script", "file", file),
    ];
    let book = book(vec![scene("a", &a, &[])]);
    let expected = SceneScript {
        component: id("file"),
        owner: None,
        code: String::new(),
        file: Some("scripts/a.luau".into()),
        on_enter: String::new(),
        on_line: "mine".into(),
        on_exit: String::new(),
    };
    assert_eq!(book.scene(id("a")).unwrap().scripts, [expected]);
}

#[test]
fn scripts_compute_what_the_engine_cannot() {
    let next = [
        edge("c", Some("calls()")),
        edge("b", Some("math.max(gold, 1) > 2")),
    ];
    let scenes = || {
        vec![
            scene("a", &[lines("d", &["one"])], &next),
            scene("b", &[lines("e", &["two"])], &[]),
            scene("c", &[], &[]),
        ]
    };
    let mut story = Story::new(book(scenes()), Some(Arc::new(Fake)));
    story.start();
    story.set_variable("gold", &Value::Int(3));
    story.advance();
    assert_eq!(log(&mut story), "+a one story.condition_script -a +b two");
    // Without the engine such conditions do not hold, and the reason is told.
    let mut story = self::story(scenes());
    assert!(
        story.book().problems().is_empty(),
        "a scripted story is not broken"
    );
    story.start();
    story.advance();
    let expected = "+a one story.needs_script story.needs_script story.no_way_on .";
    assert_eq!(log(&mut story), expected);
}

#[test]
fn what_does_not_work_is_listed_and_left_out() {
    let choice = json!({"options": [option("left", "gone", ""), option("right", "b", "gold >")]});
    let mut ops = set("s", "gold", "set", json!(1));
    let op = |var: &str, op: &str| json!({"var": id(var).to_string(), "op": op, "value": "x"});
    ops["data"]["ops"] = json!([op("gone", "set"), op("gold", "double"), op("gold", "add")]);
    let mut nameless = lines("d", &["one"]);
    nameless["data"]["lines"][0]["content_id"] = Json::Null;
    let mut off = lines("off", &["x"]);
    off["enabled"] = false.into();
    let mut story = story(vec![
        scene(
            "a",
            &[
                ops,
                nameless,
                off,
                component("rowl.choice", "menu", choice),
                component("rowl.choice", "second", json!({"options": []})),
            ],
            &[edge("gone", None), edge("b", Some("golld == 1"))],
        ),
        scene("b", &[lines("e", &["two"])], &[]),
    ]);
    let problems: Vec<String> = story
        .book()
        .problems()
        .iter()
        .map(|p: &StoryProblem| {
            assert_eq!(p.scene, id("a"));
            format!("{}: {}", p.error.code(), p.error)
        })
        .collect();
    let gone = id("gone");
    let expected = [
        format!("story.bad_operation: no variable has the id `{gone}`"),
        "story.bad_operation: `double`: unknown variable operation".into(),
        "story.line_without_id: the line has no content id".into(),
        format!("story.dead_link: scene {gone} does not exist"),
        "story.bad_condition: condition is not an expression, at byte 6".into(),
        "story.second_choice: only the first choice of a scene is asked".into(),
        format!("story.dead_link: scene {gone} does not exist"),
        "story.condition_failed: the condition failed: no variable is named `golld`".into(),
    ];
    assert_eq!(problems, expected);
    let severities = story.book().problems().iter().map(|p| p.error.severity());
    let warnings = severities.filter(|severity| *severity == Severity::Warn);
    assert_eq!(
        warnings.count(),
        2,
        "nothing is lost without an id or by a second choice"
    );
    let error = &story.book().problems()[1];
    assert_eq!(error.place, id("s"));
    assert!(matches!(error.error, StoryError::BadOperation(_)));

    story.start();
    assert_eq!(
        log(&mut story),
        "+a #0".replace("+a", "story.operation_refused +a")
    );
    assert_eq!((gold(&story), story.history().len()), (Value::Int(0), 0));
    story.advance();
    let expected = "story.all_false story.condition_failed story.no_way_on .";
    assert_eq!(log(&mut story), expected);
}

#[test]
fn objects_that_are_off_have_no_story() {
    let mut a = scene(
        "a",
        &[
            lines("d", &["one"]),
            lines("e", &["two"]),
            lines("f", &["x"]),
        ],
        &[],
    );
    // The second is below the first, which is off.
    a.1["objects"][0]["active"] = false.into();
    a.1["objects"][1]["parent"] = a.1["objects"][0]["id"].clone();
    let mut story = story(vec![a]);
    story.start();
    assert_eq!(log(&mut story), "+a x");
}

/// An object with a name.
fn place(name: &str) -> Json {
    component("rowl.transform", name, json!({"position": [1, 2]}))
}

#[test]
fn what_scripts_order_comes_after_the_scene_and_is_lost_with_a_failed_one() {
    let code = "enter o:transform.scale=2.5 sound line o:transform.scale=3.0 fail exit sound";
    let a = [place("O"), script("s", code), lines("d", &["one"])];
    let mut story = scripted(vec![
        scene("a", &a, &[edge("b", None)]),
        scene("b", &[place("P"), lines("e", &["two"])], &[]),
    ]);
    story.start();
    let first = "+a rowl.transform.scale=2.5 sound0 one story.script_failed";
    assert_eq!(log(&mut story), first);
    story.advance();
    assert_eq!(log(&mut story), "sound0 -a +b two");
    // Loading knows what was changed, without doing it again.
    let scale = BTreeMap::from([("scale".to_owned(), Value::Float(2.5))]);
    let past = Past {
        state: BTreeMap::from([(id("O"), scale)]),
        ..Past::default()
    };
    assert!(story.resume(id("a"), 0, past));
    assert_eq!(log(&mut story), "=a (one)");
}

/// What a save keeps of a story.
fn past(story: &Story) -> Past {
    let mut variables = story.values(Scope::Game);
    variables.extend(story.dice());
    Past {
        variables,
        ..Past::default()
    }
}

#[test]
fn dice_go_on_from_where_the_past_left_them() {
    let a = [
        script("s", "line dice"),
        lines("d", &["one", "two", "three"]),
    ];
    let mut story = scripted(vec![scene("a", &a, &[])]);
    let play = |story: &mut Story| {
        story.advance();
        gold(story)
    };
    story.shake(7);
    story.start();
    let past = past(&story);
    let first = (gold(&story), play(&mut story), play(&mut story));
    assert!(first.0 != first.1 && first.1 != first.2);
    assert!(story.resume(id("a"), 0, past));
    assert_eq!(
        (play(&mut story), play(&mut story)),
        (first.1, first.2.clone())
    );
    story.shake(7);
    story.start();
    assert_eq!(gold(&story), first.0);
    story.shake(8);
    story.start();
    assert_ne!(gold(&story), first.0);
}

#[test]
fn an_author_begins_anywhere_with_any_values() {
    let options = json!({"options": [option("left", "b", "")]});
    let mut story = story(vec![
        scene(
            "a",
            &[
                set("s", "gold", "add", json!(5)),
                lines("d", &["one", "two"]),
                component("rowl.choice", "menu", options),
            ],
            &[],
        ),
        scene("b", &[lines("e", &["three"])], &[]),
    ]);
    let none = BTreeMap::new();
    assert!(!story.start_at(id("gone"), None, &none));
    assert!(story.start_at(id("a"), Some(id("two")), &none));
    assert_eq!(log(&mut story), "+a two");
    assert_eq!(gold(&story), Value::Int(5));

    // The values are there before anything happens. Those that do not fit are left out.
    let values = [
        ("gold", Value::Int(37)),
        ("nothing", Value::Int(1)),
        ("met", Value::Text("a".into())),
    ];
    let values = values.map(|(name, value)| (name.to_owned(), value));
    assert!(story.start_at(id("a"), Some(id("menu")), &values.into()));
    assert_eq!(log(&mut story), "-*a +a ?");
    assert_eq!(gold(&story), Value::Int(42));
    // Only the first scene is one that begins elsewhere.
    assert!(story.choose(id("left")));
    assert_eq!(log(&mut story), "!left -!a +b three");
    assert!(story.start_at(id("a"), Some(id("gone")), &none));
    assert_eq!(log(&mut story), "-*b +a one");
    assert_eq!(gold(&story), Value::Int(5));
}

#[test]
fn a_choice_with_a_time_knows_what_happens_when_it_is_over() {
    let play = |seconds: Json, late: [&str; 3]| {
        let mut options = ["left", "right", "slow"].map(|name| option(name, "b", ""));
        for (option, late) in options.iter_mut().zip(late) {
            option["late"] = late.into();
        }
        let choice = json!({"options": options, "seconds": seconds});
        let choice = component("rowl.choice", "menu", choice);
        let end = scene("b", &[lines("d", &["one"])], &[]);
        let mut story = story(vec![scene("a", &[choice], &[]), end]);
        story.start();
        story
    };
    let mut story = play(json!(4.5), ["no", "too", "only"]);
    assert_eq!(
        (story.seconds(), story.late()),
        (Some(4.5), Some(id("slow")))
    );
    let shown: Vec<_> = menu(&story).into_iter().map(|(_, shown)| shown).collect();
    assert_eq!(shown, [Shown::Open, Shown::Open, Shown::Late]);
    assert!(story.choose(id("right")));
    assert_eq!((story.seconds(), story.late()), (None, None));
    let mut story = play(json!(4), ["no", "no", "only"]);
    assert_eq!(story.late(), Some(id("slow")));
    assert!(story.choose(id("slow")));
    let story = play(json!(4), ["no", "too", "no"]);
    assert_eq!(story.late(), Some(id("right")));
    // Whoever says nothing about it is told so, and nobody is stuck.
    let story = play(json!(4), ["no"; 3]);
    assert_eq!(story.late(), Some(id("left")));
    let codes: Vec<_> = story.book().problems().iter().collect();
    assert!(codes.iter().any(|own| own.error == StoryError::NobodyLate));
    // Without a hurry nobody is late, and all options are there.
    for seconds in [json!(0), json!(-3), json!("soon"), Json::Null] {
        let story = play(seconds, ["no", "too", "only"]);
        assert_eq!((story.seconds(), story.late()), (None, None));
        assert!(menu(&story).iter().all(|(_, shown)| *shown == Shown::Open));
        assert!(story.book().problems().is_empty());
    }
}

#[test]
fn places_in_a_scene_are_options_too() {
    let spot = |name: &str, to: Json, when: &str| {
        let to = to.as_str().map(|to| id(to).to_string());
        component(
            "rowl.hotspot",
            name,
            json!({"text": name, "to": to, "when": when}),
        )
    };
    let menu_of = |name: &str| {
        component(
            "rowl.choice",
            name,
            json!({"options": [option("talk", "b", "")]}),
        )
    };
    let end = || scene("b", &[lines("d", &["one"])], &[]);
    let play = |parts: &[Json], next: &[Json]| {
        let mut story = story(vec![scene("a", parts, next), end()]);
        story.start();
        story
    };
    let parts = [
        spot("door", json!("b"), ""),
        spot("key", json!("b"), "false"),
        lines("l", &["Look around."]),
    ];
    // First everything is said.
    let mut story = play(&parts, &[]);
    assert!(story.menu().is_none());
    story.advance();
    let expected = [(id("door"), Shown::Open), (id("key"), Shown::Hidden)];
    assert_eq!(menu(&story), expected);
    assert_eq!(
        story.scene().unwrap().choice.as_ref().unwrap().component,
        id("door")
    );
    assert!(!story.choose(id("key")) && story.choose(id("door")));
    assert_eq!(story.scene().unwrap().id, id("b"));
    // Together with a menu they come after it, wherever they are in the file.
    let mut story = play(
        &[spot("door", Json::Null, ""), menu_of("menu")],
        &[edge("b", None)],
    );
    let expected = [(id("talk"), Shown::Open), (id("door"), Shown::Open)];
    assert_eq!(menu(&story), expected);
    let spots: Vec<_> = story
        .scene()
        .unwrap()
        .choice
        .iter()
        .flat_map(|own| &own.options)
        .map(|own| own.is_spot)
        .collect();
    assert_eq!(spots, [false, true]);
    // One that leads nowhere goes the way of the scene.
    assert!(story.choose(id("door")));
    assert_eq!(story.scene().unwrap().id, id("b"));
}

fn items(keys: &[&str]) -> (String, Json) {
    let items: Vec<Json> = keys
        .iter()
        .map(|key| json!({"id": id(key).to_string(), "key": key, "name": key}))
        .collect();
    let file = json!({"format": "rowl.items/1", "items": items});
    ("extras/items.json".into(), file)
}

#[test]
fn a_key_is_found_and_opens_a_door() {
    let spot = |name: &str, data: Json| component("rowl.hotspot", name, data);
    let room = [
        spot(
            "door",
            json!({"to": id("b").to_string(), "item": id("key").to_string(), "takes": true}),
        ),
        spot(
            "carpet",
            json!({"gives": id("key").to_string(), "stays": true}),
        ),
        spot("window", json!({"to": id("b").to_string()})),
    ];
    let end = || scene("b", &[lines("d", &["one"])], &[]);
    let mut story = story(vec![scene("a", &room, &[]), end(), items(&["key"])]);
    story.start();
    // Who has no key sees the door, whatever the option says about conditions.
    let shown = |story: &Story| menu(story).into_iter().map(|own| own.1).collect::<Vec<_>>();
    assert_eq!(shown(&story), [Shown::Locked, Shown::Open, Shown::Open]);
    assert!(!story.choose(id("door")));
    // It is taken without leaving, and is there only once.
    assert!(story.choose(id("carpet")));
    assert_eq!(story.scene().unwrap().id, id("a"));
    assert_eq!(story.bag().collect::<Vec<_>>(), ["key"]);
    assert_eq!(shown(&story), [Shown::Open, Shown::Hidden, Shown::Open]);
    assert!(!story.choose(id("carpet")));
    assert!(story.choose(id("door")));
    assert_eq!(story.scene().unwrap().id, id("b"));
    assert!(!story.carries("key"));
}

#[test]
fn items_that_nobody_knows_are_told() {
    let spot = component(
        "rowl.hotspot",
        "door",
        json!({"item": id("kye").to_string()}),
    );
    let codes = |files| {
        let story = story(files);
        let problems = story.book().problems().iter();
        problems.map(|own| own.error.clone()).collect::<Vec<_>>()
    };
    let room = || scene("a", std::slice::from_ref(&spot), &[]);
    let unknown = StoryError::UnknownItem(id("kye").to_string());
    assert_eq!(codes(vec![room(), items(&["key"])]), [unknown]);
    // The bag is a variable of the author.
    let (path, mut file) = items(&["kye"]);
    file["variable"] = json!("gold");
    let no_bag = StoryError::NoBag("gold".to_owned());
    assert_eq!(codes(vec![room(), (path, file)]), [no_bag]);
}

#[test]
fn a_scene_goes_on_when_there_is_nothing_left_in_it() {
    let carpet = json!({"to": id("b").to_string(), "gives": id("key").to_string(), "stays": true});
    let carpet = [component("rowl.hotspot", "carpet", carpet)];
    let end = scene("b", &[lines("d", &["one"])], &[]);
    let mut story = story(vec![scene("a", &carpet, &[]), end, items(&["key"])]);
    story.start();
    assert!(story.choose(id("carpet")));
    assert_eq!(story.scene().unwrap().id, id("b"));
    assert_eq!(story.bag().collect::<Vec<_>>(), ["key"]);
}

#[test]
fn an_answer_on_a_phone_is_remembered() {
    let chats = json!({"format": "rowl.chats/1",
        "chats": [{"id": id("ada").to_string(), "name": "Ada"}]});
    let game = |chat: &str, sends: bool| {
        let mut said = lines("said", &["hi"]);
        said["data"]["chat"] = json!(id(chat).to_string());
        let mut yes = option("yes", "b", "");
        yes["sends"] = json!(sends);
        let ask = json!({"options": [yes]});
        let first = scene("a", &[said, component("rowl.choice", "ask", ask)], &[]);
        let last = scene("b", &[lines("end", &["bye"])], &[]);
        let mut story = story(vec![
            first,
            last,
            ("extras/chats.json".into(), chats.clone()),
        ]);
        let problems = story.book().problems().iter();
        let problems: Vec<_> = problems.map(|own| own.error.clone()).collect();
        story.start();
        story.advance();
        assert!(story.choose(id("yes")));
        let told = story.history().iter().any(|own| own.line == id("yes"));
        (story.history().len(), told, problems)
    };
    assert_eq!(game("ada", true), (3, true, vec![]));
    assert_eq!(game("ada", false), (2, false, vec![]));
    let unknown = StoryError::UnknownChat(id("bob").to_string());
    assert_eq!(game("bob", true), (2, false, vec![unknown]));
}
