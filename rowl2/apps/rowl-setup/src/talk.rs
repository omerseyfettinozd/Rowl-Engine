//! What the player is asked and told, and what is done then.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::bundle::{Bundle, Info, Trouble, UNINSTALL};
use crate::system::{self, Ask, Place};

/// Asks nothing.
const QUIET: &str = "/S";
/// Before the folder of the game, for a copy of the uninstaller elsewhere: no program can remove
/// itself.
const FROM: &str = "--from";

struct Talk {
    quiet: bool,
    info: Info,
    languages: Vec<String>,
}

impl Talk {
    fn word(&self, name: &str) -> String {
        self.info.word(&format!("setup_{name}"), &self.languages)
    }

    fn title(&self) -> String {
        format!("{} {}", self.info.name, self.info.version)
    }

    /// Asks with one button to go on and one to end. The second answer is that of the box below.
    fn ask(&self, text: &str, yes: &str, no: &str, tick: Option<&str>) -> (bool, bool) {
        if self.quiet {
            return (true, false);
        }
        system::ask(&Ask {
            window: &self.info.name,
            title: &self.title(),
            text,
            yes: Some(yes),
            no,
            tick,
        })
    }

    fn tell(&self, text: &str) {
        if !self.quiet {
            system::ask(&Ask {
                window: &self.info.name,
                title: &self.title(),
                text,
                yes: None,
                no: &self.word("close"),
                tick: None,
            });
        }
    }

    /// Whether to try once more.
    fn again(&self, trouble: &Trouble) -> bool {
        match trouble {
            Trouble::Running if !self.quiet => {
                let (again, cancel) = (self.word("again"), self.word("cancel"));
                self.ask(&self.word("running"), &again, &cancel, None).0
            }
            Trouble::Running | Trouble::Stopped => false,
            Trouble::Other(why) => {
                self.tell(&format!("{}\n\n{why}", self.word("failed")));
                false
            }
        }
    }
}

pub fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let quiet = args.iter().any(|arg| arg == QUIET);
    let own = env::current_exe().map_err(Trouble::from);
    let bundle = own.and_then(|own| Ok((Bundle::open(&own)?, own)));
    let (bundle, own) = match bundle {
        Ok(found) => found,
        Err(error) => {
            // There are no words either.
            if !quiet {
                system::ask(&Ask {
                    window: "Setup",
                    title: "This file is damaged. Please download it again.",
                    text: &format!("{error:?}"),
                    yes: None,
                    no: "OK",
                    tick: None,
                });
            }
            return ExitCode::FAILURE;
        }
    };
    let talk = Talk {
        quiet,
        info: bundle.info.clone(),
        languages: sys_locale::get_locales().collect(),
    };
    let from = args.iter().position(|arg| arg == FROM);
    let from = from.and_then(|at| args.get(at + 1)).map(PathBuf::from);
    let good = if bundle.installs() {
        install(&talk, bundle)
    } else {
        remove(&talk, &bundle, &own, from)
    };
    if good {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Where the game goes: where it is, or a new folder that no other game has.
fn folder(info: &Info) -> Result<PathBuf, Trouble> {
    if let Some(folder) = system::installed(&info.id) {
        return Ok(folder);
    }
    let all = system::folder(Place::Programs)?;
    let folder = all.join(&info.folder);
    if fs::read_dir(&folder).is_ok_and(|mut files| files.next().is_some()) {
        let short: String = info.id.chars().rev().take(6).collect();
        return Ok(all.join(format!("{} {short}", info.folder)));
    }
    Ok(folder)
}

/// The name of what leads to the game. Two games may have one name, but not one folder.
fn link(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or_default();
    format!("{}.lnk", name.to_string_lossy())
}

fn install(talk: &Talk, mut bundle: Bundle) -> bool {
    let info = &talk.info;
    let folder = match folder(info) {
        Ok(folder) => folder,
        Err(trouble) => return talk.again(&trouble),
    };
    let update = system::installed(&info.id).is_some();
    let shown = |place| Some(system::folder(place).ok()?.join(link(&folder)));
    let desktop = shown(Place::Desktop);
    let text = format!("{}\n{}", talk.word("ask"), folder.display());
    let yes = talk.word(if update { "update" } else { "install" });
    // Whoever took it away from there does not want it back.
    let tick = (!update).then(|| talk.word("desktop"));
    let (yes, on_desktop) = talk.ask(&text, &yes, &talk.word("cancel"), tick.as_deref());
    if !yes {
        return false;
    }
    loop {
        let (made, back) = work(talk, bundle, &folder);
        bundle = back;
        match made {
            Ok(()) => break,
            Err(trouble) if talk.again(&trouble) => {}
            Err(_) => return false,
        }
    }
    let program = folder.join(&info.program);
    let away = folder.join(UNINSTALL);
    let known = system::register(info, &folder, &program, &away);
    let menu = shown(Place::Menu);
    let links = menu.into_iter().chain(desktop.filter(|_| on_desktop));
    let linked: Result<Vec<()>, _> = links.map(|link| system::link(&link, &program)).collect();
    if let Err(trouble) = known.and(linked.map(drop)) {
        // The game is there, but nothing leads to it.
        talk.again(&trouble);
        return false;
    }
    if talk.quiet {
        return true;
    }
    let (play, close) = (talk.word("play"), talk.word("close"));
    if talk.ask(&talk.word("done"), &play, &close, None).0 {
        let _ = Command::new(&program).current_dir(&folder).spawn();
    }
    true
}

/// Installs it while a window shows how far that is.
fn work(talk: &Talk, mut bundle: Bundle, folder: &Path) -> (Result<(), Trouble>, Bundle) {
    if talk.quiet {
        return (bundle.install(folder, |_| true), bundle);
    }
    let (done, stop) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicBool::new(false)),
    );
    let made = Arc::new(Mutex::new(None));
    let size = talk.info.size.max(1);
    let thread = {
        let (done, stop, made) = (Arc::clone(&done), Arc::clone(&stop), Arc::clone(&made));
        let folder = folder.to_path_buf();
        std::thread::spawn(move || {
            let result = bundle.install(&folder, |bytes| {
                done.store(bytes, Ordering::Relaxed);
                !stop.load(Ordering::Relaxed)
            });
            if let Ok(mut made) = made.lock() {
                *made = Some(result);
            }
            bundle
        })
    };
    let how_far = || {
        let ready = made.lock().is_ok_and(|made| made.is_some()) || thread.is_finished();
        (!ready).then(|| (done.load(Ordering::Relaxed) * 100 / size).min(100) as u32)
    };
    let (window, cancel) = (&talk.info.name, talk.word("cancel"));
    if !system::wait(
        window,
        &talk.title(),
        &talk.word("works"),
        &cancel,
        &how_far,
    ) {
        stop.store(true, Ordering::Relaxed);
    }
    match thread.join() {
        Ok(bundle) => {
            let made = made.lock().ok().and_then(|mut made| made.take());
            (made.unwrap_or(Err(Trouble::Stopped)), bundle)
        }
        Err(broken) => std::panic::resume_unwind(broken),
    }
}

