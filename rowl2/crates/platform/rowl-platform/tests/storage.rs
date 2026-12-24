//! Contract tests for portable paths and directory storage.
#![deny(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use rowl_platform::{DirStorage, FileErrorKind as K, RandomRead, RelPath, Storage};

struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "storage-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(d.join("root")).unwrap();
        Self(d)
    }
    fn root(&self) -> PathBuf {
        self.0.join("root")
    }
    fn open(&self) -> DirStorage {
        DirStorage::open(&self.root()).unwrap()
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn p(s: &str) -> RelPath {
    RelPath::new(s).unwrap()
}
#[track_caller]
fn kind<T: std::fmt::Debug>(r: Result<T, rowl_platform::FileError>) -> K {
    r.unwrap_err().kind()
}

#[test]
fn paths_are_portable() {
    for ok in [
        "a",
        "a/b.json",
        ".rowl/sync",
        "çayır/ş.png",
        "console",
        "com10",
        "a..b",
        "...x",
        "nul_",
        "aux1.txt",
    ] {
        assert_eq!(p(ok).as_str(), ok);
    }
    let long = "a".repeat(256);
    let deep = "aaaaaaaaa/".repeat(410) + "a";
    for bad in [
        "",
        "/",
        "/a",
        "a/",
        "a//b",
        ".",
        "..",
        "a/../b",
        "a/./b",
        "a\\b",
        "C:/a",
        "c:",
        "a*",
        "a?",
        "a\"",
        "<",
        ">",
        "|",
        "a\0",
        "a\n",
        "a\u{7f}",
        "a.",
        "a /b",
        "a/b ",
        "con",
        "NUL.txt",
        "conin$",
        "COM\u{b9}.txt",
        "a/Com1.tar.gz",
        "lpt9",
        "PRN",
        "aux",
        &long,
        &deep,
    ] {
        assert_eq!(RelPath::new(bad).unwrap_err().path(), bad);
    }
    let x = p("a/b/c.txt");
    assert_eq!(
        (x.file_name(), x.parent(), p("a").parent()),
        ("c.txt", Some(p("a/b")), None)
    );
    assert_eq!(p("a").join("b/c").unwrap(), p("a/b/c"));
    assert!(p("a").join("../b").is_err() && p("a").join("/b").is_err() && p("a").join("").is_err());
}

#[test]
fn read_write_list_remove() {
    let t = Tmp::new();
    let s: Box<dyn Storage> = Box::new(t.open());
    s.write(&p("b/c/x.txt"), b"hello").unwrap();
    s.write(&p("a.txt"), b"").unwrap();
    assert_eq!(s.read(&p("b/c/x.txt"), 5).unwrap(), b"hello");
    assert_eq!(kind(s.read(&p("b/c/x.txt"), 4)), K::TooLarge);
    assert_eq!(s.read(&p("a.txt"), 0).unwrap(), b"");
    s.write(&p("b/c/x.txt"), b"hi").unwrap();
    assert_eq!(s.read(&p("b/c/x.txt"), u64::MAX).unwrap(), b"hi");
    fs::write(t.root().join(".rowl-tmp-1-1"), "x").unwrap();
    fs::write(t.root().join("z "), "x").unwrap();
    let l = s.list(None).unwrap();
    assert_eq!(
        l.iter()
            .map(|e| (e.name.as_str(), e.is_dir, e.len))
            .collect::<Vec<_>>(),
        [("a.txt", false, 0), ("b", true, 0)]
    );
    assert_eq!(s.list(Some(&p("b/c"))).unwrap()[0].len, 2);
    let e = s.read(&p("no/x"), 9).unwrap_err();
    assert_eq!((e.kind(), e.path()), (K::NotFound, "no/x"));
    assert_eq!(kind(s.list(Some(&p("no")))), K::NotFound);
    assert_eq!(kind(s.remove(&p("no"))), K::NotFound);
    assert_eq!(kind(s.read(&p("b"), 9)), K::NotAFile);
    assert_eq!(kind(s.write(&p("b"), b"")), K::NotAFile);
    assert_eq!(kind(s.remove(&p("b"))), K::NotAFile);
    assert_eq!(kind(s.write(&p("a.txt/x"), b"")), K::NotADirectory);
    assert_eq!(kind(s.read(&p("a.txt/x"), 9)), K::NotADirectory);
    assert_eq!(kind(s.list(Some(&p("a.txt")))), K::NotADirectory);
    s.remove(&p("a.txt")).unwrap();
    assert_eq!(kind(s.read(&p("a.txt"), 9)), K::NotFound);
    assert_eq!(kind(DirStorage::open(&t.root().join("no"))), K::NotFound);
    assert_eq!(
        kind(DirStorage::open(&t.root().join("b/c/x.txt"))),
        K::NotADirectory
    );
}

#[cfg(unix)]
#[test]
fn links_and_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let t = Tmp::new();
    let s = t.open();
    let out = t.0.join("out");
    fs::create_dir(&out).unwrap();
    fs::write(out.join("secret"), "s").unwrap();
    symlink(&out, t.root().join("dir")).unwrap();
    symlink(out.join("secret"), t.root().join("file")).unwrap();
    symlink(out.join("new"), t.root().join("dangling")).unwrap();
    symlink("../out", t.root().join("rel")).unwrap();
    for r in ["dir/secret", "file", "rel/secret"] {
        assert_eq!(kind(s.read(&p(r), 9)), K::Outside, "{r}");
        assert_eq!(kind(s.write(&p(r), b"x")), K::Outside, "{r}");
    }
    assert_eq!(kind(s.write(&p("dangling"), b"x")), K::Outside);
    assert_eq!(kind(s.write(&p("dir/sub/new"), b"x")), K::Outside);
    assert_eq!(kind(s.remove(&p("dir/secret"))), K::Outside);
    assert_eq!(kind(s.list(Some(&p("dir")))), K::Outside);
    assert_eq!(fs::read_dir(&out).unwrap().count(), 1);
    assert_eq!(fs::read(out.join("secret")).unwrap(), b"s");
    s.remove(&p("file")).unwrap();
    assert!(out.join("secret").exists() && !t.root().join("file").is_symlink());

    s.write(&p("real/x"), b"1").unwrap();
    fs::set_permissions(t.root().join("real/x"), fs::Permissions::from_mode(0o640)).unwrap();
    symlink("real/x", t.root().join("in")).unwrap();
    s.write(&p("in"), b"2").unwrap();
    assert!(t.root().join("in").is_symlink());
    assert_eq!(s.read(&p("real/x"), 9).unwrap(), b"2");
    assert_eq!(
        fs::metadata(t.root().join("real/x"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o640
    );

    fs::set_permissions(t.root().join("real"), fs::Permissions::from_mode(0o555)).unwrap();
    assert_eq!(kind(s.write(&p("real/x"), b"3")), K::Denied);
    assert_eq!(s.read(&p("real/x"), 9).unwrap(), b"2");
    fs::set_permissions(t.root().join("real"), fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn readers_never_see_a_mix() {
    let t = Tmp::new();
    let s = t.open();
    let f = p("save.json");
    let bodies: Vec<Vec<u8>> = (b'a'..=b'd').map(|c| vec![c; 100_000]).collect();
    s.write(&f, &bodies[0]).unwrap();
    let done = AtomicBool::new(false);
    std::thread::scope(|sc| {
        let w: Vec<_> = bodies
            .iter()
            .map(|b| sc.spawn(|| (0..25).for_each(|_| s.write(&f, b).unwrap())))
            .collect();
        let r = sc.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                let got = s.read(&f, u64::MAX).unwrap();
                assert!(bodies.contains(&got), "mixed content, {} bytes", got.len());
            }
        });
        w.into_iter().for_each(|w| w.join().unwrap());
        done.store(true, Ordering::Relaxed);
        r.join().unwrap();
    });
    assert_eq!(
        fs::read_dir(t.root()).unwrap().count(),
        1,
        "temporary files left behind"
    );
}

#[test]
fn path_limits_are_exact() {
    let part = |n: usize| "a".repeat(n);
    assert!(RelPath::new(&part(255)).is_ok());
    let base = p(&[part(255).as_str(); 15].join("/")); // 3839 bytes
    let fits = format!("{}/{}", part(255), "b");
    assert_eq!(base.join(&part(255)).unwrap().as_str().len(), 4095);
    let e = base.join(&fits).unwrap_err();
    assert_eq!(
        e.path(),
        format!("{base}/{fits}"),
        "the whole rejected path is reported"
    );
    assert_eq!(p(&["a"; 2048].join("/")).as_str().len(), 4095);
    let exact = format!("{}/bb", ["a"; 2047].join("/"));
    assert_eq!(p(&exact).as_str().len(), 4096);
    assert!(RelPath::new(&format!("{exact}b")).is_err());
    assert!(e.to_string().contains("invalid"));
}

#[test]
fn errors_name_the_path_and_keep_the_cause() {
    use std::error::Error;
    let t = Tmp::new();
    let e = t.open().read(&p("no/x"), 9).unwrap_err();
    assert!(e.to_string().contains("no/x"));
    assert!(e.source().is_some());
}

#[cfg(unix)]
#[test]
fn link_chains_and_missing_targets_are_refused() {
    use std::os::unix::fs::symlink;
    let t = Tmp::new();
    let s = t.open();
    fs::create_dir(t.0.join("out")).unwrap();
    fs::create_dir(t.root().join("nested")).unwrap();
    symlink("../out/new", t.root().join("b")).unwrap();
    symlink("b", t.root().join("a")).unwrap();
    symlink("..", t.root().join("nested/up")).unwrap();
    symlink("nested/up/../out/new", t.root().join("c")).unwrap();
    symlink("loop", t.root().join("loop")).unwrap();
    symlink("nested", t.root().join("inside")).unwrap();
    for x in ["a", "b", "c", "loop", "a/x", "loop/x"] {
        assert_eq!(kind(s.write(&p(x), b"x")), K::Outside, "{x}");
        assert_eq!(kind(s.read(&p(x), 9)), K::Outside, "{x}");
    }
    assert!(t.root().join("b").is_symlink());
    assert_eq!(fs::read_dir(t.0.join("out")).unwrap().count(), 0);
    let listed = s.list(None).unwrap();
    let names: Vec<_> = listed.iter().map(|e| (e.name.as_str(), e.is_dir)).collect();
    // Links that cannot be read show up as files.
    assert_eq!(
        names,
        [
            ("a", false),
            ("b", false),
            ("c", false),
            ("inside", true),
            ("loop", false),
            ("nested", true)
        ]
    );
    s.write(&p("inside/deep/x"), b"1").unwrap();
    assert_eq!(fs::read(t.root().join("nested/deep/x")).unwrap(), b"1");
    s.remove(&p("loop")).unwrap();
    s.remove(&p("inside")).unwrap();
    assert!(t.root().join("nested/deep/x").exists());
}

#[cfg(unix)]
#[test]
fn a_file_that_grows_past_the_limit_is_refused() {
    // Files in /proc report length 0 and then give content, like a file that grows.
    if let Ok(s) = DirStorage::open(Path::new("/proc/self")) {
        assert_eq!(kind(s.read(&p("status"), 10)), K::TooLarge);
        assert!(s.read(&p("status"), 1 << 20).unwrap().len() > 10);
    }
}

#[test]
fn random_reads_of_memory() {
    let data = vec![1u8, 2, 3, 4];
    assert_eq!(RandomRead::len(&data), 4);
    assert!(!RandomRead::is_empty(&data));
    assert!(RandomRead::is_empty(&Vec::new()));
    let mut buf = [0; 2];
    data.read_at(2, &mut buf).unwrap();
    assert_eq!(buf, [3, 4]);
    data.read_at(4, &mut []).unwrap();
    for offset in [3, 4, 5, u64::MAX] {
        assert!(data.read_at(offset, &mut buf).is_err(), "{offset}");
    }
}

#[test]
fn random_reads_of_files() {
    let tmp = Tmp::new();
    let data: Vec<u8> = (0..=255).cycle().take(1 << 16).collect();
    tmp.open().write(&p("d/f.bin"), &data).unwrap();
    let file = tmp.open().open_random(&p("d/f.bin")).unwrap();
    assert_eq!(file.len(), data.len() as u64);
    std::thread::scope(|scope| {
        for thread in 0..8 {
            let (file, data) = (&file, &data);
            scope.spawn(move || {
                for step in 0..200 {
                    let at = (thread * 997 + step * 313) % (data.len() - 100);
                    let mut buf = [0; 100];
                    file.read_at(at as u64, &mut buf).unwrap();
                    assert_eq!(buf[..], data[at..at + 100]);
                }
            });
        }
    });
    assert!(file.read_at(data.len() as u64 - 1, &mut [0; 2]).is_err());
}

#[test]
fn random_open_refuses_what_read_refuses() {
    let tmp = Tmp::new();
    let store = tmp.open();
    store.write(&p("d/f"), b"x").unwrap();
    assert_eq!(kind(store.open_random(&p("d"))), K::NotAFile);
    assert_eq!(kind(store.open_random(&p("none"))), K::NotFound);
    #[cfg(unix)]
    {
        fs::write(tmp.0.join("secret"), b"s").unwrap();
        std::os::unix::fs::symlink(tmp.0.join("secret"), tmp.root().join("out")).unwrap();
        assert_eq!(kind(store.open_random(&p("out"))), K::Outside);
    }
}

#[test]
fn memory_behaves_like_a_folder() {
    use rowl_platform::{FileErrorKind, MemoryStorage};
    let path = |path: &str| RelPath::new(path).unwrap();
    let dir = std::env::temp_dir().join(format!("rowl-memory-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let folder = DirStorage::open(&dir).unwrap();
    let memory = MemoryStorage::default();
    let both: [&dyn Storage; 2] = [&folder, &memory];
    // Everything either one does, as text.
    let logs = both.map(|storage| {
        let mut log = Vec::new();
        let mut note = |what: String| log.push(what);
        for (name, data) in [
            ("b.txt", "1"),
            ("a/x/y.txt", "22"),
            ("a/z.txt", "3"),
            ("b.txt", "444"),
        ] {
            let done = storage.write(&path(name), data.as_bytes());
            note(format!("{:?}", done.map_err(|e| e.kind())));
        }
        for name in ["b.txt", "a", "a/x/y.txt", "no", "a/x"] {
            let read = storage.read(&path(name), 2).map_err(|e| e.kind());
            note(format!("{name}: {read:?}"));
            let list = storage.list(Some(&path(name))).map_err(|e| e.kind());
            let names = list.map(|list| {
                let mut names: Vec<_> = list.into_iter().map(|e| (e.name, e.is_dir)).collect();
                names.sort();
                names
            });
            note(format!("{name}: {names:?}"));
        }
        let mut top: Vec<_> = storage
            .list(None)
            .unwrap()
            .into_iter()
            .map(|e| (e.name, e.is_dir))
            .collect();
        top.sort();
        note(format!("{top:?}"));
        for name in ["a", "no", "b.txt", "b.txt"] {
            note(format!(
                "{:?}",
                storage.remove(&path(name)).map_err(|e| e.kind())
            ));
        }
        note(format!(
            "{:?}",
            storage.write(&path("a"), b"").map_err(|e| e.kind())
        ));
        assert!(storage.write(&path("a/z.txt/below"), b"").is_err());
        log
    });
    assert_eq!(logs[0], logs[1]);
    std::fs::remove_dir_all(&dir).unwrap();

    let small = MemoryStorage::with_limit(3);
    small.write(&path("a"), b"12").unwrap();
    small.write(&path("a"), b"123").unwrap();
    let full = small.write(&path("b"), b"1").unwrap_err();
    assert_eq!(full.kind(), FileErrorKind::NoSpace);
    assert_eq!(small.read(&path("a"), 9).unwrap(), b"123");
}

#[test]
fn what_is_appended_stands_behind_what_was_there() {
    let tmp = Tmp::new();
    let disk = tmp.open();
    let memory = rowl_platform::MemoryStorage::default();
    for storage in [&disk as &dyn Storage, &memory] {
        let file = p("folder/journal");
        for text in ["one ", "", "two"] {
            storage.append(&file, text.as_bytes()).unwrap();
        }
        assert_eq!(storage.read(&file, 7).unwrap(), b"one two");
        assert_eq!(kind(storage.append(&p("folder"), b"x")), K::NotAFile);
    }
}

#[test]
fn a_claimed_file_is_only_for_one() {
    let tmp = Tmp::new();
    fs::create_dir(tmp.root().join("dir")).unwrap();
    let file = p("folder/lock");
    let first = tmp.open().claim(&file).unwrap();
    assert!(first.is_some());
    assert!(tmp.open().claim(&file).unwrap().is_none());
    assert!(tmp.open().claim(&p("other")).unwrap().is_some());
    drop(first);
    assert!(tmp.open().claim(&file).unwrap().is_some());
    assert!(tmp.open().claim(&p("dir")).is_err());
    // Nobody else can come to what is only in memory.
    let memory = rowl_platform::MemoryStorage::default();
    assert!(memory.claim(&file).unwrap().is_some());
}
