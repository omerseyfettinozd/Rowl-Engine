//! A project becomes a game that runs by itself. The players here are only stand-ins; the real
//! ones are made by `players.sh`, and a game made with them is tried by hand on each system.

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rowl_game::Files;
use rowl_pack::{
    AuthorKey, ExportError, KeyError, Target, app_id, export, file_name, is_app_id, ready,
    version_number,
};
use rowl_platform::{MemoryStorage, RelPath, Storage};
use rowl_schema::Project;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// As `aapt2` makes it of the manifest of the player for Android.
const MANIFEST: &[u8] = include_bytes!("data/AndroidManifest.xml");

/// What `build.sh` of that player makes for Google Play beside it.
const PLAY: &[u8] = include_bytes!("data/play.zip");

struct Desk(PathBuf);

impl Desk {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("rowl-export-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("players")).unwrap();
        Self(folder)
    }

    fn player(&self, path: &str, content: &[u8]) {
        let file = self.0.join("players").join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    fn export(&self, project: &Arc<dyn Storage>, to: Target) -> Result<PathBuf, ExportError> {
        let key = AuthorKey::new([7; 32]);
        export(
            project,
            to,
            &self.0.join("players"),
            &key,
            &self.0.join("out"),
            |_| {},
            &|| true,
        )
    }

    fn made(&self) -> Vec<String> {
        let Ok(files) = fs::read_dir(self.0.join("out")) else {
            return Vec::new();
        };
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn png(size: [u32; 2]) -> Vec<u8> {
    let picture = image::RgbaImage::from_fn(size[0], size[1], |x, _| {
        image::Rgba(if x < size[0] / 2 {
            [200, 0, 0, 255]
        } else {
            [0, 0, 200, 255]
        })
    });
    let mut file = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut file, image::ImageFormat::Png)
        .unwrap();
    file.into_inner()
}

fn project(change: impl FnOnce(&mut Project)) -> Arc<dyn Storage> {
    let mut project = Project::new("Deniz: Feneri");
    project.id = "01890000-0000-7000-8000-00000000abcd".parse().unwrap();
    project.version = "1.2.3".to_owned();
    change(&mut project);
    let storage = MemoryStorage::default();
    let path = |path: &str| RelPath::new(path).unwrap();
    let text = serde_json::to_vec(&project).unwrap();
    storage.write(&path("project.rowl.json"), &text).unwrap();
    storage
        .write(&path("assets/images/icon.png"), &png([64, 40]))
        .unwrap();
    storage
        .write(&path("assets/audio/sea.ogg"), b"waves")
        .unwrap();
    Arc::new(storage)
}

fn read(zip: &mut ZipArchive<File>, name: &str) -> Vec<u8> {
    let mut content = Vec::new();
    zip.by_name(name)
        .unwrap()
        .read_to_end(&mut content)
        .unwrap();
    content
}

fn open(path: &Path) -> ZipArchive<File> {
    ZipArchive::new(File::open(path).unwrap()).unwrap()
}

#[test]
fn a_game_for_a_computer_is_one_folder() {
    let desk = Desk::new("computer");
    let game = project(|_| {});
    assert!(!Target::Linux.is_there(&desk.0.join("players")));
    let missing = desk.export(&game, Target::Linux);
    assert!(
        matches!(missing, Err(ExportError::NoPlayer(Target::Linux))),
        "{missing:?}"
    );
    desk.player("linux-x86_64/rowl-player", b"runs on Linux");
    desk.player(
        "windows-x86_64/rowl-player.exe",
        &program(b"runs on Windows"),
    );
    desk.player("NOTICES.txt", b"thanks");
    assert!(Target::Linux.is_there(&desk.0.join("players")));
    let names = Target::ALL.map(Target::name);
    assert_eq!(
        names,
        [
            "linux", "windows", "setup", "android", "play", "web", "macos", "ios", "update", "mod"
        ]
    );
    assert_eq!(names.map(Target::named), Target::ALL.map(Some));

    let made = desk.export(&game, Target::Linux).unwrap();
    assert_eq!(made.file_name().unwrap(), "Deniz_ Feneri-1.2.3-linux.zip");
    let mut zip = open(&made);
    let names: Vec<_> = zip
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    let folder = |name: &str| format!("Deniz_ Feneri/{name}");
    assert_eq!(
        names,
        ["Deniz_ Feneri", "NOTICES.txt", "install.sh", "game.rowlpkg"].map(folder)
    );
    let mode = zip.by_name(&folder("Deniz_ Feneri")).unwrap().unix_mode();
    assert_eq!(mode.unwrap() & 0o777, 0o755);
    assert_eq!(read(&mut zip, &folder("Deniz_ Feneri")), b"runs on Linux");
    assert_eq!(read(&mut zip, &folder("NOTICES.txt")), b"thanks");
    let files = Files::package(read(&mut zip, &folder("game.rowlpkg"))).unwrap();
    assert_eq!(files.asset("asset:audio/sea.ogg").unwrap(), b"waves");
    let first = fs::read(&made).unwrap();
    desk.export(&game, Target::Linux).unwrap();
    assert!(
        fs::read(&made).unwrap() == first,
        "the same project makes another game"
    );

    let made = desk.export(&game, Target::Windows).unwrap();
    let made = read(&mut open(&made), &folder("Deniz_ Feneri.exe"));
    assert_eq!(code(&made), b"runs on Windows");
    // Nothing half done is left.
    let both = ["linux", "windows"].map(|name| format!("Deniz_ Feneri-1.2.3-{name}.zip"));
    assert_eq!(desk.made(), both);
}

/// The least that Windows takes for a program, with this in place of code.
fn program(code: &[u8]) -> Vec<u8> {
    let mut file = vec![0; 0x400];
    let mut put = |at: usize, data: &[u8]| file[at..at + data.len()].copy_from_slice(data);
    let four = u32::to_le_bytes;
    put(0, b"MZ");
    put(0x3c, &four(0x80));
    put(0x80, b"PE\0\0\x64\x86\x01\0");
    // How long the next header is, and that it is a program for 64 bits.
    put(0x94, &[0xf0, 0, 0x22, 0]);
    put(0x98, &[0x0b, 0x02]);
    for (at, number) in [
        (0xa8, 0x1000),
        (0xb0, 0x40_0000),
        (0xb8, 0x1000),
        (0xbc, 0x200),
        (0xd0, 0x2000),
        (0xd4, 0x200),
        (0x104, 16),
    ] {
        put(at, &four(number));
    }
    put(0x188, b".text");
    for (at, number) in [
        (0x190, code.len() as u32),
        (0x194, 0x1000),
        (0x198, 0x200),
        (0x19c, 0x200),
    ] {
        put(at, &four(number));
    }
    put(0x200, code);
    file
}

/// What was put into a [`program`], if it still is one.
fn code(program: &[u8]) -> &[u8] {
    let whole = editpe::Image::parse(program).unwrap();
    let first = whole.section_header(0_usize).unwrap();
    let (at, size) = (first.pointer_to_raw_data, first.virtual_size);
    &program[at as usize..][..size as usize]
}

/// The name, the number and the icons that Windows shows for it.
fn looks(program: &[u8]) -> (String, String, usize) {
    let whole = editpe::Image::parse(program).unwrap();
    let resources = whole.resource_directory().unwrap();
    let info = resources.get_version_info().unwrap().unwrap();
    let text = |key: &str| info.strings[0].strings[key].clone();
    let icons = resources.root().get(editpe::ResourceEntryName::ID(3));
    let icons = icons
        .and_then(|icons| icons.as_table())
        .map_or(0, |icons| icons.entries().len());
    (text("ProductName"), text("ProductVersion"), icons)
}

#[test]
fn a_program_for_windows_looks_like_the_game() {
    let desk = Desk::new("looks");
    let game = project(|project| project.icon = Some("asset:images/icon.png".to_owned()));
    let players = desk.0.join("players");
    desk.player("windows-x86_64/rowl-setup.exe", &program(b"installs"));
    // The game itself is missing.
    assert!(!Target::Setup.is_there(&players));
    let missing = desk.export(&game, Target::Setup);
    assert!(
        matches!(missing, Err(ExportError::NoPlayer(_))),
        "{missing:?}"
    );
    desk.player("windows-x86_64/rowl-player.exe", &program(b"plays"));
    assert!(Target::Setup.is_there(&players));

    let made = desk.export(&game, Target::Windows).unwrap();
    let mut zip = open(&made);
    let player = read(&mut zip, "Deniz_ Feneri/Deniz_ Feneri.exe");
    assert_eq!(code(&player), b"plays");
    let name = "Deniz: Feneri".to_owned();
    assert_eq!(looks(&player), (name.clone(), "1.2.3".to_owned(), 6));
    let icon = image::load_from_memory(&read(&mut zip, "Deniz_ Feneri/icon.png")).unwrap();
    assert_eq!((icon.width(), icon.height()), (40, 40));

    let made = desk.export(&game, Target::Setup).unwrap();
    assert_eq!(made.file_name().unwrap(), "Deniz_ Feneri-1.2.3-setup.exe");
    let whole = fs::read(&made).unwrap();
    assert_eq!(code(&whole), b"installs");
    assert_eq!(looks(&whole).0, name);
    let mut zip = open(&made);
    let info: serde_json::Value = serde_json::from_slice(&read(&mut zip, "setup.json")).unwrap();
    assert_eq!(info["name"], "Deniz: Feneri");
    assert_eq!(info["folder"], "Deniz_ Feneri");
    assert_eq!(info["program"], "Deniz_ Feneri.exe");
    let files: Vec<_> = info["files"].as_array().unwrap().iter().collect();
    assert_eq!(files, ["Deniz_ Feneri.exe", "icon.png", "game.rowlpkg"]);
    let mut size = 0;
    for name in &files {
        let name = format!("files/{}", name.as_str().unwrap());
        size += read(&mut zip, &name).len();
    }
    assert_eq!(info["size"], size);
    assert_eq!(read(&mut zip, "files/Deniz_ Feneri.exe"), player);
    let game = Files::package(read(&mut zip, "files/game.rowlpkg")).unwrap();
    assert_eq!(game.asset("asset:audio/sea.ogg").unwrap(), b"waves");

    desk.player("windows-x86_64/rowl-setup.exe", b"no program");
    let done = desk.export(&project(|_| {}), Target::Setup);
    assert!(
        matches!(done, Err(ExportError::BadPlayer(Target::Setup))),
        "{done:?}"
    );
}

#[test]
fn an_installer_speaks_every_language_of_the_game() {
    let desk = Desk::new("speaks");
    desk.player("windows-x86_64/rowl-setup.exe", &program(b"installs"));
    desk.player("windows-x86_64/rowl-player.exe", &program(b"plays"));
    let game = project(|project| project.languages = vec!["tr".to_owned(), "de".to_owned()]);
    for (language, word) in [("de", "Installieren"), ("tr", "Hadi kur")] {
        let text = format!(
            r#"{{"format": "rowl.locale/1", "locale": "{language}",
                "words": {{"setup_install": "{word}", "start": "x"}}, "entries": {{}}}}"#
        );
        let path = RelPath::new(&format!("locales/{language}.json")).unwrap();
        game.write(&path, text.as_bytes()).unwrap();
    }
    let mut zip = open(&desk.export(&game, Target::Setup).unwrap());
    let info: serde_json::Value = serde_json::from_slice(&read(&mut zip, "setup.json")).unwrap();
    let words = info["words"].as_array().unwrap();
    let languages: Vec<_> = words.iter().map(|one| &one[0]).collect();
    assert_eq!(languages, ["tr", "de", "en"]);
    let say = |at: usize, word: &str| words[at][1][word].as_str().unwrap_or_default().to_owned();
    assert_eq!(say(0, "setup_install"), "Hadi kur");
    assert_eq!(say(0, "setup_cancel"), "Vazgeç");
    assert_eq!(say(1, "setup_install"), "Installieren");
    // What the author did not translate is there all the same.
    assert_ne!(say(1, "setup_cancel"), "");
    assert_eq!(say(2, "setup_install"), "Install");
    assert_eq!(say(0, "start"), "");
}

