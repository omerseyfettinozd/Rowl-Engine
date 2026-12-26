//! The bot finds every branch, tells the way there, and plays it in the engine.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_stage::{Mistake, TextProblem};
use rowl_storybot::{Game, GameError, Limits, Mods, Report, explore, play, report};
use rowl_util::Id;
use serde_json::{Value as Json, json};

fn id(name: &str) -> String {
    let space: Id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap();
    Id::v5(space, name).to_string()
}

fn object(scene: &str, kind: &str, data: &Json) -> Json {
    let of = |what: &str| id(&format!("{scene}/{kind}/{what}"));
    json!({"id": of("object"), "name": kind, "components": [
        {"id": of("component"), "type": format!("rowl.{kind}"), "data": data}]})
}

/// A scene with two lines and more objects.
fn scene(name: &str, more: &[Json], next: &[(&str, Option<&str>)]) -> (String, Json) {
    let line = |n: u8| json!({"content_id": id(&format!("{name}/{n}")), "text": "."});
    let mut objects = vec![object(
        name,
        "dialogue",
        &json!({"lines": [line(1), line(2)]}),
    )];
    objects.extend_from_slice(more);
    let next: Vec<Json> = next
        .iter()
        .map(|(to, when)| json!({"id": id(&format!("{name}>{to}")), "to": id(to), "when": when}))
        .collect();
    let scene = json!({"format": "rowl.scene/1", "id": id(name), "title": name,
        "chapter": id("chapter"), "objects": objects, "flow": {"next": next}});
    (format!("chapters/c/{name}.scene.json"), scene)
}

/// Options as text, target and condition.
fn choice(name: &str, options: &[(&str, &str, &str)]) -> Json {
    let options: Vec<Json> = options
        .iter()
        .map(|(text, to, when)| {
            json!({"id": id(&format!("{name}:{text}")), "text": text, "to": id(to), "when": when})
        })
        .collect();
    object(name, "choice", &json!({"options": options}))
}

fn change(name: &str, var: &str, op: &str, value: i64) -> Json {
    let ops = json!({"ops": [{"var": id(var), "op": op, "value": value}]});
    object(name, "set_variables", &ops)
}

fn files(scenes: Vec<(String, Json)>) -> BTreeMap<String, Vec<u8>> {
    let variable = |name: &str, scope: &str| json!({"id": id(name), "name": name, "type": "int", "default": 0, "scope": scope});
    let mut files: BTreeMap<String, Json> = scenes.into_iter().collect();
    files.insert(
        "project.rowl.json".into(),
        json!({"format": "rowl.project/1", "id": id("game"), "name": "g", "version": "1",
            "start_scene": id("a"), "resolution": [1920, 1080], "revision": 0}),
    );
    files.insert(
        "variables.json".into(),
        json!({"format": "rowl.variables/1", "variables": [
            variable("gold", "game"), variable("unread", "game"), variable("ends", "persistent")]}),
    );
    files.insert(
        "chapters/c/chapter.json".into(),
        json!({"format": "rowl.chapter/1", "id": id("chapter"), "title": "c",
            "start_scene": id("a"), "order": 0}),
    );
    let files = files.into_iter();
    files
        .map(|(path, json)| (path, serde_json::to_vec(&json).unwrap()))
        .collect()
}

fn game(scenes: Vec<(String, Json)>) -> Result<Game, GameError> {
    Game::new(files(scenes), Mods::default())
}

fn run(scenes: Vec<(String, Json)>, limits: Limits) -> Report {
    let game = game(scenes).unwrap();
    let walk = explore(&game, limits);
    let engine = play(&game, &walk, u64::MAX).unwrap();
    report(&game, &walk, &engine, &[])
}

/// Code and place of every finding.
fn found(report: &Report) -> Vec<(String, String)> {
    let word = |json: &Json| json.as_str().unwrap().to_owned();
    let problems = report.json["problems"].as_array().unwrap();
    problems
        .iter()
        .map(|p| (word(&p["code"]), word(&p["place"])))
        .collect()
}

fn pair(code: &str, place: &str) -> (String, String) {
    (code.to_owned(), place.to_owned())
}

