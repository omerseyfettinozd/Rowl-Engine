use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rowl_audio::{Audio, Read, Speaker};
use rowl_game::Files;
use rowl_platform::window::{WindowSettings, run};
use rowl_player::{Player, Report, Watched, about, device, mods, saves};
use rowl_render::GpuWish;
use rowl_stage::{Play, Setup};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;

/// The game inside of the program.
const GAME: &str = "game.rowlpkg";

fn game() -> Result<Files, Box<dyn Error>> {
    let game = std::env::current_exe()?.with_file_name(GAME);
    Ok(Files::open_any(&game)?)
}

/// Where the phone keeps what must not get lost. It makes no such folder by itself.
fn home() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support");
    std::fs::create_dir_all(&home).ok()?;
    Some(home)
}

fn play(files: Files, home: Option<&Path>, report: Option<Report>) -> Result<(), Box<dyn Error>> {
    let home = home.ok_or("the system gives no folder for saves")?;
    let saves = saves(home, &files)?;
    let shelf = mods(&saves, &files)?;
    let device = device(Some(home.to_path_buf()));
    let setup = move || Setup {
        languages: sys_locale::get_locales().collect(),
        saves: Arc::clone(&saves),
        files: files.clone(),
        store: None,
        mods: Some(Arc::clone(&shelf)),
        device,
        scene: None,
        speaker: Box::new(|read: Read| Box::new(Audio::open(read)) as Box<dyn Speaker>),
    };
    let player = Player::with_title(Box::new(move || Play::open(setup())), GpuWish::default())?;
    let settings = WindowSettings {
        title: player.title().to_owned(),
        size: [1280.0, 720.0],
        fullscreen: true,
        ..WindowSettings::default()
    };
    Ok(run(settings, Watched::new(player, report))?)
}

pub fn main() {
    let told = Targets::new()
        .with_default(tracing::Level::INFO)
        .with_target("rowl_runtime::telemetry", LevelFilter::OFF);
    let files = game();
    let home = home();
    let about = about(files.as_ref().ok());
    let opened = home
        .as_ref()
        .map(|home| Report::open(&home.join("reports"), &about));
    let (report, no_report) = match opened.transpose() {
        Ok(opened) => (opened.map(|(report, _)| report), None),
        Err(error) => (None, Some(error)),
    };
    if let Some(report) = &report {
        report.listen();
    }
    let kept = report.clone().map(|report| {
        let kept = tracing_subscriber::fmt::layer().with_ansi(false);
        kept.with_writer(report).with_filter(told.clone())
    });
    let log = tracing_subscriber::fmt::layer().with_writer(std::io::stderr);
    let log = log.with_ansi(false).with_filter(told);
    tracing_subscriber::registry().with(kept).with(log).init();
    if let Some(error) = no_report {
        tracing::warn!("no report: {error}");
    }
    // The system never comes back from here while the game runs.
    if let Err(error) = files.and_then(|files| play(files, home.as_deref(), report.clone())) {
        tracing::error!("{error}");
        if let Some(report) = report {
            report.failed(&error);
        }
    }
}
