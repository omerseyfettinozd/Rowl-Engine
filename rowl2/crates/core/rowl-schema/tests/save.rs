//! Saves, profiles, variable operations and mod layers.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_schema::{
    Chapter, ComponentSchema, Document, Kind, ModInfo, Position, Profile, Project, ProjectFile,
    ProjectSet, ResumeVia, Save, Scope, Value, VarOp, VarType, Variables, kind_of_path,
};
use rowl_util::Id;

fn id(n: i64) -> Id {
    Id::legacy_node("3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap(), n)
}

fn save(text: &str) -> Save {
    let head = format!(
        r#"{{"format":"rowl.save/1","save_id":"{0}","device_id":"{0}","game_id":"{0}","saved_at":"2026-12-23T10:00:00Z","#,
        id(0)
    );
    Save::from_json(format!("{head}{text}}}").as_bytes()).unwrap()
}

fn value(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

fn kind(text: &str) -> VarType {
    text.parse().unwrap()
}

type Files = Vec<(String, Vec<u8>)>;

fn load(layers: &[Files]) -> ProjectSet {
    let layer = |files: &'static Files| files.iter().map(|(p, b)| (p.as_str(), b.as_slice()));
    let layers: &'static [Files] = Box::leak(layers.to_vec().into_boxed_slice());
    let info = |at| ModInfo {
        id: format!("test.mod{at}"),
        ..ModInfo::default()
    };
    let mods = layers.iter().zip(0..).skip(1);
    let mods = mods.map(|(files, at)| (Arc::new(info(at)), layer(files)));
    ProjectSet::load_with_mods(layer(&layers[0]), mods.collect())
}

fn scene(n: i64, title: &str) -> Vec<u8> {
    format!(
        r#"{{"format":"rowl.scene/1","id":"{}","title":"{title}","chapter":"{}"}}"#,
        id(n),
        id(100)
    )
    .into_bytes()
}

fn story(scenes: &[i64], chapter_start: i64, game_start: i64, redirects: &str) -> Files {
    let mut project = Project::new("x");
    project.start_scene = Some(id(game_start));
    let chapter = format!(
        r#"{{"format":"rowl.chapter/1","id":"{}","title":"c","start_scene":"{}","order":0}}"#,
        id(100),
        id(chapter_start)
    );
    let redirects = format!(r#"{{"format":"rowl.redirects/1","redirects":{{{redirects}}}}}"#);
    let mut files = vec![
        ("project.rowl.json".to_owned(), project.to_json()),
        ("chapters/a/chapter.json".to_owned(), chapter.into_bytes()),
        ("redirects.json".to_owned(), redirects.into_bytes()),
    ];
    for n in scenes {
        files.push((format!("chapters/a/s{n}.scene.json"), scene(*n, "s")));
    }
    files
}

#[test]
fn saves_and_profiles_survive_with_unknown_fields() {
    let line = id(7);
    let read = save(&format!(
        r#""playtime_s":4211.5,"position":{{"scene":"{0}","line":"{line}","line_index":3,"new":1}},"variables":{{"{0}":12}},"state":{{"{0}":{{"visible":false}}}},"audio":{{"music":{{"asset":"asset:a.ogg","position_s":31.2}}}},"trail":["{0}"],"history":[{{"scene":"{0}","line":"{line}"}}],"rollback":[{{"position":{{"scene":"{0}"}},"audio":{{"music":null}},"x":1}}],"later":true"#,
        id(1)
    ));
    assert_eq!(Save::from_json(&read.to_json()).unwrap(), read);
    assert_eq!(read.extra["later"], Value::Bool(true));
    assert_eq!(read.position.extra["new"], Value::Int(1));
    assert_eq!(read.position.line, Some(line));

    let profile = format!(
        r#"{{"format":"rowl.player-profile/1","profile_id":"{0}","game_id":"{0}","settings":{{"text_scale":1.25}},"unlocked_extras":{{"{0}":{{"unlocked_at":"2026-12-23T10:00:00Z"}}}},"later":[]}}"#,
        id(1)
    );
    let profile = Profile::from_json(profile.as_bytes()).unwrap();
    assert_eq!(Profile::from_json(&profile.to_json()).unwrap(), profile);
    assert_eq!(profile.unlocked_extras.len(), 1);
}

#[test]
fn player_files_are_not_project_files() {
    for path in [
        "save-1.json",
        "player-profile.json",
        ".rowl/sync/state.json",
        ".rowl/sync/project.rowl.json",
    ] {
        assert_eq!(kind_of_path(path), None, "{path}");
    }
    let minimal = save(&format!(r#""position":{{"scene":"{}"}}"#, id(1)));
    assert!(ProjectFile::from_json(Kind::Save, &minimal.to_json()).is_err());
    assert!(Project::from_json(&minimal.to_json()).is_err());
}

#[test]
fn a_changed_story_still_finds_a_way_on() {
    let at = |scene: i64, trail: &[i64]| {
        let trail: Vec<String> = trail.iter().map(|n| format!("\"{}\"", id(*n))).collect();
        save(&format!(
            r#""position":{{"chapter":"{}","scene":"{}"}},"trail":[{}]"#,
            id(100),
            id(scene),
            trail.join(",")
        ))
    };
    let resume = |files: Files, save: &Save| load(&[files]).resume(save).map(|r| (r.scene, r.via));
    let to = format!(r#""{}":"{}""#, id(9), id(3));
    let files = |redirects: &str| story(&[1, 2, 3, 4], 1, 2, redirects);
    let trail = at(9, &[3, 4, 8, 9]);
    assert_eq!(
        resume(files(&to), &at(4, &[3])),
        Some((id(4), ResumeVia::Exact))
    );
    assert_eq!(
        resume(files(&to), &trail),
        Some((id(3), ResumeVia::Redirect))
    );
    assert_eq!(resume(files(""), &trail), Some((id(4), ResumeVia::Trail)));
    assert_eq!(
        resume(files(""), &at(9, &[8])),
        Some((id(1), ResumeVia::ChapterStart))
    );
    assert_eq!(
        resume(story(&[2], 1, 2, ""), &at(9, &[])),
        Some((id(2), ResumeVia::GameStart))
    );
    // The start scenes follow redirects as well.
    let moved = format!(r#""{}":"{}""#, id(1), id(4));
    assert_eq!(
        resume(story(&[4], 1, 2, &moved), &at(9, &[])),
        Some((id(4), ResumeVia::ChapterStart))
    );
    assert_eq!(resume(story(&[], 1, 2, ""), &trail), None);
}

#[test]
fn a_deleted_line_continues_at_the_nearest() {
    let position = |line: Option<i64>, line_index: u32| Position {
        chapter: None,
        scene: id(1),
        line: line.map(id),
        line_index,
        extra: BTreeMap::new(),
    };
    let lines = [id(1), id(2), id(3)];
    assert_eq!(position(Some(3), 0).line_in(&lines), 2);
    assert_eq!(position(Some(9), 1).line_in(&lines), 1);
    assert_eq!(position(Some(9), 7).line_in(&lines), 2);
    assert_eq!(position(None, u32::MAX).line_in(&[]), 0);
}

#[test]
fn variables_follow_their_declaration() {
    let declare = |n, kind: &str, default: &str, scope: &str| {
        format!(
            r#"{{"id":"{}","name":"v{n}","type":"{kind}","default":{default}{scope}}}"#,
            id(n)
        )
    };
    let text = [
        declare(1, "int", "5", ""),
        declare(2, "int", "6", ""),
        declare(3, "float", "7", ""),
        declare(4, "bool", "true", r#","scope":"persistent""#),
    ];
    let text = format!(
        r#"{{"format":"rowl.variables/1","variables":[{}]}}"#,
        text.join(",")
    );
    let variables = Variables::from_json(text.as_bytes()).unwrap();
    let saved = [
        (id(1), value(r#""10""#)),
        (id(2), value("[]")),
        (id(4), value("false")),
        (id(8), value("1")),
    ];
    let saved: BTreeMap<_, _> = saved.into_iter().collect();
    let game: Vec<_> = variables.restore(Scope::Game, &saved).into_iter().collect();
    let mut expected = vec![
        (id(1), Value::Int(10)),
        (id(2), Value::Int(6)),
        (id(3), Value::Float(7.0)),
    ];
    expected.sort_by_key(|(id, _)| *id);
    assert_eq!(game, expected);
    let kept = variables.restore(Scope::Persistent, &saved);
    assert_eq!(
        kept.into_iter().collect::<Vec<_>>(),
        [(id(4), Value::Bool(false))]
    );
}

#[test]
fn values_convert_only_when_it_makes_sense() {
    for (to, from, expected) in [
        ("int", "12.9", "12"),
        ("int", "-12.9", "-12"),
        ("int", "9.3e18", "null"),
        ("int", "9223372036854775808.0", "null"),
        ("int", "-9223372036854775808.0", "-9223372036854775808"),
        ("int", "true", "1"),
        ("int", r#""2.5""#, "2"),
        ("int", r#""x""#, "null"),
        ("float", "3", "3.0"),
        ("float", r#""3.5""#, "3.5"),
        ("float", r#""inf""#, "null"),
        ("bool", "1", "true"),
        ("bool", "0", "false"),
        ("bool", "2", "null"),
        ("bool", r#""true""#, "true"),
        ("string", "3", r#""3""#),
        ("string", "true", r#""true""#),
        ("string", "1.5", r#""1.5""#),
        (
            "string",
            "18446744073709551615",
            r#""18446744073709551615""#,
        ),
        ("list<string>", "[1, true]", r#"["1","true"]"#),
        ("list<int>", r#"["1","x"]"#, "null"),
        (
            "map<string,float>",
            r#"{"a":1,"b":"2"}"#,
            r#"{"a":1.0,"b":2.0}"#,
        ),
        ("map<string,int>", r#"{"a":[]}"#, "null"),
        ("list<int>", "1", "null"),
    ] {
        let found = kind(to).convert(&value(from)).unwrap_or(Value::Null);
        assert_eq!(found, value(expected), "{from} as {to}");
    }
}

#[test]
fn operations_change_only_what_fits() {
    for (of, before, op, key, by, after) in [
        ("int", "5", "set", "", "7", Some("7")),
        ("int", "5", "add", "", "3", Some("8")),
        ("int", "5", "sub", "", "8", Some("-3")),
        (
            "int",
            "9223372036854775807",
            "add",
            "",
            "1",
            Some("9223372036854775807"),
        ),
        (
            "int",
            "-9223372036854775808",
            "sub",
            "",
            "1",
            Some("-9223372036854775808"),
        ),
        ("int", "5", "add", "", "1.5", None),
        ("int", "5", "toggle", "", "null", None),
        ("float", "1.5", "add", "", "1", Some("2.5")),
        ("float", "1.5", "sub", "", "1", Some("0.5")),
        (
            "float",
            "1.7e308",
            "add",
            "",
            "1.7e308",
            Some("1.7976931348623157e308"),
        ),
        ("float", "1.5", "set", "", "2", Some("2.0")),
        ("bool", "true", "toggle", "", "null", Some("false")),
        ("bool", "true", "add", "", "true", None),
        ("string", r#""a""#, "add", "", r#""b""#, None),
        ("list<float>", "[]", "push", "", "1", Some("[1.0]")),
        ("list<int>", "[1]", "push", "", r#""x""#, None),
        ("list<int>", "[1,2,1]", "remove", "", "1", Some("[2,1]")),
        ("list<int>", "[1]", "remove", "", "9", Some("[1]")),
        ("list<int>", "[1]", "set_key", "a", "9", None),
        (
            "map<string,int>",
            r#"{"a":1}"#,
            "set_key",
            "b",
            "2",
            Some(r#"{"a":1,"b":2}"#),
        ),
        (
            "map<string,int>",
            r#"{"a":1}"#,
            "set_key",
            "a",
            "true",
            None,
        ),
        (
            "map<string,int>",
            r#"{"a":1}"#,
            "remove",
            "a",
            "null",
            Some("{}"),
        ),
        ("map<string,int>", r#"{"a":1}"#, "push", "", "1", None),
        ("list<float>", "[]", "set", "", "[1,2.5]", Some("[1.0,2.5]")),
        (
            "map<string,float>",
            "{}",
            "set",
            "",
            r#"{"a":18446744073709551615}"#,
            Some(r#"{"a":18446744073709551615.0}"#),
        ),
    ] {
        let mut current = value(before);
        let op: VarOp = op.parse().unwrap();
        let done = kind(of).apply(&mut current, op, key, &value(by));
        assert_eq!(done.is_ok(), after.is_some(), "{of} {op:?} {by}: {done:?}");
        assert_eq!(current, value(after.unwrap_or(before)), "{of} {op:?} {by}");
    }
    assert!("Set".parse::<VarOp>().is_err());
    let error = |op, by: &str| {
        kind("int")
            .apply(&mut Value::Int(1), op, "", &value(by))
            .unwrap_err()
            .to_string()
    };
    assert_eq!(error(VarOp::Toggle, "1"), "`toggle` does not work on `int`");
    assert_eq!(
        error(VarOp::SetKey, "1"),
        "`set_key` does not work on `int`"
    );
    assert_eq!(
        error(VarOp::Set, "true"),
        "value of `set` does not fit `int`"
    );
}

#[test]
fn only_saved_fields_enter_a_save() {
    let schema = ComponentSchema::from_json(
        br#"{"format":"rowl.component-schema/1","type":"a.b","version":1,"label":"L","fields":[
        {"name":"seen","type":"bool","saved":true},{"name":"mood","type":"string","saved":true},{"name":"image","type":"string"}]}"#,
    )
    .unwrap();
    let Value::Map(data) = value(r#"{"seen":true,"mood":3,"image":"x","new":1}"#) else {
        panic!()
    };
    let part = schema.saved_part(&data);
    assert_eq!(
        part.into_iter().collect::<Vec<_>>(),
        [("seen".to_owned(), Value::Bool(true))]
    );
}

#[test]
fn a_mod_replaces_by_path_or_id_and_adds_the_rest() {
    let variables = |list: &str| {
        format!(r#"{{"format":"rowl.variables/1","variables":[{list}]}}"#).into_bytes()
    };
    let variable = |n: i64, name: &str| {
        format!(
            r#"{{"id":"{}","name":"{name}","type":"int","default":0}}"#,
            id(n)
        )
    };
    let locale = |list: &str| {
        format!(r#"{{"format":"rowl.locale/1","locale":"tr","entries":{{{list}}}}}"#).into_bytes()
    };
    let entry = |n: i64, text: &str| format!(r#""{}":{{"text":"{text}"}}"#, id(n));
    let mut base = story(&[1, 2], 1, 2, &format!(r#""{}":"{}""#, id(50), id(1)));
    base.push((
        "variables.json".into(),
        variables(&[variable(20, "a"), variable(21, "b")].join(",")),
    ));
    base.push((
        "locales/tr.json".into(),
        locale(&[entry(30, "x"), entry(31, "y")].join(",")),
    ));
    let base_name = ProjectSet::project(&load(&[base.clone()])).unwrap().clone();

    let mut addon = story(&[], 1, 2, &format!(r#""{}":"{}""#, id(51), id(3)));
    addon.push(("chapters/mod/s1.scene.json".into(), scene(1, "mod")));
    addon.push(("chapters/a/s3.scene.json".into(), scene(3, "new")));
    addon.push((
        "variables.json".into(),
        variables(&[variable(21, "b"), variable(22, "d")].join(",")),
    ));
    addon.push((
        "locales/tr.json".into(),
        locale(&[entry(31, "z"), entry(32, "w")].join(",")),
    ));
    let set = load(&[base.clone(), addon]);
    assert_eq!(set.problems(), []);
    assert_eq!(set.project(), Some(&base_name));
    assert_eq!(set.path_of(id(1)), Some("chapters/mod/s1.scene.json"));
    assert_eq!(set.scene(id(1)).unwrap().title, "mod");
    assert_eq!(set.scene(id(2)).unwrap().title, "s");
    assert_eq!(set.scene(id(3)).unwrap().title, "new");
    assert_eq!(
        (set.resolve_scene(id(50)), set.resolve_scene(id(51))),
        (Some(id(1)), Some(id(3)))
    );
    let Some(ProjectFile::Variables(found)) = set.file("variables.json") else {
        panic!()
    };
    assert_eq!(
        found
            .variables
            .iter()
            .map(|v| v.name.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "d"]
    );
    let Some(ProjectFile::Locale(found)) = set.file("locales/tr.json") else {
        panic!()
    };
    let text = |n| found.entries[&id(n)].text.as_str();
    assert_eq!([text(30), text(31), text(32)], ["x", "z", "w"]);

    // A mod's chapter does not replace a scene, and its own double ids are reported.
    let twice = vec![
        ("chapters/m/a.scene.json".to_owned(), scene(1, "m1")),
        ("chapters/m/b.scene.json".to_owned(), scene(1, "m2")),
    ];
    let set = load(&[base.clone(), twice]);
    assert_eq!(set.problems().len(), 1);
    assert_eq!(set.problems()[0].code().as_str(), "schema.duplicate_id");
    let same_id = format!(
        r#"{{"format":"rowl.chapter/1","id":"{}","title":"c","order":1}}"#,
        id(1)
    );
    assert!(Chapter::from_json(same_id.as_bytes()).is_ok());
    let set = load(&[
        base,
        vec![("chapters/m/chapter.json".to_owned(), same_id.into_bytes())],
    ]);
    assert!(set.scene(id(1)).is_some());
}

#[test]
fn every_file_with_an_identity_can_move() {
    let file = |kind: &str, rest: &str| {
        format!(r#"{{"format":"rowl.{kind}/1","id":"{}"{rest}}}"#, id(70)).into_bytes()
    };
    for (kind, rest, old, new) in [
        (
            "chapter",
            r#","title":"t","order":1"#,
            "chapters/x/chapter.json",
            "chapters/y/chapter.json",
        ),
        (
            "scene",
            r#","title":"t","chapter":"00000000-0000-7000-8000-000000000000""#,
            "chapters/x/a.scene.json",
            "chapters/x/b.scene.json",
        ),
        (
            "character",
            r#","name":"t""#,
            "characters/a.character.json",
            "characters/b.character.json",
        ),
        (
            "style",
            r#","name":"t""#,
            "styles/a.style.json",
            "styles/b.style.json",
        ),
        (
            "screen",
            r#","name":"t""#,
            "ui/a.screen.json",
            "ui/b.screen.json",
        ),
    ] {
        let bytes = file(kind, rest);
        let set = load(&[
            vec![(old.to_owned(), bytes.clone())],
            vec![(new.to_owned(), bytes)],
        ]);
        let paths: Vec<_> = set.files().map(|(path, _)| path).collect();
        assert_eq!(paths, [new], "{kind}: {:?}", set.problems());
    }
    // The first mod gave the old path to another scene; moving that one's id must not touch it.
    let at = |path: &str, n| vec![(path.to_owned(), scene(n, "t"))];
    let set = load(&[
        at("chapters/x/a.scene.json", 1),
        at("chapters/x/a.scene.json", 2),
        at("chapters/x/b.scene.json", 1),
    ]);
    assert!(set.scene(id(1)).is_some() && set.scene(id(2)).is_some());
}

#[test]
fn a_mod_stays_within_its_bounds() {
    let text = |text: String| text.into_bytes();
    let variables = |all: &[(i64, &str)]| {
        let one = |(n, name): &(i64, &str)| {
            format!(
                r#"{{"id":"{}","name":"{name}","type":"int","default":0}}"#,
                id(*n)
            )
        };
        let all: Vec<_> = all.iter().map(one).collect();
        let head = r#"{"format":"rowl.variables/1","variables":["#;
        text(format!("{head}{}]}}", all.join(",")))
    };
    let schema = |name: &str| {
        text(format!(
            r#"{{"format":"rowl.component-schema/1","type":"{name}","version":1,"label":"x","fields":[]}}"#
        ))
    };
    let mut base = story(&[1, 2], 1, 1, "");
    base.push((
        "variables.json".to_owned(),
        variables(&[(50, "gold"), (51, "key"), (52, "map")]),
    ));
    let addon: Files = vec![
        (
            "variables.json".to_owned(),
            text(
                String::from_utf8(variables(&[
                    (50, "coins"),
                    (51, "key"),
                    (52, "map"),
                    (60, "key"),
                    (61, "boat"),
                ]))
                .unwrap()
                .replacen(
                    r#""key","type":"int","default":0"#,
                    r#""key","type":"int","default":7"#,
                    1,
                )
                // For it alone it would be one that anybody may change.
                .replace(
                    r#""map","type":"int""#,
                    r#""map","type":"int","scope":"persistent""#,
                ),
            ),
        ),
        ("schemas/own.json".to_owned(), schema("test.mod1.boat")),
        ("schemas/other.json".to_owned(), schema("test.mod10.boat")),
        ("chapters/a/s2.scene.json".to_owned(), scene(2, "new")),
    ];
    let set = load(&[base, addon]);
    assert_eq!(set.mods().len(), 1);
    let owner = |path: &str| set.owner_of(path).map(|owner| owner.id.as_str());
    assert_eq!(owner("chapters/a/s2.scene.json"), Some("test.mod1"));
    assert_eq!(owner("schemas/own.json"), Some("test.mod1"));
    assert_eq!(owner("chapters/a/s1.scene.json"), None);
    assert_eq!(owner("variables.json"), None);
    assert!(set.file("schemas/other.json").is_none());
    let Some(ProjectFile::Variables(all)) = set.file("variables.json") else {
        panic!("no variables")
    };
    let names: Vec<_> = all.variables.iter().map(|one| &*one.name).collect();
    assert_eq!(names, ["gold", "key", "map", "boat"]);
    assert_eq!(all.variables[1].default, Value::Int(7));
    assert_eq!(all.variables[2].scope, Scope::Game);
    let told = set.problems().iter();
    let told: Vec<_> = told
        .map(|one| (one.path(), one.code().as_str(), one.what()))
        .collect();
    let wanted = [
        (
            "mods/test.mod1/schemas/other.json",
            "schema.foreign_type",
            Some("test.mod10.boat"),
        ),
        (
            "mods/test.mod1/variables.json",
            "schema.taken_name",
            Some("coins"),
        ),
        (
            "mods/test.mod1/variables.json",
            "schema.taken_name",
            Some("map"),
        ),
        (
            "mods/test.mod1/variables.json",
            "schema.taken_name",
            Some("key"),
        ),
    ];
    assert_eq!(told, wanted);
}
