use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use rowl_convert::ConvertError;
use rowl_editor_core::{
    Ear, EditError, Editor, Exporting, Getting, Hear, NewMod, NotBegun, Playing, Sharing,
};
use rowl_stage::{Area, Frame, Placed};
use rowl_util::Id;
use serde::de::DeserializeOwned;
use serde_json::error::Category;
use serde_json::{Value as Json, json};

use crate::listeners::Listeners;

/// How a call ended.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowlStatus {
    /// It is done.
    Ok = 0,
    /// Nothing has this id, or the path leads nowhere.
    NotFound = 1,
    /// A value is not JSON.
    InvalidJson = 2,
    /// The project is closed, or never was open.
    InvalidHandle = 3,
    /// A text is not UTF-8.
    InvalidUtf8 = 4,
    /// The memory of the caller is too small; the size that is needed was told.
    BufferTooSmall = 5,
    /// The engine broke down now or before; `rowl_shutdown` makes it work again.
    Panic = 6,
    /// An argument makes no sense.
    InvalidArgument = 7,
    /// The project would not be right any more, so nothing was changed.
    Refused = 8,
    /// Another program changed the file since.
    Changed = 9,
    /// There is nothing to undo or redo.
    Nothing = 10,
    /// A file cannot be read or written.
    File = 11,
    /// The folder is no project that can be opened.
    Project = 12,
    /// A picture cannot be made.
    Picture = 13,
}

#[derive(Debug)]
pub(crate) struct Failure(pub(crate) RowlStatus, pub(crate) String);

impl Failure {
    pub(crate) fn new(status: RowlStatus, text: impl Into<String>) -> Self {
        Self(status, text.into())
    }
}

impl From<EditError> for Failure {
    fn from(error: EditError) -> Self {
        let status = match error {
            EditError::Project(_) => RowlStatus::Project,
            EditError::File(_) | EditError::History(_) => RowlStatus::File,
            EditError::NotFound(_) => RowlStatus::NotFound,
            EditError::Unclear(_) | EditError::Invalid(_) => RowlStatus::Refused,
            EditError::Changed(_) => RowlStatus::Changed,
            EditError::Nothing => RowlStatus::Nothing,
            EditError::Picture(_) => RowlStatus::Picture,
        };
        Self(status, error.to_string())
    }
}

pub(crate) type Outcome<T> = Result<T, Failure>;

/// Tells a listener: its own number, what happened (1: a value of the thing with this id was
/// changed; 2: more than that was changed, here or by other programs), and an id in UTF-8 that is
/// gone after the call.
pub type RowlListener =
    extern "C" fn(user_data: usize, event: i32, id: *const u8, id_length: usize);

/// What a listener is told.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// A value of something with an id was changed, taken back or done again.
    Changed = 1,
    /// More than one value was changed, by a command or by other programs.
    Refreshed = 2,
}

/// Somebody who wants to be told.
#[derive(Clone, Copy)]
pub(crate) struct Listener {
    pub(crate) function: RowlListener,
    pub(crate) user_data: usize,
}

/// What there is to know about a picture.
#[derive(Default)]
struct About {
    problems: Vec<String>,
    objects: Vec<Placed>,
    /// Of a screen: where its parts are, and its values.
    screen: Option<(Vec<Area>, Json)>,
}

pub(crate) struct Project {
    editor: Arc<Mutex<Editor>>,
    ear: Ear,
    playing: Playing,
    exporting: Exporting,
    sharing: Sharing,
    pub(crate) listeners: Listeners<Listener>,
    /// What could not be shown in the last picture, and where the objects are in it.
    about: Mutex<About>,
}

struct Projects {
    last: u64,
    open: BTreeMap<u64, Arc<Project>>,
}

static PROJECTS: Mutex<Projects> = Mutex::new(Projects {
    last: 0,
    open: BTreeMap::new(),
});
/// Every shutdown begins a new life of the engine, which is two more. A panic adds one, so odd means
/// broken. A call that began in the life before cannot break this one.
static LIFE: AtomicU64 = AtomicU64::new(0);

fn is_broken() -> bool {
    LIFE.load(Ordering::SeqCst) % 2 == 1
}

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
    static ANSWER: RefCell<String> = const { RefCell::new(String::new()) };
}