fn base() -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let packed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, content) in [
        ("AndroidManifest.xml", MANIFEST),
        ("res/drawable-nodpi-v4/icon.png", b"ours"),
        ("resources.arsc", b"names"),
        ("lib/arm64-v8a/librowl_player_android.so", b"runs on phones"),
    ] {
        zip.start_file(name, packed).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// All texts of binary XML that has them in UTF-16.
fn has(manifest: &[u8], text: &str) -> bool {
    let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    manifest.windows(text.len()).any(|part| part == text)
}

#[test]
fn a_game_for_a_phone_is_one_signed_file() {
    let desk = Desk::new("phone");
    desk.player("android/player.apk", &base());
    desk.player("NOTICES.txt", b"thanks");
    let plain = project(|_| {});
    let made = desk.export(&plain, Target::Android).unwrap();
    assert_eq!(made.file_name().unwrap(), "Deniz_ Feneri-1.2.3.apk");
    let bytes = fs::read(&made).unwrap();
    assert!(bytes.windows(16).any(|part| part == b"APK Sig Block 42"));
    let mut zip = open(&made);
    let manifest = read(&mut zip, "AndroidManifest.xml");
    for text in [
        "rowl.game.g00000000abcd",
        "Deniz: Feneri",
        "1.2.3",
        "android.app.NativeActivity",
    ] {
        assert!(has(&manifest, text), "{text}");
    }
    assert!(!has(&manifest, "com.rowl.player") && !has(&manifest, "Rowl Player"));
    assert!(
        manifest
            .windows(4)
            .any(|part| part == 1_002_003_u32.to_le_bytes())
    );
    assert_eq!(read(&mut zip, "res/drawable-nodpi-v4/icon.png"), b"ours");
    assert_eq!(read(&mut zip, "assets/NOTICES.txt"), b"thanks");
    for (name, page) in [
        ("lib/arm64-v8a/librowl_player_android.so", 16384),
        ("resources.arsc", 4),
        ("assets/game.rowlpkg", 4),
    ] {
        let entry = zip.by_name(name).unwrap();
        assert_eq!(entry.compression(), CompressionMethod::Stored, "{name}");
        assert_eq!(entry.data_start().unwrap() % page, 0, "{name}");
    }

    let own = project(|project| {
        project.app_id = Some("com.example.deniz".to_owned());
        project.icon = Some("asset:images/icon.png".to_owned());
        project.resolution = [1080, 1920];
    });
    let mut zip = open(&desk.export(&own, Target::Android).unwrap());
    let upright = read(&mut zip, "AndroidManifest.xml");
    assert!(has(&upright, "com.example.deniz"));
    let icon = image::load_from_memory(&read(&mut zip, "res/drawable-nodpi-v4/icon.png")).unwrap();
    let icon = icon.to_rgba8();
    assert_eq!(icon.dimensions(), (432, 432));
    // Its edge goes on, since every phone cuts another shape.
    let colors = [(0, 0), (80, 200), (350, 200), (431, 431)].map(|(x, y)| icon.get_pixel(x, y).0);
    assert_eq!(
        colors,
        [
            [200, 0, 0, 255],
            [200, 0, 0, 255],
            [0, 0, 200, 255],
            [0, 0, 200, 255]
        ]
    );

    let before = desk.made();
    for id in ["deniz", "com.2deniz", "com..deniz", "com.deniz feneri", ""] {
        let done = desk.export(
            &project(|one| one.app_id = Some(id.to_owned())),
            Target::Android,
        );
        assert!(
            matches!(&done, Err(ExportError::AppId(name)) if name == id),
            "{done:?}"
        );
    }
    for icon in [
        "asset:images/none.png",
        "asset:audio/sea.ogg",
        "../icon.png",
    ] {
        let done = desk.export(
            &project(|one| one.icon = Some(icon.to_owned())),
            Target::Android,
        );
        assert!(matches!(done, Err(ExportError::Icon(_))), "{done:?}");
    }
    desk.player("android/player.apk", b"no zip");
    let done = desk.export(&plain, Target::Android);
    assert!(
        matches!(done, Err(ExportError::BadPlayer(Target::Android))),
        "{done:?}"
    );
    assert_eq!(desk.made(), before);
}

#[test]
fn google_play_gets_a_bundle() {
    let desk = Desk::new("play");
    let players = desk.0.join("players");
    desk.player("android/play.zip", PLAY);
    assert!(!Target::Play.is_there(&players));
    desk.player("android/player.apk", &base());
    assert!(Target::Play.is_there(&players));
    desk.player("NOTICES.txt", b"thanks");
    let game = project(|project| {
        project.app_id = Some("com.example.deniz".to_owned());
        project.icon = Some("asset:images/icon.png".to_owned());
        project.resolution = [1080, 1920];
    });
    let made = desk.export(&game, Target::Play).unwrap();
    assert_eq!(made.file_name().unwrap(), "Deniz_ Feneri-1.2.3.aab");
    let mut zip = open(&made);
    let names: Vec<_> = zip
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    // Some tools of Java look for the signature only at the beginning.
    assert_eq!(
        names[..3],
        [
            "META-INF/MANIFEST.MF",
            "META-INF/ROWL.SF",
            "META-INF/ROWL.RSA"
        ]
    );
    let library = "base/lib/arm64-v8a/librowl_player_android.so";
    assert_eq!(read(&mut zip, library), b"runs on phones");
    assert!(
        names
            .iter()
            .all(|name| !name.contains(".arsc") && !name.ends_with('/'))
    );
    let packed = Files::package(read(&mut zip, "game/assets/game.rowlpkg")).unwrap();
    assert_eq!(packed.asset("asset:audio/sea.ogg").unwrap(), b"waves");
    assert_eq!(read(&mut zip, "game/assets/NOTICES.txt"), b"thanks");
    let icon = read(&mut zip, "base/res/drawable-nodpi-v4/icon.png");
    assert_eq!(image::load_from_memory(&icon).unwrap().width(), 432);
    let says = |manifest: &[u8], text: &[u8]| manifest.windows(text.len()).any(|part| part == text);
    let manifest = read(&mut zip, "base/manifest/AndroidManifest.xml");
    // versionCode and screenOrientation as `aapt2` writes them.
    let number = [0x32, 6, 0x3a, 4, 0x30, 0x93, 0x94, 0x3d];
    let turned = [0x32, 4, 0x3a, 2, 0x30, 7];
    for text in [
        &b"com.example.deniz"[..],
        "Deniz: Feneri".as_bytes(),
        b"1.2.3",
        &number,
        &turned,
    ] {
        assert!(says(&manifest, text), "{text:?}");
    }
    assert!(!says(&manifest, b"Rowl Player") && !says(&manifest, b"com.rowl.player"));
    assert!(says(
        &read(&mut zip, "game/manifest/AndroidManifest.xml"),
        b"com.example.deniz"
    ));
    let first = fs::read(&made).unwrap();
    desk.export(&game, Target::Play).unwrap();
    assert!(
        fs::read(&made).unwrap() == first,
        "the same project makes another bundle"
    );

    // Java and Google decide themselves, where they are.
    let told = |program: &str, args: &[&OsStr]| {
        let done = std::process::Command::new(program)
            .args(args)
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&[done.stdout, done.stderr].concat()).into_owned())
    };
    let signed = || told("jarsigner", &["-verify".as_ref(), made.as_ref()]);
    let Some(good) = signed() else {
        eprintln!("not tried: there is no jarsigner");
        return;
    };
    assert!(
        good.contains("jar verified") && !good.contains("unsigned entries"),
        "{good}"
    );
    let tool = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let tool = tool.join(".cache/rowl-tools/bundletool.jar");
    if tool.is_file() {
        let file = OsString::from(format!("--bundle={}", made.display()));
        let args = [
            "-jar".as_ref(),
            tool.as_ref(),
            "validate".as_ref(),
            file.as_ref(),
        ];
        let told = told("java", &args).unwrap();
        assert!(told.contains("Asset pack: game"), "{told}");
    } else {
        eprintln!("not tried: there is no bundletool");
    }
    let mut bytes = first;
    let game = bytes.windows(5).rposition(|part| part == b"waves").unwrap();
    bytes[game] ^= 1;
    fs::write(&made, bytes).unwrap();
    assert!(
        !signed().unwrap().contains("jar verified"),
        "a changed game is a good one"
    );

    desk.player("android/play.zip", &base());
    let done = desk.export(&project(|_| {}), Target::Play);
    assert!(
        matches!(done, Err(ExportError::BadPlayer(Target::Play))),
        "{done:?}"
    );
}

