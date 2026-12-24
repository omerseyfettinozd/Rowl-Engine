//! The mods that a player installs for a game.
#![deny(unsafe_code)]

use std::sync::Arc;

use rowl_game::{Files, NotInstalled, Shelf, ShelfMod, ShelfRules};
use rowl_mods::Why;
use rowl_platform::{MemoryStorage, RelPath, Storage};
use rowl_util::Id;
use rowl_vfs::{Content, SigningKey, write_package};
use serde_json::{Value as Json, json};

const GAME: &str = "01890a5d-ac96-774b-bcce-b302099a8057";

fn path(path: &str) -> RelPath {
    RelPath::new(path).unwrap()
}

fn package(key: u8, files: &[(&str, Json)]) -> Vec<u8> {
    let mut out = Vec::new();
    let paths = files.iter().map(|(name, _)| path(name)).collect();
    write_package(&mut out, &SigningKey::from_bytes(&[key; 32]), paths, |at| {
        let (_, file) = files.iter().find(|(name, _)| *name == at.as_str()).unwrap();
        let data = match file {
            Json::String(text) => text.clone().into_bytes(),
            file => file.to_string().into_bytes(),
        };
        Ok(Content { data, zstd: None })
    })
    .unwrap();
    out
}

fn about(id: &str, more: Json) -> Json {
    let mut all = json!({"id": id, "version": "1.0.0", "rowl_api": "^1"});
    all.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    all
}

fn plain(key: u8, id: &str, more: Json) -> Vec<u8> {
    package(key, &[("mod.rowl.json", about(id, more))])
}

/// A game that the key 1 signed, with these mods inside of it, the first of which are on.
fn game(inside: &[&str], on: usize, more: Json) -> Files {
    let mut project = json!({"format": "rowl.project/1", "id": GAME, "name": "Game",
        "version": "1", "resolution": [1280, 720], "revision": 0, "mods": &inside[..on]});
    project
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let names: Vec<_> = inside
        .iter()
        .map(|id| format!("mods/{id}/mod.rowl.json"))
        .collect();
    let mut files = vec![("project.rowl.json", project)];
    for (name, id) in names.iter().zip(inside) {
        files.push((name, about(id, json!({}))));
    }
    Files::package(package(1, &files)).unwrap()
}

fn open(saves: &Arc<MemoryStorage>, game: &Files, rules: ShelfRules) -> Shelf {
    Shelf::open(Arc::clone(saves) as Arc<dyn Storage>, game, rules).unwrap()
}

fn install(shelf: &Shelf, file: Vec<u8>) -> Result<String, &'static str> {
    shelf
        .install(Box::new(file))
        .map_err(|error: NotInstalled| error.code())
}

fn find(shelf: &Shelf, id: &str) -> ShelfMod {
    let all = shelf.list();
    all.into_iter().find(|one| one.manifest.id == id).unwrap()
}

fn order(shelf: &Shelf) -> Vec<String> {
    shelf
        .list()
        .into_iter()
        .map(|one| one.manifest.id)
        .collect()
}

/// What the game is loaded with.
fn loaded(shelf: &Shelf, game: &Files) -> Vec<String> {
    let files = shelf.apply(game).unwrap();
    let ids = files.mods().iter().map(|one| one.manifest().id.clone());
    ids.collect()
}

fn files(saves: &MemoryStorage) -> Vec<String> {
    let all = saves.list(Some(&path("mods"))).unwrap_or_default();
    let mut all: Vec<_> = all.into_iter().map(|entry| entry.name).collect();
    all.sort();
    all
}

#[test]
fn the_mods_of_the_game_can_be_switched() {
    let saves = Arc::default();
    let game = game(&["a.a", "b.b", "c.c"], 2, json!({}));
    let shelf = open(&saves, &game, ShelfRules::default());
    assert_eq!(order(&shelf), ["a.a", "b.b", "c.c"]);
    assert_eq!(loaded(&shelf, &game), ["a.a", "b.b"]);
    assert!(!shelf.changed() && !shelf.fell());
    let one = find(&shelf, "a.a");
    assert!(one.own && one.by_author && one.on && !one.stranger && !one.code);

    assert!(shelf.set_on("a.a", false));
    assert!(shelf.changed());
    assert!(shelf.set_on("c.c", true));
    assert!(!shelf.set_on("d.d", true));
    assert!(shelf.shift("c.c", -1));
    assert!(!shelf.shift("a.a", -1));
    assert!(!shelf.shift("d.d", 1));
    assert_eq!(order(&shelf), ["a.a", "c.c", "b.b"]);
    assert_eq!(loaded(&shelf, &game), ["c.c", "b.b"]);
    assert!(!shelf.changed());
    // They cannot be deleted, and nothing about them is a risk.
    assert!(!shelf.remove("a.a").unwrap());
    assert_eq!(files(&saves), ["choice.json"]);

    // The next time it is the same.
    let shelf = open(&saves, &game, ShelfRules::default());
    assert_eq!(loaded(&shelf, &game), ["c.c", "b.b"]);
    assert!(shelf.shift("c.c", 9));
    assert_eq!(order(&shelf), ["a.a", "b.b", "c.c"]);
}