/// A panic closes the whole bridge, so what it left behind is not used again.
fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn last_error() -> String {
    LAST_ERROR.with_borrow(String::clone)
}

/// Keeps an answer until its thread reads it, so that nothing is done twice for lack of room.
pub(crate) fn keep(answer: String) {
    ANSWER.set(answer);
}

pub(crate) fn kept<T>(read: impl FnOnce(&str) -> T) -> T {
    ANSWER.with_borrow(|answer| read(answer))
}

/// Runs the body of a function of the ABI: no panic gets past this.
pub(crate) fn guarded(work: impl FnOnce() -> Outcome<()>) -> RowlStatus {
    match is_broken() {
        true => ended(Err(broken_before())),
        false => ended(caught(work)),
    }
}

/// As [`guarded`], for what only ends something: that is done even when the engine broke down, and
/// the caller hears of the breakdown afterwards.
pub(crate) fn tidied(work: impl FnOnce() -> Outcome<()>) -> RowlStatus {
    let done = caught(work);
    match is_broken() && !matches!(done, Err(Failure(RowlStatus::Panic, _))) {
        true => ended(Err(broken_before())),
        false => ended(done),
    }
}

fn broken_before() -> Failure {
    let text = "the engine broke down before and has to be shut down";
    Failure::new(RowlStatus::Panic, text)
}

fn caught(work: impl FnOnce() -> Outcome<()>) -> Outcome<()> {
    let life = LIFE.load(Ordering::SeqCst) / 2 * 2;
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|panic| {
        // It fails when the life is over, or broken already.
        let _ = LIFE.compare_exchange(life, life + 1, Ordering::SeqCst, Ordering::SeqCst);
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
        let text = text.unwrap_or("for an unknown reason");
        let text = format!("the engine broke down: {text}");
        Err(Failure(RowlStatus::Panic, text))
    })
}

fn ended(done: Outcome<()>) -> RowlStatus {
    let (status, text) = match done {
        Ok(()) => (RowlStatus::Ok, String::new()),
        Err(Failure(status, text)) => (status, text),
    };
    match status {
        // Nothing went wrong, or it was told already where it happened.
        RowlStatus::Ok | RowlStatus::BufferTooSmall | RowlStatus::Nothing | RowlStatus::Panic => {}
        _ => tracing::warn!(name: "error", code = ?status, message = text),
    }
    LAST_ERROR.set(text);
    status
}

/// Closes every project; after that the engine can be used again, even if it broke down.
pub(crate) fn shut_down() {
    let life = LIFE.load(Ordering::SeqCst) / 2;
    let open = std::mem::take(&mut lock(&PROJECTS).open);
    for project in open.values() {
        project.listeners.clear();
    }
    // Unless somebody else did that while this waited for the listeners.
    let next = |now: u64| (now / 2 == life).then_some((life + 1) * 2);
    let _ = LIFE.try_update(Ordering::SeqCst, Ordering::SeqCst, next);
}

pub(crate) fn open(folder: &str) -> Outcome<u64> {
    let begin = Instant::now();
    let editor = Editor::open(Path::new(folder))?;
    tracing::info!(name: "project.open", ms = ms(begin));
    let (ear, files) = (editor.ear(), editor.files().clone());
    let editor = Arc::new(Mutex::new(editor));
    let known = Arc::clone(&editor);
    let sharing = Sharing::new(folder, Arc::clone(&editor));
    let project = Project {
        ear,
        editor,
        playing: Playing::new(files, move || lock(&known).texts().clone()),
        exporting: Exporting::new(folder),
        sharing,
        listeners: Listeners::new(),
        about: Mutex::default(),
    };
    let mut projects = lock(&PROJECTS);
    projects.last += 1;
    let handle = projects.last;
    projects.open.insert(handle, Arc::new(project));
    Ok(handle)
}

pub(crate) fn convert(from: &str, to: &str) -> Outcome<String> {
    let report = rowl_convert::convert_folder(Path::new(from), Path::new(to)).map_err(|error| {
        let status = match error {
            ConvertError::Io { .. } | ConvertError::Target(_) => RowlStatus::File,
            _ => RowlStatus::Project,
        };
        Failure::new(status, error.to_string())
    })?;
    let lines: Vec<String> = report.iter().map(ToString::to_string).collect();
    Ok(Json::from(lines).to_string())
}

