use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rowl_audio::{Audio, Read, Speaker};
use rowl_game::Files;
use rowl_platform::android::{AndroidApp, opened_with, packed_file, share};
use rowl_platform::window::{WindowSettings, run_android};
use rowl_platform::{MemoryStorage, Storage};
use rowl_player::{Player, Records, Report, Trial, Watched, about, device, mods, saves};
use rowl_render::GpuWish;
use rowl_stage::{Play, Setup};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;

/// The game inside of the program.
const GAME: &str = "game.rowlpkg";

fn play(
    android: AndroidApp,
    files: Files,
    started: Instant,
    report: Option<Report>,
    last: Option<PathBuf>,
) -> Result<(), Box<dyn Error>> {
    let home = android.internal_data_path();
    let home = home.ok_or("the system gives no folder for saves")?;
    let saves: Arc<dyn Storage> = match cfg!(feature = "trial") {
        true => Arc::new(MemoryStorage::default()),
        false => saves(&home, &files)?,
    };
    let shelf = mods(&saves, &files)?;
    let device = device(Some(home));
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
    let wish = GpuWish::default();
    // A trial presses keys for the story, not for a title.
    let mut player = if cfg!(feature = "trial") {
        Player::new(Play::start(setup())?, wish)
    } else {
        Player::with_title(Box::new(move || Play::open(setup())), wish)?
    };
    match opened_with(&android) {
        Ok(Some(file)) => player.add_mod(file, Duration::ZERO),
        Ok(None) => {}
        Err(error) => tracing::warn!("the file cannot be opened: {error}"),
    }
    if let Some(last) = last {
        let android = android.clone();
        player.stopped(Box::new(move || {
            let text = Report::read(&last).map_err(|error| error.to_string());
            let shared =
                text.and_then(|text| share(&android, &text).map_err(|error| error.to_string()));
            if let Err(error) = shared {
                tracing::warn!("the report cannot be shared: {error}");
            }
        }));
    }
    let settings = WindowSettings {
        title: player.title().to_owned(),
        size: [1280.0, 720.0],
        fullscreen: true,
        ..WindowSettings::default()
    };
    if cfg!(feature = "trial") {
        // Some phones keep no log, and this folder can be read from a computer.
        let report = android.external_data_path();
        let report = report.map(|folder| folder.join("trial.json"));
        let trial = Trial::new(player, started, report);
        return Ok(run_android(android, settings, trial)?);
    }
    Ok(run_android(
        android,
        settings,
        Watched::new(player, report),
    )?)
}

/// Android calls this in a thread of its own.
#[allow(unsafe_code)]
// SAFETY: no other function of the program has this name.
#[unsafe(no_mangle)]
fn android_main(android: AndroidApp) {
    let started = Instant::now();
    // What is written here appears in the log of the phone, which has its own times.
    let told = Targets::new()
        .with_default(tracing::Level::INFO)
        .with_target("rowl_runtime::telemetry", LevelFilter::OFF);
    let log = tracing_subscriber::fmt::layer().with_writer(std::io::stderr);
    let log = log
        .with_ansi(false)
        .without_time()
        .with_filter(told.clone());
    // A trial writes down everything, where a computer can fetch it.
    let folder = android.external_data_path();
    let folder = folder.filter(|_| cfg!(feature = "trial"));
    let records = folder.map(|folder| Records::open(&folder.join("telemetry")));
    let (records, failed) = match records.transpose() {
        Ok(records) => (records, None),
        Err(error) => (None, Some(error)),
    };
    let (layer, _records) = records.unzip();
    let files = packed_file(&android, GAME).map_err(Box::<dyn Error>::from);
    let files = files.and_then(|file| Ok(Files::package(file)?));
    let home = android.internal_data_path();
    let opened = home.filter(|_| !cfg!(feature = "trial"));
    let about = about(files.as_ref().ok());
    let opened = opened.map(|home| Report::open(&home.join("reports"), &about));
    let (opened, no_report) = match opened.transpose() {
        Ok(opened) => (opened, None),
        Err(error) => (None, Some(error)),
    };
    let (report, last) = opened.map_or((None, None), |(report, last)| (Some(report), last));
    if let Some(report) = &report {
        report.listen();
    }
    let kept = report.clone().map(|report| {
        let kept = tracing_subscriber::fmt::layer().with_ansi(false);
        kept.with_writer(report).with_filter(told.clone())
    });
    let all = tracing_subscriber::registry().with(kept).with(log);
    all.with(layer.map(|layer| layer.with_filter(LevelFilter::INFO)))
        .init();
    if let Some(error) = failed {
        tracing::warn!("nothing is written down: {error}");
    }
    if let Some(error) = no_report {
        tracing::warn!("no report: {error}");
    }
    match files.and_then(|files| play(android, files, started, report.clone(), last)) {
        Ok(()) => {
            if let Some(report) = report {
                report.done();
            }
        }
        Err(error) => {
            tracing::error!("{error}");
            if let Some(report) = report {
                report.failed(&error);
            }
        }
    }
    // The activity ends when this returns, and the process with it.
}
