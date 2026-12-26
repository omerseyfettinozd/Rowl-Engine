#![allow(unsafe_code)]
//! The functions as C sees them. Every one of them only turns addresses into slices and calls
//! `bridge`.
//!
//! What every caller promises: an address with a length may be read, or written where the function
//! gives something back, for that many bytes during the call; an address without a length for
//! what it points to. An address may be null only when its length is 0 or where it says so.

use crate::activity;
use crate::bridge::{
    Failure, Listener, Outcome, RowlListener, RowlStatus, begin_mod, close, convert, get, guarded,
    keep, kept, last_error, open, project, shut_down, tidied,
};

/// Longer sides cannot be drawn anywhere.
const LONGEST: u32 = 16_384;

/// Goes up when a function changes its meaning; new functions leave it as it is.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_abi_version() -> u32 {
    3
}

fn bad(what: &str) -> Failure {
    Failure::new(RowlStatus::InvalidArgument, what)
}

/// # Safety
/// See the promise of the caller at the top.
unsafe fn text<'a>(address: *const u8, length: usize) -> Outcome<&'a str> {
    if length == 0 {
        return Ok("");
    }
    if address.is_null() || length > isize::MAX as usize {
        return Err(bad("a text has no address"));
    }
    // SAFETY: the caller promises that so many bytes can be read there, and it is not null.
    let bytes = unsafe { std::slice::from_raw_parts(address, length) };
    std::str::from_utf8(bytes)
        .map_err(|_| Failure::new(RowlStatus::InvalidUtf8, "a text is not UTF-8"))
}

/// # Safety
/// See the promise of the caller at the top.
unsafe fn give<T>(place: *mut T, value: T) -> Outcome<()> {
    if place.is_null() {
        return Err(bad("there is no place for the answer"));
    }
    // SAFETY: the caller promises that it can be written, and it is not null. Nothing is
    // dropped there: these are plain numbers.
    unsafe { place.write_unaligned(value) };
    Ok(())
}

/// Copies an answer to the caller, or tells how much room it needs.
///
/// # Safety
/// See the promise of the caller at the top.
unsafe fn answer(bytes: &[u8], buffer: *mut u8, size: usize, needed: *mut usize) -> Outcome<()> {
    // SAFETY: passed on.
    unsafe { give(needed, bytes.len())? };
    if bytes.len() > size {
        let status = RowlStatus::BufferTooSmall;
        return Err(Failure::new(
            status,
            format!("{} bytes are needed", bytes.len()),
        ));
    }
    if bytes.is_empty() {
        return Ok(());
    }
    if buffer.is_null() {
        return Err(bad("there is no place for the answer"));
    }
    // SAFETY: the caller promises `size` bytes there, which are enough; they belong to the
    // caller, so they are not those of `bytes`.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, bytes.len()) };
    Ok(())
}

/// Why the last call of this thread did not work, in words. The text stays until the next call.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_last_error(
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    // Not guarded: that would replace the text, and there is nothing here that can panic.
    // SAFETY: passed on.
    match unsafe { answer(last_error().as_bytes(), buffer, size, needed) } {
        Ok(()) => RowlStatus::Ok,
        Err(Failure(status, _)) => status,
    }
}

/// Closes every project. This is the only way on after `Panic`.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_shutdown() -> RowlStatus {
    tidied(|| {
        shut_down();
        Ok(())
    })
}

/// Breaks down on purpose, to see that the editor survives it.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_debug_panic() -> RowlStatus {
    guarded(|| panic!("on purpose"))
}

/// Begins to keep what the engine and the editor do, for those who look for a mistake. It is kept in
/// files of `folder` and stays on this device; when `folder` is empty it is only kept in memory.
/// What was begun before ends with this, so an empty `folder` is also how a program ends. `build`
/// is the version of the editor. Even when the files cannot be written, memory is.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_watch(
    folder: *const u8,
    folder_length: usize,
    build: *const u8,
    build_length: usize,
) -> RowlStatus {
    tidied(|| {
        // SAFETY: passed on.
        let (folder, build) = unsafe { (text(folder, folder_length)?, text(build, build_length)?) };
        activity::watch(folder, build)
    })
}