#[test]
fn a_mod_of_the_author_is_on_at_once() {
    let saves = Arc::default();
    let game = game(&[], 0, json!({}));
    assert_eq!(
        game.signer(),
        Some(&SigningKey::from_bytes(&[1; 32]).verifying_key())
    );
    let shelf = open(&saves, &game, ShelfRules::default());
    assert_eq!(
        install(&shelf, plain(1, "a.more", json!({}))),
        Ok("a.more".to_owned())
    );
    let one = find(&shelf, "a.more");
    assert!(one.on && one.by_author && !one.own && !one.stranger);
    assert_eq!(files(&saves), ["a.more@000001.rowlmod", "choice.json"]);
    assert_eq!(loaded(&shelf, &game), ["a.more"]);
    shelf.settle();

    // The same file once more is nothing new.
    install(&shelf, plain(1, "a.more", json!({}))).unwrap();
    assert!(!shelf.changed());
    // But whoever adds it wants it.
    shelf.set_on("a.more", false);
    install(&shelf, plain(1, "a.more", json!({}))).unwrap();
    assert!(find(&shelf, "a.more").on);

    // A newer one takes its place.
    install(&shelf, plain(1, "a.more", json!({"version": "2.0.0"}))).unwrap();
    assert!(shelf.changed());
    assert_eq!(find(&shelf, "a.more").manifest.version.to_string(), "2.0.0");
    assert_eq!(files(&saves), ["a.more@000002.rowlmod", "choice.json"]);
    // Nobody else can bring one of this name.
    let other = plain(2, "a.more", json!({"version": "3.0.0"}));
    assert_eq!(install(&shelf, other.clone()), Err("mod.other_author"));
    assert!(shelf.remove("a.more").unwrap());
    assert!(!shelf.remove("a.more").unwrap());
    assert_eq!(files(&saves), ["choice.json"]);
    install(&shelf, other).unwrap();
    assert!(find(&shelf, "a.more").stranger);
}

#[test]
fn the_player_says_yes_to_a_stranger() {
    let saves = Arc::default();
    let game = game(&[], 0, json!({}));
    let shelf = open(&saves, &game, ShelfRules::default());
    install(&shelf, plain(2, "b.more", json!({}))).unwrap();
    let one = find(&shelf, "b.more");
    assert!(one.stranger && !one.on && !one.by_author);
    // Nothing is different until somebody says yes.
    assert!(!shelf.changed());
    let key = SigningKey::from_bytes(&[2; 32]).verifying_key();
    let key: String = key.as_bytes()[..8]
        .iter()
        .map(|one| format!("{one:02x}"))
        .collect();
    assert_eq!(one.key, key);
    assert!(!shelf.set_on("b.more", true));
    assert!(loaded(&shelf, &game).is_empty());
    assert!(shelf.trust("b.more") && !shelf.trust("c.more"));
    assert_eq!(loaded(&shelf, &game), ["b.more"]);
    // The next version of the same author needs no question.
    install(&shelf, plain(2, "b.more", json!({"version": "1.1.0"}))).unwrap();
    assert_eq!(loaded(&shelf, &game), ["b.more"]);
    // One that somebody else put into its place does.
    let other = plain(3, "b.more", json!({}));
    saves
        .write(&path("mods/b.more@000002.rowlmod"), &other)
        .unwrap();
    let shelf = open(&saves, &game, ShelfRules::default());
    assert!(find(&shelf, "b.more").stranger);
    assert!(loaded(&shelf, &game).is_empty());
}