/// `a` lets the player choose; `secret` opens in the second game only; `never` needs more gold
/// than there is.
fn branches() -> Vec<(String, Json)> {
    let options = [
        ("left", "b", ""),
        ("right", "c", ""),
        ("secret", "secret", "ends >= 1"),
        ("rich", "never", "gold >= 5"),
    ];
    vec![
        scene("a", &[choice("a", &options)], &[]),
        scene(
            "b",
            &[change("b", "gold", "add", 1)],
            &[("d", Some("gold == 2")), ("c", None)],
        ),
        scene("c", &[change("c", "ends", "add", 1)], &[]),
        scene("d", &[], &[]),
        scene("secret", &[], &[]),
        scene("never", &[], &[]),
    ]
}

#[test]
fn every_branch_is_found_and_played() {
    let few = Limits {
        per_scene: 20,
        ..Limits::default()
    };
    // `ends` counts without end, so the search cannot be complete.
    let sampled = run(branches(), few);
    assert_eq!(sampled.json["complete"], false);
    assert!(found(&sampled).is_empty(), "{}", sampled.text);
    assert!(sampled.text.contains("Not everything was seen"));

    // With a flag instead of a counter it is.
    let mut scenes = branches();
    scenes[2] = scene("c", &[change("c", "ends", "set", 1)], &[]);
    let report = run(scenes, Limits::default());
    assert_eq!(report.json["complete"], true);
    let seen = json!({"scenes": {"seen": 4, "all": 6}, "options": {"seen": 3, "all": 4},
        "edges": {"seen": 1, "all": 2}});
    assert_eq!(report.json["seen"], seen, "{}", report.text);
    let expected = [
        pair("bot.never_open", "a"),
        pair("bot.unreachable", "d"),
        pair("bot.unreachable", "never"),
    ];
    let mut all = found(&report);
    all.sort();
    assert_eq!(all, expected, "{}", report.text);
    assert_eq!(report.problems, 3);
    for absent in ["Not everything", "script", "Way:"] {
        assert!(!report.text.contains(absent), "{}", report.text);
    }

    let ends = report.json["ends"].as_array().unwrap();
    let way = |scene: &str| ends.iter().find(|end| end["scene"] == scene).unwrap()["way"].clone();
    assert_eq!(way("c"), json!(["a: \"right\"", "c"]));
    assert_eq!(
        way("secret"),
        json!(["a: \"right\"", "c", "new game", "a: \"secret\"", "secret"])
    );
    let engine = &report.json["engine"];
    assert!(engine["loads"].as_u64().unwrap() >= 6, "{engine}");
    // All but the start scene, without which there is no game.
    assert_eq!(engine["deleted_scenes"], 3);
}

#[test]
fn a_loop_ends_when_nothing_new_can_happen() {
    let unread = || {
        let options = [("again", "a", ""), ("out", "b", "")];
        let more = [change("a", "unread", "add", 1), choice("a", &options)];
        vec![scene("a", &more, &[]), scene("b", &[], &[])]
    };
    let report = run(unread(), Limits::default());
    assert_eq!(
        report.json["complete"], true,
        "nobody reads the counter: {}",
        report.text
    );
    assert_eq!(report.problems, 0, "{}", report.text);

    // The counter opens the way out after three rounds.
    let options = [("again", "a", "gold < 3"), ("out", "b", "gold == 3")];
    let more = [change("a", "gold", "add", 1), choice("a", &options)];
    let report = run(
        vec![scene("a", &more, &[]), scene("b", &[], &[])],
        Limits::default(),
    );
    assert_eq!(report.problems, 0, "{}", report.text);
    let again = "a: \"again\"";
    assert_eq!(
        report.json["ends"][0]["way"],
        json!([again, again, "a: \"out\"", "b"])
    );
}

#[test]
fn problems_come_with_the_shortest_way() {
    let shut = [("no", "b", "gold > 9"), ("neither", "b", "gold > 8")];
    let report = run(
        vec![
            scene("a", &[], &[("b", None)]),
            scene("b", &[choice("b", &shut)], &[]),
        ],
        Limits::default(),
    );
    let problems = report.json["problems"].as_array().unwrap();
    let problem = problems.iter().find(|p| p["code"] == "story.all_false");
    assert_eq!(
        problem.unwrap()["way"],
        json!(["a", "b"]),
        "{}",
        report.text
    );

    assert!(report.text.contains("  - Way: a → b\n"), "{}", report.text);

    // One object with two components of a type does not load as it is.
    let mut broken = scene("a", &[], &[]);
    let component = broken.1["objects"][0]["components"][0].clone();
    let mut second = component;
    second["id"] = id("second").into();
    let components = broken.1["objects"][0]["components"].as_array_mut().unwrap();
    components.push(second);
    let report = run(vec![broken], Limits::default());
    assert!(report.text.contains("a: object"), "{}", report.text);
    let codes = found(&report);
    assert!(
        codes.contains(&pair("bot.engine", "a")),
        "the engine says it: {codes:?}"
    );
    assert!(
        codes.iter().any(|c| c.0 == "schema.duplicate_component"),
        "{codes:?}"
    );
}

