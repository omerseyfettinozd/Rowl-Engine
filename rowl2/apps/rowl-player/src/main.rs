//! Desktop player.
#![deny(unsafe_code)]

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use rowl_audio::{Audio, Read, Silence, Speaker};
use rowl_game::Files;
use rowl_platform::window::{WindowSettings, run};
use rowl_platform::{MemoryStorage, folders};
use rowl_player::{Play, Player, Setup, Talk, compose, device, saves};
use rowl_render::{Gpu, GpuWish, Images, Painter, Picture};
use rowl_util::Id;

const HELP: &str = "rowl-player <project folder or .rowlpkg file> [options]

  --scene <id>       begin with this scene
  --gpu <which>      low, high, or a part of the name of a graphics card
  --window           do not fill the screen
  --shot <file.png>  write the first picture to a file and end
";

struct Options {
    project: PathBuf,
    scene: Option<Id>,
    gpu: GpuWish,
    window: bool,
    shot: Option<PathBuf>,
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut folder = None;
    let mut options = Options {
        project: PathBuf::new(),
        scene: None,
        gpu: GpuWish::default(),
        window: false,
        shot: None,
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
            name if name.starts_with("--") => return Err(format!("{name} is not known")),
            _ if folder.is_some() => return Err("only one project can be played".to_owned()),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    options.project = folder.ok_or("which project?")?;
    Ok(options)
}

/// The picture at the start, with all that is said in its first line.
fn shot(play: &Play, file: &Path) -> Result<(), Box<dyn Error>> {
    let gpu = pollster::block_on(Gpu::without_window())?;
    let mut painter = Painter::new(&gpu)?;
    let mut images = Images::new(0);
    let view = play.view().ok_or("there is nothing to see")?;
    let files = play.files();
    let read = |name: &str| files.asset(name).map_err(|error| error.to_string());
    let mut talk = Talk::default();
    talk.refresh(play, Duration::ZERO);
    talk.finish(Duration::ZERO);
    let shown = view.images().into_iter().chain(talk.images());
    let failed = images.prepare(&gpu, &mut painter, shown, read);
    let picture = Picture::new(&gpu, play.size())?;
    let scene = view.draw_list(|name| images.get(name));
    let list = compose(&scene, &mut talk, Duration::ZERO, play.size(), &images);
    for part in talk.new_parts() {
        painter.set_part(&gpu, &part)?;
    }
    painter.paint(&gpu, &picture, &list);
    let missing = talk.missing();
    if !missing.is_empty() {
        tracing::warn!("no font has {missing:?}");
    }
    std::fs::write(file, picture.png(&gpu)?)?;
    match failed.first() {
        None => Ok(()),
        Some((name, why)) => Err(format!("{name} cannot be shown: {why}").into()),
    }
}

fn start(options: Options) -> Result<(), Box<dyn Error>> {
    let files = Files::open_any(&options.project)?;
    let saves = match options.shot {
        Some(_) => Arc::new(MemoryStorage::default()),
        None => {
            let data = folders::user_data().ok_or("this system has no folder for saves")?;
            saves(&data.join("rowl"), &files)?
        }
    };
    let play = Play::start(Setup {
        files,
        saves,
        device: device(folders::user_state().map(|folder| folder.join("rowl"))),
        scene: options.scene,
        speaker: match options.shot {
            Some(_) => Box::new(|_| Box::new(Silence)),
            None => Box::new(|read: Read| Box::new(Audio::open(read)) as Box<dyn Speaker>),
        },
    })?;
    if let Some(file) = options.shot {
        return shot(&play, &file);
    }
    let settings = WindowSettings {
        title: play.title().to_owned(),
        size: [1280.0, 720.0],
        fullscreen: !options.window,
    };
    Ok(run(settings, Player::new(play, options.gpu))?)
}

fn main() -> ExitCode {
    let level = tracing_subscriber::fmt().with_writer(std::io::stderr);
    level.with_max_level(tracing::Level::INFO).init();
    let options = match options(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    match start(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
