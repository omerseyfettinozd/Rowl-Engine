//! Desktop player.
#![deny(unsafe_code)]

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use rowl_audio::{Audio, Read, Silence, Speaker};
use rowl_game::Files;
use rowl_platform::window::{WindowSettings, run};
use rowl_platform::{MemoryStorage, folders};
use rowl_player::{Player, Trial, device, saves};
use rowl_render::GpuWish;
use rowl_stage::{Play, Setup, Studio};
use rowl_util::Id;

const HELP: &str = "rowl-player <project folder or .rowlpkg file> [options]

  --scene <id>       begin with this scene
  --gpu <which>      low, high, or a part of the name of a graphics card
  --window           do not fill the screen
  --trial <file>     play by itself, write how fast it was to a file and end
  --shot <file.png>  write the first picture to a file and end
";

struct Options {
    project: PathBuf,
    scene: Option<Id>,
    gpu: GpuWish,
    window: bool,
    shot: Option<PathBuf>,
    trial: Option<PathBuf>,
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
            "--shot" => options.shot = Some(value()?.into()),
            "--trial" => options.trial = Some(value()?.into()),
            name if name.starts_with("--") => return Err(format!("{name} is not known")),
            _ if folder.is_some() => return Err("only one project can be played".to_owned()),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    options.project = folder.ok_or("which project?")?;
    Ok(options)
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
    let player = if scene.is_some() || options.trial.is_some() {
        Player::new(Play::start(setup())?, options.gpu)
    } else {
        Player::with_title(Box::new(move || Play::open(setup())), options.gpu)?
    };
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

fn main() -> ExitCode {
    let started = Instant::now();
    let level = tracing_subscriber::fmt().with_writer(std::io::stderr);
    level.with_max_level(tracing::Level::INFO).init();
    let options = match options(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match start(options, started) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