fn script(scene: &str, data: &Json) -> Json {
    object(scene, "script", data)
}

/// Scripts open ways, in the search and in the engine alike.
#[test]
fn scripts_open_ways() {
    let file = json!({"file": "asset:scripts/a.lua"});
    let line = "function on_line(n) rowl.var_set('gold', rowl.var_get('gold') + n) end";
    let options = [
        ("on", "b", ""),
        ("rich", "c", "gold > 5"),
        ("poor", "d", "gold < 6"),
    ];
    let strange = Some("math.max(gold, 1) == 9");
    let mut files = files(vec![
        scene("a", &[script("a", &file)], &[("m", None)]),
        // Two lines: 1 + 2 more.
        scene(
            "m",
            &[script("m", &json!({"code": line})), choice("m", &options)],
            &[],
        ),
        scene("b", &[], &[("c", strange), ("d", None)]),
        scene("c", &[], &[]),
        scene("d", &[], &[]),
    ]);
    let code = "function on_exit() rowl.var_set('gold', '6') end";
    files.insert("assets/scripts/a.lua".into(), code.into());
    let game = Game::new(files, Mods::default()).unwrap();
    let walk = explore(&game, Limits::default());
    let engine = play(&game, &walk, u64::MAX).unwrap();
    let report = report(&game, &walk, &engine, &[]);
    let found = found(&report);
    let expected = [
        ("bot.never_open".to_owned(), "m".to_owned()),
        ("bot.unreachable".to_owned(), "d".to_owned()),
    ];
    assert_eq!(found, expected, "{}", report.text);
    assert_eq!(report.json["scenes_with_scripts"], 2);
    assert!(report.text.contains("with scripts: 2\n"), "{}", report.text);
    assert_eq!(report.json["scripted_conditions"], 1);
    assert!(report.text.contains("computed: 1\n"), "{}", report.text);
}

#[test]
fn broken_scripts_are_found() {
    let gone = json!({"file": "asset:scripts/gone.luau"});
    let endless = json!({"code": "function on_enter() while true do end end"});
    let report = run(
        vec![
            scene("a", &[script("a", &gone)], &[("b", None)]),
            scene("b", &[script("b", &endless)], &[]),
        ],
        Limits::default(),
    );
    let of = |scene: &str| ("story.script_failed".to_owned(), scene.to_owned());
    assert_eq!(found(&report), [of("a"), of("b")], "{}", report.text);
    assert!(
        report
            .text
            .contains("scripts/gone.luau: the file does not exist")
    );
    assert!(report.text.contains("too long"), "{}", report.text);
}

#[test]
fn a_project_without_a_start_is_refused() {
    let nothing = game(vec![scene("b", &[], &[])]);
    assert!(matches!(nothing, Err(GameError::NoStart)));
}

/// States are the same when nothing that is still read differs.
#[test]
fn states_merge_only_when_the_future_is_the_same() {
    let states = |op: &str, when: &str| {
        let options = [("one", "b", ""), ("two", "c", "")];
        let limits = Limits::default();
        let game = game(vec![
            scene("a", &[choice("a", &options)], &[]),
            scene("b", &[change("b", "gold", "set", 1)], &[("m", None)]),
            scene("c", &[change("c", "gold", "set", 2)], &[("m", None)]),
            scene("m", &[], &[("d", None)]),
            scene("d", &[change("d", "gold", op, 5)], &[("e", Some(when))]),
            scene("e", &[], &[]),
        ]);
        let walk = explore(&game.unwrap(), limits);
        assert!(walk.complete);
        walk.states
    };
    // a, b, c, m, d, e and the end.
    assert_eq!(states("set", "gold == 5"), 7);
    // The gold of b and c still counts in m and d, and no longer after them.
    assert_eq!(states("add", "gold > 5"), 9);
    // Nobody asks for it at all.
    assert_eq!(states("add", "true"), 7);
}

