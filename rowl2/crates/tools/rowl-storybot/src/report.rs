use std::fmt::Write as _;

use rowl_story::{StoryError, When};
use rowl_util::{Coded, Id};
use serde_json::{Value as Json, json};

use crate::engine::EngineResult;
use crate::project::Game;
use crate::search::{Move, Walk};

/// The result for programs and for people.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// `rowl.storybot-report/1`
    pub json: Json,
    /// The same as Markdown.
    pub text: String,
    /// Number of things that are certainly wrong.
    pub problems: usize,
    /// Number of things that are wrong unless a script, which the bot does not run, helps.
    pub unsure: usize,
}

/// One thing to look at.
struct Finding {
    code: String,
    place: String,
    message: String,
    /// How to get there from a new game.
    way: Vec<String>,
    certain: bool,
}

/// Puts everything together.
pub fn report(game: &Game, walk: &Walk, engine: &EngineResult) -> Report {
    let mut findings = Vec::new();
    for problem in game.project.problems() {
        findings.push(Finding {
            code: problem.code().to_string(),
            place: problem.path().to_owned(),
            message: problem.message().to_owned(),
            way: Vec::new(),
            certain: true,
        });
    }
    let scripts = scenes_with_scripts(game, walk);
    let mut find = |code: &str, scene: Id, message: String, node: Option<usize>| {
        findings.push(Finding {
            code: code.to_owned(),
            place: game.title(scene).to_owned(),
            message,
            way: node.map_or_else(Vec::new, |node| way(game, walk, node)),
            // A script on the way may change a variable, and then this is wrong.
            certain: scripts == 0 || !matches!(code, "bot.unreachable" | "bot.never_open"),
        });
    };
    for problem in game.book.problems() {
        let code = problem.error.code();
        find(
            code.as_str(),
            problem.scene,
            problem.error.to_string(),
            None,
        );
    }
    for (problem, node) in &walk.problems {
        let code = problem.error.code();
        let message = match &problem.error {
            StoryError::AllFalse => "no option can be chosen, the engine picks a way".to_owned(),
            error => error.to_string(),
        };
        find(code.as_str(), problem.scene, message, Some(*node));
    }
    for problem in &engine.problems {
        let scene = walk.nodes[problem.node].scene;
        find(
            "bot.engine",
            scene,
            problem.what.clone(),
            Some(problem.node),
        );
    }
    let (mut options, mut edges, mut scripted) = ((0, 0), (0, 0), 0);
    for scene in game.book.scenes() {
        let reached = walk.scenes.contains_key(&scene.id);
        // Without the whole search nobody can say that there is no way.
        if !reached && walk.complete {
            find(
                "bot.unreachable",
                scene.id,
                "no way leads here".to_owned(),
                None,
            );
        }
        let choice = scene.choice.iter().flat_map(|choice| &choice.options);
        let choice = choice.map(|option| (option.id, &option.when, true));
        let exits = scene.exits.iter().map(|exit| (exit.id, &exit.when, false));
        for (id, when, is_option) in choice.chain(exits) {
            let taken = walk.taken.contains_key(&id);
            let count = if is_option { &mut options } else { &mut edges };
            count.0 += usize::from(taken);
            count.1 += 1;
            scripted += usize::from(matches!(when, When::Script(_)));
            // An option without a target is counted by the exit it takes.
            if !taken && reached && walk.complete && is_option {
                let name = option_name(game, scene.id, id);
                let message = format!("the option \"{name}\" can never be chosen");
                find("bot.never_open", scene.id, message, None);
            }
        }
    }

    let counts = json!({
        "scenes": {"seen": walk.scenes.len(), "all": game.book.scenes().len()},
        "options": {"seen": options.0, "all": options.1},
        "edges": {"seen": edges.0, "all": edges.1},
    });
    let ends: Vec<Json> = walk
        .ends
        .iter()
        .map(|(scene, node)| {
            json!({"id": scene.to_string(), "scene": game.title(*scene), "way": way(game, walk, *node)})
        })
        .collect();
    let listed: Vec<Json> = findings
        .iter()
        .map(|f| {
            json!({"code": f.code, "place": f.place, "message": f.message, "way": f.way,
            "certain": f.certain})
        })
        .collect();
    let json = json!({
        "format": "rowl.storybot-report/1",
        "complete": walk.complete,
        "states": walk.states,
        "seen": counts,
        "scripted_conditions": scripted,
        "scenes_with_scripts": scripts,
        "ends": ends,
        "engine": {"ways": engine.ways, "frames": engine.frames, "loads": engine.loads,
            "deleted_scenes": engine.deleted},
        "problems": listed,
    });

    let mut text = String::from("# Story bot\n\n");
    let mut line = |what: String| {
        // Writing to a string cannot fail.
        let _ = writeln!(text, "{what}");
    };
    let of = |(seen, all): (usize, usize)| format!("{seen} of {all}");
    let scenes = (walk.scenes.len(), game.book.scenes().len());
    line(format!("- Scenes: {}", of(scenes)));
    line(format!("- Options: {}", of(options)));
    line(format!("- Edges: {}", of(edges)));
    line(format!("- Ends: {}", walk.ends.len()));
    line(format!("- States: {}", walk.states));
    if !walk.complete {
        line("- **Not everything was seen:** the story has too many states.".to_owned());
    }
    if scripted > 0 {
        line(format!(
            "- Conditions only scripts can compute, taken as true: {scripted}"
        ));
    }
    if scripts > 0 {
        line(format!(
            "- Scenes with scripts, which were not run: {scripts}"
        ));
    }
    line(format!(
        "- In the engine: {} ways, {} saves loaded, {} deleted scenes",
        engine.ways, engine.loads, engine.deleted
    ));
    let (certain, unsure): (Vec<_>, Vec<_>) = findings.iter().partition(|f| f.certain);
    line(format!("\n## Problems: {}\n", certain.len()));
    for (at, finding) in certain.iter().chain(&unsure).enumerate() {
        if at == certain.len() {
            line(format!("\n## Unless a script helps: {}\n", unsure.len()));
        }
        line(format!(
            "- `{}` {}: {}",
            finding.code, finding.place, finding.message
        ));
        if !finding.way.is_empty() {
            line(format!("  - Way: {}", finding.way.join(" → ")));
        }
    }
    Report {
        json,
        text,
        problems: certain.len(),
        unsure: unsure.len(),
    }
}

