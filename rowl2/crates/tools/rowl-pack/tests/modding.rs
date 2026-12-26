//! A mod is begun as a copy of a game, and is what differs from it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rowl_game::{Files, ModFiles};
use rowl_pack::{
    AuthorKey, ExportError, Modding, NewMod, NotBegun, PackError, SigningKey, Target, begin,
    export, pack, ready,
};
use rowl_platform::{DirStorage, Storage};
use rowl_util::Id;
use serde_json::{Value, json};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("rowl-modding-{}", Id::new_v7()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn json(&self, name: &str, value: &Value) {
        self.write(name, value.to_string());
    }

    fn storage(&self) -> Arc<dyn Storage> {
        Arc::new(DirStorage::open(&self.0).unwrap())
    }

    fn look(&self) -> Modding {
        Modding::look(&self.storage()).unwrap().unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn id(name: &str) -> String {
    let space: Id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap();
    Id::v5(space, name).to_string()
}

fn png(color: [u8; 4]) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(6, 5, image::Rgba(color));
    let mut file = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut file, image::ImageFormat::Png)
        .unwrap();
    file.into_inner()
}

fn variable(name: &str, start: i32) -> Value {
    json!({"id": id(name), "name": name, "type": "int", "default": start, "scope": "game"})
}

fn variables(all: &[Value]) -> Value {
    json!({"format": "rowl.variables/1", "variables": all})
}

fn items(all: &[&str]) -> Value {
    let all = all.iter();
    let all = all.map(|name| json!({"id": id(name), "key": name, "name": name}));
    json!({"format": "rowl.items/1", "items": all.collect::<Vec<_>>()})
}

fn scene(name: &str, title: &str) -> Value {
    json!({"format": "rowl.scene/1", "id": id(name), "title": title, "chapter": id("chapter"),
        "objects": [], "flow": {"next": []}})
}

fn locale(entries: &Value) -> Value {
    json!({"format": "rowl.locale/1", "locale": "tr", "entries": entries})
}

fn project() -> Value {
    json!({"format": "rowl.project/1", "id": id("game"), "name": "The sea", "version": "1.2",
        "start_scene": id("a"), "resolution": [1280, 720], "revision": 0, "mods": ["ada.old"]})
}

fn game() -> Folder {
    let game = Folder::new();
    game.json("project.rowl.json", &project());
    game.json(
        "chapters/c/chapter.json",
        &json!({"format": "rowl.chapter/1", "id": id("chapter"), "title": "c", "order": 0}),
    );
    for name in ["a", "b"] {
        game.json(&format!("chapters/c/{name}.scene.json"), &scene(name, name));
    }
    let all = variables(&[variable("gold", 1), variable("trust", 2)]);
    game.json("variables.json", &all);
    game.json("extras/items.json", &items(&["key", "map"]));
    let entry = |text: &str| json!({"text": text});
    let all = locale(&json!({id("x"): entry("bir"), id("y"): entry("iki")}));
    game.json("locales/tr.json", &all);
    game.write("assets/images/sky.png", png([200, 100, 50, 128]));
    game.write("assets/audio/sea.ogg", "waves");
    game.write("assets/scripts/main.luau", "return 1");
    game.write("mods/ada.old/mod.rowl.json", "{}");
    game.write("web/index.html", "page");
    game.write(".git/config", "secret");
    game
}

fn about() -> NewMod {
    NewMod {
        id: "ada.night".into(),
        name: "Gece".into(),
        language: "tr".into(),
        author: "Ada".into(),
    }
}

fn mod_of(game: &Path) -> Folder {
    let own = Folder::new();
    begin(game, &own.0, &about()).unwrap();
    own
}

fn changed(modding: &Modding) -> Vec<&str> {
    modding.changed.iter().map(String::as_str).collect()
}