#[test]
fn an_option_without_a_target_takes_the_way_of_the_scene() {
    let mut choice = choice("a", &[("on", "b", "")]);
    choice["components"][0]["data"]["options"][0]["to"] = Json::Null;
    let scenes = |choice| vec![scene("a", &[choice], &[("b", None)]), scene("b", &[], &[])];
    let report = run(scenes(choice.clone()), Limits::default());
    assert_eq!(report.problems, 0, "{}", report.text);
    assert_eq!(report.json["seen"]["options"], json!({"seen": 1, "all": 1}));
    // A target that cannot be read is a mistake, not a missing target.
    choice["components"][0]["data"]["options"][0]["to"] = "scene b".into();
    let codes = found(&run(scenes(choice), Limits::default()));
    assert!(codes.contains(&pair("story.dead_link", "a")), "{codes:?}");
}

#[test]
fn a_story_may_end_with_an_answer() {
    let mut ask = choice("a", &[("stay", "b", ""), ("go", "b", "")]);
    ask["components"][0]["data"]["options"][0]["to"] = Json::Null;
    let scenes = vec![scene("a", &[ask], &[]), scene("b", &[], &[])];
    let report = run(scenes, Limits::default());
    assert_eq!(found(&report), []);
    assert_eq!(report.json["engine"]["ways"], 2);
}

#[test]
fn a_scene_has_a_share_of_the_search() {
    let options = [("again", "a", "gold < 100"), ("out", "b", "")];
    let more = [change("a", "gold", "add", 1), choice("a", &options)];
    let game = game(vec![scene("a", &more, &[]), scene("b", &[], &[])]).unwrap();
    for (per_scene, states) in [(5, 1_000), (1_000, 10)] {
        let walk = explore(&game, Limits { per_scene, states });
        assert!(!walk.complete);
        // Five times a; b and the end are always the same.
        assert_eq!(walk.states, 7);
    }
}

