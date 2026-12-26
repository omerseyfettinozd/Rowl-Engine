//! Two people and their common place; also over HTTP, against the server that git brings.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use rowl_share::{
    Answer, Answers, Journey, Login, ShareError, Shared, Taken, Told, address_of, get,
};
use serde_json::{Value as Json, json};

struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rowl-share-{}-{number}", std::process::id());
        let place = std::env::temp_dir().join(name);
        fs::create_dir_all(&place).unwrap();
        Self(place)
    }

    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.0.join(name);
        fs::create_dir_all(&folder).unwrap();
        folder
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn journey(who: &str) -> Journey {
    Journey {
        who: who.to_owned(),
        login: None,
        stop: Arc::new(AtomicBool::new(false)),
        told: Arc::new(|_| {}),
    }
}

const ID: &str = "0190b1c2-0000-7000-8000-000000000001";

fn write(folder: &Path, file: &str, text: impl AsRef<[u8]>) {
    let file = folder.join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn text(folder: &Path, file: &str) -> String {
    fs::read_to_string(folder.join(file)).unwrap()
}

fn project(folder: &Path, id: &str, name: &str) {
    let json = json!({"format": "rowl.project/1", "id": id, "name": name, "version": "0.1.0"});
    write(folder, "project.rowl.json", json.to_string());
}

fn scene(folder: &Path, file: &str, number: u8, title: &str) {
    let json = json!({"format": "rowl.scene/1", "id": format!("0190b1c2-0000-7000-8000-0000000001{number:02}"),
        "title": title, "chapter": ID, "objects": [], "flow": {"next": []}});
    write(folder, file, serde_json::to_vec_pretty(&json).unwrap());
}

fn title(folder: &Path, file: &str) -> String {
    let json: Json = serde_json::from_str(&text(folder, file)).unwrap();
    json["title"].as_str().unwrap().to_owned()
}

/// What the editor does with what it gets.
fn take(folder: &Path, who: &str, answers: &Answers) -> Taken {
    let shared = Shared::open(folder).unwrap().unwrap();
    let journey = journey(who);
    shared.prepare(&journey).unwrap();
    shared.fetch(&journey).unwrap();
    let taken = shared.take(&journey, "", answers).unwrap();
    for (path, bytes) in &taken.writes {
        match bytes {
            Some(bytes) => write(folder, path, bytes),
            None => fs::remove_file(folder.join(path)).unwrap(),
        }
    }
    shared.settle(&taken).unwrap();
    taken
}

fn send(folder: &Path, who: &str) -> Taken {
    let taken = take(folder, who, &Answers::new());
    assert!(taken.conflicts.is_empty(), "{:?}", taken.conflicts);
    let shared = Shared::open(folder).unwrap().unwrap();
    assert!(shared.send(&journey(who)).unwrap());
    assert_eq!(shared.waiting().unwrap(), (0, 0));
    taken
}

/// Two people with the same project.
fn two(place: &Place) -> (PathBuf, PathBuf) {
    let (common, ada, can) = (
        place.folder("common"),
        place.folder("ada"),
        place.0.join("can"),
    );
    project(&ada, ID, "Fener");
    scene(&ada, "chapters/a/hill.scene.json", 1, "Hill");
    write(&ada, "assets/images/a.png", [0xff, 1, 2]);
    write(&ada, ".rowl/history/1", "own");
    write(&ada, "assets/.DS_Store", "junk");
    let common = common.to_str().unwrap().to_owned();
    let shared = Shared::begin(&ada, &common).unwrap();
    assert_eq!(shared.address().as_deref(), Some(&*common));
    assert_eq!(shared.waiting().unwrap(), (4, 0));
    send(&ada, "Ada");
    get(&common, &can, &journey("Can")).unwrap();
    (ada, can)
}

#[test]
fn a_project_goes_from_one_to_the_other() {
    let place = Place::new();
    let (ada, can) = two(&place);
    assert_eq!(
        text(&can, "project.rowl.json"),
        text(&ada, "project.rowl.json")
    );
    assert_eq!(
        fs::read(can.join("assets/images/a.png")).unwrap(),
        [0xff, 1, 2]
    );
    assert!(!can.join(".rowl").exists() && !can.join("assets/.DS_Store").exists());
    assert_eq!(
        Shared::open(&can).unwrap().unwrap().waiting().unwrap(),
        (0, 0)
    );

    scene(&can, "chapters/a/sea.scene.json", 2, "Sea");
    fs::remove_file(can.join("assets/images/a.png")).unwrap();
    let shared = Shared::open(&can).unwrap().unwrap();
    assert_eq!(shared.waiting().unwrap(), (2, 0));
    shared
        .take(&journey("Can"), " The sea\n", &Answers::new())
        .unwrap();
    assert_eq!(shared.waiting().unwrap(), (0, 1));
    let last = &shared.exchanges(10).unwrap();
    let told: Vec<_> = last
        .iter()
        .map(|one| (&*one.who, &*one.note, one.files, one.is_sent))
        .collect();
    assert_eq!(told, [("Can", "The sea", 2, false), ("Ada", "", 4, true)]);
    assert_eq!(shared.exchanges(1).unwrap().len(), 1);
    send(&can, "Can");

    let taken = take(&ada, "Ada", &Answers::new());
    assert_eq!(taken.from, ["Can"]);
    let paths: Vec<_> = taken
        .writes
        .iter()
        .map(|(path, bytes)| (&**path, bytes.is_some()))
        .collect();
    assert_eq!(
        paths,
        [
            ("assets/images/a.png", false),
            ("chapters/a/sea.scene.json", true)
        ]
    );
    assert_eq!(title(&ada, "chapters/a/sea.scene.json"), "Sea");
    assert!(ada.join(".rowl/history/1").exists());
    // There is nothing new, and git sees nothing either.
    let taken = take(&ada, "Ada", &Answers::new());
    assert!(taken.writes.is_empty() && taken.from.is_empty());
    let git = Command::new("git")
        .args(["status", "--short"])
        .current_dir(&ada)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(git.stdout).unwrap(), "");
}

