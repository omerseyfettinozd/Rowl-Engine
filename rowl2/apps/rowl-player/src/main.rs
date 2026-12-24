//! Desktop player.
#![deny(unsafe_code)]
// A game needs no black window beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rowl_audio::{Audio, Read, Silence, Speaker};
use rowl_game::Files;
use rowl_platform::menu::{Shelf, into_menu, name_for_systems, out_of_menu};
use rowl_platform::window::{WindowSettings, run};
use rowl_platform::{FileSource, MemoryStorage, folders};
use rowl_player::{
    NoUpdate, Player, Records, Report, Trial, Watched, about, device, is_update, mods, renew,
    saves, updates,
};
use rowl_render::GpuWish;
use rowl_schema::ProjectSet;
use rowl_stage::{Play, Setup, Studio, languages};
use rowl_util::Id;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;

/// The game beside its player.
const GAME: &str = "game.rowlpkg";
const ICON: &str = "icon.png";

const HELP: &str = "rowl-player <project folder or .rowlpkg file> [options]

Without a project it plays the file game.rowlpkg beside this program. Updates (.rowlupdate) that lie
there make it newer first; one can also be given instead of the project.

  --scene <id>       begin with this scene
  --slot <name>      begin with this save: 1, 2 and so on, auto or quick
  --gpu <which>      low, high, or a part of the name of a graphics card
  --window           do not fill the screen
  --mod <file>       add a mod (.rowlmod); a file of this kind alone does the same
  --no-mods          play without any mods this time
  --install          put the game into the menu of this computer (Linux), and end
  --uninstall        take it out of the menu again, and end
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
    /// Mods to add.
    mods: Vec<PathBuf>,
    /// Play without any.
    no_mods: bool,
    shot: Option<PathBuf>,
    trial: Option<PathBuf>,
    slot: Option<String>,
    telemetry: Option<PathBuf>,
    /// Whether the game shall be in the menu.
    menu: Option<bool>,
    /// Makes the game beside this program newer.
    update: Option<PathBuf>,
    /// A player started it, not an author.
    alone: bool,
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut folder = None;
    let mut options = Options {
        project: PathBuf::new(),
        scene: None,
        gpu: GpuWish::default(),
        window: false,
        mods: Vec::new(),
        no_mods: false,
        shot: None,
        trial: None,
        slot: None,
        telemetry: None,
        menu: None,
        update: None,
        alone: false,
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
            "--mod" => options.mods.push(value()?.into()),
            "--no-mods" => options.no_mods = true,
            "--install" => options.menu = Some(true),
            "--uninstall" => options.menu = Some(false),
            "--slot" => options.slot = Some(value()?),
            "--telemetry" => options.telemetry = Some(value()?.into()),
            "--shot" => options.shot = Some(value()?.into()),
            "--trial" => options.trial = Some(value()?.into()),
            name if name.starts_with("--") => return Err(format!("{name} is not known")),
            // What the system does when somebody opens one with the game.
            file if is_mod(Path::new(file)) => options.mods.push(arg.into()),
            _ if folder.is_some() || options.update.is_some() => {
                return Err("only one project can be played".to_owned());
            }
            _ if is_update(Path::new(&arg)) => options.update = Some(arg.into()),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    let elsewhere = options.scene.is_some() || options.shot.is_some() || options.trial.is_some();
    if options.slot.is_some() && elsewhere {
        return Err("--slot does not go together with --scene, --shot or --trial".to_owned());
    }
    if options.no_mods && !options.mods.is_empty() {
        return Err("--no-mods does not go together with a mod".to_owned());
    }
    if elsewhere && !options.mods.is_empty() {
        return Err("a mod is not added together with --scene, --shot or --trial".to_owned());
    }
    options.alone = folder.is_none();
    if options.menu.is_some() && !(options.alone && cfg!(target_os = "linux")) {
        return Err("only a game for Linux can put itself into the menu".to_owned());
    }
    options.project = folder.or_else(beside).ok_or("which project?")?;
    Ok(options)
}