#[test]
fn a_mod_is_what_differs() {
    let game = game();
    let own = mod_of(&game.0);
    for name in [".git", "web", "mods"] {
        assert!(!own.0.join(name).exists(), "{name}");
    }
    let modding = own.look();
    assert_eq!(modding.game(), ("The sea", "1.2"));
    assert_eq!(changed(&modding), [""; 0]);
    assert!(!modding.settings && modding.gone.is_empty());
    let manifest = modding.manifest().unwrap();
    assert_eq!((&*manifest.id, &*manifest.author), ("ada.night", "Ada"));
    assert_eq!(manifest.title(&["tr".into()]), "Gece");
    assert_eq!(manifest.game.unwrap().to_string(), id("game"));

    // Written in another way, but the same.
    let text = serde_json::to_string_pretty(&scene("a", "a")).unwrap();
    own.write("chapters/c/a.scene.json", text);
    assert_eq!(changed(&own.look()), [""; 0]);

    own.json("chapters/c/a.scene.json", &scene("a", "night"));
    own.json("chapters/c/new.scene.json", &scene("new", "new"));
    let all = [
        variable("gold", 9),
        variable("trust", 2),
        variable("moon", 0),
    ];
    own.json("variables.json", &variables(&all));
    let entry = |text: &str| json!({"text": text});
    let all = json!({id("x"): entry("bir"), id("y"): entry("çift"), id("z"): entry("üç")});
    own.json("locales/tr.json", &locale(&all));
    own.json("extras/items.json", &items(&["key", "map", "lamp"]));
    own.write("assets/images/sky.png", png([0, 0, 50, 255]));
    own.write("assets/audio/wind.ogg", "wind");
    let modding = own.look();
    let all = [
        "assets/audio/wind.ogg",
        "assets/images/sky.png",
        "chapters/c/a.scene.json",
        "chapters/c/new.scene.json",
        "extras/items.json",
        "locales/tr.json",
        "variables.json",
    ];
    assert_eq!(changed(&modding), all);

    // Only what is new, so that a newer game keeps what is its own.
    let out = Folder::new();
    let key = AuthorKey::new([7; 32]);
    let storage = own.storage();
    let file = export(
        &storage,
        Target::Mod,
        Path::new(""),
        &key,
        &out.0,
        |_| {},
        &|| true,
    );
    let file = file.unwrap();
    assert_eq!(file.file_name().unwrap(), "Gece-1.0.0.rowlmod");
    assert_eq!(fs::read_dir(&out.0).unwrap().count(), 1);
    let files = Files::open_any(&file).unwrap();
    let paths: Vec<_> = files.paths().unwrap();
    let paths: Vec<_> = paths.iter().map(|path| path.as_str()).collect();
    assert_eq!(paths[..6], all[..6]);
    assert_eq!(paths[6..], ["mod.rowl.json", "variables.json"]);
    let read =
        |name: &str| -> Value { serde_json::from_slice(&files.story().unwrap()[name]).unwrap() };
    let new = variables(&[variable("gold", 9), variable("moon", 0)]);
    assert_eq!(read("variables.json"), new);
    let new = json!({id("y"): entry("çift"), id("z"): entry("üç")});
    assert_eq!(read("locales/tr.json"), locale(&new));
    assert_eq!(read("extras/items.json"), items(&["lamp"]));

    // The game plays it.
    let there = ModFiles::package(fs::read(&file).unwrap()).unwrap();
    let game = Files::open(&game.0).unwrap();
    let with = game.with_mods(vec![there], &["ada.night".into()]).unwrap();
    assert_eq!(with.mods().iter().len(), 1);
    assert_eq!(with.asset("asset:audio/wind.ogg").unwrap(), b"wind");
}