/// `{"id": "author.mod", "name": "…", "language": "en", "author": "…"}`
pub(crate) fn begin_mod(from: &str, to: &str, about: &str) -> Outcome<String> {
    let about: NewMod = read(about)?;
    let begun = rowl_editor_core::begin_mod(Path::new(from), Path::new(to), &about);
    let code = begun.as_ref().err().map(NotBegun::code);
    let text = begun.err().map(|error| error.to_string());
    Ok(serde_json::json!({"error": code, "text": text}).to_string())
}

/// Brings projects of others here; there is no open project to do it.
pub(crate) fn get(order: &str) -> Outcome<String> {
    static GETTING: OnceLock<Getting> = OnceLock::new();
    let state = GETTING.get_or_init(Getting::default).order(read(order)?);
    Ok(state?.to_string())
}

pub(crate) fn close(handle: u64) -> Outcome<()> {
    // The table is free again before anybody is waited for.
    let project = lock(&PROJECTS).open.remove(&handle);
    let project = project.ok_or_else(no_project)?;
    project.listeners.clear();
    Ok(())
}

fn no_project() -> Failure {
    Failure::new(RowlStatus::InvalidHandle, "the project is not open")
}

pub(crate) fn project(handle: u64) -> Outcome<Arc<Project>> {
    let projects = lock(&PROJECTS);
    projects.open.get(&handle).cloned().ok_or_else(no_project)
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// What a caller calls it, for the records; never what is in it.
fn named(what: &Json, key: &str) -> String {
    let name = |key: &str| what[key].as_str().unwrap_or_default().to_owned();
    match (name(key), name("label")) {
        (many, label) if many == "many" && !label.is_empty() => format!("many: {label}"),
        (name, _) => name,
    }
}

/// What a caller wants, from JSON.
fn from<T: DeserializeOwned>(value: Json) -> Outcome<T> {
    serde_json::from_value(value)
        .map_err(|error| Failure::new(RowlStatus::InvalidArgument, error.to_string()))
}

pub(crate) fn read<T: DeserializeOwned>(text: &str) -> Outcome<T> {
    serde_json::from_str(text).map_err(|error| {
        let status = match error.classify() {
            Category::Data => RowlStatus::InvalidArgument,
            _ => RowlStatus::InvalidJson,
        };
        Failure::new(status, error.to_string())
    })
}

impl Project {
    fn tell(&self, event: Event, id: &str) {
        self.listeners.tell(|listener| {
            (listener.function)(listener.user_data, event as i32, id.as_ptr(), id.len());
        });
    }

    pub(crate) fn run(&self, command: &str) -> Outcome<String> {
        let command: Json = read(command)?;
        let name = named(&command, "do");
        let begin = Instant::now();
        // Those who are told may ask at once, so the lock is over by then.
        let done = lock(&self.editor).run(from(command)?);
        tracing::info!(name: "editor.action", action = name, ms = ms(begin), ok = done.is_ok());
        let done = done?;
        self.playing.changed();
        // A value is told by its id. Anything else may have changed everywhere.
        let about = done["about"].as_str().unwrap_or_default();
        match about.split_once('/') {
            Some((id, _)) if id.parse::<Id>().is_ok() => self.tell(Event::Changed, id),
            _ => self.tell(Event::Refreshed, ""),
        }
        Ok(done.to_string())
    }

    pub(crate) fn ask(&self, question: &str) -> Outcome<String> {
        let question: Json = read(question)?;
        let name = named(&question, "ask");
        let begin = Instant::now();
        let answer = lock(&self.editor).ask(from(question)?);
        tracing::debug!(name: "editor.question", question = name, ms = ms(begin), ok = answer.is_ok());
        Ok(answer?.to_string())
    }

    pub(crate) fn hear(&self, wanted: &str) -> Outcome<String> {
        let wanted: Hear = read(wanted)?;
        let sounds = |scene| lock(&self.editor).sounds(scene);
        Ok(self.ear.hear(wanted, sounds)?.to_string())
    }

    pub(crate) fn export(&self, order: &str) -> Outcome<String> {
        let order: Json = read(order)?;
        let name = named(&order, "export");
        let state = self.exporting.order(from(order)?);
        if name != "now" {
            tracing::info!(name: "editor.export", order = name, ok = state.is_ok());
        }
        Ok(state?.to_string())
    }

    pub(crate) fn share(&self, order: &str) -> Outcome<String> {
        let order: Json = read(order)?;
        let name = named(&order, "share");
        let state = self.sharing.order(from(order)?);
        if name != "now" {
            tracing::info!(name: "editor.share", order = name, ok = state.is_ok());
        }
        Ok(state?.to_string())
    }

    pub(crate) fn play(&self, order: &str) -> Outcome<String> {
        let order: Json = read(order)?;
        let name = named(&order, "play");
        let begin = Instant::now();
        let state = self.playing.order(from(order)?);
        // Every move of the mouse is one of these.
        if !matches!(name.as_str(), "now" | "input") {
            tracing::info!(name: "editor.play", order = name, ms = ms(begin), ok = state.is_ok());
        }
        Ok(state?.to_string())
    }

    /// The newest picture of the game goes to `take` unless it is the one with the number `after`.
    pub(crate) fn frame<T>(
        &self,
        after: u64,
        take: impl FnOnce(&Frame) -> Outcome<T>,
    ) -> Outcome<T> {
        self.playing.look(|frame| {
            if frame.rgba.is_empty() || frame.number == after {
                return Err(EditError::Nothing.into());
            }
            take(frame)
        })
    }

    pub(crate) fn refresh(&self) -> Outcome<bool> {
        let changed = lock(&self.editor).refresh()?;
        // Pictures and sounds may be other ones too, and nobody looked for that.
        self.playing.changed();
        if changed {
            self.tell(Event::Refreshed, "");
        }
        Ok(changed)
    }

    pub(crate) fn picture(&self, view: &str, size: [u32; 2]) -> Outcome<Vec<u8>> {
        let view: Json = read(view)?;
        // If nothing comes of it, nobody hears of the picture before.
        *lock(&self.about) = Default::default();
        let begin = Instant::now();
        let has = |name| view.get(name).is_some_and(|one: &Json| !one.is_null());
        let (shot, screen) = if has("style") {
            (lock(&self.editor).style(&from(view)?, size)?, None)
        } else if has("screen") {
            let seen = lock(&self.editor).screen(&from(view)?, size)?;
            (seen.shot, Some((seen.parts, json!(seen.values))))
        } else {
            (lock(&self.editor).picture(&from(view)?, size)?, None)
        };
        let [width, height] = size;
        tracing::debug!(name: "editor.picture", width, height, ms = ms(begin));
        for problem in &shot.problems {
            tracing::warn!(name: "picture.problem", message = problem);
        }
        *lock(&self.about) = About {
            problems: shot.problems,
            objects: shot.objects,
            screen,
        };
        Ok(shot.rgba)
    }

    #[cfg(test)]
    pub(crate) fn leave_problem(&self, text: &str) {
        lock(&self.about).problems.push(text.to_owned());
    }

    pub(crate) fn about_picture(&self) -> String {
        let about = &*lock(&self.about);
        let (problems, objects) = (&about.problems, &about.objects);
        let objects = objects.iter().map(|one| {
            let area = [one.area.x, one.area.y, one.area.w, one.area.h];
            json!({
                "id": one.object, "area": area, "shown": one.shown.0, "camera": one.camera.0,
                "visible": one.visible, "sized": one.sized,
            })
        });
        let mut told = json!({"problems": problems, "objects": objects.collect::<Vec<_>>()});
        if let Some((parts, values)) = &about.screen {
            let parts = parts.iter().map(|one| {
                json!({"part": one.part.to_string(), "rows": one.rows, "area": one.area,
                    "seen": one.seen})
            });
            told["parts"] = parts.collect();
            told["values"] = values.clone();
        }
        told.to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn what_is_done_is_told_by_its_name() {
        let name = |what: Json| named(&what, "do");
        assert_eq!(name(json!({"do": "set", "value": "secret"})), "set");
        assert_eq!(name(json!({"do": "set", "label": "a"})), "set");
        assert_eq!(name(json!({"do": "many", "label": "order"})), "many: order");
        assert_eq!(name(json!({"do": "many"})), "many");
        assert_eq!(name(json!([1])), "");
        let long = ms(Instant::now() - Duration::from_secs(2));
        assert!((2_000.0..60_000.0).contains(&long), "{long}");
    }
}