#[test]
fn both_work_at_the_same_time() {
    let place = Place::new();
    let (ada, can) = two(&place);
    // The same name for something else, another name for the same thing.
    scene(&ada, "chapters/a/new.scene.json", 3, "Of Ada");
    scene(&can, "chapters/a/new.scene.json", 4, "Of Can");
    fs::rename(
        ada.join("chapters/a/hill.scene.json"),
        ada.join("chapters/a/mountain.scene.json"),
    )
    .unwrap();
    scene(&can, "chapters/a/hill.scene.json", 1, "High hill");
    send(&ada, "Ada");
    let taken = send(&can, "Can");
    assert_eq!(taken.from, ["Ada"]);
    take(&ada, "Ada", &Answers::new());
    for folder in [&ada, &can] {
        assert_eq!(title(folder, "chapters/a/new.scene.json"), "Of Can");
        assert_eq!(title(folder, "chapters/a/new-2.scene.json"), "Of Ada");
        assert_eq!(title(folder, "chapters/a/mountain.scene.json"), "High hill");
        assert!(!folder.join("chapters/a/hill.scene.json").exists());
    }
    let shared = Shared::open(&ada).unwrap().unwrap();
    let who: Vec<_> = shared
        .exchanges(9)
        .unwrap()
        .into_iter()
        .map(|one| one.who)
        .collect();
    assert_eq!(who.len(), 3, "{who:?}");
}

