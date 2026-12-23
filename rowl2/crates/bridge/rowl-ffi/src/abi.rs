#![allow(unsafe_code)]
//! The functions as C sees them. Every one of them only turns addresses into slices and calls
//! `bridge`.
//!
//! What every caller promises: an address with a length may be read, or written where the function
//! gives something back, for that many bytes during the call; an address without a length for
//! what it points to. An address may be null only when its length is 0 or where it says so.

use crate::bridge::{
    Failure, Listener, Outcome, RowlListener, RowlStatus, close, guarded, last_error, open,
    project, shut_down, tidied,
};

/// Longer sides cannot be drawn anywhere.
const LONGEST: u32 = 16_384;

/// Goes up when a function changes its meaning; new functions leave it as it is.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_abi_version() -> u32 {
    1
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

/// Closes a project. Its listeners are not called any more after this.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_project_close(project: u64) -> RowlStatus {
    tidied(|| close(project))
}

/// The project with its chapters and scenes, as JSON.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_outline(
    project: u64,
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    guarded(|| {
        let found = self::project(project)?.outline();
        // SAFETY: passed on.
        unsafe { answer(found.as_bytes(), buffer, size, needed) }
    })
}

/// Everything that is not right in the project, as JSON.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_problems(
    project: u64,
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    guarded(|| {
        let found = self::project(project)?.problems();
        // SAFETY: passed on.
        unsafe { answer(found.as_bytes(), buffer, size, needed) }
    })
}

/// The objects of a scene with the names of their components, as JSON.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_scene(
    project: u64,
    id: *const u8,
    id_length: usize,
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let id = unsafe { text(id, id_length)? };
        let found = self::project(project)?.scene(id)?;
        // SAFETY: passed on.
        unsafe { answer(found.as_bytes(), buffer, size, needed) }
    })
}

/// A component with its data and the description of its fields, as JSON.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_component(
    project: u64,
    id: *const u8,
    id_length: usize,
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let id = unsafe { text(id, id_length)? };
        let found = self::project(project)?.component(id)?;
        // SAFETY: passed on.
        unsafe { answer(found.as_bytes(), buffer, size, needed) }
    })
}

/// Changes one value and writes its file. `path` leads from the thing with the id to the value,
/// such as `/data/lines/0/text`. `value` is JSON; when it is null the value goes away. With
/// `join` other than 0 it becomes one step with the change before if that was the same value.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_set(
    project: u64,
    id: *const u8,
    id_length: usize,
    path: *const u8,
    path_length: usize,
    value: *const u8,
    value_length: usize,
    join: u8,
) -> RowlStatus {
    guarded(|| {
        // SAFETY: passed on.
        let (id, path) = unsafe { (text(id, id_length)?, text(path, path_length)?) };
        let value = match value.is_null() {
            true => None,
            // SAFETY: passed on.
            false => Some(unsafe { text(value, value_length)? }),
        };
        self::project(project)?.set(id, path, value, join != 0)
    })
}

/// Takes the last change back.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_undo(project: u64) -> RowlStatus {
    guarded(|| self::project(project)?.undo())
}

/// Does again what was taken back.
#[unsafe(no_mangle)]
pub extern "C" fn rowl_redo(project: u64) -> RowlStatus {
    guarded(|| self::project(project)?.redo())
}

/// How many changes can be taken back, and how many done again.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_history(project: u64, undo: *mut u32, redo: *mut u32) -> RowlStatus {
    guarded(|| {
        let counts = self::project(project)?.history();
        let [back, again] = counts.map(|count| u32::try_from(count).unwrap_or(u32::MAX));
        // SAFETY: passed on.
        unsafe {
            give(undo, back)?;
            give(redo, again)
        }
    })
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

/// What the player would show first in a scene: row by row from the top, four bytes for each
/// pixel (red, green, blue, and how solid it is).
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_snapshot(
    project: u64,
    scene: *const u8,
    scene_length: usize,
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
        let scene = unsafe { text(scene, scene_length)? };
        let picture = self::project(project)?.picture(scene, [width, height])?;
        // SAFETY: passed on.
        unsafe { answer(&picture, buffer, size, needed) }
    })
}

