use std::error::Error;
use std::sync::Arc;
use std::time::Instant;

use rowl_audio::{Audio, Read, Speaker};
use rowl_game::Files;
use rowl_platform::android::{AndroidApp, packed_file};
use rowl_platform::window::{WindowSettings, run_android};
use rowl_platform::{MemoryStorage, Storage};
use rowl_player::{Player, Records, Trial, device, saves};
use rowl_render::GpuWish;
use rowl_stage::{Play, Setup};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;

/// The game inside of the program.
const GAME: &str = "game.rowlpkg";

fn play(android: AndroidApp, started: Instant) -> Result<(), Box<dyn Error>> {
    let files = Files::package(packed_file(&android, GAME)?)?;
    let home = android.internal_data_path();
    let home = home.ok_or("the system gives no folder for saves")?;
    let saves: Arc<dyn Storage> = match cfg!(feature = "trial") {
        true => Arc::new(MemoryStorage::default()),
        false => saves(&home, &files)?,
    };
    let device = device(Some(home));
    let setup = move || Setup {
        languages: sys_locale::get_locales().collect(),
        saves: Arc::clone(&saves),
        files: files.clone(),
        device,
        scene: None,
        speaker: Box::new(|read: Read| Box::new(Audio::open(read)) as Box<dyn Speaker>),
    };
    let wish = GpuWish::default();
    // A trial presses keys for the story, not for a title.
    let player = if cfg!(feature = "trial") {
        Player::new(Play::start(setup())?, wish)
    } else {
        Player::with_title(Box::new(move || Play::open(setup())), wish)?
    };
    let settings = WindowSettings {
        title: player.title().to_owned(),
        size: [1280.0, 720.0],
        fullscreen: true,
    };
    if cfg!(feature = "trial") {
        // Some phones keep no log, and this folder can be read from a computer.
        let report = android.external_data_path();
        let report = report.map(|folder| folder.join("trial.json"));
        let trial = Trial::new(player, started, report);
        return Ok(run_android(android, settings, trial)?);
    }
    Ok(run_android(android, settings, player)?)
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
    let log = log.with_ansi(false).without_time().with_filter(told);
    // A trial writes down everything, where a computer can fetch it.
    let folder = android.external_data_path();
    let folder = folder.filter(|_| cfg!(feature = "trial"));
    let records = folder.map(|folder| Records::open(&folder.join("telemetry")));
    let (records, failed) = match records.transpose() {
        Ok(records) => (records, None),
        Err(error) => (None, Some(error)),
    };
    let (layer, _records) = records.unzip();
    let all = tracing_subscriber::registry().with(log);
    all.with(layer.map(|layer| layer.with_filter(LevelFilter::INFO)))
        .init();
    if let Some(error) = failed {
        tracing::warn!("nothing is written down: {error}");
    }
    if let Err(error) = play(android, started) {
        tracing::error!("{error}");
    }
    // The activity ends when this returns, and the process with it.
}