/// Android itself decides whether a signature is good; its tool does the same.
#[test]
fn android_takes_the_signature() {
    let home = std::env::var_os("ANDROID_HOME").map(PathBuf::from);
    let home = home.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join("Android/Sdk")));
    let tool = home.map(|home| home.join("build-tools/36.0.0/apksigner"));
    let Some(tool) = tool.filter(|tool| tool.is_file()) else {
        eprintln!("not tried: there is no apksigner");
        return;
    };
    let desk = Desk::new("signature");
    desk.player("android/player.apk", &base());
    // More than one part of a megabyte, and not a whole number of them.
    let game = project(|_| {});
    let noise: Vec<u8> = (0_u32..700_000)
        .flat_map(|at| at.wrapping_mul(2_654_435_761).to_le_bytes())
        .collect();
    game.write(&RelPath::new("assets/audio/noise.ogg").unwrap(), &noise)
        .unwrap();
    let made = desk.export(&game, Target::Android).unwrap();
    let verify = || {
        let mut command = std::process::Command::new(&tool);
        let done = command
            .args(["verify", "--verbose", "--print-certs"])
            .arg(&made)
            .output()
            .unwrap();
        (
            done.status.success(),
            String::from_utf8_lossy(&done.stdout).into_owned(),
        )
    };
    let (good, told) = verify();
    assert!(
        good && told.contains("v2 scheme (APK Signature Scheme v2): true"),
        "{told}"
    );
    assert!(told.contains("CN=Rowl game author"), "{told}");
    let mut bytes = fs::read(&made).unwrap();
    bytes[1_500_000] ^= 1;
    fs::write(&made, bytes).unwrap();
    assert!(!verify().0, "a changed game is taken for a good one");
}