#[test]
fn what_both_changed_is_asked() {
    let place = Place::new();
    let (ada, can) = two(&place);
    scene(&ada, "chapters/a/hill.scene.json", 1, "Of Ada");
    write(&ada, "assets/images/a.png", [0xff, 3]);
    send(&ada, "Ada");
    scene(&can, "chapters/a/hill.scene.json", 1, "Of Can");
    write(&can, "assets/images/a.png", [0xff, 4, 4]);
    let taken = take(&can, "Can", &Answers::new());
    assert!(taken.writes.is_empty());
    assert_eq!(taken.from, ["Ada"]);
    assert_eq!(title(&can, "chapters/a/hill.scene.json"), "Of Can");
    let keys: Vec<_> = taken.conflicts.iter().map(|one| &*one.key).collect();
    let (scene_key, picture) = ("chapters/a/hill.scene.json#/title", "assets/images/a.png#");
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, [picture, scene_key]);
    assert_eq!(taken.others[picture], [0xff, 3]);
    let asked = taken
        .conflicts
        .iter()
        .find(|one| one.key == scene_key)
        .unwrap();
    assert_eq!(
        (&asked.base, &asked.mine, &asked.theirs, &*asked.title),
        (&json!("Hill"), &json!("Of Can"), &json!("Of Ada"), "Of Can")
    );

    // Half of the answers are not enough.
    let mut answers = Answers::from([(scene_key.to_owned(), Answer::Value(json!("Of both")))]);
    assert_eq!(take(&can, "Can", &answers).conflicts.len(), 1);
    answers.insert(picture.to_owned(), Answer::Theirs);
    let taken = take(&can, "Can", &answers);
    assert_eq!(taken.writes.len(), 2);
    assert_eq!(title(&can, "chapters/a/hill.scene.json"), "Of both");
    send(&can, "Can");
    take(&ada, "Ada", &Answers::new());
    assert_eq!(title(&ada, "chapters/a/hill.scene.json"), "Of both");
    assert_eq!(
        fs::read(ada.join("assets/images/a.png")).unwrap(),
        [0xff, 3]
    );
}

#[test]
fn who_is_late_takes_first() {
    let place = Place::new();
    let (ada, can) = two(&place);
    scene(&can, "chapters/a/sea.scene.json", 2, "Sea");
    take(&can, "Can", &Answers::new());
    scene(&ada, "chapters/a/wood.scene.json", 3, "Wood");
    send(&ada, "Ada");
    let shared = Shared::open(&can).unwrap().unwrap();
    assert!(!shared.send(&journey("Can")).unwrap());
    send(&can, "Can");
    assert_eq!(title(&can, "chapters/a/wood.scene.json"), "Wood");
}

#[test]
fn it_goes_on_where_it_was_cut_off() {
    let place = Place::new();
    let (ada, can) = two(&place);
    scene(&can, "chapters/a/sea.scene.json", 2, "Sea");
    send(&can, "Can");
    scene(&ada, "chapters/a/wood.scene.json", 3, "Wood");
    let shared = Shared::open(&ada).unwrap().unwrap();
    shared.fetch(&journey("Ada")).unwrap();
    // The files are written, but nobody could say so any more.
    let taken = shared.take(&journey("Ada"), "", &Answers::new()).unwrap();
    for (path, bytes) in &taken.writes {
        write(&ada, path, bytes.as_ref().unwrap());
    }
    send(&ada, "Ada");
    take(&can, "Can", &Answers::new());
    assert_eq!(title(&can, "chapters/a/wood.scene.json"), "Wood");
    assert_eq!(title(&ada, "chapters/a/sea.scene.json"), "Sea");
}

#[test]
fn what_is_not_ours_stays_as_it_is() {
    let place = Place::new();
    let (ada, can) = two(&place);
    let git = |args: &[&str]| {
        let done = Command::new("git")
            .args(["-c", "user.name=G", "-c", "user.email=g@localhost"])
            .args(args)
            .current_dir(&can)
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
    };
    write(&can, "own.log", "x");
    write(&can, ".gitignore", "/.rowl/\n*.log\n");
    write(&can, "assets/images/a.png", [0xff, 9]);
    #[cfg(unix)]
    std::os::unix::fs::symlink("own.log", can.join("link")).unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "by hand"]);
    scene(&can, "chapters/a/sea.scene.json", 2, "Sea");
    let shared = Shared::open(&can).unwrap().unwrap();
    assert_eq!(shared.waiting().unwrap(), (1, 1));
    send(&can, "Can");
    let taken = take(&ada, "Ada", &Answers::new());
    let paths: Vec<_> = taken.writes.keys().map(|path| &**path).collect();
    assert_eq!(
        paths,
        [
            ".gitignore",
            "assets/images/a.png",
            "chapters/a/sea.scene.json"
        ]
    );
    assert!(!ada.join("link").exists() && !ada.join("own.log").exists());
    // Although Ada never had the link, it is not taken away.
    scene(&ada, "chapters/a/wood.scene.json", 3, "Wood");
    send(&ada, "Ada");
    git(&["fetch", "-q"]);
    let list = Command::new("git")
        .args(["ls-tree", "-r", "--name-only", "origin/main"])
        .current_dir(&can)
        .output()
        .unwrap();
    let list = String::from_utf8(list.stdout).unwrap();
    assert_eq!(
        list.lines().any(|line| line == "link"),
        cfg!(unix),
        "{list}"
    );
    assert!(!list.contains("own.log"));
}