/// What could not be shown in the last picture: a JSON list of texts.
///
/// # Safety
/// See the promise of the caller in the description of the library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_problems(
    project: u64,
    buffer: *mut u8,
    size: usize,
    needed: *mut usize,
) -> RowlStatus {
    guarded(|| {
        let found = self::project(project)?.picture_problems();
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
    use serde_json::Value as Json;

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

    fn set(project: u64, id: &str, path: &str, value: Option<&str>) -> RowlStatus {
        let (at, length) = value.map_or((null(), 0), |value| (value.as_ptr(), value.len()));
        // SAFETY: all texts live through the call.
        unsafe {
            rowl_set(
                project,
                id.as_ptr(),
                id.len(),
                path.as_ptr(),
                path.len(),
                at,
                length,
                0,
            )
        }
    }

    fn outline(project: u64) -> Json {
        // SAFETY: `read` gives places that live through the call.
        let text =
            read(|buffer, size, needed| unsafe { rowl_outline(project, buffer, size, needed) });
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn a_project_is_read_and_changed() {
        let game = game();
        assert_eq!(rowl_abi_version(), 1);
        assert_eq!(
            set(game.project, SCENE, "/title", Some("\"\u{130}ki\"")),
            RowlStatus::Ok
        );
        assert_eq!(outline(game.project)["scenes"][0]["title"], "İki");
        assert_eq!(rowl_undo(game.project), RowlStatus::Ok);
        assert_eq!(outline(game.project)["scenes"][0]["title"], "Bahçe");
        let (mut undo, mut redo) = (9, 9);
        // SAFETY: both live through the call.
        let status = unsafe { rowl_history(game.project, &mut undo, &mut redo) };
        assert_eq!((status, undo, redo), (RowlStatus::Ok, 0, 1));
        assert_eq!(rowl_redo(game.project), RowlStatus::Ok);
        assert_eq!(error(), "");
        assert_eq!(rowl_redo(game.project), RowlStatus::Nothing);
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
        assert_eq!(
            set(project, "x", "/title", None),
            RowlStatus::InvalidArgument
        );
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
            assert_eq!(
                rowl_outline(project, null_mut(), 0, null_mut()),
                RowlStatus::InvalidArgument
            );
            let mut needed = 0;
            let far = 1 << 20;
            assert_eq!(
                rowl_outline(project, null_mut(), far, &mut needed),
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
        assert_eq!(rowl_undo(project), RowlStatus::InvalidHandle);
    }

    #[test]
    fn what_is_wrong_is_told() {
        let game = game();
        let project = game.project;
        // SAFETY: `read` gives places that live through the call.
        let problems =
            || read(|to, size, needed| unsafe { rowl_problems(project, to, size, needed) });
        // SAFETY: as above.
        let shown =
            || read(|to, size, needed| unsafe { rowl_view_problems(project, to, size, needed) });
        assert_eq!((problems().as_str(), shown().as_str()), ("[]", "[]"));
        fs::write(game.folder.join("chapters/c/a.scene.json"), "{").unwrap();
        let mut changed = 0;
        // SAFETY: it lives through the call.
        let status = unsafe { rowl_refresh(project, &mut changed) };
        assert_eq!(status, RowlStatus::Ok);
        assert!(problems().contains("a.scene.json"));
        let open = crate::bridge::project(project).unwrap_or_else(|_| panic!("it is open"));
        open.leave_problem("a picture is missing");
        assert_eq!(shown(), r#"["a picture is missing"]"#);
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
        assert_eq!(rowl_undo(game.project), RowlStatus::Panic);
        assert!(error().contains("shut down"));
        let folder = game.folder.to_str().unwrap();
        assert_eq!(try_open(folder).0, RowlStatus::Panic);
        assert_eq!(rowl_shutdown(), RowlStatus::Ok);
        assert_eq!(rowl_undo(game.project), RowlStatus::InvalidHandle);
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
        assert_eq!(rowl_undo(game.project), RowlStatus::Ok);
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
        assert_eq!(heard, [one(1, SCENE), one(1, SCENE), one(2, "")]);
        assert_eq!(rowl_unsubscribe(game.project, number), RowlStatus::Ok);
        assert_eq!(
            set(game.project, SCENE, "/title", Some("\"c\"")),
            RowlStatus::Ok
        );
        assert_eq!(HEARD.lock().unwrap().len(), 0);
    }
}