#[test]
fn who_does_not_want_to_wait_gets_nothing() {
    let desk = Desk::new("stopped");
    desk.player("linux-x86_64/rowl-player", b"runs");
    let game = project(|_| {});
    let key = AuthorKey::new([7; 32]);
    let (players, out) = (desk.0.join("players"), desk.0.join("out"));
    // Whenever it is that somebody has enough.
    for patience in 0.. {
        let asked = Cell::new(0);
        let goes_on = || asked.replace(asked.get() + 1) < patience;
        let done = export(&game, Target::Linux, &players, &key, &out, |_| {}, &goes_on);
        if done.is_ok() {
            assert!(patience > 5, "{patience}");
            assert_eq!(desk.made().len(), 1);
            break;
        }
        assert!(matches!(done, Err(ExportError::Stopped)), "{done:?}");
        assert!(desk.made().is_empty(), "{patience}: {:?}", desk.made());
    }
    let nothing: Arc<dyn Storage> = Arc::new(MemoryStorage::default());
    let done = desk.export(&nothing, Target::Linux);
    assert!(matches!(done, Err(ExportError::NoProject)), "{done:?}");
}

#[test]
fn all_that_ask_at_once_get_the_same_key() {
    let desk = Desk::new("keys");
    let file = desk.0.join("keys/author.key");
    let open = || AuthorKey::open(&file).unwrap().package().to_bytes();
    let keys: Vec<_> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..8).map(|_| scope.spawn(open)).collect();
        all.into_iter().map(|one| one.join().unwrap()).collect()
    });
    assert!(keys.iter().all(|key| *key == keys[0]));
    // Nothing else lies there.
    assert_eq!(fs::read_dir(desk.0.join("keys")).unwrap().count(), 1);
}