#[test]
fn what_somebody_ignores_is_not_gone() {
    let place = Place::new();
    let (ada, can) = two(&place);
    write(&can, ".gitignore", "/.rowl/\n/chapters/a/\n");
    let taken = send(&can, "Can");
    assert!(taken.writes.is_empty());
    let taken = take(&ada, "Ada", &Answers::new());
    let paths: Vec<_> = taken.writes.keys().map(|path| &**path).collect();
    assert_eq!(paths, [".gitignore"]);
}

#[test]
fn who_writes_while_it_is_read_is_seen() {
    let place = Place::new();
    let (ada, _) = two(&place);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let files = [
        ".gitignore",
        "assets/images/a.png",
        "chapters/a/hill.scene.json",
        "project.rowl.json",
    ];
    let mut journey = journey("Ada");
    let folder = ada.clone();
    journey.told = Arc::new(move |now| {
        if now == Told::Looks(files.len()) {
            for file in files {
                let mut bytes = fs::read(folder.join(file)).unwrap();
                bytes.push(b'\n');
                write(&folder, file, bytes);
                let file = fs::File::options()
                    .write(true)
                    .open(folder.join(file))
                    .unwrap();
                file.set_modified(old).unwrap();
            }
        }
    });
    let shared = Shared::open(&ada).unwrap().unwrap();
    shared.prepare(&journey).unwrap();
    assert_eq!(shared.waiting().unwrap(), (files.len(), 0));
}

#[test]
fn a_file_and_a_folder_of_the_same_name() {
    let place = Place::new();
    let (ada, can) = two(&place);
    write(&ada, "assets/foo", "a file");
    write(&ada, "assets/bar/x.txt", "x");
    send(&ada, "Ada");
    write(&can, "assets/foo/y.txt", "y");
    write(&can, "assets/bar", "a file, too");
    let taken = {
        let shared = Shared::open(&can).unwrap().unwrap();
        let journey = journey("Can");
        shared.fetch(&journey).unwrap();
        shared.take(&journey, "", &Answers::new()).unwrap()
    };
    let writes: Vec<_> = taken
        .writes
        .iter()
        .map(|(path, bytes)| (&**path, bytes.as_deref()))
        .collect();
    assert_eq!(
        writes,
        [
            ("assets/bar", None),
            ("assets/bar-2", Some(&b"a file, too"[..])),
            ("assets/bar/x.txt", Some(b"x")),
            ("assets/foo-2", Some(b"a file")),
        ]
    );
}

#[test]
fn an_id_that_looks_like_a_file() {
    let place = Place::new();
    let (ada, can) = two(&place);
    let strange = json!({"format": "rowl.scene/1", "id": "/assets/b.png", "title": "Strange",
        "chapter": ID, "objects": [], "flow": {"next": []}});
    write(&ada, "chapters/a/x.scene.json", strange.to_string());
    write(&ada, "assets/b.png", [0xff]);
    send(&ada, "Ada");
    let taken = take(&can, "Can", &Answers::new());
    let paths: Vec<_> = taken.writes.keys().map(|path| &**path).collect();
    assert_eq!(paths, ["assets/b.png", "chapters/a/x.scene.json"]);
}

