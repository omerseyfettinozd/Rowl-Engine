//! Measures loading and writing a large project: `cargo run --release --example load_bench`.
#![deny(unsafe_code)]

use std::time::Instant;

use rowl_schema::ProjectSet;
use rowl_util::Id;

fn main() {
    const SCENES: i64 = 10_000;
    let project = Id::new_v7();
    let chapter = Id::new_v7();
    let mut files = vec![
        (
            "project.rowl.json".to_owned(),
            format!(
                r#"{{"format":"rowl.project/1","id":"{project}","name":"n","version":"1","resolution":[1,1],"revision":1}}"#
            ),
        ),
        (
            "chapters/a/chapter.json".to_owned(),
            format!(r#"{{"format":"rowl.chapter/1","id":"{chapter}","title":"a","order":0}}"#),
        ),
    ];
    for n in 0..SCENES {
        let objects: Vec<String> = (0..6)
            .map(|o| {
                format!(
                    r#"{{"id":"{}","name":"o","components":[{{"id":"{}","type":"a.b","data":{{"position":[1.5,2.0],"text":"Merhaba dünya, bu bir satır."}}}}]}}"#,
                    Id::legacy_object(project, n, &o.to_string()),
                    Id::legacy_object(project, n, &format!("c{o}")),
                )
            })
            .collect();
        files.push((
            format!("chapters/a/{n}.scene.json"),
            format!(
                r#"{{"format":"rowl.scene/1","id":"{}","title":"s","chapter":"{chapter}","objects":[{}],"flow":{{"next":[{{"id":"{}","to":"{}"}}]}}}}"#,
                Id::legacy_node(project, n),
                objects.join(","),
                Id::legacy_object(project, n, "e"),
                Id::legacy_node(project, (n + 1) % SCENES),
            ),
        ));
    }
    let bytes: usize = files.iter().map(|(_, text)| text.len()).sum();
    let start = Instant::now();
    let set = ProjectSet::load(files.iter().map(|(p, t)| (p.as_str(), t.as_bytes())));
    let load = start.elapsed();
    assert!(set.problems().is_empty(), "{:?}", set.problems().first());
    let start = Instant::now();
    let written: usize = set.files().map(|(_, file)| file.to_json().len()).sum();
    println!(
        "{SCENES} scenes, {} MB: load {load:.0?}, write {:.0?} ({} MB)",
        bytes >> 20,
        start.elapsed(),
        written >> 20
    );
}