fn is_mod(file: &Path) -> bool {
    let ending = file.extension();
    ending.is_some_and(|ending| ending.eq_ignore_ascii_case("rowlmod")) && file.is_file()
}

/// The game that came together with this program.
fn beside() -> Option<PathBuf> {
    beside_program(&std::env::current_exe().ok()?, GAME)
}

/// A file that came with the program. A game for a Mac has its files in a folder of their own.
fn beside_program(program: &Path, name: &str) -> Option<PathBuf> {
    let folder = program.parent()?;
    let mut places = vec![folder.join(name)];
    if folder.ends_with("Contents/MacOS") {
        places.push(folder.with_file_name("Resources").join(name));
    }
    places.into_iter().find(|file| file.is_file())
}

/// The picture beside the game.
fn icon() -> Option<([u32; 2], Vec<u8>)> {
    let file = beside_program(&std::env::current_exe().ok()?, ICON)?;
    let picture = image::open(file).ok()?.into_rgba8();
    Some((picture.dimensions().into(), picture.into_raw()))
}

/// Puts the game into the menu, or takes it out. Tells what happened.
fn menu(files: &Files, into: bool) -> Result<String, Box<dyn Error>> {
    let data = folders::user_data().ok_or("this system has no folder for menus")?;
    let game = files.project()?;
    let id = game.id.to_string();
    if into {
        let program = std::env::current_exe()?;
        let icon = program.with_file_name(ICON);
        let file = into_menu(&data, &id, &game.name, &program, &icon, Shelf::Games)?;
        return Ok(format!("{} is in the menu: {}", game.name, file.display()));
    }
    Ok(match out_of_menu(&data, &id)? {
        true => format!("{} is no longer in the menu", game.name),
        false => format!("{} was not in the menu", game.name),
    })
}

/// Makes the game newer if somebody wants that. Tells the player if it stays as it is.
fn newer(options: &Options) {
    let game = &options.project;
    let mut left = updates(game);
    let beside = left.len();
    left.extend(options.update.clone());
    let mut left: Vec<(PathBuf, bool)> = left
        .into_iter()
        .enumerate()
        .map(|(at, file)| (file, at < beside))
        .collect();
    // One can be for a version that another one makes.
    loop {
        let mut some = false;
        let mut refused = Vec::new();
        for (file, is_beside) in left {
            let error = match renew(game, &file) {
                Ok(version) => {
                    if let Some(version) = version {
                        eprintln!("the game is {version} now");
                        some = true;
                    }
                    if is_beside && let Err(error) = std::fs::remove_file(&file) {
                        eprintln!("{} cannot be removed: {error}", file.display());
                    }
                    continue;
                }
                Err(error) => error,
            };
            refused.push((file, is_beside, error));
        }
        if !some {
            for (file, is_beside, error) in refused {
                stays(game, &file, is_beside, &error);
            }
            return;
        }
        left = refused
            .into_iter()
            .map(|(file, is_beside, _)| (file, is_beside))
            .collect();
    }
}

/// Tells the player why a game did not become newer.
fn stays(game: &Path, file: &Path, is_beside: bool, error: &NoUpdate) {
    let why = format!("{}: {error}", file.display());
    eprintln!("{why}");
    if is_beside && !error.may_work() {
        // Nobody wants to read this at every start.
        let mut refused = file.to_path_buf().into_os_string();
        refused.push(".refused");
        let _ = std::fs::rename(file, refused);
    }
    let word = match error {
        // Nothing is wrong with the game.
        NoUpdate::Older | NoUpdate::Busy => return,
        NoUpdate::Write(_) => "update_unwritten",
        _ => "update_refused",
    };
    let told = std::env::temp_dir().join(format!("{GAME}.txt"));
    let text = format!("{}\n\n{why}\n", say(game, word));
    if std::fs::write(&told, text).is_ok() {
        show(&told);
    }
}

