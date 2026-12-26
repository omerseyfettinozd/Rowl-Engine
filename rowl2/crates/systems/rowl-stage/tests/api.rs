//! What mods, scripts and screens can rely on is written down, and nobody takes it away by mistake.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rowl_game::Permission;
use rowl_schema::Kind;
use rowl_script::{ALONE, HANDLERS, ROWL, definitions};
use rowl_stage::{SCREEN_PARTS, STYLE_PARTS};
use serde_json::{Map, Value, json};

fn at(path: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    root.join(path)
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// The fields of a schema by name, with their type and what they can be.
fn fields(all: &Value) -> Value {
    let all = all.as_array().into_iter().flatten().map(|field| {
        let mut own = Map::from_iter([("type".to_owned(), field["type"].clone())]);
        for more in ["values", "fields", "items"] {
            match field.get(more) {
                Some(inside) if inside.pointer("/0/name").is_some() => {
                    own.insert(more.to_owned(), fields(inside));
                }
                Some(inside) => {
                    own.insert(more.to_owned(), inside.clone());
                }
                None => {}
            }
        }
        (
            field["name"].as_str().unwrap().to_owned(),
            Value::Object(own),
        )
    });
    Value::Object(all.collect())
}

/// Things that have a name and fields.
fn parts(all: &Value) -> Value {
    let all = all.as_array().into_iter().flatten();
    let all = all.map(|one| {
        let name = one["name"].as_str().unwrap().to_owned();
        (name, fields(&one["fields"]))
    });
    Value::Object(all.collect())
}

fn surface() -> Value {
    let types = |all: &[(&str, &str)]| -> Value {
        let all = all
            .iter()
            .map(|(name, kind)| ((*name).to_owned(), json!(kind)));
        Value::Object(all.collect())
    };
    let names = rowl_script::names().unwrap();
    let own = ["rowl", "signatures", "moments", "channels", "sound"];
    let luau = names
        .iter()
        .filter(|(name, _)| !own.contains(&name.as_str()));
    let mut components = Map::new();
    for entry in fs::read_dir(at("schemas")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ending| ending == "json") {
            let schema = read(&path);
            let name = schema["type"].as_str().unwrap().to_owned();
            let own = json!({"version": schema["version"], "fields": fields(&schema["fields"])});
            components.insert(name, own);
        }
    }
    let files = Kind::ALL.iter();
    let files = files.map(|kind| (kind.name().to_owned(), json!(kind.version())));
    let screens: Value = serde_json::from_str(SCREEN_PARTS).unwrap();
    let styles: Value = serde_json::from_str(STYLE_PARTS).unwrap();
    json!({
        "version": rowl_game::API,
        "scripts": {
            "rowl": types(&ROWL),
            "alone": types(&ALONE),
            "handlers": types(&HANDLERS),
            "moments": names["moments"],
            "channels": names["channels"],
            "changes": names["changes"],
            "sound": names["sound"],
            "luau": luau.collect::<BTreeMap<_, _>>(),
            "variables": [rowl_story::INSTALLED_MODS],
        },
        "permissions": Permission::ALL.map(Permission::name),
        "components": components,
        "files": files.collect::<Map<_, _>>(),
        "screens": {
            "parts": parts(&screens["groups"]),
            "actions": parts(&screens["actions"]),
            "styles": parts(&styles["groups"]),
        },
    })
}

/// Every single thing that can be relied on. The order of a list means nothing.
fn leaves(path: &str, value: &Value, all: &mut BTreeMap<String, String>) {
    match value {
        Value::Object(inside) => {
            all.insert(format!("{path}/"), String::new());
            for (name, value) in inside {
                leaves(&format!("{path}/{name}"), value, all);
            }
        }
        Value::Array(inside) => {
            for value in inside {
                all.insert(format!("{path}/{value}"), String::new());
            }
        }
        value => {
            all.insert(path.to_owned(), value.to_string());
        }
    }
}

/// Whether a function only got more parameters at its end that nobody has to give.
fn only_longer(old: &str, new: &str) -> bool {
    let split = |kind: &str| -> Option<(String, String)> {
        let (inside, returns) = kind.trim_matches('"').rsplit_once(") -> ")?;
        Some((inside.strip_prefix('(')?.to_owned(), returns.to_owned()))
    };
    let (Some((old, gave)), Some((new, gives))) = (split(old), split(new)) else {
        return false;
    };
    let Some(more) = new.strip_prefix(&old).filter(|_| gave == gives) else {
        return false;
    };
    let more = if old.is_empty() {
        Some(more)
    } else {
        more.strip_prefix(", ")
    };
    more.is_some_and(|more| more.split(", ").all(|one| one.ends_with('?')))
}