#[test]
fn a_copy_with_the_same_id() {
    let place = Place::new();
    let (ada, can) = two(&place);
    let hill = "chapters/a/hill.scene.json";
    fs::copy(can.join(hill), can.join("chapters/a/copy.scene.json")).unwrap();
    scene(&ada, hill, 1, "Of Ada");
    send(&ada, "Ada");
    let taken = send(&can, "Can");
    let paths: Vec<_> = taken.writes.keys().map(|path| &**path).collect();
    assert_eq!(paths, [hill]);
    assert_eq!(title(&can, hill), "Of Ada");
    assert_eq!(title(&can, "chapters/a/copy.scene.json"), "Hill");
}

#[test]
fn a_decision_is_about_one_file() {
    let place = Place::new();
    let (ada, can) = two(&place);
    let (a, b) = ("chapters/a/hill.scene.json", "chapters/a/sea.scene.json");
    scene(&ada, b, 2, "Sea");
    send(&ada, "Ada");
    take(&can, "Can", &Answers::new());
    // Ada takes one away and gives its name to the other.
    fs::remove_file(ada.join(a)).unwrap();
    let mut json: Json = serde_json::from_str(&text(&ada, b)).unwrap();
    json["note"] = json!("Of Ada");
    fs::remove_file(ada.join(b)).unwrap();
    write(&ada, a, json.to_string());
    send(&ada, "Ada");
    scene(&can, a, 1, "Of Can");
    scene(&can, b, 2, "Of Can, too");
    let taken = take(&can, "Can", &Answers::new());
    assert_eq!(taken.conflicts.len(), 1, "{:?}", taken.conflicts);
    let key = taken.conflicts[0].key.clone();
    take(&can, "Can", &Answers::from([(key, Answer::Theirs)]));
    let json: Json = serde_json::from_str(&text(&can, a)).unwrap();
    assert_eq!(
        (&json["title"], &json["note"]),
        (&json!("Of Can, too"), &json!("Of Ada"))
    );
    assert!(!can.join(b).exists());
}

#[test]
fn who_uses_git_loses_nothing() {
    let place = Place::new();
    let (ada, _) = two(&place);
    let git = |args: &[&str]| {
        let done = Command::new("git").args(args).current_dir(&ada).status();
        assert!(done.unwrap().success());
    };
    git(&["checkout", "-q", "--detach"]);
    let shared = Shared::open(&ada).unwrap().unwrap();
    let journey = journey("Ada");
    let error = shared.take(&journey, "", &Answers::new()).unwrap_err();
    assert_eq!(error.code(), "git");
    git(&["checkout", "-q", "main"]);
    shared.take(&journey, "", &Answers::new()).unwrap();
}

#[test]
fn what_cannot_be_shared() {
    let place = Place::new();
    let (ada, can) = two(&place);
    // Somebody works there.
    let error = Shared::begin(&ada, can.to_str().unwrap()).unwrap_err();
    assert_eq!(error.code(), "address");
    let fails = |done: Result<(), ShareError>, code: &str| {
        let error = done.unwrap_err();
        assert_eq!(error.code(), code, "{error}");
        assert!(!error.to_string().is_empty());
    };
    let common = place.0.join("common");
    // Another project in the same place.
    let other = place.folder("other");
    project(&other, "0190b1c2-0000-7000-8000-000000000009", "Deniz");
    let shared = Shared::begin(&other, common.to_str().unwrap()).unwrap();
    shared.fetch(&journey("Eda")).unwrap();
    let error = shared
        .take(&journey("Eda"), "", &Answers::new())
        .unwrap_err();
    assert_eq!(error, ShareError::Other("Fener".to_owned()));
    shared.end().unwrap();
    shared.end().unwrap();
    assert_eq!(shared.address(), None);
    fails(shared.fetch(&journey("Eda")), "no_place");
    // Something that is no common place, and an empty one.
    fails(
        Shared::begin(&other, ada.join("chapters").to_str().unwrap()).map(drop),
        "address",
    );
    let empty = place.folder("empty");
    Shared::begin(&other, empty.to_str().unwrap()).unwrap();
    fails(
        get(empty.to_str().unwrap(), &place.0.join("x"), &journey("Eda")),
        "no_project",
    );
    fails(get(common.to_str().unwrap(), &ada, &journey("Eda")), "full");
    assert!(!place.0.join("x").exists());
    let left = fs::read_dir(&place.0).unwrap().filter(|one| {
        one.as_ref()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".rowl")
    });
    assert_eq!(left.count(), 0);
    // A part of something bigger.
    let inside = place.folder("ada/games/one");
    project(&inside, ID, "One");
    Shared::begin(&inside, empty.to_str().unwrap()).unwrap();
    fs::remove_dir_all(inside.join(".git")).unwrap();
    send(&ada, "Ada");
    fails(
        Shared::begin(&inside, empty.to_str().unwrap()).map(drop),
        "inside",
    );
    // Nobody wants it any more.
    let stopped = journey("Ada");
    stopped.stop.store(true, Ordering::SeqCst);
    fails(
        Shared::open(&ada).unwrap().unwrap().prepare(&stopped),
        "stopped",
    );
}