#[test]
fn a_key_is_only_made_for_a_game_that_can_be_made() {
    let desk = Desk::new("ready");
    let players = desk.0.join("players");
    let game = project(|_| {});
    let missing = ready(&game, Target::Linux, &players);
    assert!(matches!(missing, Err(ExportError::NoPlayer(Target::Linux))));
    desk.player("linux-x86_64/rowl-player", b"runs");
    assert!(ready(&game, Target::Linux, &players).is_ok());
    let nothing: Arc<dyn Storage> = Arc::new(MemoryStorage::default());
    let missing = ready(&nothing, Target::Linux, &players);
    assert!(matches!(missing, Err(ExportError::NoProject)));
}

/// A game made with it would leave out what the older engine does not know, and nobody would say so.
#[test]
fn a_player_of_another_version_is_not_taken() {
    let desk = Desk::new("old-player");
    let players = desk.0.join("players");
    let game = project(|_| {});
    desk.player("linux-x86_64/rowl-player", b"runs");
    desk.player("windows-x86_64/rowl-player.exe", b"runs");
    desk.player("windows-x86_64/rowl-setup.exe", b"installs");
    let api = include_bytes!("../../../../api/rowl-api.json");
    desk.player("linux-x86_64.api.json", api);
    desk.player("windows-x86_64.api.json", b"{}");
    assert!(ready(&game, Target::Linux, &players).is_ok());
    for to in [Target::Windows, Target::Setup] {
        let old = ready(&game, to, &players);
        assert!(matches!(old, Err(ExportError::OldPlayer(of)) if of == to));
    }
}

