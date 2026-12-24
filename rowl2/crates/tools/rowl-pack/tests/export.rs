//! A project becomes a game that runs by itself. The players here are only stand-ins; the real
//! ones are made by `players.sh`, and a game made with them is tried by hand on each system.

use std::cell::Cell;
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
    desk.player("windows-x86_64/rowl-player.exe", b"runs on Windows");
    desk.player("NOTICES.txt", b"thanks");
    assert!(Target::Linux.is_there(&desk.0.join("players")));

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
        ["Deniz_ Feneri", "game.rowlpkg", "NOTICES.txt"].map(folder)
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
    assert_eq!(
        read(&mut open(&made), &folder("Deniz_ Feneri.exe")),
        b"runs on Windows"
    );
    // Nothing half done is left.
    let both = ["linux", "windows"].map(|name| format!("Deniz_ Feneri-1.2.3-{name}.zip"));
    assert_eq!(desk.made(), both);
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
