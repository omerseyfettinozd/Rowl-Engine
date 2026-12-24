//! Starts the editor that is used, or tries the new one.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Child, Command, ExitStatus};
use std::time::Duration;

use crate::slots::{Home, Slot, State};
use crate::{FAILED, GOOD, START};

/// How an editor ended.
#[derive(Debug)]
pub struct Outcome {
    /// Which one it was.
    pub slot: Slot,
    pub status: ExitStatus,
}

/// Starts the editor and waits for its end. A new version that ends before its window is there
/// is not started again; the one before takes its place at once.
pub fn start(home: &Home, own: &Path, args: &[OsString]) -> io::Result<Outcome> {
    let mut failed = None;
    // Without the lock somebody else tries it now, or makes it.
    let change = home.change().ok().flatten();
    let state = home.state();
    if change.is_some() && state.waits {
        let new = state.now.other();
        let release = home.release(new);
        // One that was tried before did not get to its window, or the computer was switched off.
        if !state.tried
            && release.is_some()
            && let Ok(in_use) = home.in_use(new)
        {
            home.put_state(State {
                tried: true,
                ..state
            })?;
            // An old one that stays would speak for the new version.
            let _ = fs::remove_file(home.good());
            let silent = match home.good().try_exists()? {
                true => Err(io::ErrorKind::AlreadyExists.into()),
                false => Ok(()),
            };
            let begun = silent
                .and_then(|()| command(home, own, new, args))
                .map(|mut command| {
                    command.env(GOOD, home.good());
                    command.spawn()
                });
            if let Ok(mut child) = begun.and_then(|child| child)
                && works(home, &mut child)?
            {
                home.put_state(State {
                    now: new,
                    ..State::default()
                })?;
                let _ = fs::remove_file(home.good());
                drop(change);
                let status = child.wait()?;
                drop(in_use);
                return Ok(Outcome { slot: new, status });
            }
        }
        home.put_state(State {
            now: state.now,
            ..State::default()
        })?;
        failed = Some(release.map_or_else(|| "?".to_owned(), |release| release.version));
    }
    // Somebody without the right to write here cannot lock it, but nobody can change it either.
    let mut slot = state.now;
    let mut in_use = home.in_use(slot);
    while change.is_none() && home.state().now != slot {
        // The one who had the lock is done with the new version.
        slot = home.state().now;
        in_use = home.in_use(slot);
    }
    drop(change);
    let mut command = command(home, own, slot, args)?;
    if let Some(version) = failed {
        command.env(FAILED, version);
    }
    let status = command.status()?;
    drop(in_use);
    Ok(Outcome { slot, status })
}

fn command(home: &Home, own: &Path, slot: Slot, args: &[OsString]) -> io::Result<Command> {
    let release = home.release(slot).ok_or(io::ErrorKind::NotFound)?;
    let mut command = Command::new(home.folder(slot).join(release.program));
    command.args(args).env(START, own);
    command.env_remove(GOOD).env_remove(FAILED);
    Ok(command)
}

/// Waits until the editor says that it works; `false` if it ends before.
fn works(home: &Home, child: &mut Child) -> io::Result<bool> {
    loop {
        if home.good().exists() {
            return Ok(true);
        }
        if child.try_wait()?.is_some() {
            // It may have said so with its last breath.
            return Ok(home.good().exists());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
