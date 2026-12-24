//! Times the bot on made-up stories: `cargo run --release -p rowl-storybot --example bench_storybot`.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::time::Instant;

use rowl_storybot::{Game, Limits, Mods, explore, play};
use rowl_util::Id;
use serde_json::{Value, json};

const FLAGS: usize = 30;

fn id(name: &str) -> String {
    let space = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse();
    space.map_or_else(|_| String::new(), |space| Id::v5(space, name).to_string())
}

/// `count` scenes, each with a choice of two ways on. With `worst`, every scene of the first
/// `2 * FLAGS` sets a flag or does not, and all of them are read at the end.
fn story(count: usize, worst: bool) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut put = |path: String, json: Value| {
        files.insert(path, serde_json::to_vec(&json).unwrap_or_default());
    };
    for at in 0..count {
        let to = |step: usize| id(&format!("s{}", (at + step).min(count - 1)));
        let flag = id(&format!("f{}", at / 2 % FLAGS));
        let when = if !worst && at < 2 * FLAGS {
            // Asks for what was decided a moment ago.
            format!("f{} < 3", at.saturating_sub(1) / 2 % FLAGS)
        } else if worst && at + FLAGS >= count {
            format!("f{} == 0", at % FLAGS)
        } else {
            String::new()
        };
        let component = |kind: &str, data: Value| json!({"id": id(&format!("s{at}/{kind}")), "type": format!("rowl.{kind}"), "data": data});
        let mut components = vec![component(
            "dialogue",
            json!({"lines": [{"content_id": id(&format!("s{at}/line")), "text": "."}]}),
        )];
        if at + 1 < count {
            let option = |n: usize, when: &str| json!({"id": id(&format!("s{at}/{n}")), "text": "t", "to": to(n), "when": when});
            let options = json!({"options": [option(1, ""), option(2, &when)]});
            components.push(component("choice", options));
        }
        if at % 2 == 1 && (!worst || at < 2 * FLAGS) {
            let ops = json!({"ops": [{"var": flag, "op": "set", "value": 1}]});
            components.push(component("set_variables", ops));
        }
        put(
            format!("chapters/c/{at}.scene.json"),
            json!({"format": "rowl.scene/1", "id": to(0), "title": format!("{at}"),
                "chapter": id("c"), "flow": {"next": []}, "objects": [
                    {"id": id(&format!("s{at}/o")), "name": "o", "components": components}]}),
        );
    }
    let variables: Vec<Value> = (0..FLAGS)
        .map(|n| json!({"id": id(&format!("f{n}")), "name": format!("f{n}"), "type": "int", "default": 0, "scope": "game"}))
        .collect();
    put(
        "variables.json".into(),
        json!({"format": "rowl.variables/1", "variables": variables}),
    );
    put(
        "chapters/c/chapter.json".into(),
        json!({"format": "rowl.chapter/1", "id": id("c"), "title": "c", "start_scene": id("s0"),
            "order": 0}),
    );
    put(
        "project.rowl.json".into(),
        json!({"format": "rowl.project/1", "id": id("p"), "name": "p", "version": "1",
            "start_scene": id("s0"), "resolution": [1920, 1080], "revision": 0}),
    );
    files
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for (name, count, worst) in [
        ("typical", 1_000, false),
        ("typical", 5_000, false),
        ("2^30 states", 100, true),
    ] {
        let files = story(count, worst);
        let clock = Instant::now();
        let game = Game::new(files, Mods::default())?;
        let loaded = clock.elapsed();
        let walk = explore(&game, Limits::default());
        let explored = clock.elapsed() - loaded;
        let clock = Instant::now();
        let engine = play(&game, &walk, 20_000)?;
        println!(
            "{name}, {count} scenes: load {loaded:.1?}, search {explored:.1?} ({} states, \
             complete: {}), engine {:.1?} ({} frames, {} loads, {} problems)",
            walk.states,
            walk.complete,
            clock.elapsed(),
            engine.frames,
            engine.loads,
            engine.problems.len(),
        );
    }
    Ok(())
}