/// A word of the engine in the best language that the game has.
fn say(game: &Path, word: &str) -> String {
    let files = Files::open_any(game).and_then(|files| files.story());
    let files = files.unwrap_or_default();
    let project = ProjectSet::load(files.iter().map(|(path, file)| (path.as_str(), &**file)));
    let languages = languages(&project);
    let wanted: Vec<String> = sys_locale::get_locales().collect();
    let catalog = languages.catalog(languages.best(wanted.iter().map(String::as_str)));
    catalog.words().get(word).unwrap_or(&"").to_string()
}

/// Opens a file with the program that the player likes for it.
fn show(file: &Path) {
    let opener = match std::env::consts::OS {
        "windows" => "explorer",
        "macos" => "open",
        _ => "xdg-open",
    };
    // It is not waited for: the text may stay open longer than the game.
    if let Err(error) = Command::new(opener).arg(file).spawn() {
        tracing::warn!("{} cannot be shown: {error}", file.display());
    }
}

fn start(
    options: Options,
    files: Files,
    started: Instant,
    report: Option<Report>,
    last: Option<PathBuf>,
) -> Result<(), Box<dyn Error>> {
    let saves = match (&options.shot, &options.trial) {
        (None, None) => {
            let data = folders::user_data().ok_or("this system has no folder for saves")?;
            saves(&data.join("rowl"), &files)?
        }
        _ => Arc::new(MemoryStorage::default()),
    };
    let id = files.project()?.id.to_string();
    let device = device(folders::user_state().map(|folder| folder.join("rowl")));
    let quiet = options.shot.is_some();
    let shelf = (!options.no_mods)
        .then(|| mods(&saves, &files))
        .transpose()?;
    let scene = options.scene;
    let setup = move || Setup {
        languages: sys_locale::get_locales().collect(),
        files: files.clone(),
        saves: Arc::clone(&saves),
        store: None,
        mods: shelf.clone(),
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
    for file in &options.mods {
        let source = FileSource::open(file);
        let source = source.map_err(|error| format!("{}: {error}", file.display()))?;
        player.add_mod(Box::new(source), Duration::ZERO);
    }
    if let Some(last) = last {
        player.stopped(Box::new(move || show(&last)));
    }
    let settings = WindowSettings {
        id: name_for_systems(&id),
        icon: options.alone.then(icon).flatten(),
        title: player.title().to_owned(),
        size: [1280.0, 720.0],
        fullscreen: !options.window && player.fullscreen(),
    };
    if options.trial.is_some() {
        return Ok(run(settings, Trial::new(player, started, options.trial))?);
    }
    Ok(run(settings, Watched::new(player, report))?)
}

/// Tells the author what goes wrong, and writes down everything while a game is being made.
fn log(options: &Options, report: Option<Report>) -> Option<Records> {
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
    let kept = report.map(|report| {
        let kept = tracing_subscriber::fmt::layer().with_ansi(false);
        kept.with_writer(report).with_filter(told.clone())
    });
    let all = tracing_subscriber::registry().with(kept);
    let all = all.with(text.with_filter(told));
    all.with(layer.map(|layer| layer.with_filter(LevelFilter::INFO)))
        .init();
    if let Some(error) = failed {
        tracing::warn!("no telemetry: {error}");
    }
    records
}

/// Begins a report of this run, and finds that of one that stopped. The game goes on without.
fn keep_report(files: &Files) -> Option<(Report, Option<PathBuf>)> {
    let id = files.project().ok()?.id.to_string();
    let folder = folders::user_state()?.join("rowl").join("reports").join(id);
    let opened = Report::open(&folder, &about(Some(files)));
    let opened = opened.inspect_err(|error| eprintln!("no report: {error}"));
    let (report, last) = opened.ok()?;
    report.listen();
    Some((report, last))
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
    if options.alone {
        newer(&options);
    }
    let files = Files::open_any(&options.project);
    let files = match files {
        Ok(files) => files,
        Err(error) => {
            let why = format!("{}: {error}\n", options.project.display());
            eprint!("{why}");
            // A player sees no console, and nothing is known that a report could have for its name.
            let file = std::env::temp_dir().join(format!("{GAME}.txt"));
            if options.alone && std::fs::write(&file, why).is_ok() {
                show(&file);
            }
            return ExitCode::FAILURE;
        }
    };
    if let Some(into) = options.menu {
        return match menu(&files, into) {
            Ok(done) => {
                println!("{done}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let watched = options.shot.is_none() && options.trial.is_none();
    let (report, last) = watched
        .then(|| keep_report(&files))
        .flatten()
        .map_or((None, None), |(report, last)| (Some(report), last));
    let _records = log(&options, report.clone());
    let alone = options.alone;
    let result = start(options, files, started, report.clone(), last);
    match (result, report) {
        (Ok(()), report) => {
            if let Some(report) = report {
                report.done();
            }
            ExitCode::SUCCESS
        }
        (Err(error), report) => {
            eprintln!("{error}");
            let file = report.and_then(|report| report.failed(&error));
            // Players see no console.
            if let Some(file) = file.filter(|_| alone) {
                show(&file);
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Result<Options, String> {
        options(line.split_whitespace().map(str::to_owned))
    }

    fn wrong(line: &str) -> String {
        read(line).err().unwrap()
    }

    #[test]
    fn a_line_says_how_to_play() {
        let plain = read("game").unwrap();
        assert_eq!(plain.project, Path::new("game"));
        assert!(!plain.window && !plain.alone && plain.scene.is_none() && plain.slot.is_none());
        assert_eq!(plain.gpu, GpuWish::default());

        let all = read("--window --gpu low game --slot auto --telemetry told").unwrap();
        assert_eq!(all.project, Path::new("game"));
        assert!(all.window);
        assert_eq!(all.gpu, GpuWish::parse("low"));
        assert_eq!(all.slot.as_deref(), Some("auto"));
        assert_eq!(all.telemetry.as_deref(), Some(Path::new("told")));

        let id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b";
        let some = read(&format!("game --scene {id} --shot a.png --trial b.json")).unwrap();
        assert_eq!(some.scene, id.parse().ok());
        assert_eq!(some.shot.as_deref(), Some(Path::new("a.png")));
        assert_eq!(some.trial.as_deref(), Some(Path::new("b.json")));
    }

    #[test]
    fn a_game_for_a_mac_lies_in_a_folder_of_its_own() {
        let top = std::env::temp_dir().join(format!("rowl-beside-{}", std::process::id()));
        let app = top.join("Game.app/Contents");
        std::fs::create_dir_all(app.join("Resources")).unwrap();
        let game = app.join("Resources").join(GAME);
        std::fs::write(&game, "").unwrap();
        let found = |program: &str| beside_program(&app.join(program), GAME);
        assert_eq!(found("MacOS/player"), Some(game));
        assert_eq!(found("Other/player"), None);
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn a_line_that_makes_no_sense_says_why() {
        assert_eq!(wrong("game --width"), "--width is not known");
        assert!(wrong("game --install").starts_with("only a game for Linux"));
        assert_eq!(wrong("game --slot"), "--slot needs a value");
        assert_eq!(wrong("game --scene here"), "here is not an id");
        assert_eq!(wrong("one two"), "only one project can be played");
        assert_eq!(wrong("--window"), "which project?");
        assert_eq!(wrong("new.rowlupdate"), "which project?");
        assert_eq!(
            wrong("new.rowlupdate game"),
            "only one project can be played"
        );
        for other in [
            "--shot a",
            "--trial a",
            "--scene 3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b",
        ] {
            assert!(wrong(&format!("game --slot 1 {other}")).starts_with("--slot does not go"));
        }
    }

    /// Everything that can be said is in the help, and nothing else.
    #[test]
    fn the_help_is_complete() {
        for word in HELP
            .split_whitespace()
            .filter(|word| word.starts_with("--"))
        {
            assert!(
                !wrong(&format!("{word} --nothing")).contains(&format!("{word} is")),
                "{word}"
            );
        }
    }
}
