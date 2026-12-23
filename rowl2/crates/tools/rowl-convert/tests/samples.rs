//! The three sample projects of the old engine, through the file system.
#![deny(unsafe_code)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use common::{check_output, read_tree, temporary};
use rowl_convert::{REPORT_FILE, Severity, convert_folder};

const SAMPLES: [(&str, usize); 3] = [
    ("first_light", 3),
    ("second_signal", 4),
    ("kayip_tablo", 184),
];

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../samples")
        .join(name)
}

fn stamps(folder: &Path, out: &mut BTreeMap<PathBuf, SystemTime>) {
    out.insert(
        folder.to_path_buf(),
        folder.metadata().unwrap().modified().unwrap(),
    );
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            stamps(&path, out);
        } else {
            out.insert(path.clone(), path.metadata().unwrap().modified().unwrap());
        }
    }
}

#[test]
fn every_sample_loads_clean_twice_the_same_and_leaves_the_source_alone() {
    for (name, scenes) in SAMPLES {
        let source = sample(name);
        let before = read_tree(&source);
        let mut times = BTreeMap::new();
        stamps(&source, &mut times);

        let folder = temporary(name);
        let report = convert_folder(&source, &folder.join("a")).unwrap();
        convert_folder(&source, &folder.join("b")).unwrap();

        let out = read_tree(&folder.join("a"));
        assert_eq!(out, read_tree(&folder.join("b")), "{name}");
        assert_eq!(before, read_tree(&source), "{name}");
        let mut after = BTreeMap::new();
        stamps(&source, &mut after);
        assert_eq!(times, after, "{name}");

        check_output(&out);
        let count = out.keys().filter(|p| p.ends_with(".scene.json")).count();
        assert_eq!(count, scenes, "{name}");
        for (path, bytes) in &before {
            if let Some(rest) = path.strip_prefix("Assets/")
                && !rest.starts_with("json/")
                && !rest.starts_with("locales/")
            {
                assert_eq!(
                    out.get(&format!("assets/{rest}")),
                    Some(bytes),
                    "{name} {path}"
                );
            }
        }
        let text = String::from_utf8(out[REPORT_FILE].clone()).unwrap();
        assert_eq!(text.lines().count(), report.len());
        // Only the doubts that are really in the samples.
        for line in report.iter().filter(|l| l.severity == Severity::Warn) {
            assert!(
                line.message.starts_with("script kept")
                    || (name == "second_signal" && line.path == "project_uuid"),
                "{name}: {line}"
            );
        }
        fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn target_must_be_new_and_apart_from_the_source() {
    let folder = temporary("target");
    let source = folder.join("source");
    for (path, bytes) in common::project(r#"{"id": 1}"#) {
        fs::create_dir_all(source.join(&path).parent().unwrap()).unwrap();
        fs::write(source.join(path), bytes).unwrap();
    }
    let before = read_tree(&folder);
    for target in [
        source.clone(),
        source.join("new"),
        folder.clone(),
        source.join("x/../y"),
    ] {
        assert!(
            convert_folder(&source, &target).is_err(),
            "{}",
            target.display()
        );
    }
    assert_eq!(read_tree(&folder), before);

    let full = folder.join("full");
    fs::create_dir(&full).unwrap();
    fs::write(full.join("keep"), "mine").unwrap();
    assert!(convert_folder(&source, &full).is_err());
    assert_eq!(fs::read(full.join("keep")).unwrap(), b"mine");

    let empty = folder.join("empty");
    fs::create_dir(&empty).unwrap();
    convert_folder(&source, &empty).unwrap();
    assert!(empty.join("project.rowl.json").is_file());
    fs::remove_dir_all(folder).unwrap();
}

#[cfg(unix)]
#[test]
fn links_are_not_followed() {
    let folder = temporary("links");
    let source = folder.join("source");
    for (path, bytes) in common::project(r#"{"id": 1}"#) {
        fs::create_dir_all(source.join(&path).parent().unwrap()).unwrap();
        fs::write(source.join(path), bytes).unwrap();
    }
    fs::write(folder.join("secret"), "secret").unwrap();
    std::os::unix::fs::symlink(folder.join("secret"), source.join("secret.txt")).unwrap();
    let report = convert_folder(&source, &folder.join("out")).unwrap();
    assert!(!folder.join("out/secret.txt").exists());
    assert!(
        report
            .iter()
            .any(|l| l.file == "secret.txt" && l.severity == Severity::Warn)
    );
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_failed_write_leaves_nothing() {
    let folder = temporary("failed");
    // `a` cannot be a file and a folder, so the second write fails.
    let files = BTreeMap::from([
        ("a".to_owned(), b"1".to_vec()),
        ("a/b".to_owned(), b"2".to_vec()),
    ]);
    assert!(rowl_convert::write_project(&files, &folder.join("out")).is_err());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);

    for name in ["../escape", "/absolute", "a\\b", "a/../../escape"] {
        let files = BTreeMap::from([(name.to_owned(), b"x".to_vec())]);
        assert!(
            rowl_convert::write_project(&files, &folder.join("out")).is_err(),
            "{name}"
        );
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "{name}");
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn command_line_exit_codes() {
    let folder = temporary("cli");
    let binary = env!("CARGO_BIN_EXE_rowl-convert");
    let run = |args: &[&Path]| Command::new(binary).args(args).output().unwrap();
    let out = folder.join("out");
    assert_eq!(run(&[]).status.code(), Some(2));
    assert_eq!(run(&[&folder.join("missing"), &out]).status.code(), Some(1));
    let done = run(&[&sample("first_light"), &out]);
    assert_eq!(done.status.code(), Some(0));
    assert_eq!(done.stdout, fs::read(out.join(REPORT_FILE)).unwrap());
    fs::remove_dir_all(folder).unwrap();
}
