//! Layer order, shadowing and failures.
#![deny(unsafe_code)]

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use common::{open, p, pack, packed, raw};
use rowl_platform::{DirStorage, Entry, FileError, FileErrorKind, RelPath, Storage};
use rowl_util::Coded;
use rowl_vfs::{LayerSource, PackageError, Vfs, VfsError};

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "vfs-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("root")).unwrap();
        Self(dir)
    }

    /// A directory layer with these files; a path ending in `/` is an empty directory.
    fn with(files: &[(&str, &str)]) -> Self {
        let tmp = Self::new();
        for (path, content) in files {
            let full = tmp.0.join("root").join(path);
            if path.ends_with('/') {
                fs::create_dir_all(full).unwrap();
            } else {
                fs::create_dir_all(full.parent().unwrap()).unwrap();
                fs::write(full, content).unwrap();
            }
        }
        tmp
    }

    fn layer(&self) -> LayerSource {
        LayerSource::Dir(Box::new(DirStorage::open(&self.0.join("root")).unwrap()))
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn package(files: &[(&str, &str)]) -> LayerSource {
    let entries: Vec<_> = files
        .iter()
        .map(|(path, content)| (*path, raw(content.as_bytes())))
        .collect();
    LayerSource::Package(open(pack(&entries)).unwrap())
}

fn read(vfs: &Vfs, path: &str) -> Option<String> {
    let opened = vfs.open(&p(path), 1000);
    match vfs.read(&p(path), 1000) {
        Ok(data) => {
            let opened = opened.unwrap();
            assert_eq!(opened.len(), data.len() as u64);
            for (at, byte) in (0..).zip(&data) {
                let mut one = [0];
                opened.read_at(at, &mut one).unwrap();
                assert_eq!(one, [*byte]);
            }
            assert!(opened.read_at(opened.len(), &mut [0]).is_err());
            Some(String::from_utf8(data).unwrap())
        }
        Err(VfsError::NotFound(_)) if opened.is_ok() => panic!("{path} can be opened"),
        Err(VfsError::NotFound(found)) => {
            assert_eq!(found, p(path));
            None
        }
        Err(other) => panic!("{other}"),
    }
}

fn files(vfs: &Vfs) -> Vec<(String, String)> {
    vfs.files()
        .unwrap()
        .into_iter()
        .map(|file| (file.path.to_string(), file.layer.to_owned()))
        .collect()
}

fn owned(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

/// `read`, `layer_of` and `files` must tell the same story about every path.
fn agree(vfs: &Vfs, paths: &[&str]) {
    let listed = files(vfs);
    for path in paths {
        let layer = vfs.layer_of(&p(path)).unwrap();
        let in_list = listed.iter().find(|file| file.0 == *path);
        assert_eq!(layer, in_list.map(|file| file.1.as_str()), "{path}");
        assert_eq!(layer.is_some(), read(vfs, path).is_some(), "{path}");
    }
}

#[test]
fn upper_layers_win() {
    let dir = Tmp::with(&[("b", "dir b"), ("d/e", "dir e"), ("only-dir", "1")]);
    let mut vfs = Vfs::new();
    assert_eq!(read(&vfs, "a"), None);
    assert!(vfs.files().unwrap().is_empty());
    vfs.push(
        "base",
        package(&[("a", "base a"), ("b", "base b"), ("d/e", "base e")]),
    );
    vfs.push("loose", dir.layer());
    vfs.push("mod", package(&[("d/e", "mod e"), ("m/n/o", "deep")]));

    assert_eq!(read(&vfs, "a").as_deref(), Some("base a"));
    assert_eq!(read(&vfs, "b").as_deref(), Some("dir b"));
    assert_eq!(read(&vfs, "d/e").as_deref(), Some("mod e"));
    assert_eq!(read(&vfs, "m/n/o").as_deref(), Some("deep"));
    assert_eq!(
        files(&vfs),
        owned(&[
            ("a", "base"),
            ("b", "loose"),
            ("d/e", "mod"),
            ("m/n/o", "mod"),
            ("only-dir", "loose"),
        ])
    );
    agree(
        &vfs,
        &[
            "a", "b", "d/e", "d", "m", "m/n", "m/n/o", "only-dir", "x", "a/x", "x/y",
        ],
    );
    assert_eq!(format!("{vfs:?}"), r#"["base", "loose", "mod"]"#);
}

#[test]
fn a_file_and_a_directory_of_the_same_name() {
    let lower: &[(&str, &str)] = &[("f", "file"), ("g/h/i", "deep"), ("keep", "k")];
    let upper: &[(&str, &str)] = &[("f/inside", "x"), ("g", "flat")];
    let lower_dir = Tmp::with(lower);
    let upper_dir = Tmp::with(upper);
    let paths = ["f", "f/inside", "g", "g/h", "g/h/i", "g/h/i/j", "keep"];
    for bottom_is_dir in [false, true] {
        for top_is_dir in [false, true] {
            let mut vfs = Vfs::new();
            let bottom = if bottom_is_dir {
                lower_dir.layer()
            } else {
                package(lower)
            };
            vfs.push("low", bottom);
            let top = if top_is_dir {
                upper_dir.layer()
            } else {
                package(upper)
            };
            vfs.push("high", top);
            assert_eq!(read(&vfs, "f"), None);
            assert_eq!(read(&vfs, "g/h/i"), None);
            assert_eq!(read(&vfs, "g/h/i/j"), None);
            assert_eq!(read(&vfs, "g").as_deref(), Some("flat"));
            assert_eq!(read(&vfs, "f/inside").as_deref(), Some("x"));
            assert_eq!(
                files(&vfs),
                owned(&[("f/inside", "high"), ("g", "high"), ("keep", "low")])
            );
            agree(&vfs, &paths);
        }
    }
}

#[test]
fn a_directory_in_the_middle_of_a_package_is_found() {
    let mut vfs = Vfs::new();
    vfs.push("low", package(&[("m", "file")]));
    vfs.push(
        "high",
        package(&[("a", "1"), ("b", "2"), ("m/n", "3"), ("z", "4")]),
    );
    assert_eq!(read(&vfs, "m"), None);
    assert_eq!(vfs.layer_of(&p("m")).unwrap(), None);
}

#[test]
fn every_level_of_a_package_directory_hides() {
    let mut vfs = Vfs::new();
    vfs.push("low", package(&[("a", "file"), ("b/c", "file")]));
    vfs.push("high", package(&[("a/x/y", "1"), ("b/c/d/e", "2")]));
    assert_eq!(
        files(&vfs),
        owned(&[("a/x/y", "high"), ("b/c/d/e", "high")])
    );
    agree(&vfs, &["a", "a/x", "a/x/y", "b/c", "b/c/d/e"]);
}

/// A storage whose root holds this many files and directories, all empty.
struct Wide {
    files: usize,
    dirs: usize,
}

impl Storage for Wide {
    fn read(&self, _: &RelPath, _: u64) -> Result<Vec<u8>, FileError> {
        unreachable!("listing does not read")
    }

    fn write(&self, _: &RelPath, _: &[u8]) -> Result<(), FileError> {
        unreachable!("listing does not write")
    }

    fn remove(&self, _: &RelPath) -> Result<(), FileError> {
        unreachable!("listing does not remove")
    }

    fn list(&self, path: Option<&RelPath>) -> Result<Vec<Entry>, FileError> {
        if path.is_some() {
            return Ok(Vec::new());
        }
        Ok((0..self.files + self.dirs)
            .map(|n| Entry {
                name: n.to_string(),
                is_dir: n >= self.files,
                len: 0,
            })
            .collect())
    }
}

#[test]
fn a_listing_has_a_size_limit() {
    const LIMIT: usize = 1 << 20;
    let list = |files, dirs| {
        let mut vfs = Vfs::new();
        vfs.push("wide", LayerSource::Dir(Box::new(Wide { files, dirs })));
        vfs.files().map(|found| found.len())
    };
    assert_eq!(list(LIMIT - 2, 2).unwrap(), LIMIT - 2);
    for (files, dirs) in [(LIMIT + 1, 0), (LIMIT - 1, 2)] {
        assert!(matches!(list(files, dirs), Err(VfsError::Endless { .. })));
    }
}

#[test]
fn hidden_entries_still_hide() {
    // The middle layer is covered by the top one and still covers the bottom one.
    let mut vfs = Vfs::new();
    vfs.push("low", package(&[("a/b", "low"), ("c", "low")]));
    vfs.push("middle", package(&[("a", "middle"), ("c/d", "middle")]));
    vfs.push("top", package(&[("a/x", "top"), ("c", "top")]));
    assert_eq!(files(&vfs), owned(&[("a/x", "top"), ("c", "top")]));
    agree(&vfs, &["a", "a/b", "a/x", "c", "c/d"]);
}

#[test]
fn an_empty_directory_hides_a_file() {
    let empty = Tmp::with(&[("f/", ""), ("g/h/", "")]);
    let mut vfs = Vfs::new();
    vfs.push("low", package(&[("f", "1"), ("g/h", "2"), ("g/i", "3")]));
    vfs.push("high", empty.layer());
    assert_eq!(files(&vfs), owned(&[("g/i", "low")]));
    agree(&vfs, &["f", "g", "g/h", "g/i"]);
}

#[test]
fn a_broken_copy_never_falls_back() {
    let good = pack(&[("a", raw(b"new"))]);
    let mut bad = good.clone();
    bad[156] ^= 1;
    let mut vfs = Vfs::new();
    vfs.push("base", package(&[("a", "old")]));
    vfs.push("patch", LayerSource::Package(open(bad).unwrap()));
    let error = vfs.read(&p("a"), 100).unwrap_err();
    assert!(matches!(
        &error,
        VfsError::Package { layer, path, source: PackageError::Corrupt(_) }
            if layer == "patch" && *path == p("a")
    ));
    assert!(error.to_string().contains("`patch`"));
    assert_eq!(error.code().as_str(), "vfs.package_corrupt");
    assert!(std::error::Error::source(&error).is_some());
    assert_eq!(vfs.layer_of(&p("a")).unwrap(), Some("patch"));
}

#[test]
fn too_large_never_falls_back() {
    let dir = Tmp::with(&[("b", "long content")]);
    let mut vfs = Vfs::new();
    vfs.push("base", package(&[("a", "1"), ("b", "1")]));
    let big = pack(&[("a", packed(&[0; 500]))]);
    vfs.push("pack", LayerSource::Package(open(big).unwrap()));
    vfs.push("loose", dir.layer());
    assert!(matches!(
        vfs.read(&p("a"), 10),
        Err(VfsError::Package {
            source: PackageError::TooLarge { len: 500, max: 10 },
            ..
        })
    ));
    let error = vfs.read(&p("b"), 1).unwrap_err();
    assert!(matches!(
        &error,
        VfsError::Dir { layer, source } if layer == "loose" && source.kind() == FileErrorKind::TooLarge
    ));
    assert_eq!(error.code().as_str(), "vfs.layer_io");
    assert!(error.to_string().contains("`loose`"));
    assert!(std::error::Error::source(&error).is_some());
    let missing = vfs.read(&p("zz"), 1).unwrap_err();
    assert_eq!(missing.code().as_str(), "vfs.not_found");
    assert!(missing.to_string().contains("zz"));
    assert!(std::error::Error::source(&missing).is_none());
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_outside_is_an_error() {
    let dir = Tmp::with(&[]);
    fs::write(dir.0.join("secret"), "s").unwrap();
    std::os::unix::fs::symlink(dir.0.join("secret"), dir.0.join("root/a")).unwrap();
    std::os::unix::fs::symlink(&dir.0, dir.0.join("root/out")).unwrap();
    let mut vfs = Vfs::new();
    vfs.push("base", package(&[("a", "old"), ("out/secret", "old")]));
    vfs.push("loose", dir.layer());
    for path in ["a", "out/secret"] {
        for result in [
            vfs.read(&p(path), 100).map(drop),
            vfs.layer_of(&p(path)).map(drop),
        ] {
            assert!(matches!(
                result,
                Err(VfsError::Dir { source, .. }) if source.kind() == FileErrorKind::Outside
            ));
        }
    }
    // The listing agrees: the broken links cover what is below them.
    let files: Vec<_> = vfs.files().unwrap();
    let files: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.layer)).collect();
    assert_eq!(files, [("a", "loose"), ("out", "loose")]);
}

#[cfg(unix)]
#[test]
fn a_cycle_of_links_ends_the_listing() {
    let dir = Tmp::with(&[("d/f", "x")]);
    let root = dir.0.join("root");
    std::os::unix::fs::symlink(&root, root.join("d/again")).unwrap();
    let mut vfs = Vfs::new();
    vfs.push("loop", dir.layer());
    let error = vfs.files().unwrap_err();
    assert!(matches!(&error, VfsError::Endless { layer } if layer == "loop"));
    assert_eq!(error.code().as_str(), "vfs.layer_endless");
    assert!(error.to_string().contains("loop"));
    assert!(std::error::Error::source(&error).is_none());
    assert_eq!(read(&vfs, "d/again/d/f").as_deref(), Some("x"));
}

#[test]
fn a_deep_tree_is_listed() {
    let deep = "d/".repeat(64) + "f";
    let dir = Tmp::with(&[(&deep, "x")]);
    let mut vfs = Vfs::new();
    vfs.push("deep", dir.layer());
    assert_eq!(files(&vfs), owned(&[(&deep, "deep")]));
}

#[test]
fn a_vanished_directory_layer_fails_the_listing() {
    let dir = Tmp::with(&[]);
    let mut vfs = Vfs::new();
    vfs.push("gone", dir.layer());
    fs::remove_dir(dir.0.join("root")).unwrap();
    assert!(matches!(vfs.files(), Err(VfsError::Dir { layer, .. }) if layer == "gone"));
}