/// Adds something that the editor did. `note` is JSON such as
/// `{"level": "info", "kind": "editor.panel", "data": {"name": "log"}}`. What is in `data`
/// under a name that begins with `private_` is left out.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_note(note: *const u8, length: usize) -> RowlStatus {
    tidied(|| {
        // SAFETY: passed on.
        activity::note(unsafe { text(note, length)? })
    })
}

/// What was done after the record with a number, 0 for all that is known: `records`, the number of
/// the `last` one, and the `folder` with the files. It is in `rowl_answer`.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_watched(after: u64) -> RowlStatus {
    guarded(|| {
        keep(activity::watched(after));
        Ok(())
    })
}

/// Opens the folder of a project.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_project_open(
    folder: *const u8,
    folder_length: usize,
    project: *mut u64,
) -> RowlStatus {
    guarded(|| {
        if project.is_null() {
            return Err(bad("there is no place for the project"));
        }
        // SAFETY: passed on.
        unsafe { give(project, open(text(folder, folder_length)?)?) }
    })
}

/// Makes a project of the old engine into one of this engine. `to` must not be there yet, or be
/// empty; `from` stays as it is. What could not be taken over is in `rowl_answer`, as a list of
/// texts.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_project_convert(
    from: *const u8,
    from_length: usize,
    to: *const u8,
    to_length: usize,
) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let (from, to) = unsafe { (text(from, from_length)?, text(to, to_length)?) };
        keep(convert(from, to)?);
        Ok(())
    })
}

/// Begins a mod or an additional package: a project in the folder `to`, which must not be there
/// yet or be empty. `from` is the folder of a game or its `.rowlpkg` file. `about` is JSON:
/// `{"id": "author.mod", "name": "…", "language": "en", "author": "…"}`. `rowl_answer` has an
/// `error` if it cannot be done, such as `not_allowed`, and why in `text`.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_mod_begin(
    from: *const u8,
    from_length: usize,
    to: *const u8,
    to_length: usize,
    about: *const u8,
    about_length: usize,
) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let (from, to) = unsafe { (text(from, from_length)?, text(to, to_length)?) };
        // SAFETY: passed on.
        let about = unsafe { text(about, about_length)? };
        keep(begin_mod(from, to, about)?);
        Ok(())
    })
}

/// Closes a project. Its listeners are not called any more after this.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_project_close(project: u64) -> RowlStatus {
    tidied(|| close(project))
}

/// Does what an author wants. `command` is JSON such as
/// `{"do": "set", "target": "<id>", "path": "/title", "value": "Garden"}`; see `Command` in
/// `rowl-editor-core` for all of them. What came of it is in `rowl_answer`.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_run(project: u64, command: *const u8, length: usize) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let command = unsafe { text(command, length)? };
        keep(self::project(project)?.run(command)?);
        Ok(())
    })
}

/// Asks something. `question` is JSON such as `{"ask": "scene", "id": "<id>"}`; see `Ask` in
/// `rowl-editor-core` for all of them. The answer is in `rowl_answer`.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_ask(project: u64, question: *const u8, length: usize) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let question = unsafe { text(question, length)? };
        keep(self::project(project)?.ask(question)?);
        Ok(())
    })
}

/// Lets the author hear a file or a scene. `wanted` is JSON such as
/// `{"hear": "file", "asset": "asset:audio/rain.ogg"}`; see `Hear` in `rowl-editor-core` for all of
/// it. The answer is in `rowl_answer`. It never waits for the other functions, except for `scene`.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_hear(project: u64, wanted: *const u8, length: usize) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let wanted = unsafe { text(wanted, length)? };
        keep(self::project(project)?.hear(wanted)?);
        Ok(())
    })
}

/// Plays the game. `order` is JSON such as `{"play": "start", "size": [1280, 720]}`; see `PlayOrder`
/// in `rowl-editor-core` for all of them. How the game stands after that is in `rowl_answer`. It
/// never waits for the other functions, and they do not wait for it.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_play(project: u64, order: *const u8, length: usize) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let order = unsafe { text(order, length)? };
        keep(self::project(project)?.play(order)?);
        Ok(())
    })
}

/// Makes a game that players get. `order` is JSON such as `{"export": "start", "for": "linux"}`; see
/// `ExportOrder` in `rowl-editor-core` for all of them. It does not wait until the game is made: how
/// that stands is in `rowl_answer`.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_export(project: u64, order: *const u8, length: usize) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let order = unsafe { text(order, length)? };
        keep(self::project(project)?.export(order)?);
        Ok(())
    })
}