#[test]
fn what_a_newer_editor_wrote_is_not_touched() {
    let place = Place::new();
    let (ada, can) = two(&place);
    let file = "chapters/a/hill.scene.json";
    write(
        &can,
        file,
        text(&can, file).replace("rowl.scene/1", "rowl.scene/2"),
    );
    send(&can, "Can");
    let shared = Shared::open(&ada).unwrap().unwrap();
    shared.fetch(&journey("Ada")).unwrap();
    let error = shared
        .take(&journey("Ada"), "", &Answers::new())
        .unwrap_err();
    assert_eq!(error, ShareError::Newer(file.to_owned()));
}

#[test]
fn addresses() {
    for (given, address) in [
        (
            "https://github.com/ada/fener.git",
            "https://github.com/ada/fener.git",
        ),
        (
            " https://github.com/ada/fener/tree/main/x?tab=1#a ",
            "https://github.com/ada/fener",
        ),
        (
            "https://ada:secret@github.com/ada/fener",
            "https://github.com/ada/fener",
        ),
        ("github.com/ada/fener/", "https://github.com/ada/fener"),
        (
            "git@github.com:ada/fener.git",
            "https://github.com/ada/fener.git",
        ),
        (
            "ssh://git@codeberg.org/ada/fener",
            "https://codeberg.org/ada/fener",
        ),
        (
            "https://gitlab.com/a/b/c/-/tree/main",
            "https://gitlab.com/a/b/c",
        ),
        ("http://localhost:3000/a", "http://localhost:3000/a"),
        match cfg!(windows) {
            true => (r"C:\Users\ada\shared", r"C:\Users\ada\shared"),
            false => ("/home/ada/shared", "/home/ada/shared"),
        },
    ] {
        assert_eq!(address_of(given).as_deref(), Ok(address));
    }
    for given in [
        "",
        "fener",
        "http://example.org/a",
        "https://github.com",
        "ftp://a.b/c",
        "file:///a",
        "ssh://ada@x.y/z",
        "https:///a",
        "a.b/c\nd",
    ] {
        assert!(
            matches!(address_of(given), Err(ShareError::Address(_))),
            "{given}"
        );
    }
}

/// The server of git behind a small one for HTTP. Only Ada may come in, with `key`.
struct Server {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

fn serve(root: PathBuf) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let told = Arc::clone(&asked);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let (root, told) = (root.clone(), Arc::clone(&told));
            thread::spawn(move || answer(stream.unwrap(), &root, &told));
        }
    });
    Server { address, asked }
}

