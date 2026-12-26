//! A game is played with mods, and goes on without them.
#![deny(unsafe_code)]

mod common;

use std::fs;
use std::sync::Arc;

use common::{Folder, id, line, object, project, scene, start};
use rowl_audio::Silence;
use rowl_game::{Files, Shelf, ShelfRules};
use rowl_platform::{MemoryStorage, RandomRead, RelPath, Storage};
use rowl_schema::Value;
use rowl_stage::{Menus, Play, Setup, Wish};
use rowl_ui::Way;
use rowl_vfs::{Content, SigningKey, write_package};
use serde_json::{Value as Json, json};

fn variable(name: &str, scope: &str) -> Json {
    json!({"id": id(name).to_string(), "name": name, "type": "int", "default": 0, "scope": scope})
}

fn variables(all: &[Json]) -> Json {
    json!({"format": "rowl.variables/1", "variables": all})
}

fn text(folder: &Folder, path: &str, text: &str) {
    let path = folder.0.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Two scenes with a picture, and the mods that it names.
fn game(test: &str, mods: &[&str]) -> Folder {
    let picture = json!({"image": "asset:images/sky.png"});
    let sky = |scene: &str| {
        object(
            scene,
            "sky",
            &[("transform", json!({})), ("sprite", picture.clone())],
        )
    };
    let folder = project(
        test,
        vec![
            scene("a", &[sky("a"), line("a")], &["b"]),
            scene("b", &[sky("b"), line("b")], &[]),
        ],
    );
    folder.write(
        "variables.json",
        variables(&[variable("gold", "game"), variable("ever", "persistent")]),
    );
    let path = folder.0.join("project.rowl.json");
    let mut info: Json = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    info["mods"] = json!(mods);
    fs::write(path, info.to_string()).unwrap();
    text(&folder, "assets/images/sky.png", "sky");
    text(&folder, "assets/images/sea.png", "sea");
    folder
}

fn add(folder: &Folder, id: &str, more: Json) {
    let mut all = json!({"id": id, "version": "1.2.0", "rowl_api": "^1"});
    all.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    folder.write(&format!("mods/{id}/mod.rowl.json"), all);
}

fn at(play: &Play) -> &str {
    &play.story().unwrap().scene().unwrap().doc().title
}

fn value(play: &Play, name: &str) -> Option<Value> {
    play.story().unwrap().variable(name).cloned()
}

#[test]
fn a_mod_changes_and_adds() {
    let folder = game("mod", &["ada.end", "ada.sky"]);
    add(&folder, "ada.sky", json!({}));
    text(&folder, "mods/ada.sky/assets/images/sky.png", "night");
    text(
        &folder,
        "mods/ada.sky/assets/locales/tr/images/sea.png",
        "deniz",
    );
    text(&folder, "mods/ada.sky/assets/fonts/Own.ttf", "font");
    add(&folder, "ada.end", json!({"load_after": ["ada.sky"]}));
    let (path, mut own) = scene("b", &[line("b")], &["c"]);
    own["title"] = json!("other");
    folder.write(&format!("mods/ada.end/{path}"), own);
    let (path, new) = scene("c", &[line("c")], &[]);
    folder.write(&format!("mods/ada.end/{path}"), new);
    text(&folder, "mods/ada.end/assets/images/sky.png", "red");
    // One that the project does not name, and one that says nothing.
    add(&folder, "ada.off", json!({}));
    text(&folder, "mods/ada.off/assets/images/sea.png", "off");
    text(&folder, "mods/broken/mod.rowl.json", "{");

    let plain = Files::open(&folder.0).unwrap();
    assert_eq!(
        plain
            .mods_inside()
            .unwrap()
            .iter()
            .filter(|one| one.is_err())
            .count(),
        1
    );
    assert_eq!(plain.asset("asset:images/sky.png").unwrap(), b"sky");
    let files = plain.with_own_mods().unwrap();
    let loaded: Vec<_> = files.mods().iter().map(|one| &*one.manifest().id).collect();
    assert_eq!(loaded, ["ada.sky", "ada.end"]);
    assert_eq!(files.asset("asset:images/sky.png").unwrap(), b"red");
    assert_eq!(files.asset("asset:images/sea.png").unwrap(), b"sea");
    files.speak(vec!["tr".to_owned()]);
    assert_eq!(files.asset("asset:images/sea.png").unwrap(), b"deniz");
    let fonts: Vec<_> = files.fonts().iter().map(ToString::to_string).collect();
    assert_eq!(fonts, ["assets/fonts/Own.ttf"]);

    let saves = Arc::default();
    let mut play = start(&folder, &saves, None).unwrap();
    for wanted in ["a", "other", "c"] {
        assert_eq!(at(&play), wanted);
        play.save("quick");
        play.advance();
        play.step(0.1);
    }
    // Without the mod there is no such scene any more, and the game goes on where it can.
    let mut info: Json =
        serde_json::from_slice(&fs::read(folder.0.join("project.rowl.json")).unwrap()).unwrap();
    info["mods"] = json!([]);
    folder.write("project.rowl.json", info);
    let mut play = start(&folder, &saves, None).unwrap();
    let slots = play.saves();
    let save = slots[0].content.as_ref().unwrap();
    let mods: Vec<_> = save
        .mods
        .iter()
        .map(|one| (&*one.id, &*one.version))
        .collect();
    assert_eq!(mods, [("ada.sky", "1.2.0"), ("ada.end", "1.2.0")]);
    play.load("quick");
    play.step(0.1);
    assert_eq!(at(&play), "b");
}

#[test]
fn every_mod_has_scripts_of_its_own() {
    let folder = game("script", &["ada.gold", "ada.hog", "ada.ever", "ada.last"]);
    let script = json!({"script": "scripts/main.luau"});
    add(&folder, "ada.gold", script.clone());
    text(
        &folder,
        "mods/ada.gold/assets/scripts/main.luau",
        "
        function on_enter() rowl.var_set('gold', rowl.var_get('gold') + 2) end
        rowl.on('line', function() rowl.var_set('ada_lines', rowl.var_get('ada_lines') + 1) end)",
    );
    folder.write(
        "mods/ada.gold/variables.json",
        variables(&[variable("ada_lines", "game")]),
    );
    // It wants everything, and gets only its own share. All at once: a slow computer would else
    // stop it for the time that it takes.
    add(&folder, "ada.hog", script.clone());
    text(
        &folder,
        "mods/ada.hog/assets/scripts/main.luau",
        "
        local all = string.rep('x', 1e9)",
    );
    add(&folder, "ada.ever", script.clone());
    text(
        &folder,
        "mods/ada.ever/assets/scripts/main.luau",
        "function on_enter() rowl.var_set('ever', 1) end",
    );
    let mut allowed = script;
    allowed["permissions"] = json!(["persistent_vars"]);
    add(&folder, "ada.last", allowed);
    text(
        &folder,
        "mods/ada.last/assets/scripts/main.luau",
        "
        function on_enter() rowl.var_set('ever', rowl.var_get('ever') + 5) print('here') end",
    );
    // Neither can it write into the scripts of the game.
    text(
        &folder,
        "assets/scripts/own.luau",
        "function on_enter() rowl.var_set('gold', 10) end",
    );
    text(
        &folder,
        "mods/ada.gold/assets/scripts/own.luau",
        "function on_enter() rowl.var_set('gold', 99) end",
    );
    let mut info: Json =
        serde_json::from_slice(&fs::read(folder.0.join("project.rowl.json")).unwrap()).unwrap();
    info["script"] = json!("scripts/own.luau");
    folder.write("project.rowl.json", info);

    let play = start(&folder, &Arc::default(), None).unwrap();
    assert_eq!(value(&play, "gold"), Some(Value::Int(12)));
    assert_eq!(value(&play, "ada_lines"), Some(Value::Int(1)));
    assert_eq!(value(&play, "ever"), Some(Value::Int(5)));
    let problems = play.problems();
    // The one that wants everything tries it again with the first line.
    let wanted = ["not enough memory", "persistent_vars", "not enough memory"];
    assert_eq!(problems.len(), 3, "{problems:?}");
    for (problem, wanted) in problems.iter().zip(wanted) {
        assert!(problem.contains(wanted), "{problems:?}");
    }
}

#[test]
fn a_mod_has_the_scripts_that_it_names() {
    let folder = game("shared", &["ada.lib", "ada.own", "ada.uses"]);
    let add_up = |by: i32| {
        format!("function on_enter() rowl.var_set('gold', rowl.var_get('gold') * 10 + {by}) end")
    };
    add(&folder, "ada.lib", json!({}));
    let lib = "scripts/lib.luau";
    text(&folder, &format!("mods/ada.lib/assets/{lib}"), &add_up(5));
    text(&folder, &format!("assets/{lib}"), &add_up(1));
    for (id, more) in [
        ("ada.own", json!([])),
        ("ada.uses", json!([{"id": "ada.lib", "version": "^1"}])),
    ] {
        add(&folder, id, json!({"script": lib, "depends": more}));
    }
    let play = start(&folder, &Arc::default(), None).unwrap();
    assert!(play.problems().is_empty(), "{:?}", play.problems());
    assert_eq!(value(&play, "gold"), Some(Value::Int(15)));
}

#[test]
fn the_story_asks_for_an_additional_package() {
    let folder = game("package", &["ada.more"]);
    let (path, mut own) = scene("a", &[line("a")], &["c", "b"]);
    own["flow"]["next"][0]["when"] = json!("has(installed_mods, 'ada.more')");
    folder.write(&path, own);
    // What only the script engine understands sees the same.
    let (path, mut own) = scene("b", &[line("b")], &["a", "c"]);
    own["flow"]["next"][0]["when"] =
        json!("table.find(installed_mods, 'ada.more') == nil and gold < 0");
    folder.write(&path, own);
    let (path, own) = scene("c", &[line("c")], &[]);
    folder.write(&path, own);
    let names = |all: &[&str]| {
        let all = all.iter().map(|one| Value::Text((*one).to_owned()));
        Some(Value::List(all.collect()))
    };
    let saves = Arc::default();
    let mut play = start(&folder, &saves, None).unwrap();
    // Only that it is not there.
    assert_eq!(play.problems().len(), 1, "{:?}", play.problems());
    assert_eq!(value(&play, "installed_mods"), names(&[]));
    play.save("before");
    for wanted in ["a", "b", "c"] {
        assert_eq!(at(&play), wanted);
        play.advance();
        play.step(0.1);
    }
    add(&folder, "ada.more", json!({}));
    let mut play = start(&folder, &saves, None).unwrap();
    assert!(play.problems().is_empty(), "{:?}", play.problems());
    // A save from before does not keep the old list.
    play.load("before");
    assert_eq!(value(&play, "installed_mods"), names(&["ada.more"]));
    for wanted in ["a", "c"] {
        assert_eq!(at(&play), wanted);
        play.advance();
        play.step(0.1);
    }
    let own = json!({"format": "rowl.variables/1", "variables": [
        {"id": id("mine").to_string(), "name": "installed_mods", "type": "int", "default": 3,
            "scope": "game"}]});
    folder.write("variables.json", own);
    // A game that has such a variable already keeps it.
    let play = start(&folder, &saves, None).unwrap();
    assert_eq!(value(&play, "installed_mods"), Some(Value::Int(3)));
}

#[test]
fn a_mod_brings_a_plugin() {
    let folder = game("plugin", &["ada.math", "ada.bad", "ada.gone", "ada.torn"]);
    let more = json!({"script": "main.luau", "plugin": "math.wasm"});
    add(&folder, "ada.math", more.clone());
    // Answers with the arguments it got.
    let plugin = r#"(module (memory (export "memory") 1)
        (func (export "rowl_alloc") (param i32) (result i32) i32.const 1024)
        (func (export "stop") (param i32 i32) (result i64) unreachable)
        (func (export "echo") (param i32 i32) (result i64)
            (i64.or (i64.shl (i64.extend_i32_u (local.get 0)) (i64.const 32))
                (i64.extend_i32_u (local.get 1)))))"#;
    let plugin = wat::parse_str(plugin).unwrap();
    fs::create_dir_all(folder.0.join("mods/ada.math/assets")).unwrap();
    fs::write(folder.0.join("mods/ada.math/assets/math.wasm"), plugin).unwrap();
    text(
        &folder,
        "mods/ada.math/assets/main.luau",
        "
        function on_enter()
            local all = rowl.call('echo', 40, {a = 'x'})
            assert(all[2].a == 'x')
            rowl.var_set('gold', all[1] + 2)
            assert(not pcall(rowl.call, 'stop'))
            assert(not pcall(rowl.call))
            rowl.call('none')
        end",
    );
    add(&folder, "ada.bad", more);
    text(&folder, "mods/ada.bad/assets/math.wasm", "no");
    text(
        &folder,
        "mods/ada.bad/assets/main.luau",
        "function on_enter() rowl.call('echo') end",
    );
    text(&folder, "mods/ada.torn/mod.rowl.json", "{");
    text(
        &folder,
        "assets/own.luau",
        "function on_enter() rowl.call('echo') end",
    );
    let path = folder.0.join("project.rowl.json");
    let mut info: Json = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    info["script"] = json!("own.luau");
    folder.write("project.rowl.json", info);

    let play = start(&folder, &Arc::default(), None).unwrap();
    let problems = play.problems();
    let wanted = [
        "the mod `ada.gone` is off: it is not there",
        "the mod `ada.torn` is off: `mod.rowl.json` cannot be read",
        "the mod `ada.bad`: the plugin cannot be read",
        "own.luau:1: `rowl.call`: there is no plugin",
        "ada.math/main.luau:8: `none`: the plugin has no function `none`",
        "ada.bad/main.luau:1: `echo`: the plugin cannot be read",
    ];
    assert_eq!(problems.len(), wanted.len(), "{problems:#?}");
    for wanted in wanted {
        assert!(
            problems.iter().any(|one| one.contains(wanted)),
            "{wanted}: {problems:#?}"
        );
    }
    // What went wrong later takes back what it did before.
    assert_eq!(value(&play, "gold"), Some(Value::Int(0)));
}