#[test]
fn the_key_stays_the_same() {
    let desk = Desk::new("key");
    let file = desk.0.join("keys/author.key");
    let key = AuthorKey::open(&file).unwrap();
    let again = AuthorKey::open(&file).unwrap();
    assert_eq!(key.package().to_bytes(), again.package().to_bytes());
    assert_ne!(
        key.package().to_bytes(),
        AuthorKey::new([0; 32]).package().to_bytes()
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    assert!(!format!("{key:?}").contains(&key.package().to_bytes()[0].to_string()));
    fs::write(&file, b"something else").unwrap();
    assert!(matches!(AuthorKey::open(&file), Err(KeyError::NoKey)));
    assert_eq!(fs::read(&file).unwrap(), b"something else");
}

#[test]
fn a_game_has_a_name_everywhere() {
    for (name, file) in [
        ("Fener", "Fener"),
        ("Kim? Sen: \"ben\"", "Kim_ Sen_ _ben_"),
        ("  ..Uzak.. ", "Uzak"),
        ("con", "_con"),
        ("LPT1.oyun", "_LPT1.oyun"),
        ("COM10", "COM10"),
        ("company", "company"),
        ("灯台", "灯台"),
        ("///", "___"),
        (" . ", "game"),
        ("a\nb", "a_b"),
    ] {
        assert_eq!(file_name(name), file);
    }
    assert_eq!(file_name(&"ş".repeat(300)).chars().count(), 80);
    for (id, good) in [
        ("a.b", true),
        ("com.Example.g_2", true),
        ("com", false),
        ("a.", false),
        ("a.b-c", false),
        ("a._b", false),
        ("a.ş", false),
    ] {
        assert_eq!(is_app_id(id), good, "{id}");
    }
    assert!(!is_app_id(&format!("a.{}", "b".repeat(149))));
    assert!(is_app_id(&format!("a.{}", "b".repeat(148))));
    assert!(is_app_id(&app_id(&Project::new("x"))));
    let numbers = [
        "1.2.3",
        "v2",
        "0.1.0",
        "",
        "1.0-beta5",
        "3000.5000.7",
        "1.2.3.4",
        "1.x.4",
        "2.99999999999.0",
    ];
    let numbers = numbers.map(version_number);
    assert_eq!(
        numbers,
        [
            1_002_003,
            2_000_000,
            1000,
            1,
            1_000_000,
            2_099_999_007,
            1_002_003,
            1_000_004,
            2_999_000
        ]
    );
}

const WEB_PAGE: &str =
    "<html lang='{{language}}'><title>{{name}}</title>{{game}}<script src='{{engine}}/start.js'>";

fn names(zip: &ZipArchive<File>) -> Vec<String> {
    let names = zip.file_names().map(|name| name.unwrap().into_owned());
    names.collect()
}

/// Numbers as they stand in a file for a Mac.
fn long(file: &[u8], at: usize) -> usize {
    u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize
}

#[test]
fn a_game_for_a_mac_is_one_program() {
    let desk = Desk::new("mac");
    let project = project(|project| {
        project.name = "Deniz & Feneri".to_owned();
        project.app_id = Some("com.example.deniz_feneri".to_owned());
        project.languages = vec!["tr".to_owned(), "en".to_owned()];
        project.icon = Some("asset:images/icon.png".to_owned());
    });
    let missing = desk.export(&project, Target::Mac);
    assert!(matches!(missing, Err(ExportError::NoPlayer(Target::Mac))));
    desk.player("macos/rowl-player", b"no program");
    let bad = desk.export(&project, Target::Mac);
    assert!(matches!(bad, Err(ExportError::BadPlayer(Target::Mac))));
    let program = b"\xca\xfe\xba\xbe and two programs";
    desk.player("macos/rowl-player", program);
    desk.player("NOTICES.txt", b"thanks");
    let made = desk.export(&project, Target::Mac).unwrap();
    assert_eq!(made.file_name().unwrap(), "Deniz & Feneri-1.2.3-macos.zip");
    let mut zip = open(&made);
    let app = "Deniz & Feneri.app/Contents";
    let mut all = names(&zip);
    all.sort();
    let inside = [
        "Info.plist",
        "MacOS/player",
        "Resources/NOTICES.txt",
        "Resources/game.rowlpkg",
        "Resources/icon.icns",
    ];
    assert_eq!(all, inside.map(|file| format!("{app}/{file}")));
    assert_eq!(read(&mut zip, &format!("{app}/MacOS/player")), program);
    let mode = zip.by_name(&format!("{app}/MacOS/player")).unwrap();
    assert_eq!(mode.unix_mode().unwrap() & 0o777, 0o755);
    drop(mode);

    let info = String::from_utf8(read(&mut zip, &format!("{app}/Info.plist"))).unwrap();
    for (name, value) in [
        ("CFBundleName", "<string>Deniz &amp; Feneri</string>"),
        (
            "CFBundleIdentifier",
            "<string>com.example.deniz-feneri</string>",
        ),
        ("CFBundleShortVersionString", "<string>1.2.3</string>"),
        ("CFBundleVersion", "<string>1002003</string>"),
        ("CFBundleExecutable", "<string>player</string>"),
        ("CFBundleIconFile", "<string>icon</string>"),
        (
            "CFBundleLocalizations",
            "<array><string>tr</string><string>en</string></array>",
        ),
    ] {
        let line = format!("<key>{name}</key>{value}\n");
        assert!(info.contains(&line), "{line}{info}");
    }

    let icon = read(&mut zip, &format!("{app}/Resources/icon.icns"));
    assert_eq!((&icon[..4], long(&icon, 4)), (&b"icns"[..], icon.len()));
    let mut at = 8;
    let mut sizes = Vec::new();
    while at < icon.len() {
        let end = at + long(&icon, at + 4);
        sizes.push(image::load_from_memory(&icon[at + 8..end]).unwrap().width());
        at = end;
    }
    assert_eq!(sizes, [32, 64, 128, 256, 256, 512, 512]);
}

#[test]
fn a_game_for_an_iphone_waits_for_its_signature() {
    let desk = Desk::new("ios");
    desk.player("ios/rowl-player", b"\xcf\xfa\xed\xfe a program");
    let own = project(|project| project.icon = Some("asset:images/icon.png".to_owned()));
    let made = desk.export(&own, Target::Ios).unwrap();
    let ending = "Feneri-1.2.3-ios-unsigned.ipa";
    assert!(made.to_str().unwrap().ends_with(ending), "{made:?}");
    let mut zip = open(&made);
    let app = "Payload/Deniz_ Feneri.app";
    let info = String::from_utf8(read(&mut zip, &format!("{app}/Info.plist"))).unwrap();
    assert!(info.contains("LandscapeLeft") && !info.contains("Portrait"));
    assert!(info.contains("<key>UILaunchScreen</key><dict/>"));
    assert!(info.contains("<key>CFBundleIcons~ipad</key>"));
    let privacy = read(&mut zip, &format!("{app}/PrivacyInfo.xcprivacy"));
    assert!(String::from_utf8(privacy).unwrap().contains("35F9.1"));
    for (icon, side) in [
        ("60x60@2x", 120),
        ("60x60@3x", 180),
        ("76x76@2x~ipad", 152),
        ("83.5x83.5@2x~ipad", 167),
        ("1024", 1024),
    ] {
        let icon = read(&mut zip, &format!("{app}/AppIcon{icon}.png"));
        let icon = image::load_from_memory(&icon).unwrap();
        assert_eq!(icon.width(), side);
        assert!(!icon.color().has_alpha(), "the store refuses it");
    }
    let game = zip.by_name(&format!("{app}/game.rowlpkg")).unwrap();
    assert_eq!(
        game.compression(),
        CompressionMethod::Stored,
        "it is read where it lies"
    );
    drop(game);

    let upright = project(|project| project.resolution = [720, 1280]);
    let mut zip = open(&desk.export(&upright, Target::Ios).unwrap());
    let info = String::from_utf8(read(&mut zip, &format!("{app}/Info.plist"))).unwrap();
    assert!(info.contains("Portrait") && !info.contains("Landscape"));
    assert!(!info.contains("CFBundleIcons"));
}

#[test]
fn a_game_for_browsers_is_a_page_with_all_that_it_needs() {
    let desk = Desk::new("web");
    let game = project(|game| {
        game.name = "Deniz </title> & \"{{game}}\"".to_owned();
        game.icon = Some("asset:images/icon.png".to_owned());
        game.languages = vec!["tr".to_owned(), "en".to_owned()];
    });
    assert!(matches!(
        desk.export(&game, Target::Web),
        Err(ExportError::NoPlayer(Target::Web))
    ));
    desk.player("web/index.html", WEB_PAGE.as_bytes());
    desk.player("web/style.css", b"plain");
    desk.player("web/start.js", b"start");
    desk.player("web/snippets/a/b.js", b"sound");
    desk.player("NOTICES.txt", b"thanks");
    let made = desk.export(&game, Target::Web).unwrap();
    let mut zip = open(&made);
    let all = names(&zip);
    let find = |end: &str| {
        let name = all.iter().find(|name| name.ends_with(end));
        name.unwrap_or_else(|| panic!("{end} in {all:?}")).clone()
    };
    let (start, part) = (find("/start.js"), find("/0"));
    let engine = start.strip_suffix("/start.js").unwrap().to_owned();
    assert!(engine.starts_with("engine-") && part.starts_with("game-"));
    let sound = format!("{engine}/snippets/a/b.js");
    let mut right = vec![
        "NOTICES.txt",
        "icon.png",
        "index.html",
        "style.css",
        &sound,
        &start,
        &part,
    ];
    let mut sorted: Vec<_> = all.iter().map(String::as_str).collect();
    right.sort_unstable();
    sorted.sort_unstable();
    assert_eq!(sorted, right);

    let package = read(&mut zip, &part);
    let page = String::from_utf8(read(&mut zip, "index.html")).unwrap();
    // The name of the game is a text, whatever is in it.
    assert_eq!(
        page,
        format!(
            "<html lang='tr'><title>Deniz &lt;/title&gt; &amp; &quot;{{{{game}}}}&quot;</title>\
             {{ \"size\": {}, \"parts\": [\"{part}\"] }}<script src='{engine}/start.js'>",
            package.len()
        )
    );
    assert!(image::load_from_memory(&read(&mut zip, "icon.png")).is_ok());
    let files = Files::package(package).unwrap();
    assert_eq!(files.asset("asset:audio/sea.ogg").unwrap(), b"waves");
}

#[test]
fn names_in_a_page_change_with_what_is_behind_them() {
    let desk = Desk::new("web-names");
    desk.player("web/index.html", WEB_PAGE.as_bytes());
    desk.player("web/start.js", b"start");
    let folders = |desk: &Desk, game: &Arc<dyn Storage>| {
        let made = desk.export(game, Target::Web).unwrap();
        let all = names(&open(&made));
        let find = |begin: &str| {
            let name = all.iter().find(|name| name.starts_with(begin)).unwrap();
            name.split('/').next().unwrap().to_owned()
        };
        (find("engine-"), find("game-"))
    };
    let game = project(|_| {});
    let first = folders(&desk, &game);
    assert_eq!(folders(&desk, &game), first);
    let sea = RelPath::new("assets/audio/sea.ogg").unwrap();
    game.write(&sea, b"storm").unwrap();
    let second = folders(&desk, &game);
    assert!(second.0 == first.0 && second.1 != first.1);
    desk.player("web/start.js", b"begin");
    let third = folders(&desk, &game);
    assert!(third.0 != second.0 && third.1 == second.1);
}

#[test]
fn a_large_game_comes_in_parts() {
    let desk = Desk::new("web-parts");
    desk.player("web/index.html", WEB_PAGE.as_bytes());
    let game = project(|_| {});
    // Nothing that a package could make smaller.
    let mut state = 1_u64;
    let noise: Vec<u8> = std::iter::repeat_with(|| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as u8
    })
    .take(25 << 20)
    .collect();
    let sea = RelPath::new("assets/audio/sea.ogg").unwrap();
    game.write(&sea, &noise).unwrap();
    let made = desk.export(&game, Target::Web).unwrap();
    let mut zip = open(&made);
    let mut parts: Vec<_> = names(&zip);
    parts.retain(|name| name.starts_with("game-"));
    assert_eq!(parts.len(), 2);
    let whole: Vec<u8> = parts.iter().flat_map(|part| read(&mut zip, part)).collect();
    assert_eq!(read(&mut zip, &parts[0]).len(), 24 << 20);
    let page = String::from_utf8(read(&mut zip, "index.html")).unwrap();
    let list = format!(
        "{{ \"size\": {}, \"parts\": [\"{}\", \"{}\"] }}",
        whole.len(),
        parts[0],
        parts[1]
    );
    assert!(page.contains(&list), "{page}");
    let files = Files::package(whole).unwrap();
    assert!(files.asset("asset:audio/sea.ogg").unwrap() == noise);
}