#[test]
fn what_a_mod_cannot_do_is_told() {
    let game = game();
    let own = mod_of(&game.0);
    let mut settings = project();
    settings["name"] = json!("Mine");
    own.json("project.rowl.json", &settings);
    fs::remove_file(own.0.join("assets/audio/sea.ogg")).unwrap();
    fs::remove_file(own.0.join("chapters/c/a.scene.json")).unwrap();
    // This one only has another name now.
    fs::rename(
        own.0.join("chapters/c/b.scene.json"),
        own.0.join("chapters/c/bb.scene.json"),
    )
    .unwrap();
    // Another type for a variable of the game.
    let mut gold = variable("gold", 1);
    gold["type"] = json!("bool");
    gold["default"] = json!(true);
    own.json("variables.json", &variables(&[gold, variable("trust", 2)]));
    let modding = own.look();
    assert!(modding.settings);
    let gone = ["chapters/c/a.scene.json", "assets/audio/sea.ogg"];
    assert_eq!(modding.gone, gone);
    let (with, alone) = modding.sets().unwrap();
    assert!(alone.problems().is_empty(), "{:?}", alone.problems());
    let wrong: Vec<_> = with.problems().iter().collect();
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert_eq!(wrong[0].path(), "mods/ada.night/variables.json");
    assert_eq!(wrong[0].code().as_str(), "schema.taken_name");

    own.write("mod.rowl.json", r#"{"id": "Ada"}"#);
    let modding = own.look();
    assert!(modding.manifest().is_err() && modding.sets().is_none());
    let out = Folder::new();
    let make = |project: &Folder, to| {
        let key = AuthorKey::new([7; 32]);
        let storage = project.storage();
        ready(&storage, to, Path::new(""))?;
        export(&storage, to, Path::new(""), &key, &out.0, |_| {}, &|| true)
    };
    assert!(matches!(make(&own, Target::Mod), Err(ExportError::Mod(_))));
    assert!(matches!(
        make(&own, Target::Update),
        Err(ExportError::NoSuch(Target::Update))
    ));
    assert!(matches!(
        make(&game, Target::Mod),
        Err(ExportError::NoSuch(Target::Mod))
    ));
    let fresh = mod_of(&game.0);
    assert!(matches!(
        make(&fresh, Target::Mod),
        Err(ExportError::NothingNew)
    ));
    fresh.write("base.rowl.json", "{}");
    let look = Modding::look(&fresh.storage());
    assert!(matches!(look, Err(PackError::Base(_))));
    assert_eq!(fs::read_dir(&out.0).unwrap().count(), 0);
}

fn packed(game: &Folder) -> PathBuf {
    let mut file = Vec::new();
    let key = SigningKey::from_bytes(&[1; 32]);
    pack(&game.storage(), &key, &mut file, |_| {}, &|| true).unwrap();
    game.write(".out/game.rowlpkg", file);
    game.0.join(".out/game.rowlpkg")
}

#[test]
fn a_mod_is_made_for_a_packed_game() {
    let game = game();
    let own = mod_of(&packed(&game));
    let picture = fs::read(own.0.join("assets/images/sky.png")).unwrap();
    let picture = image::load_from_memory(&picture).unwrap().to_rgba8();
    assert_eq!(picture.dimensions(), (6, 5));
    let pixel = picture.get_pixel(3, 2).0;
    let near = |(one, other): (u8, u8)| one.abs_diff(other) <= 4;
    assert!(
        pixel.into_iter().zip([200, 100, 50, 128]).all(near),
        "{pixel:?}"
    );
    assert_eq!(changed(&own.look()), [""; 0]);
    let mods = Files::open(&own.0).unwrap().project().unwrap().mods;
    assert!(mods.is_empty());

    // Nobody but the makers of this one.
    let mut strict = project();
    strict["only_own_mods"] = json!(true);
    game.json("project.rowl.json", &strict);
    let into = Folder::new();
    let begun = begin(&packed(&game), &into.0, &about());
    assert!(matches!(begun, Err(NotBegun::NotAllowed)));
    assert!(begin(&game.0, &into.0, &about()).is_ok());
}

#[test]
fn nothing_is_begun_where_it_does_not_fit() {
    let game = game();
    let own = mod_of(&game.0);
    let into = Folder::new();
    let code = |from: &Path, into: &Path, id: &str| {
        let about = NewMod {
            id: id.into(),
            ..about()
        };
        begin(from, into, &about).unwrap_err().code()
    };
    assert_eq!(code(&own.0, &into.0, "ada.x"), "is_mod");
    assert_eq!(code(&into.0, &own.0, "ada.x"), "no_game");
    assert_eq!(code(&game.0, &into.0, "Ada X"), "id");
    assert_eq!(code(&game.0, &into.0, "rowl.x"), "id");
    assert_eq!(code(&game.0, &own.0, "ada.x"), "taken");
    assert_eq!(fs::read_dir(&into.0).unwrap().count(), 0);
}

#[test]
fn a_mod_is_tried_as_what_it_is() {
    let own = mod_of(&game().0);
    let file = own.0.join("mod.rowl.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    manifest["script"] = json!("scripts/night.luau");
    own.json("mod.rowl.json", &manifest);
    own.write("assets/scripts/night.luau", "return 2");
    let files = Files::open(&own.0).unwrap().with_own_mods().unwrap();
    let ids: Vec<_> = files.mods().iter().map(|one| &*one.manifest().id).collect();
    assert_eq!(ids, ["ada.night"]);
    own.write("mod.rowl.json", "{");
    let files = Files::open(&own.0).unwrap().with_own_mods().unwrap();
    assert_eq!(files.mods().iter().len(), 0);
    assert_eq!(files.mods().problems().len(), 1);
}

#[test]
fn what_no_longer_makes_sense_is_not_passed_over() {
    let game = game();
    // The engine reads scripts in any encoding of old editors as they are.
    game.write("assets/scripts/old.luau", [b'-', b'-', 0xfe]);
    let own = mod_of(&game.0);
    assert_eq!(changed(&own.look()), [""; 0]);
    own.json(
        "variables.json",
        &json!({"format": "rowl.variables/1", "variables": "gold"}),
    );
    let modding = own.look();
    assert_eq!(changed(&modding), ["variables.json"]);
    let (with, _) = modding.sets().unwrap();
    assert!(!with.problems().is_empty());

    // A mod that has lost the memory of its game is no game all the same.
    fs::remove_file(own.0.join("base.rowl.json")).unwrap();
    let into = Folder::new();
    let begun = begin(&own.0, &into.0, &about());
    assert!(matches!(begun, Err(NotBegun::IsMod)), "{begun:?}");
}

#[test]
fn a_mod_is_made_of_what_was_looked_at() {
    let own = mod_of(&game().0);
    own.json("chapters/c/a.scene.json", &scene("a", "night"));
    own.write("assets/images/new.png", png([1, 2, 3, 255]));
    let out = Folder::new();
    let key = AuthorKey::new([7; 32]);
    // The author goes on while the pictures are made.
    let told = |_: rowl_pack::Making<'_>| {
        own.json("chapters/c/a.scene.json", &scene("a", "half"));
        own.write("mod.rowl.json", "{");
    };
    let storage = own.storage();
    let none = Path::new("");
    let file = export(&storage, Target::Mod, none, &key, &out.0, told, &|| true).unwrap();
    let files = Files::open_any(&file).unwrap();
    let story = files.story().unwrap();
    let read: Value = serde_json::from_slice(&story["chapters/c/a.scene.json"]).unwrap();
    assert_eq!(read["title"], "night");
    assert!(rowl_game::Manifest::from_json(&story["mod.rowl.json"]).is_ok());
    // Nobody gives the whole game away with it.
    let game = export(&storage, Target::Linux, none, &key, &out.0, |_| {}, &|| {
        true
    });
    assert!(matches!(game, Err(rowl_pack::ExportError::NoSuch(_))));
}
