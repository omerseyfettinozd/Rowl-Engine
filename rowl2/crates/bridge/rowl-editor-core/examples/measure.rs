//! How long a change takes until its picture is there, in a project of many scenes:
//! `cargo run --release -p rowl-editor-core --example measure -- <project folder> [copies]`.
//! The folder is copied before; nothing in it changes.
#![deny(unsafe_code)]

use std::path::Path;
use std::time::Instant;

use rowl_editor_core::{Ask, Editor, View};
use rowl_util::Id;
use serde_json::json;

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        match entry.file_type()?.is_dir() {
            true => copy(&entry.path(), &to)?,
            false => drop(std::fs::copy(entry.path(), to)?),
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let from = args.next().ok_or("which project?")?;
    let copies: usize = args.next().map_or(Ok(0), |count| count.parse())?;
    let folder = std::env::temp_dir().join(format!("rowl-measure-{}", Id::new_v7()));
    copy(Path::new(&from), &folder)?;
    let outline = Editor::open(&folder)?.ask(Ask::Outline)?;
    let first = &outline["scenes"][0];
    let path = first["path"].as_str().ok_or("no scene")?;
    let text = std::fs::read_to_string(folder.join(path))?;
    let ids = ids_of(&text);
    for number in 0..copies {
        let mut text = text.clone();
        for id in &ids {
            text = text.replace(id, &Id::new_v7().to_string());
        }
        std::fs::write(
            folder.join(path.replace(".scene", &format!("-{number}.scene"))),
            text,
        )?;
    }
    let start = Instant::now();
    let mut editor = Editor::open(&folder)?;
    println!("open: {:.1?}", start.elapsed());
    let scene: Id = first["id"].as_str().ok_or("no id")?.parse()?;
    let objects = editor.ask(Ask::Scene { id: scene })?;
    let says = objects["objects"].as_array().into_iter().flatten();
    let mut says = says.flat_map(|object| object["components"].as_array().into_iter().flatten());
    let says = says.find(|component| component["type"] == "rowl.dialogue");
    let says: Id = says
        .and_then(|says| says["id"].as_str())
        .ok_or("no line")?
        .parse()?;
    let size = [1280, 720];
    editor.picture(&View::of(scene), size)?;
    let (mut set, mut picture) = (Vec::new(), Vec::new());
    for number in 0..100 {
        let start = Instant::now();
        let text = json!(format!("Line {number}"));
        editor.set(says, "/data/lines/0/text", Some(&text), true)?;
        set.push(start.elapsed());
        editor.picture(&View::of(scene), size)?;
        picture.push(start.elapsed());
    }
    for (name, mut times) in [("change", set), ("change and picture", picture)] {
        times.sort();
        println!("{name}: middle {:.1?}, p99 {:.1?}", times[50], times[98]);
    }
    for (name, question) in [
        ("outline", Ask::Outline),
        ("flow", Ask::Flow),
        ("problems", Ask::Problems),
        ("problems of texts", Ask::TextProblems),
        (
            "search",
            Ask::Search {
                text: "line 9".into(),
                field: None,
                count: 100,
            },
        ),
        (
            "search without an end",
            Ask::Search {
                text: "a".into(),
                field: None,
                count: 100,
            },
        ),
        (
            "uses",
            Ask::Uses {
                expression: None,
                what: scene.to_string(),
            },
        ),
    ] {
        let start = Instant::now();
        editor.ask(question)?;
        println!("{name}: {:.1?}", start.elapsed());
    }
    std::fs::remove_dir_all(folder)?;
    Ok(())
}

/// Every id in a text but that of its chapter.
fn ids_of(text: &str) -> Vec<String> {
    let mut ids: Vec<String> = text
        .lines()
        .filter(|line| !line.contains("\"chapter\"") && !line.contains("_style\""))
        .flat_map(|line| line.split('"'))
        .filter(|part| part.parse::<Id>().is_ok())
        .map(str::to_owned)
        .collect();
    ids.sort();
    ids.dedup();
    ids
}