fn answer(stream: TcpStream, root: &Path, told: &Mutex<Vec<String>>) {
    let mut reader = BufReader::new(stream);
    loop {
        let mut head = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let line = line.trim_end().to_owned();
            if line.is_empty() {
                break;
            }
            head.push(line);
        }
        let of = |name: &str| {
            let mut lines = head.iter().filter_map(|line| line.split_once(": "));
            let line = lines.find(|(one, _)| one.eq_ignore_ascii_case(name));
            line.map_or("", |(_, value)| value).to_owned()
        };
        let mut first = head[0].split(' ');
        let (method, target) = (first.next().unwrap(), first.next().unwrap());
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let known = match of("authorization").is_empty() {
            true => "",
            false => " with a key",
        };
        told.lock()
            .unwrap()
            .push(format!("{method} {target}{known}"));
        let mut body = vec![0; of("content-length").parse().unwrap_or(0)];
        reader.read_exact(&mut body).unwrap();
        let out = reader.get_mut();
        let (path, is_open) = match path.strip_prefix("/open") {
            Some(path) => (path, true),
            None => (path, false),
        };
        if !is_open && of("authorization") != "Basic QWRhOmtleQ==" {
            out.write_all(b"HTTP/1.1 401 No\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
            continue;
        }
        if let Some(rest) = path.strip_prefix("/old/") {
            let to = format!(
                "HTTP/1.1 301 Moved\r\nLocation: /{rest}?{query}\r\nContent-Length: 0\r\n\r\n"
            );
            out.write_all(to.as_bytes()).unwrap();
            continue;
        }
        // The same place by another name, for which nobody gave a key.
        if let Some(rest) = path.strip_prefix("/far/") {
            let to = format!(
                "HTTP/1.1 302 Moved\r\nLocation: http://localhost:{}/open/{rest}?{query}\r\nContent-Length: 0\r\n\r\n",
                out.local_addr().unwrap().port()
            );
            out.write_all(to.as_bytes()).unwrap();
            continue;
        }
        let mut git = Command::new("git")
            .arg("http-backend")
            .env("GIT_PROJECT_ROOT", root)
            .env("GIT_HTTP_EXPORT_ALL", "1")
            .env("REMOTE_USER", "Ada")
            .env("REQUEST_METHOD", method)
            .env("PATH_INFO", path)
            .env("QUERY_STRING", query)
            .env("CONTENT_TYPE", of("content-type"))
            .env("CONTENT_LENGTH", body.len().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut to = git.stdin.take().unwrap();
        let writes = thread::spawn(move || drop(to.write_all(&body)));
        let done = git.wait_with_output().unwrap().stdout;
        writes.join().unwrap();
        let cut = done
            .windows(4)
            .position(|four| four == b"\r\n\r\n")
            .unwrap();
        let headers = String::from_utf8(done[..cut].to_vec()).unwrap();
        let status = headers
            .lines()
            .find_map(|line| line.strip_prefix("Status: "));
        let rest = &done[cut + 4..];
        let begin = format!(
            "HTTP/1.1 {}\r\n{headers}\r\nContent-Length: {}\r\n\r\n",
            status.unwrap_or("200 OK"),
            rest.len()
        );
        out.write_all(begin.as_bytes()).unwrap();
        out.write_all(rest).unwrap();
    }
}

#[test]
fn over_the_network() {
    let place = Place::new();
    let root = place.folder("server");
    let made = Command::new("git")
        .args(["init", "-q", "--bare", "-b", "trunk", "fener.git"])
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(made.success());
    let config = Command::new("git")
        .args(["config", "http.receivepack", "true"])
        .current_dir(root.join("fener.git"))
        .status()
        .unwrap();
    assert!(config.success());
    let server = serve(root.clone());
    let address = format!("{}/old/fener.git", server.address);

    let ada = place.folder("ada");
    project(&ada, ID, "Fener");
    // More than stays in memory, and nothing that gets smaller.
    let mut number = 1_u64;
    let much: Vec<u8> = std::iter::repeat_with(|| {
        number = number
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (number >> 33) as u8
    })
    .take(3 << 20)
    .collect();
    write(&ada, "assets/audio/a.ogg", &much);
    let shared = Shared::begin(&ada, &address).unwrap();
    let error = shared.fetch(&journey("Ada")).unwrap_err();
    assert_eq!(error.code(), "refused", "{error}");

    let sent = Arc::new(Mutex::new(Vec::new()));
    let told = Arc::clone(&sent);
    let mut known = journey("Ada");
    known.login = Some(Login {
        name: "Ada".to_owned(),
        secret: "key".to_owned(),
    });
    known.told = Arc::new(move |now| told.lock().unwrap().push(now));
    shared.fetch(&known).unwrap();
    shared.take(&known, "", &Answers::new()).unwrap();
    assert!(
        shared.send(&known).unwrap(),
        "{:?}",
        server.asked.lock().unwrap()
    );
    assert_eq!(shared.waiting().unwrap(), (0, 0));
    let last = sent.lock().unwrap().iter().rev().find_map(|now| match now {
        Told::Sends(done, all) => Some((*done, *all)),
        _ => None,
    });
    assert!(
        last.is_some_and(|(done, all)| done == all && all > 3 << 20),
        "{last:?}"
    );
    assert!(fs::read_dir(ada.join(".git")).unwrap().all(|one| {
        !one.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("rowl-send")
    }));

    let can = place.0.join("can");
    get(&address, &can, &known).unwrap();
    assert_eq!(fs::read(can.join("assets/audio/a.ogg")).unwrap(), much);
    assert!(
        sent.lock()
            .unwrap()
            .iter()
            .any(|now| matches!(now, Told::Takes(done, all) if done == all && *all > 0))
    );
    scene(&can, "chapters/a/sea.scene.json", 2, "Sea");
    let there = Shared::open(&can).unwrap().unwrap();
    there.fetch(&known).unwrap();
    there.take(&known, "", &Answers::new()).unwrap();
    assert!(there.send(&known).unwrap());
    scene(&ada, "chapters/a/wood.scene.json", 3, "Wood");
    shared.take(&known, "", &Answers::new()).unwrap();
    assert!(!shared.send(&known).unwrap());
    shared.fetch(&known).unwrap();
    assert_eq!(
        shared
            .take(&known, "", &Answers::new())
            .unwrap()
            .writes
            .len(),
        1
    );

    // Who sends somebody elsewhere does not give their key away.
    let far = format!("{}/far/fener.git", server.address);
    get(&far, &place.0.join("far"), &known).unwrap();
    let asked = server.asked.lock().unwrap().join("\n");
    assert!(asked.contains("POST /open/"), "{asked}");
    let mut open = asked.lines().filter(|line| line.contains(" /open/"));
    assert!(open.all(|line| !line.ends_with("with a key")), "{asked}");

    // Nor does a project that came with settings of its own.
    let git = Command::new("git")
        .args(["config", "remote.origin.pushurl"])
        .arg(server.address.replace("127.0.0.1", "localhost") + "/fener.git")
        .current_dir(&can)
        .status()
        .unwrap();
    assert!(git.success());
    scene(&can, "chapters/a/sea.scene.json", 2, "Other sea");
    there.fetch(&known).unwrap();
    there.take(&known, "", &Answers::new()).unwrap();
    let own = Shared::open(&can).unwrap().unwrap();
    assert_eq!(own.send(&known).unwrap_err().code(), "refused");
    Shared::begin(&can, &address).unwrap();
    assert!(there.waiting().unwrap().1 > 0);
    let there = Shared::open(&can).unwrap().unwrap();
    there.fetch(&known).unwrap();
    assert!(there.send(&known).unwrap());

    let nowhere = format!("{}/nothing.git", server.address);
    assert_eq!(
        get(&nowhere, &place.0.join("x"), &known)
            .unwrap_err()
            .code(),
        "not_found"
    );
    known.stop.store(true, Ordering::SeqCst);
    assert_eq!(
        get(&address, &place.0.join("x"), &known)
            .unwrap_err()
            .code(),
        "stopped"
    );

    // The server has a rule of its own.
    known.stop.store(false, Ordering::SeqCst);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let hook = root.join("fener.git/hooks/pre-receive");
        write(
            &root,
            "fener.git/hooks/pre-receive",
            "#!/bin/sh\necho 'too large: a.ogg' >&2\nexit 1\n",
        );
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        scene(&can, "chapters/a/sea.scene.json", 2, "Big sea");
        there.fetch(&known).unwrap();
        there.take(&known, "", &Answers::new()).unwrap();
        let error = there.send(&known).unwrap_err();
        assert_eq!(error.code(), "rejected");
        assert!(error.to_string().contains("too large: a.ogg"), "{error}");
        assert_eq!(there.waiting().unwrap(), (0, 1));
    }
}