fn file(id: &str, more: Json) -> Box<dyn RandomRead> {
    let mut all = json!({"id": id, "version": "1.2.0", "rowl_api": "^1", "author": "Ada",
        "name": {"en": "Night", "tr": "Gece"}, "about": {"en": "Dark."}});
    all.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let mut out = Vec::new();
    let paths = vec![RelPath::new("mod.rowl.json").unwrap()];
    write_package(&mut out, &SigningKey::from_bytes(&[7; 32]), paths, |_| {
        let data = all.to_string().into_bytes();
        Ok(Content { data, zstd: None })
    })
    .unwrap();
    Box::new(out)
}

fn with_shelf(folder: &Folder, saves: &Arc<MemoryStorage>, language: &str) -> Play {
    let files = Files::open(&folder.0).unwrap();
    let saves = Arc::clone(saves) as Arc<dyn Storage>;
    let shelf = Shelf::open(Arc::clone(&saves), &files, ShelfRules::default()).unwrap();
    Play::open(Setup {
        languages: vec![language.to_owned()],
        files,
        saves,
        store: None,
        mods: Some(Arc::new(shelf)),
        device: id("device"),
        scene: None,
        speaker: Box::new(|_| Box::new(Silence)),
    })
    .unwrap()
}

/// What can be read on the screen.
fn seen(menus: &mut Menus) -> String {
    menus.view().unwrap().texts().join("|")
}

