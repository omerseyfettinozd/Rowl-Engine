//! Times saving and loading late in a long game:
//! `cargo run --release -p rowl-save --example bench_save [folder]`.
#![deny(unsafe_code)]

use std::sync::Arc;
use std::time::Instant;

use rowl_platform::{DirStorage, MemoryStorage, Storage};
use rowl_save::SaveFiles;
use rowl_schema::{Document, Save};
use rowl_util::Id;
use serde_json::{Map, Value, json};

/// 500 variables, 200 changed components, the longest past there is and 50 steps to go back.
fn save(game: Id) -> Result<Save, Box<dyn std::error::Error>> {
    let id = |n: usize| Id::v5(game, &n.to_string()).to_string();
    let map = |from: usize, count: usize, value: Value| -> Map<String, Value> {
        (from..from + count)
            .map(|n| (id(n), value.clone()))
            .collect()
    };
    let position = json!({"scene": id(0), "line": id(1), "line_index": 3});
    let line = |n: usize| json!({"scene": id(n / 20), "line": id(n)});
    let step = |n: usize| {
        json!({"position": position, "trail_added": 1, "history_added": 1,
            "variables": map(n, 3, json!(1)), "state": map(n, 2, json!({"opacity": 0.5}))})
    };
    let save = json!({
        "format": "rowl.save/1", "save_id": id(1), "device_id": id(2), "game_id": game.to_string(),
        "saved_at": "2026-12-23T10:00:00Z", "playtime_s": 40_000.5, "position": position,
        "variables": map(0, 500, json!(12)), "state": map(0, 200, json!({"opacity": 0.5, "x": 12.5})),
        "trail": (0..1_000).map(id).collect::<Vec<_>>(),
        "history": (0..1_000).map(line).collect::<Vec<_>>(),
        "rollback": (0..50).map(step).collect::<Vec<_>>(),
    });
    Ok(Save::from_json(&serde_json::to_vec(&save)?)?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = Id::new_v7();
    let save = save(game)?;
    println!("{} KiB", save.to_json().len() / 1024);
    let mut places: Vec<(&str, Arc<dyn Storage>)> =
        vec![("memory", Arc::new(MemoryStorage::default()))];
    if let Some(folder) = std::env::args().nth(1) {
        places.push(("disk", Arc::new(DirStorage::open(folder.as_ref())?)));
    }
    for (name, storage) in places {
        let files = SaveFiles::new(storage, game, None);
        let mut times = [Vec::new(), Vec::new()];
        for _ in 0..200 {
            let copy = save.clone();
            let start = Instant::now();
            files.write("bench", copy)?;
            times[0].push(start.elapsed());
            let start = Instant::now();
            files.read("bench")?;
            times[1].push(start.elapsed());
        }
        for (what, times) in ["write", "read"].iter().zip(&mut times) {
            times.sort();
            println!(
                "{name} {what}: median {:.2?}, p99 {:.2?}",
                times[100], times[198]
            );
        }
    }
    Ok(())
}
