//! Shared by the test files; not every one uses everything.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rowl_convert::{Conversion, convert};
use rowl_schema::{ComponentSchema, Document, ProjectFile, ProjectSet};
use rowl_util::Id;
use serde_json::Value as Json;

pub const UUID: &str = "3f9c2e8a-5b41-4d6e-8a07-91c4d2f6b5e1";
pub const GRAPH: &str = "Assets/json/full_story_graph.json";

pub fn uuid() -> Id {
    UUID.parse().unwrap()
}

pub fn scene_id(node: i64) -> String {
    Id::legacy_node(uuid(), node).to_string()
}

pub fn temporary(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!(
        "rowl-convert-{name}-{}-{number}",
        std::process::id()
    ));
    fs::create_dir_all(&folder).unwrap();
    folder
}

pub fn read_tree(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(folder: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                walk(&entry.path(), &format!("{name}/"), out);
            } else {
                out.insert(name, fs::read(entry.path()).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(folder, "", &mut out);
    out
}

/// An old project with the given nodes, as the inside of the `nodes` list.
pub fn project(nodes: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = format!(
        r#"{{"project_uuid": "{UUID}", "name": "T", "version": "2.0",
            "virtualResolution": {{"width": 1280, "height": 720}},
            "defaultLocale": "tr", "supportedLocales": ["en", "tr"]}}"#
    );
    let graph = format!(r#"{{"format_version": 4, "start_node_id": 1, "nodes": [{nodes}]}}"#);
    BTreeMap::from([
        ("project.rowlproj".to_owned(), manifest.into_bytes()),
        (GRAPH.to_owned(), graph.into_bytes()),
    ])
}

/// One node holding one object with these components, as `(type, data)`.
pub fn node(id: u64, components: &[(&str, &str)], rest: &str) -> String {
    let components: Vec<String> = components
        .iter()
        .enumerate()
        .map(|(i, (kind, data))| {
            format!(r#"{{"type": "{kind}", "id": "c{i}", "enabled": true, "data": {data}}}"#)
        })
        .collect();
    format!(
        r#"{{"id": {id}, "title": "N{id}", "objects": [{{"id": "o", "name": "O",
            "is_active": true, "components": [{}]}}]{rest}}}"#,
        components.join(",")
    )
}

pub fn schemas() -> BTreeMap<String, ComponentSchema> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../schemas");
    read_tree(&folder)
        .into_iter()
        .filter(|(name, _)| name.ends_with(".json"))
        .map(|(_, bytes)| {
            let schema = ComponentSchema::from_json(&bytes).unwrap();
            (schema.type_name.to_string(), schema)
        })
        .collect()
}

/// The new project loads without a problem and every component fits its schema.
pub fn check_output(files: &BTreeMap<String, Vec<u8>>) {
    let set = ProjectSet::load(files.iter().map(|(p, b)| (p.as_str(), b.as_slice())));
    assert_eq!(set.problems(), []);
    assert!(set.project().unwrap().start_scene.is_some());
    let schemas = schemas();
    for (path, file) in set.files() {
        let ProjectFile::Scene(scene) = file else {
            continue;
        };
        for component in scene.objects.iter().flat_map(|o| &o.components) {
            let schema = &schemas[component.type_name.as_str()];
            assert_eq!(
                schema.check_data(&component.data),
                Vec::<String>::new(),
                "{path}"
            );
            for key in component.data.keys() {
                assert!(
                    schema.fields.iter().any(|f| f.name == *key),
                    "{path}: {key}"
                );
            }
        }
    }
}

pub fn converted(files: &BTreeMap<String, Vec<u8>>) -> Conversion {
    let conversion = convert(files).unwrap();
    check_output(&conversion.files);
    conversion
}

pub fn json(conversion: &Conversion, path: &str) -> Json {
    serde_json::from_slice(&conversion.files[path]).unwrap()
}

/// The scene of an old node.
pub fn scene(conversion: &Conversion, node: i64) -> Json {
    let id = scene_id(node);
    conversion
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".scene.json"))
        .map(|(_, bytes)| serde_json::from_slice::<Json>(bytes).unwrap())
        .find(|scene| scene["id"] == id.as_str())
        .unwrap()
}

/// The data of every component of a type, in order.
pub fn data(scene: &Json, kind: &str) -> Vec<Json> {
    let objects = scene["objects"].as_array().unwrap();
    objects
        .iter()
        .flat_map(|o| o["components"].as_array().unwrap())
        .filter(|c| c["type"] == format!("rowl.{kind}"))
        .map(|c| c["data"].clone())
        .collect()
}

pub fn warnings(conversion: &Conversion) -> Vec<String> {
    conversion
        .report
        .iter()
        .filter(|l| l.severity == rowl_convert::Severity::Warn)
        .map(ToString::to_string)
        .collect()
}

#[track_caller]
pub fn assert_warns(conversion: &Conversion, parts: &[&str]) {
    let all = warnings(conversion);
    assert!(
        all.iter().any(|w| parts.iter().all(|p| w.contains(p))),
        "no warning with {parts:?} in {all:#?}"
    );
}