fn press(menus: &mut Menus, play: &mut Play, name: &str, id: &str) -> Option<Wish> {
    for _ in 0..40 {
        menus.go(Way::Next);
        let action = menus.view().unwrap().choose().unwrap();
        let meant = action.with.get("mod");
        if action.name == name && (id.is_empty() || meant == Some(&Value::Text(id.to_owned()))) {
            return menus.press(play);
        }
    }
    panic!("no button does {name} with {id}");
}

#[test]
fn the_player_adds_a_mod() {
    let folder = game("shelf", &["ada.sky"]);
    let path = folder.0.join("project.rowl.json");
    let mut info: Json = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    info["languages"] = json!(["en", "tr"]);
    folder.write("project.rowl.json", info);
    folder.write(
        "locales/tr.json",
        json!({"format": "rowl.locale/1", "locale": "tr", "entries": {}}),
    );
    add(&folder, "ada.sky", json!({}));
    text(&folder, "mods/ada.sky/assets/images/sky.png", "night");
    let saves = Arc::default();
    let mut play = with_shelf(&folder, &saves, "tr");
    let mut menus = Menus::at_title(&mut play);
    let texts = seen(&mut menus);
    assert!(texts.contains("Modlar"), "{texts}");
    press(&mut menus, &mut play, "open", "");
    menus.show(&play, "mods");
    let texts = seen(&mut menus);
    assert!(
        texts.contains("ada.sky|Oyunla geldi · 1.2.0|Açık"),
        "{texts}"
    );

    // One of a stranger comes with a question.
    let wants = json!({"permissions": ["persistent_vars"]});
    assert!(menus.add_mod(&play, file("eve.night", wants)));
    assert_eq!(menus.name(), Some("mod_ask"));
    let texts = seen(&mut menus);
    assert!(texts.contains("Bu mod açılsın mı?|Gece|Ada|"), "{texts}");
    assert!(texts.contains("Yapanın anahtarı: "), "{texts}");
    assert!(texts.contains("Bütün oyunlarda"), "{texts}");
    press(&mut menus, &mut play, "close", "");
    let texts = seen(&mut menus);
    assert!(texts.contains("Gece|Ada · 1.2.0|Dark.|Kapalı"), "{texts}");
    // The button asks as well.
    press(&mut menus, &mut play, "mod_on", "eve.night");
    assert_eq!(menus.name(), Some("mod_ask"));
    press(&mut menus, &mut play, "mod_trust", "eve.night");
    assert_eq!(menus.name(), Some("mods"));
    assert!(seen(&mut menus).contains("Gece|Ada · 1.2.0|Dark.|Açık"));
    let shelf = Arc::clone(play.shelf().unwrap());
    assert!(shelf.changed());
    press(&mut menus, &mut play, "mod_move", "eve.night");
    let first = |shelf: &Shelf| shelf.list()[0].manifest.id.clone();
    assert_eq!(first(&shelf), "eve.night");
    press(&mut menus, &mut play, "mod_on", "ada.sky");
    assert!(seen(&mut menus).contains("Oyunla geldi · 1.2.0|Kapalı"));

    // What cannot be added says why.
    assert!(menus.add_mod(&play, file("ada.sky", json!({}))));
    assert_eq!(menus.name(), Some("mods"));
    assert!(seen(&mut menus).contains("Bu mod oyunla geliyor"));

    // The game with it, and a save that knows.
    let mut play = with_shelf(&folder, &saves, "en");
    let ids: Vec<_> = play.files().mods().saved();
    assert_eq!(ids.len(), 1);
    assert_eq!(ids[0].id, "eve.night");
    let mut menus = Menus::at_title(&mut play);
    press(&mut menus, &mut play, "start", "");
    assert!(play.save_now("1", None));
    play.shelf().unwrap().settle();
    menus.show(&play, "mods");
    press(&mut menus, &mut play, "open", "eve.night");
    assert_eq!(menus.name(), Some("mod_remove"));
    assert!(seen(&mut menus).contains("Delete this mod?|Night"));
    press(&mut menus, &mut play, "mod_remove", "eve.night");
    assert_eq!(menus.name(), Some("mods"));
    assert!(!seen(&mut menus).contains("Night"));

    let mut play = with_shelf(&folder, &saves, "en");
    let mut menus = Menus::at_title(&mut play);
    menus.show(&play, "saves");
    let texts = seen(&mut menus);
    assert!(texts.contains("Missing mods: eve.night"), "{texts}");
}

#[test]
fn a_mod_says_why_it_is_off() {
    let folder = game("why", &["ada.sky"]);
    let needs = json!({"depends": [{"id": "ada.more", "version": "^2"}]});
    add(&folder, "ada.sky", needs);
    let saves: Arc<MemoryStorage> = Arc::default();
    let trying = RelPath::new("mods/trying").unwrap();
    saves.write(&trying, b"1").unwrap();
    let mut play = with_shelf(&folder, &saves, "en");
    assert_eq!(play.problems().len(), 1, "{:?}", play.problems());
    let mut menus = Menus::at_title(&mut play);
    menus.show(&play, "mods");
    let texts = seen(&mut menus);
    assert!(texts.contains("It also needs: ada.more ^2"), "{texts}");
    assert!(
        texts.contains("The game did not start with the mods last time"),
        "{texts}"
    );
}