/// Scenes the bot came to whose scripts might have done something there.
fn scenes_with_scripts(game: &Game, walk: &Walk) -> usize {
    let scenes = walk.scenes.keys().filter_map(|id| game.book.scene(*id));
    let scripted = scenes.filter(|scene| {
        let mut components = scene.doc().objects.iter().flat_map(|o| &o.components);
        components.any(|component| component.type_name.as_str() == "rowl.script")
    });
    scripted.count()
}

/// The label or text of an option.
fn option_name(game: &Game, scene: Id, option: Id) -> String {
    let find = || {
        let scene = game.book.scene(scene)?;
        let choice = scene.choice.as_ref()?;
        let at = choice.options.iter().position(|other| other.id == option)?;
        let components = scene.doc().objects.iter().flat_map(|o| &o.components);
        let component = components.into_iter().find(|c| c.id == choice.component)?;
        let data = serde_json::to_value(&component.data).ok()?;
        let entry = data.get("options")?.get(at)?;
        let names = ["label", "text"]
            .iter()
            .filter_map(|name| entry.get(name)?.as_str());
        names.map(str::to_owned).find(|name| !name.is_empty())
    };
    find().unwrap_or_else(|| option.to_string())
}

/// What the player does to get to a node.
fn way(game: &Game, walk: &Walk, node: usize) -> Vec<String> {
    let mut words = Vec::new();
    for node in walk.way(node) {
        let node = &walk.nodes[node];
        let from = node.parent.map(|parent| walk.nodes[parent].scene);
        match (node.step, from) {
            (Move::Start, Some(_)) => words.push("new game".to_owned()),
            (Move::Go { choose, .. }, Some(from)) => {
                let title = game.title(from);
                words.push(match choose {
                    Some(option) => {
                        format!("{title}: \"{}\"", option_name(game, from, option))
                    }
                    None => title.to_owned(),
                });
            }
            (_, None) => {}
        }
    }
    let node = &walk.nodes[node];
    let from = node.parent.map(|parent| walk.nodes[parent].scene);
    // The last click of the last scene is no new place.
    if !(node.over && from == Some(node.scene)) {
        words.push(game.title(node.scene).to_owned());
    }
    words
}
