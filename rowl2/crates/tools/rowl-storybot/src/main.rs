//! `rowl-storybot <project folder> [report.json]`: 0 when all is well, 1 with problems, 2 when
//! it cannot play.
#![deny(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;

use rowl_game::Files;
use rowl_stage::proofread;
use rowl_storybot::{Game, Limits, explore, play, report};

/// About a minute.
const MAX_FRAMES: u64 = 3_000_000;

fn run(folder: &str, json: Option<&String>) -> Result<usize, String> {
    let game = Game::open(Path::new(folder)).map_err(|error| error.to_string())?;
    let walk = explore(&game, Limits::default());
    let engine = play(&game, &walk, MAX_FRAMES).map_err(|error| error.to_string())?;
    let files = Files::open(Path::new(folder)).map_err(|error| error.to_string())?;
    let texts = proofread(&files).map_err(|error| error.to_string())?;
    let report = report(&game, &walk, &engine, &texts);
    print!("{}", report.text);
    if let Some(path) = json {
        let text = format!("{:#}\n", report.json);
        std::fs::write(path, text).map_err(|error| format!("{path}: {error}"))?;
    }
    Ok(report.problems)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let ([folder] | [folder, _]) = arguments.as_slice() else {
        eprintln!("usage: rowl-storybot <project folder> [report.json]");
        return ExitCode::from(2);
    };
    match run(folder, arguments.get(1)) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(1),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