/// What is new, and what is not there any more or is something else.
fn differences(old: &Value, new: &Value) -> (Vec<String>, Vec<String>) {
    let all = |value: &Value| {
        let mut all = BTreeMap::new();
        leaves("", value, &mut all);
        all.remove("/version");
        all
    };
    let (old, new) = (all(old), all(new));
    let (mut added, mut broken) = (Vec::new(), Vec::new());
    for (path, was) in &old {
        match new.get(path) {
            Some(is) if is == was => {}
            Some(is) if only_longer(was, is) => added.push(path.clone()),
            _ => broken.push(path.clone()),
        }
    }
    added.extend(new.into_keys().filter(|path| !old.contains_key(path)));
    (added, broken)
}

/// Why the version does not fit what has changed since `old` was given to players.
fn wrong_version(old: &Value, new: &Value) -> Option<String> {
    let version = |api: &Value| -> (u64, u64) {
        let text = api["version"].as_str().unwrap();
        let mut numbers = text.split('.').map(|part| part.parse().unwrap());
        (numbers.next().unwrap(), numbers.next().unwrap())
    };
    let (was, is) = (version(old), version(new));
    let (added, broken) = differences(old, new);
    if !broken.is_empty() && is.0 <= was.0 {
        return Some(format!(
            "mods rely on these, so the first number has to grow: {broken:?}"
        ));
    }
    if !added.is_empty() && is <= was {
        return Some(format!(
            "these are new, so the second number has to grow: {added:?}"
        ));
    }
    None
}

#[test]
fn the_api_is_written_down() {
    let (json, luau) = (at("api/rowl-api.json"), at("api/rowl.d.luau"));
    let now = surface();
    if std::env::var_os("ROWL_BLESS").is_some() {
        fs::write(&json, serde_json::to_string_pretty(&now).unwrap() + "\n").unwrap();
        fs::write(&luau, definitions()).unwrap();
    }
    let written = read(&json);
    let (added, broken) = differences(&written, &now);
    assert!(
        written == now,
        "new: {added:?}\ngone or changed: {broken:?}\n\
         if that is meant: ROWL_BLESS=1 cargo test -p rowl-stage --test api"
    );
    assert_eq!(fs::read_to_string(&luau).unwrap(), definitions());
    let released = at("api/released.json");
    if released.is_file() {
        assert_eq!(wrong_version(&read(&released), &now), None);
    }
}

#[test]
fn the_types_are_luau() {
    // The compiler of the engine knows no `declare`, but all types behind it.
    let text = definitions().replace("declare rowl: {", "type Rowl = {");
    let lines = text.lines().filter(|line| !line.starts_with("declare "));
    let text: Vec<_> = lines.collect();
    assert_eq!(rowl_script::check(&text.join("\n")), None);
    for (name, kind) in ALONE.iter().chain(&HANDLERS) {
        let text = format!("type T = {kind}");
        assert_eq!(rowl_script::check(&text), None, "{name}");
    }
}

#[test]
fn nothing_is_taken_away_unseen() {
    let api = |version: &str, scripts: Value| json!({"version": version, "scripts": scripts});
    let old = json!({"play": "(a: string) -> ()", "go": "() -> ()", "moments": ["enter", "line"]});
    let with = |name: &str, value: Value| {
        let mut new = old.clone();
        new[name] = value;
        new
    };
    let check = |version: &str, scripts: &Value| {
        wrong_version(&api("1.2.0", old.clone()), &api(version, scripts.clone()))
    };
    assert_eq!(
        check("1.2.0", &with("moments", json!(["line", "enter"]))),
        None
    );

    for (more, name) in [
        (with("stop", json!("() -> ()")), "/scripts/stop"),
        (with("moments", json!(["enter", "line", "exit"])), "exit"),
        (with("play", json!("(a: string, b: number?) -> ()")), "play"),
        (with("go", json!("(b: number?, c: any?) -> ()")), "go"),
    ] {
        let why = check("1.2.9", &more).unwrap();
        assert!(why.contains("second") && why.contains(name), "{why}");
        assert_eq!(check("1.3.0", &more), None);
        assert_eq!(check("2.0.0", &more), None);
    }
    for less in [
        with("moments", json!(["enter"])),
        json!({"go": "() -> ()", "moments": ["enter", "line"]}),
        with("play", json!("(a: string, b: number) -> ()")),
        with("play", json!("(a: string?) -> ()")),
        with("play", json!("(a: string) -> string")),
        with("play", json!("(a: number) -> ()")),
        with("play", json!({"now": "a table"})),
    ] {
        let why = check("1.3.0", &less).unwrap();
        assert!(why.contains("first"), "{why}");
        assert_eq!(check("2.0.0", &less), None);
    }
}