#[test]
fn the_page_can_be_the_one_of_the_author() {
    let desk = Desk::new("web-own");
    desk.player("web/index.html", WEB_PAGE.as_bytes());
    desk.player("web/style.css", b"plain");
    desk.player("web/start.js", b"start");
    let game = project(|_| {});
    let write = |path: &str, data: &[u8]| {
        game.write(&RelPath::new(path).unwrap(), data).unwrap();
    };
    write("web/style.css", b"pink");
    write("web/art/back.png", b"sky");
    write("web/.notes", b"not for players");
    let made = desk.export(&game, Target::Web).unwrap();
    let mut zip = open(&made);
    assert_eq!(read(&mut zip, "style.css"), b"pink");
    assert_eq!(read(&mut zip, "art/back.png"), b"sky");
    let all = names(&zip);
    assert!(!all.iter().any(|name| name.contains(".notes")));
    assert_eq!(all.iter().filter(|name| *name == "style.css").count(), 1);
    // It is no part of the game.
    let part = all.iter().find(|name| name.starts_with("game-")).unwrap();
    let files = Files::package(read(&mut zip, part)).unwrap();
    assert!(
        files
            .story()
            .unwrap()
            .keys()
            .all(|path| !path.starts_with("web"))
    );

    write("web/index.html", b"<p>{{name}} {{engine}} {{game}}");
    let made = desk.export(&game, Target::Web).unwrap();
    let page = read(&mut open(&made), "index.html");
    assert!(page.starts_with(b"<p>Deniz: Feneri engine-"));
    // A page without the game is a mistake that nobody should find out from players.
    write("web/index.html", b"<p>{{name}}");
    let failed = desk.export(&game, Target::Web);
    assert!(matches!(failed, Err(ExportError::Page)), "{failed:?}");
}
