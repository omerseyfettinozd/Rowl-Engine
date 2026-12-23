use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rowl_editor_core::{EditError, Editor};
use rowl_util::Id;
use serde_json::Value as Json;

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
            EditError::File(_) => RowlStatus::File,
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

/// Tells a listener: its own number, what happened (1: something with this id was changed; 2:
/// files were changed by other programs), and an id in UTF-8 that is gone after the call.
pub type RowlListener =
    extern "C" fn(user_data: usize, event: i32, id: *const u8, id_length: usize);

/// What a listener is told.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// Something with an id was changed, taken back or done again.
    Changed = 1,
    /// Files were changed by other programs.
    Refreshed = 2,
}

/// Somebody who wants to be told.
#[derive(Clone, Copy)]
pub(crate) struct Listener {
    pub(crate) function: RowlListener,
    pub(crate) user_data: usize,
}

pub(crate) struct Project {
    editor: Mutex<Editor>,
    pub(crate) listeners: Listeners<Listener>,
    /// What could not be shown in the last picture.
    problems: Mutex<Vec<String>>,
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
}

/// A panic closes the whole bridge, so what it left behind is not used again.
fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn last_error() -> String {
    LAST_ERROR.with_borrow(String::clone)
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
    let project = Project {
        editor: Mutex::new(Editor::open(Path::new(folder))?),
        listeners: Listeners::new(),
        problems: Mutex::default(),
    };
    let mut projects = lock(&PROJECTS);
    projects.last += 1;
    let handle = projects.last;
    projects.open.insert(handle, Arc::new(project));
    Ok(handle)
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

fn id(text: &str) -> Outcome<Id> {
    text.parse()
        .map_err(|_| Failure::new(RowlStatus::InvalidArgument, format!("{text:?} is no id")))
}

impl Project {
    fn tell(&self, event: Event, id: &str) {
        self.listeners.tell(|listener| {
            (listener.function)(listener.user_data, event as i32, id.as_ptr(), id.len());
        });
    }

    pub(crate) fn outline(&self) -> String {
        lock(&self.editor).outline().to_string()
    }

    pub(crate) fn problems(&self) -> String {
        lock(&self.editor).problems().to_string()
    }

    pub(crate) fn scene(&self, scene: &str) -> Outcome<String> {
        Ok(lock(&self.editor).scene(id(scene)?)?.to_string())
    }

    pub(crate) fn component(&self, component: &str) -> Outcome<String> {
        let found = lock(&self.editor).component(id(component)?)?;
        Ok(found.to_string())
    }

    pub(crate) fn set(
        &self,
        what: &str,
        path: &str,
        value: Option<&str>,
        join: bool,
    ) -> Outcome<()> {
        let value: Option<Json> = value
            .map(serde_json::from_str)
            .transpose()
            .map_err(|error| Failure::new(RowlStatus::InvalidJson, error.to_string()))?;
        // Those who are told may ask at once, so the lock is over by then.
        lock(&self.editor).set(id(what)?, path, value.as_ref(), join)?;
        self.tell(Event::Changed, what);
        Ok(())
    }

    pub(crate) fn undo(&self) -> Outcome<()> {
        let id = lock(&self.editor).undo()?;
        self.tell(Event::Changed, &id.to_string());
        Ok(())
    }

    pub(crate) fn redo(&self) -> Outcome<()> {
        let id = lock(&self.editor).redo()?;
        self.tell(Event::Changed, &id.to_string());
        Ok(())
    }

    pub(crate) fn history(&self) -> [usize; 2] {
        lock(&self.editor).history()
    }

    pub(crate) fn refresh(&self) -> Outcome<bool> {
        let changed = lock(&self.editor).refresh()?;
        if changed {
            self.tell(Event::Refreshed, "");
        }
        Ok(changed)
    }

    pub(crate) fn picture(&self, scene: &str, size: [u32; 2]) -> Outcome<Vec<u8>> {
        let shot = lock(&self.editor).picture(id(scene)?, size)?;
        *lock(&self.problems) = shot.problems;
        Ok(shot.rgba)
    }

    #[cfg(test)]
    pub(crate) fn leave_problem(&self, text: &str) {
        lock(&self.problems).push(text.to_owned());
    }

    pub(crate) fn picture_problems(&self) -> String {
        Json::from(lock(&self.problems).clone()).to_string()
    }
}