/// Works on a project together with others. `order` is JSON such as
/// `{"share": "send", "who": "Ada", "secret": "…"}`; see `ShareOrder` in `rowl-editor-core` for all of
/// them. It does not wait for the network: how it stands is in `rowl_answer`, with an `error` if
/// something is wrong.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_share(project: u64, order: *const u8, length: usize) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let order = unsafe { text(order, length)? };
        keep(self::project(project)?.share(order)?);
        Ok(())
    })
}

/// Brings a project here that others share. `order` is JSON such as
/// `{"get": "start", "address": "…", "folder": "…", "who": "Ada"}`; see `GetOrder` in
/// `rowl-editor-core` for all of them. Otherwise it is as `rowl_share`.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_get(order: *const u8, length: usize) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let order = unsafe { text(order, length)? };
        keep(get(order)?);
        Ok(())
    })
}

/// The newest picture of the game that is played: row by row from the top, four bytes for each pixel.
/// `about` has three numbers: that of the picture, its width and its height. `Nothing` means that
/// there is none after the one with the number `after`.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_play_frame(
    project: u64,
    after: u64,
    about: *mut u64,
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    guarded(|| {
        if about.is_null() {
            return Err(bad("about is null"));
        }
        self::project(project)?.frame(after, |frame| {
            let [width, height] = frame.size.map(u64::from);
            for (at, one) in [frame.number, width, height].into_iter().enumerate() {
                // SAFETY: the caller promises room for three numbers.
                unsafe { about.add(at).write(one) };
            }
            // SAFETY: passed on.
            unsafe { answer(&frame.rgba, buffer, size, needed) }
        })
    })
}

/// What the last `rowl_run`, `rowl_ask`, `rowl_hear`, `rowl_play`, `rowl_export` or
/// `rowl_watched` of this thread
/// that worked had to say, as JSON. It can be read as often as wanted until the next one.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_answer(
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    // SAFETY: passed on.
    guarded(|| kept(|answer| unsafe { self::answer(answer.as_bytes(), buffer, size, needed) }))
}

/// Looks for changes of other programs; `changed` becomes 1 if there are any.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_refresh(project: u64, changed: *mut u8) -> RowlStatus {
    guarded(|| {
        let found = self::project(project)?.refresh()?;
        // SAFETY: passed on.
        unsafe { give(changed, u8::from(found)) }
    })
}

/// What the player would show, such as `{"scene": id, "line": id}`: row by row from the top, four
/// bytes for each pixel (red, green, blue, and how solid it is). Without a line it is the beginning
/// of the scene. Values in `set` (`{"id", "path", "value"}`) are other ones only in this picture.
///
/// With `screen` it is a screen of the player over the scene: the id of one, or the name of one that
/// comes with the engine. `values` are what it is filled with, `usual` only where the game has
/// nothing, and `chosen` is the part that the player is at with its rows.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_snapshot(
    project: u64,
    view: *const u8,
    length: usize,
    width: u32,
    height: u32,
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    guarded(|| {
        if ![width, height]
            .iter()
            .all(|side| (1..=LONGEST).contains(side))
        {
            return Err(bad("a picture cannot have this size"));
        }
        // It is known without drawing.
        let bytes = width as usize * height as usize * 4;
        if bytes > size {
            // SAFETY: passed on.
            unsafe { give(needed, bytes)? };
            let status = RowlStatus::BufferTooSmall;
            return Err(Failure::new(status, format!("{bytes} bytes are needed")));
        }
        // SAFETY: passed on.
        let view = unsafe { text(view, length)? };
        let picture = self::project(project)?.picture(view, [width, height])?;
        // SAFETY: passed on.
        unsafe { answer(&picture, buffer, size, needed) }
    })
}

/// What there is to know about the last picture: `problems` are texts about what could not be shown,
/// `objects` where each of them is, from back to front. `area` is the box of an object as it is
/// written, `shown` leads from there to the picture and `camera` from a place in the scene; both
/// are the six numbers of a transform, in the pixels of the game. Of a screen there are also `parts`,
/// the last one on top, and the `values` it can use.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_about(
    project: u64,
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    guarded(|| {
        let found = self::project(project)?.about_picture();
        // SAFETY: passed on.
        unsafe { answer(found.as_bytes(), buffer, size, needed) }
    })
}

