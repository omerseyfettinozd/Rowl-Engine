//! Desktop player.
#![deny(unsafe_code)]
// A game needs no black window beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use rowl_audio::{Audio, Read, Silence, Speaker};
use rowl_game::Files;
use rowl_platform::window::{WindowSettings, run};
use rowl_platform::{MemoryStorage, folders};
use rowl_player::{Player, Records, Trial, device, saves};
use rowl_render::GpuWish;
use rowl_stage::{Play, Setup, Studio};
use rowl_util::Id;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;

/// The game beside its player.
const GAME: &str = "game.rowlpkg";

const HELP: &str = "rowl-player <project folder or .rowlpkg file> [options]

Without a project it plays the file game.rowlpkg beside this program.

  --scene <id>       begin with this scene
  --slot <name>      begin with this save: 1, 2 and so on, auto or quick
  --gpu <which>      low, high, or a part of the name of a graphics card
  --window           do not fill the screen
  --trial <file>     play by itself, write how fast it was to a file and end
  --shot <file.png>  write the first picture to a file and end
  --telemetry <dir>  write down what happens in the game. A project folder does so anyway, in the
                     state folder of the user; nothing leaves this computer
";

struct Options {
    project: PathBuf,
    scene: Option<Id>,
    gpu: GpuWish,
    window: bool,
    shot: Option<PathBuf>,
    trial: Option<PathBuf>,
    slot: Option<String>,
    telemetry: Option<PathBuf>,
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut folder = None;
    let mut options = Options {
        project: PathBuf::new(),
        scene: None,
        gpu: GpuWish::default(),
        window: false,
        shot: None,
        trial: None,
        slot: None,
        telemetry: None,
    };
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--scene" => {
                let id = value()?;
                let id = id.parse().map_err(|_| format!("{id} is not an id"))?;
                options.scene = Some(id);
            }
            "--gpu" => options.gpu = GpuWish::parse(&value()?),
            "--window" => options.window = true,
            "--slot" => options.slot = Some(value()?),
            "--telemetry" => options.telemetry = Some(value()?.into()),
            "--shot" => options.shot = Some(value()?.into()),
            "--trial" => options.trial = Some(value()?.into()),
            name if name.starts_with("--") => return Err(format!("{name} is not known")),
            _ if folder.is_some() => return Err("only one project can be played".to_owned()),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    let elsewhere = options.scene.is_some() || options.shot.is_some() || options.trial.is_some();
    if options.slot.is_some() && elsewhere {
        return Err("--slot does not go together with --scene, --shot or --trial".to_owned());
    }
    options.project = folder.or_else(beside).ok_or("which project?")?;
    Ok(options)
}

/// The game that came together with this program.
fn beside() -> Option<PathBuf> {
    let game = std::env::current_exe().ok()?.with_file_name(GAME);
    game.is_file().then_some(game)
}

fn start(options: Options, started: Instant) -> Result<(), Box<dyn Error>> {
    let files = Files::open_any(&options.project)?;
    let saves = match (&options.shot, &options.trial) {
        (None, None) => {
            let data = folders::user_data().ok_or("this system has no folder for saves")?;
            saves(&data.join("rowl"), &files)?
        }
        _ => Arc::new(MemoryStorage::default()),
    };
    let device = device(folders::user_state().map(|folder| folder.join("rowl")));
    let quiet = options.shot.is_some();
    let scene = options.scene;
    let setup = move || Setup {
        languages: sys_locale::get_locales().collect(),
        files: files.clone(),
        saves: Arc::clone(&saves),
        device,
        scene,
        speaker: match quiet {
            true => Box::new(|_| Box::new(Silence)),
            false => Box::new(|read: Read| Box::new(Audio::open(read)) as Box<dyn Speaker>),
        },
    };
    if let Some(file) = options.shot {
        let play = Play::start(setup())?;
        let picture = Studio::open()?.png(&play, None, play.size())?;
        std::fs::write(file, picture)?;
        return Ok(());
    }
    // Who asks for a scene wants to see that, and a trial presses keys for the story.
    let mut player = if scene.is_some() || options.trial.is_some() {
        Player::new(Play::start(setup())?, options.gpu)
    } else {
        Player::with_title(Box::new(move || Play::open(setup())), options.gpu)?
    };
    if let Some(slot) = &options.slot
        && !player.go_on_from(slot)
    {
        return Err(format!("the save {slot} cannot be loaded").into());
    }
    let settings = WindowSettings {
        title: player.title().to_owned(),
        size: [1280.0, 720.0],
        fullscreen: !options.window,
    };
    if options.trial.is_some() {
        return Ok(run(settings, Trial::new(player, started, options.trial))?);
    }
    Ok(run(settings, player)?)
}

/// Tells the author what goes wrong, and writes down everything while a game is being made.
fn log(options: &Options) -> Option<Records> {
    let own = || {
        Some(
            folders::user_state()?
                .join("rowl")
                .join("telemetry")
                .join("player"),
        )
    };
    let made = options.project.is_dir() && options.shot.is_none();
    let folder = options.telemetry.clone().or_else(|| own().filter(|_| made));
    let records = folder.map(|folder| Records::open(&folder));
    let (records, failed) = match records.transpose() {
        Ok(records) => (records, None),
        Err(error) => (None, Some(error)),
    };
    let (layer, records) = records.unzip();
    // Every event of the game would be too much to read.
    let told = Targets::new()
        .with_default(tracing::Level::INFO)
        .with_target("rowl_runtime::telemetry", LevelFilter::OFF);
    let text = tracing_subscriber::fmt::layer().with_writer(std::io::stderr);
    let all = tracing_subscriber::registry().with(text.with_filter(told));
    all.with(layer.map(|layer| layer.with_filter(LevelFilter::INFO)))
        .init();
    if let Some(error) = failed {
        tracing::warn!("no telemetry: {error}");
    }
    records
}

fn main() -> ExitCode {
    let started = Instant::now();
    let options = match options(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    let _records = log(&options);
    match start(options, started) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