#[test]
fn the_program_tells_by_its_exit_code() {
    let folder = std::env::temp_dir().join(format!("rowl-bot-{}", std::process::id()));
    let run = |scenes: Vec<(String, Json)>| {
        let _ = std::fs::remove_dir_all(&folder);
        for (path, bytes) in files(scenes) {
            let path = folder.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        let report = folder.join("report.json");
        let bot = std::process::Command::new(env!("CARGO_BIN_EXE_rowl-storybot"))
            .args([&folder, &report])
            .output()
            .unwrap();
        let json = std::fs::read(&report).ok();
        let json = json.map(|bytes| serde_json::from_slice::<Json>(&bytes).unwrap());
        (bot.status.code(), json)
    };
    let (code, json) = run(vec![scene("a", &[], &[])]);
    assert_eq!(code, Some(0));
    assert_eq!(json.unwrap()["format"], "rowl.storybot-report/1");
    assert_eq!(
        run(vec![scene("a", &[], &[]), scene("b", &[], &[])]).0,
        Some(1)
    );
    assert_eq!(run(vec![scene("b", &[], &[])]).0, Some(2));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn every_side_of_the_dice_is_tried() {
    // Dice on entering, on a line and on choosing; the engine has to see the same ones.
    let code = "
        function on_enter() rowl.var_set('gold', math.random(3)) end
        function on_line(line)
            if line == 2 and math.random(4) == 4 then rowl.var_set('gold', 9) end
        end
        rowl.on('choice', function()
            if math.random(5) == 1 then rowl.var_set('gold', 10) end
        end)";
    let more = [
        script("a", &json!({"code": code})),
        choice("a", &[("go", "m", "")]),
    ];
    let next = [1, 2, 3, 9, 10].map(|gold| (format!("s{gold}"), format!("gold == {gold}")));
    let next: Vec<_> = next
        .iter()
        .map(|(to, when)| (&**to, Some(&**when)))
        .collect();
    let mut scenes = vec![scene("a", &more, &[]), scene("m", &[], &next)];
    scenes.extend(next.iter().map(|(name, _)| scene(name, &[], &[])));
    let report = run(scenes, Limits::default());
    assert_eq!(found(&report), [], "{}", report.text);
    assert_eq!(report.json["seen"]["scenes"], json!({"seen": 7, "all": 7}));
    // What seldom happens may have been missed.
    assert_eq!(report.json["complete"], false);
}

#[test]
fn mistakes_in_texts_are_told_with_their_scene() {
    let game = game(vec![scene("a", &[], &[])]).unwrap();
    let walk = explore(&game, Limits::default());
    let engine = play(&game, &walk, u64::MAX).unwrap();
    let wrong = |scene| TextProblem {
        scene,
        text: None,
        language: "ja".to_owned(),
        what: Mistake::Letters(['漢'].into()),
    };
    let scene: Id = id("a").parse().unwrap();
    let report = report(&game, &walk, &engine, &[wrong(Some(scene)), wrong(None)]);
    assert_eq!(found(&report), [pair("text", "a"), pair("text", "a name")]);
    let told = "- `text` a: no font has 漢; put one in assets/fonts (ja)\n";
    assert!(report.text.contains(told), "{}", report.text);
    assert_eq!(report.problems, 2);
}

#[test]
fn mods_are_played_and_taken_away() {
    let folder = std::env::temp_dir().join(format!("rowl-bot-{}", Id::new_v7()));
    let mut all = files(vec![scene("a", &[], &[("b", None)]), scene("b", &[], &[])]);
    let info = all.get_mut("project.rowl.json").unwrap();
    let mut project: Json = serde_json::from_slice(info).unwrap();
    project["mods"] = json!(["ada.end"]);
    *info = project.to_string().into_bytes();
    let own = json!({"id": "ada.end", "version": "1.0.0", "rowl_api": "1", "script": "end.luau"});
    let mut add =
        |path: &str, content: Vec<u8>| all.insert(format!("mods/ada.end/{path}"), content);
    add("mod.rowl.json", own.to_string().into_bytes());
    add(
        "assets/end.luau",
        "function on_enter() rowl.var_set('gold', 1) end".into(),
    );
    for (path, scene) in [scene("b", &[], &[("c", None)]), scene("c", &[], &[])] {
        add(&path, scene.to_string().into_bytes());
    }
    for (path, content) in all {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    let game = Game::open(&folder);
    std::fs::remove_dir_all(&folder).unwrap();
    let game = game.unwrap();
    let walk = explore(&game, Limits::default());
    let engine = play(&game, &walk, u64::MAX).unwrap();
    let report = report(&game, &walk, &engine, &[]);
    assert_eq!(found(&report), [], "{}", report.text);
    assert_eq!(report.json["seen"]["scenes"]["seen"], 3, "{}", report.json);
    // Without its first scene there is no game.
    assert_eq!(engine.deleted, 2);
}

#[test]
fn being_too_slow_is_a_way_too() {
    let mut ask = choice("a", &[("go", "b", ""), ("wait", "c", "")]);
    ask["components"][0]["data"]["seconds"] = 5.into();
    ask["components"][0]["data"]["options"][1]["late"] = "only".into();
    let ends = [scene("b", &[], &[]), scene("c", &[], &[])];
    let scenes = [vec![scene("a", &[ask], &[])], ends.to_vec()].concat();
    let report = run(scenes, Limits::default());
    assert_eq!(found(&report), []);
    assert_eq!(report.json["seen"]["options"], json!({"seen": 2, "all": 2}));
    assert_eq!(report.json["engine"]["ways"], 2);
}

#[test]
fn a_key_is_looked_for_before_the_door() {
    let spot = |name: &str, data: Json| {
        let component = json!({"id": id(name), "type": "rowl.hotspot", "data": data});
        json!({"id": id(&format!("{name}/object")), "name": name, "components": [component]})
    };
    let room = [
        spot(
            "door",
            json!({"text": "door", "to": id("b"), "item": id("key"), "takes": true}),
        ),
        spot(
            "carpet",
            json!({"text": "carpet", "gives": id("key"), "stays": true}),
        ),
        spot("window", json!({"text": "window", "to": id("c")})),
    ];
    let mut files = files(vec![
        scene("a", &room, &[]),
        scene("b", &[], &[]),
        scene("c", &[], &[]),
    ]);
    let items = json!({"format": "rowl.items/1", "items": [
        {"id": id("key"), "key": "key", "name": "Key"}]});
    files.insert("extras/items.json".into(), items.to_string().into_bytes());
    let bag = json!({"format": "rowl.variables/1", "variables": [{"id": id("bag"),
        "name": "inventory", "type": "list<string>", "default": [], "scope": "game"}]});
    files.insert("variables.json".into(), bag.to_string().into_bytes());
    let game = Game::new(files, Mods::default()).unwrap();
    let walk = explore(&game, Limits::default());
    let engine = play(&game, &walk, u64::MAX).unwrap();
    let report = report(&game, &walk, &engine, &[]);
    assert_eq!(found(&report), []);
    assert_eq!(report.json["seen"]["options"], json!({"seen": 3, "all": 3}));
    assert_eq!(report.json["seen"]["scenes"], json!({"seen": 3, "all": 3}));
}
