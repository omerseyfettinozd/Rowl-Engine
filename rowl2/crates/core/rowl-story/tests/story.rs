//! The story by itself: lines, choices, variables, silent scenes and going on from a save.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_schema::{
    ComponentSchema, Document, HistoryEntry, IfFalse, ProjectSet, SchemaRegistry, Scope, Value,
};
use rowl_story::{
    ConditionScripts, Past, Shown, Story, StoryBook, StoryError, StoryEvent, StoryProblem,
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
        include_str!("../../../../schemas/rowl.set_variables.json"),
        include_str!("../../../../schemas/rowl.sprite.json"),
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
    assert_eq!(
        story.values(Scope::Game),
        BTreeMap::from([(id("gold"), Value::Int(42))])
    );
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

impl ConditionScripts for Fake {
    fn holds(&self, source: &str, get: &dyn Fn(&str) -> Option<Value>) -> Result<bool, String> {
        assert_eq!(get("golld"), None);
        match source {
            "math.max(gold, 1) > 2" => Ok(get("gold") == Some(Value::Int(3))),
            _ => Err("no such function".into()),
        }
    }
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