fn remove(talk: &Talk, bundle: &Bundle, own: &Path, from: Option<PathBuf>) -> bool {
    let Some(folder) = from else {
        let text = format!("{}\n{}", talk.word("remove_ask"), talk.word("saves"));
        let (yes, no) = (talk.word("remove"), talk.word("cancel"));
        if !talk.ask(&text, &yes, &no, None).0 {
            return false;
        }
        return leave(talk, own);
    };
    // Only what was installed goes away, wherever this program was copied to.
    if system::installed(&talk.info.id).as_deref() != Some(&*folder) {
        return false;
    }
    let mut tries = 20;
    loop {
        match bundle.remove(&folder) {
            // The one that started this is still there for a moment.
            Err(Trouble::Running) if tries > 0 => {
                tries -= 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            Ok(()) => break,
            Err(trouble) if talk.again(&trouble) => {}
            Err(_) => return false,
        }
    }
    let link = link(&folder);
    for place in [Place::Menu, Place::Desktop] {
        if let Ok(at) = system::folder(place) {
            let _ = fs::remove_file(at.join(&link));
        }
    }
    system::forget(&talk.info.id);
    talk.tell(&talk.word("removed"));
    true
}

/// Goes on as a copy in the folder for what nobody needs for long.
fn leave(talk: &Talk, own: &Path) -> bool {
    let Some(folder) = system::installed(&talk.info.id) else {
        // Somebody took it away before.
        talk.tell(&talk.word("removed"));
        return true;
    };
    let name = format!("rowl-uninstall-{}-{}.exe", talk.info.id, std::process::id());
    let copy = env::temp_dir().join(name);
    let started = fs::copy(own, &copy).and_then(|_| {
        let mut command = Command::new(&copy);
        command.arg(FROM).arg(folder);
        command.args(talk.quiet.then_some(QUIET));
        // Nobody stands in the folder that has to go.
        command.current_dir(env::temp_dir()).spawn()
    });
    match started {
        Ok(_) => true,
        Err(error) => talk.again(&error.into()),
    }
}