#[test]
fn what_does_not_fit_stays_out() {
    let saves = Arc::default();
    let game = game(&["a.own"], 1, json!({}));
    let shelf = open(&saves, &game, ShelfRules::default());
    let refused = |file| install(&shelf, file).unwrap_err();
    assert_eq!(refused(b"nothing".to_vec()), "mod.broken");
    // Not a name that Windows takes for a file.
    assert_eq!(refused(plain(1, "con.a", json!({}))), "mod.broken");
    let mut torn = package(
        1,
        &[
            ("mod.rowl.json", about("b.b", json!({}))),
            ("assets/x", json!("some text")),
        ],
    );
    let at = torn
        .windows(9)
        .position(|part| part == b"some text")
        .unwrap();
    torn[at] = b'S';
    assert_eq!(refused(torn), "mod.broken");
    let other = json!({"game": Id::new_v7().to_string()});
    assert_eq!(refused(plain(1, "b.b", other)), "mod.other_game");
    assert_eq!(
        refused(plain(1, "a.own", json!({"version": "2.0.0"}))),
        "mod.own"
    );
    assert!(!shelf.changed());
    assert!(!files(&saves).contains(&"half.part".to_owned()));
    install(&shelf, plain(1, "b.b", json!({"game": GAME}))).unwrap();
    // What it needs is not there.
    install(
        &shelf,
        plain(
            1,
            "c.c",
            json!({"depends": [{"id": "d.d", "version": "^1"}]}),
        ),
    )
    .unwrap();
    assert!(matches!(&find(&shelf, "c.c").why[..], [Why::Needs { id, .. }] if id == "d.d"));
    assert_eq!(loaded(&shelf, &game), ["a.own", "b.b"]);

    let strict = game_of_one_author();
    let shelf = open(&Arc::default(), &strict, ShelfRules::default());
    assert_eq!(
        install(&shelf, plain(2, "b.b", json!({}))),
        Err("mod.not_allowed")
    );
    assert!(install(&shelf, plain(1, "b.b", json!({}))).is_ok());
}

fn game_of_one_author() -> Files {
    game(&[], 0, json!({"only_own_mods": true}))
}

#[test]
fn some_systems_allow_no_code() {
    let game = game(&[], 0, json!({}));
    let saves = Arc::default();
    let script =
        json!({"format": "rowl.scene/1", "objects": [{"components": [{"type": "rowl.script"}]}]});
    let all = [
        plain(1, "a.script", json!({"script": "x.luau"})),
        plain(1, "a.plugin", json!({"plugin": "x.wasm"})),
        package(
            1,
            &[
                ("mod.rowl.json", about("a.file", json!({}))),
                ("assets/x.luau", json!("x")),
            ],
        ),
        package(
            1,
            &[
                ("mod.rowl.json", about("a.scene", json!({}))),
                ("chapters/a/a.scene.json", script),
            ],
        ),
    ];
    let rules = ShelfRules {
        no_code: true,
        ..ShelfRules::default()
    };
    let shelf = open(&saves, &game, rules);
    for file in &all {
        assert_eq!(install(&shelf, file.clone()), Err("mod.code"));
    }
    install(
        &shelf,
        package(
            1,
            &[
                ("mod.rowl.json", about("a.look", json!({}))),
                ("assets/x.png", json!("x")),
            ],
        ),
    )
    .unwrap();
    assert_eq!(loaded(&shelf, &game), ["a.look"]);
    shelf.settle();
    // One that came another way stays off as well.
    saves.write(&path("mods/by-hand.rowlmod"), &all[0]).unwrap();
    let shelf = open(&saves, &game, rules);
    assert!(find(&shelf, "a.script").code && !find(&shelf, "a.look").code);
    assert_eq!(loaded(&shelf, &game), ["a.look"]);
    assert!(!shelf.set_on("a.script", true));
    shelf.settle();
    let shelf = open(&saves, &game, ShelfRules::default());
    assert!(!find(&shelf, "a.script").code);
    // To trust one does not let it in.
    let stranger = plain(2, "b.script", json!({"script": "x.luau"}));
    saves.write(&path("mods/b.rowlmod"), &stranger).unwrap();
    let shelf = open(&saves, &game, rules);
    assert!(!shelf.trust("b.script") && find(&shelf, "b.script").stranger);
}