/// Tells a listener whenever something changes, in the thread that changed it and after the
/// change is done, so it may call every function here.
///
/// # Safety
/// See the promise of the caller in the description of the library. The listener must not throw,
/// and `user_data` must be of use to it until `rowl_unsubscribe` or `rowl_project_close` is over.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_subscribe(
    project: u64,
    listener: Option<RowlListener>,
    user_data: usize,
    subscription: *mut u64,
) -> RowlStatus {
    guarded(|| {
        let listener = listener.ok_or_else(|| bad("there is no listener"))?;
        if subscription.is_null() {
            return Err(bad("there is no place for the number"));
        }
        let number = self::project(project)?.listeners.add(Listener {
            function: listener,
            user_data,
        });
        // SAFETY: passed on.
        unsafe { give(subscription, number) }
    })
}

/// The listener is not called any more after this, not even by another thread. A listener that
/// calls this itself does not wait for calls that other threads are in.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_unsubscribe(project: u64, subscription: u64) -> RowlStatus {
    tidied(|| {
        let found = self::project(project)?.listeners.remove(subscription);
        let missing = || Failure::new(RowlStatus::NotFound, "nobody listens with this number");
        found.then_some(()).ok_or_else(missing)
    })
}

/// The library for windows wants this on Android, where it can start a program by itself. Here the
/// editor has started already, and without this the system would not load the engine at all.
#[cfg(target_os = "android")]
// SAFETY: no other function has this name. Only `ANativeActivity_onCreate` calls it, and Android
// calls that only for an activity that names this library; the editor has none.
#[unsafe(no_mangle)]
fn android_main() {}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use rowl_util::Id;
    use serde_json::{Value as Json, json};

    use super::*;

    /// One test at a time: a shutdown closes the projects of all.
    static ALONE: Mutex<()> = Mutex::new(());

    const SCENE: &str = "00000000-0000-7000-8000-00000000000a";

    struct Game {
        folder: PathBuf,
        project: u64,
        _alone: MutexGuard<'static, ()>,
    }

    impl Drop for Game {
        fn drop(&mut self) {
            rowl_shutdown();
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn try_open(folder: &str) -> (RowlStatus, u64) {
        let mut project = 0;
        let (at, length) = (folder.as_ptr(), folder.len());
        // SAFETY: both live through the call.
        let status = unsafe { rowl_project_open(at, length, &mut project) };
        (status, project)
    }

    fn game() -> Game {
        let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = std::env::temp_dir().join(format!("rowl-ffi-{}", Id::new_v7()));
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/game");
        fs::create_dir_all(folder.join("chapters/c")).unwrap();
        for file in [
            "project.rowl.json",
            "chapters/c/chapter.json",
            "chapters/c/a.scene.json",
        ] {
            fs::copy(from.join(file), folder.join(file)).unwrap();
        }
        let (status, project) = try_open(folder.to_str().unwrap());
        assert_eq!(status, RowlStatus::Ok, "{}", error());
        Game {
            folder,
            project,
            _alone: alone,
        }
    }

    fn read(call: impl Fn(*mut u8, usize, *mut usize) -> RowlStatus) -> String {
        let mut needed = 0;
        let status = call(null_mut(), 0, &mut needed);
        if needed == 0 {
            assert_eq!(status, RowlStatus::Ok);
            return String::new();
        }
        assert_eq!(status, RowlStatus::BufferTooSmall);
        let mut bytes = vec![0; needed];
        assert_eq!(
            call(bytes.as_mut_ptr(), needed, &mut needed),
            RowlStatus::Ok
        );
        assert_eq!(needed, bytes.len());
        String::from_utf8(bytes).unwrap()
    }

    fn error() -> String {
        // SAFETY: `read` gives places that live through the call.
        read(|buffer, size, needed| unsafe { rowl_last_error(buffer, size, needed) })
    }

    fn run(project: u64, command: &str) -> RowlStatus {
        // SAFETY: the text lives through the call.
        unsafe { rowl_run(project, command.as_ptr(), command.len()) }
    }

    fn ask(project: u64, question: &str) -> RowlStatus {
        // SAFETY: the text lives through the call.
        unsafe { rowl_ask(project, question.as_ptr(), question.len()) }
    }

    fn answer() -> Json {
        // SAFETY: `read` gives places that live through the call.
        let text = read(|buffer, size, needed| unsafe { rowl_answer(buffer, size, needed) });
        serde_json::from_str(&text).unwrap()
    }

    fn undo(project: u64) -> RowlStatus {
        run(project, r#"{"do": "undo"}"#)
    }

    fn set(project: u64, id: &str, path: &str, value: Option<&str>) -> RowlStatus {
        let place = format!(r#""target": "{id}", "path": "{path}""#);
        let command = match value {
            Some(value) => format!(r#"{{"do": "set", {place}, "value": {value}}}"#),
            None => format!(r#"{{"do": "unset", {place}}}"#),
        };
        run(project, &command)
    }

    fn outline(project: u64) -> Json {
        assert_eq!(ask(project, r#"{"ask": "outline"}"#), RowlStatus::Ok);
        answer()
    }

    #[test]
    fn a_project_is_read_and_changed() {
        let game = game();
        assert_eq!(rowl_abi_version(), 3);
        assert_eq!(
            set(game.project, SCENE, "/title", Some("\"\u{130}ki\"")),
            RowlStatus::Ok
        );
        assert_eq!(outline(game.project)["scenes"][0]["title"], "İki");
        assert_eq!(undo(game.project), RowlStatus::Ok);
        assert_eq!(outline(game.project)["scenes"][0]["title"], "Bahçe");
        assert_eq!(ask(game.project, r#"{"ask": "steps"}"#), RowlStatus::Ok);
        assert_eq!(answer(), json!({"undo": 0, "redo": 1, "trial": null}));
        let redo = r#"{"do": "redo"}"#;
        assert_eq!(run(game.project, redo), RowlStatus::Ok);
        assert_eq!(answer()["about"], format!("{SCENE}/title"));
        assert_eq!(error(), "");
        assert_eq!(run(game.project, redo), RowlStatus::Nothing);
        assert_eq!(error(), "there is nothing to undo or redo");
        // The same text can be asked for twice.
        assert_eq!(error(), "there is nothing to undo or redo");
        let mut changed = 9;
        // SAFETY: it lives through the call.
        let status = unsafe { rowl_refresh(game.project, &mut changed) };
        assert_eq!(status, RowlStatus::Ok);
        assert_eq!(changed, 0);
    }

    #[test]
    fn mistakes_have_their_numbers() {
        let game = game();
        let project = game.project;
        assert_eq!(
            set(project, SCENE, "/title", Some("\"")),
            RowlStatus::InvalidJson
        );
        assert_eq!(
            set(project, SCENE, "/title", Some("1")),
            RowlStatus::Refused
        );
        assert_eq!(set(project, SCENE, "/title", None), RowlStatus::Refused);
        assert_eq!(set(project, "x", "/title", None), RowlStatus::NotFound);
        for wrong in [r#"{"do": "dance"}"#, r#"{"ask": "outline"}"#, "[]"] {
            assert_eq!(run(project, wrong), RowlStatus::InvalidArgument);
        }
        for wrong in [r#"{"ask": "scene", "id": "x"}"#, r#"{"do": "undo"}"#, "7"] {
            assert_eq!(ask(project, wrong), RowlStatus::InvalidArgument);
        }
        assert_eq!(ask(project, "{"), RowlStatus::InvalidJson);
        assert_eq!(
            set(project, &SCENE.replace('a', "b"), "/a", None),
            RowlStatus::NotFound
        );
        assert_eq!(
            set(project + 1, SCENE, "/title", None),
            RowlStatus::InvalidHandle
        );
        assert_eq!(try_open("/nowhere/at/all").0, RowlStatus::File);
        let bad = [0xff_u8];
        let mut handle = 0;
        // SAFETY: what is not null lives through the calls.
        unsafe {
            assert_eq!(
                rowl_project_open(bad.as_ptr(), 1, &mut handle),
                RowlStatus::InvalidUtf8
            );
            assert_eq!(
                rowl_project_open(null(), 1, &mut handle),
                RowlStatus::InvalidArgument
            );
            assert_eq!(
                rowl_project_open(bad.as_ptr(), 1, null_mut()),
                RowlStatus::InvalidArgument
            );
            assert_eq!(rowl_ask(project, null(), 1), RowlStatus::InvalidArgument);
            assert_eq!(rowl_hear(project, null(), 1), RowlStatus::InvalidArgument);
            let now = br#"{"hear": "now"}"#;
            assert_eq!(rowl_hear(project, now.as_ptr(), now.len()), RowlStatus::Ok);
            assert_eq!(rowl_play(project, null(), 1), RowlStatus::InvalidArgument);
            let mut about = [0_u64; 3];
            let (seen, none) = (about.as_mut_ptr(), null_mut());
            let picture = |after, about, needed| {
                rowl_play_frame(project, after, about, null_mut(), 0, needed)
            };
            assert_eq!(picture(0, seen, none), RowlStatus::Nothing);
            assert_eq!(picture(0, none.cast(), none), RowlStatus::InvalidArgument);
            let play = br#"{"play": "start", "size": [32, 18], "muted": true}"#;
            assert_eq!(
                rowl_play(project, play.as_ptr(), play.len()),
                RowlStatus::Ok
            );
            let mut needed = 0;
            let begin = std::time::Instant::now();
            while picture(0, seen, &mut needed) == RowlStatus::Nothing {
                assert!(begin.elapsed().as_secs() < 20, "no picture");
                std::thread::yield_now();
            }
            assert_eq!(picture(0, seen, &mut needed), RowlStatus::BufferTooSmall);
            assert_eq!((needed, about[1], about[2]), (32 * 18 * 4, 32, 18));
            assert_eq!(ask(project, r#"{"ask": "outline"}"#), RowlStatus::Ok);
            assert_eq!(
                rowl_answer(null_mut(), 0, null_mut()),
                RowlStatus::InvalidArgument
            );
            let mut needed = 0;
            let far = 1 << 20;
            assert_eq!(
                rowl_answer(null_mut(), far, &mut needed),
                RowlStatus::InvalidArgument
            );
            let scene = (SCENE.as_ptr(), SCENE.len());
            let mut look = |width, height| {
                rowl_view_snapshot(
                    project,
                    scene.0,
                    scene.1,
                    width,
                    height,
                    null_mut(),
                    0,
                    &mut needed,
                )
            };
            assert_eq!(look(0, 9), RowlStatus::InvalidArgument);
            assert_eq!(look(9, LONGEST + 1), RowlStatus::InvalidArgument);
            assert_eq!(look(9, 5), RowlStatus::BufferTooSmall);
            assert_eq!(needed, 9 * 5 * 4);
            assert_eq!(
                rowl_subscribe(project, None, 0, &mut handle),
                RowlStatus::InvalidArgument
            );
        }
        assert_eq!(rowl_unsubscribe(project, 77), RowlStatus::NotFound);
        assert_eq!(rowl_project_close(project), RowlStatus::Ok);
        assert_eq!(rowl_project_close(project), RowlStatus::InvalidHandle);
        assert_eq!(undo(project), RowlStatus::InvalidHandle);
    }

    #[test]
    fn what_is_wrong_is_told() {
        let game = game();
        let project = game.project;
        let problems = || {
            assert_eq!(ask(project, r#"{"ask": "problems"}"#), RowlStatus::Ok);
            answer().to_string()
        };
        // SAFETY: `read` gives places that live through the call.
        let shown =
            || read(|to, size, needed| unsafe { rowl_view_about(project, to, size, needed) });
        let nothing = r#"{"objects":[],"problems":[]}"#;
        assert_eq!((problems().as_str(), shown().as_str()), ("[]", nothing));
        fs::write(game.folder.join("chapters/c/a.scene.json"), "{").unwrap();
        let mut changed = 0;
        // SAFETY: it lives through the call.
        let status = unsafe { rowl_refresh(project, &mut changed) };
        assert_eq!(status, RowlStatus::Ok);
        assert!(problems().contains("a.scene.json"));
        let open = crate::bridge::project(project).unwrap_or_else(|_| panic!("it is open"));
        open.leave_problem("a picture is missing");
        assert!(shown().contains(r#""problems":["a picture is missing"]"#));
    }

    #[test]
    fn listeners_can_leave_after_a_panic() {
        extern "C" fn slow(entered: usize, _: i32, _: *const u8, _: usize) {
            // SAFETY: the test keeps it until the call is over.
            let state = unsafe { &*(entered as *const AtomicU32) };
            state.store(1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(80));
            state.store(2, Ordering::SeqCst);
        }
        let game = game();
        let state = AtomicU32::new(0);
        let mut number = 0;
        let at = &raw const state as usize;
        // SAFETY: both live until the listener has left.
        let status = unsafe { rowl_subscribe(game.project, Some(slow), at, &mut number) };
        assert_eq!(status, RowlStatus::Ok);
        std::thread::scope(|scope| {
            scope.spawn(|| set(game.project, SCENE, "/title", Some("\"Dam\"")));
            while state.load(Ordering::SeqCst) == 0 {
                std::thread::yield_now();
            }
            assert_eq!(rowl_debug_panic(), RowlStatus::Panic);
            assert_eq!(rowl_unsubscribe(game.project, number), RowlStatus::Panic);
            // It was waited for although the engine is broken.
            assert_eq!(state.load(Ordering::SeqCst), 2);
        });
        assert_eq!(rowl_project_close(game.project), RowlStatus::Panic);
        assert_eq!(rowl_shutdown(), RowlStatus::Ok);
    }

    #[test]
    fn a_panic_of_the_life_before_breaks_nothing() {
        let game = game();
        let status = guarded(|| {
            assert_eq!(rowl_shutdown(), RowlStatus::Ok);
            panic!("too late")
        });
        assert_eq!(status, RowlStatus::Panic);
        assert_eq!(try_open(game.folder.to_str().unwrap()).0, RowlStatus::Ok);
    }

    #[test]
    fn after_a_panic_only_a_shutdown_helps() {
        let game = game();
        assert_eq!(rowl_debug_panic(), RowlStatus::Panic);
        assert_eq!(error(), "the engine broke down: on purpose");
        assert_eq!(undo(game.project), RowlStatus::Panic);
        assert!(error().contains("shut down"));
        let folder = game.folder.to_str().unwrap();
        assert_eq!(try_open(folder).0, RowlStatus::Panic);
        assert_eq!(rowl_shutdown(), RowlStatus::Ok);
        assert_eq!(undo(game.project), RowlStatus::InvalidHandle);
        let (status, again) = try_open(folder);
        assert_eq!(status, RowlStatus::Ok);
        assert!(again > game.project);
        assert_eq!(outline(again)["scenes"][0]["title"], "Bahçe");
    }

    static HEARD: Mutex<Vec<(usize, i32, String)>> = Mutex::new(Vec::new());

    extern "C" fn hear(user_data: usize, event: i32, id: *const u8, length: usize) {
        // SAFETY: the bridge gives a text that lives through this call.
        let id = unsafe { text(id, length) }.ok().unwrap_or("?").to_owned();
        // The change is done: the project answers.
        assert!(outline(user_data as u64)["scenes"].is_array());
        HEARD.lock().unwrap().push((user_data, event, id));
    }

    #[test]
    fn listeners_are_told_what_changed() {
        let game = game();
        let mut number = 0;
        let own = game.project as usize;
        // SAFETY: the number lives through the call, and the listener asks nothing of its data.
        let status = unsafe { rowl_subscribe(game.project, Some(hear), own, &mut number) };
        assert_eq!(status, RowlStatus::Ok);
        assert_eq!(
            set(game.project, SCENE, "/title", Some("\"b\"")),
            RowlStatus::Ok
        );
        assert_eq!(
            set(game.project, SCENE, "/title", Some("4")),
            RowlStatus::Refused
        );
        assert_eq!(undo(game.project), RowlStatus::Ok);
        let chapter = r#"{"do": "add_chapter", "title": "x"}"#;
        assert_eq!(run(game.project, chapter), RowlStatus::Ok);
        let file = game.folder.join("chapters/c/a.scene.json");
        let text = fs::read_to_string(&file).unwrap().replace("Bahçe", "Üç");
        fs::write(&file, text).unwrap();
        let mut changed = 0;
        // SAFETY: it lives through the call.
        let status = unsafe { rowl_refresh(game.project, &mut changed) };
        assert_eq!(status, RowlStatus::Ok);
        assert_eq!(changed, 1);
        let heard = std::mem::take(&mut *HEARD.lock().unwrap());
        let one = |event, id: &str| (own, event, id.to_owned());
        let all = one(2, "");
        let expected = [one(1, SCENE), one(1, SCENE), all.clone(), all];
        assert_eq!(heard, expected);
        assert_eq!(rowl_unsubscribe(game.project, number), RowlStatus::Ok);
        assert_eq!(
            set(game.project, SCENE, "/title", Some("\"c\"")),
            RowlStatus::Ok
        );
        assert_eq!(HEARD.lock().unwrap().len(), 0);
    }
}