#[test]
fn a_game_that_does_not_start_loses_its_mods() {
    let saves = Arc::default();
    let game = game(&["a.own"], 1, json!({}));
    let shelf = open(&saves, &game, ShelfRules::default());
    install(&shelf, plain(1, "b.b", json!({}))).unwrap();
    assert_eq!(loaded(&shelf, &game), ["a.own", "b.b"]);
    assert!(files(&saves).contains(&"trying".to_owned()));
    // It ends here.
    let shelf = open(&saves, &game, ShelfRules::default());
    assert!(shelf.fell());
    assert_eq!(loaded(&shelf, &game), ["a.own"]);
    assert!(!files(&saves).contains(&"trying".to_owned()));
    // The player tries it again.
    assert!(shelf.set_on("b.b", true) && !shelf.fell());
    assert_eq!(loaded(&shelf, &game), ["a.own", "b.b"]);
    shelf.settle();
    assert!(!files(&saves).contains(&"trying".to_owned()));
    let shelf = open(&saves, &game, ShelfRules::default());
    assert!(!shelf.fell());
    assert_eq!(loaded(&shelf, &game), ["a.own", "b.b"]);
}

#[test]
fn files_that_were_put_there_are_found() {
    let saves: Arc<MemoryStorage> = Arc::default();
    let game = game(&["a.own"], 1, json!({}));
    let put = |name: &str, file: &[u8]| saves.write(&path(name), file).unwrap();
    put("mods/one.rowlmod", &plain(1, "b.b", json!({})));
    put("mods/two.rowlmod", b"broken");
    put("mods/three.zip", &plain(1, "c.c", json!({})));
    put(
        "mods/own.rowlmod",
        &plain(1, "a.own", json!({"version": "9.0.0"})),
    );
    put("mods/choice.json", b"{");
    // An older copy that could not go when the next one came.
    put("mods/d.d@000001.rowlmod", &plain(1, "d.d", json!({})));
    put(
        "mods/d.d@000002.rowlmod",
        &plain(1, "d.d", json!({"version": "2.0.0"})),
    );
    let shelf = open(&saves, &game, ShelfRules::default());
    assert_eq!(order(&shelf), ["a.own", "b.b", "d.d"].map(str::to_owned));
    assert_eq!(find(&shelf, "a.own").manifest.version.to_string(), "1.0.0");
    assert_eq!(find(&shelf, "d.d").manifest.version.to_string(), "2.0.0");
    assert!(!files(&saves).contains(&"d.d@000001.rowlmod".to_owned()));
    // Somebody else signed this one, so it is not an old copy of the same.
    put("mods/b.b@000001.rowlmod", &plain(1, "b.b", json!({})));
    put("mods/a.b.rowlmod", &plain(2, "b.b", json!({})));
    put("mods/b.b@000000.rowlmod", &plain(2, "b.b", json!({})));
    let shelf = open(&saves, &game, ShelfRules::default());
    assert!(find(&shelf, "b.b").by_author);
    assert!(files(&saves).contains(&"b.b@000000.rowlmod".to_owned()));
    // All of them go together, and nothing comes back.
    assert!(shelf.remove("b.b").unwrap());
    assert!(!files(&saves).iter().any(|name| name.contains("b.")));
    let shelf = open(&saves, &game, ShelfRules::default());
    assert_eq!(order(&shelf), ["a.own", "d.d"]);
    put("mods/one.rowlmod", &plain(1, "b.b", json!({})));
    let shelf = open(&saves, &game, ShelfRules::default());
    // A newer one replaces it whatever its name was.
    install(&shelf, plain(1, "b.b", json!({"version": "2.0.0"}))).unwrap();
    assert!(!files(&saves).contains(&"one.rowlmod".to_owned()));
}

#[test]
fn a_damaged_mod_stops_nothing() {
    let saves: Arc<MemoryStorage> = Arc::default();
    let game = game(&["a.own"], 1, json!({}));
    let mut torn = package(
        1,
        &[
            ("mod.rowl.json", about("b.b", json!({}))),
            ("variables.json", json!("some text")),
        ],
    );
    let at = torn
        .windows(9)
        .position(|part| part == b"some text")
        .unwrap();
    torn[at] = b'S';
    saves.write(&path("mods/b.rowlmod"), &torn).unwrap();
    let needs = json!({"depends": [{"id": "b.b", "version": "^1"}]});
    saves
        .write(&path("mods/c.rowlmod"), &plain(1, "c.c", needs))
        .unwrap();
    let shelf = open(&saves, &game, ShelfRules::default());
    let files = shelf.apply(&game).unwrap();
    let ids: Vec<_> = files.mods().iter().map(|one| &*one.manifest().id).collect();
    assert_eq!(ids, ["a.own"]);
    assert_eq!(files.mods().broken().len(), 1);
    assert_eq!(files.mods().broken()[0].0, "b.b");
    assert_eq!(files.mods().saved()[0].version, "1.0.0");
}
