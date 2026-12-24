use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use rowl_platform::{FileError, FileErrorKind, RelPath, Storage};
use serde::{Deserialize, Serialize};

use crate::change::{Change, Content, Contents, Edit, apply_all, hash};
use crate::store::{Saved, Store};

/// Nothing in a project comes near this.
const MAX_FILE: u64 = 4 << 30;
const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

/// Files by path.
pub type Texts = BTreeMap<String, Vec<u8>>;
/// What files are to become; without content they go away.
pub type Writes = BTreeMap<String, Option<Vec<u8>>>;

/// Why something cannot be done.
#[derive(Debug)]
pub enum HistoryError {
    /// A file cannot be read or written.
    File(FileError),
    /// Something in the history is not as it was written.
    Damaged(String),
    /// Another program changed this file since; see [`History::outside`].
    Changed(String),
    /// A project cannot have a file with this name.
    Name(String),
    /// There is no such moment.
    NoMoment(u64),
}

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => write!(f, "{error}"),
            Self::Damaged(what) => write!(f, "the history is damaged: {what}"),
            Self::Changed(path) => write!(f, "another program changed {path}"),
            Self::Name(path) => write!(f, "{path:?} is no name for a file"),
            Self::NoMoment(number) => write!(f, "the history has no moment {number}"),
        }
    }
}

impl std::error::Error for HistoryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File(error) => Some(error),
            _ => None,
        }
    }
}

impl From<FileError> for HistoryError {
    fn from(error: FileError) -> Self {
        Self::File(error)
    }
}

/// What kind of moment something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The author changed something.
    Change,
    /// Another program did.
    Outside,
    /// The author took a step back.
    Undo,
    /// And did it again.
    Redo,
    /// The author gave this moment a name. It is never forgotten.
    Point,
    /// All that happened in an hour or a day long ago.
    Thinned,
    /// The entry before could not be done.
    Failed,
}

/// What the author does.
#[derive(Clone, Copy, Debug, Default)]
pub struct Act<'a> {
    /// What it is called in the list of all changes.
    pub label: &'a str,
    /// What it is about, to show that when it is taken back.
    pub about: &'a str,
    /// Whether it is one step with the change before if that is about the same, as for the
    /// letters of a word. The step keeps the label it began with.
    pub join: bool,
}

/// One line of the journal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    number: u64,
    /// Milliseconds since 1970.
    at: u64,
    kind: Kind,
    /// The first entry of the step that this one belongs to, takes back or does again.
    step: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    about: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    changes: Vec<Change>,
}

/// A step that was taken back or done again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned {
    /// As [`Act::label`].
    pub label: String,
    pub about: String,
    /// The files that it changed.
    pub files: Vec<String>,
}

/// A moment of the project for a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    /// For [`History::texts_at`] and [`History::back_to`].
    pub number: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    pub kind: Kind,
    /// As [`Act::label`]; that of the step for one that was taken back or done again.
    pub label: String,
    pub about: String,
    /// The files that changed.
    pub files: Vec<String>,
    /// Those of them that were not there before.
    pub came: Vec<String>,
    /// Those of them that were not there afterwards.
    pub went: Vec<String>,
    /// Moments that are taken back together have the same.
    pub step: u64,
}

/// What a file was at a moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Past {
    /// It was not there.
    Nothing,
    Text(Vec<u8>),
    /// A picture or something else that is no text.
    Other,
}

/// What was found when a history was opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Files that were changed while nobody looked.
    pub outside: Vec<String>,
    /// Files that a change did not come to when the program ended suddenly. They have it now.
    pub finished: Vec<String>,
    /// The old history cannot be read. It was left where it is.
    pub damaged: bool,
    /// Another program has this project open, or it cannot be written to, so that nothing is kept
    /// after this one ends.
    pub shared: bool,
}

/// Entries that are taken back together.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    number: u64,
    /// Places in the list of all entries.
    entries: Vec<usize>,
}

/// A file that is about to change.
struct File {
    path: String,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}

/// All changes of a project. What it says is on the disk when a call returns.
pub struct History {
    storage: Arc<dyn Storage>,
    /// Missing while another program has it.
    store: Option<Store>,
    clock: Box<dyn Fn() -> u64 + Send>,
    /// All texts as they are now, and what else was ever changed.
    now: Contents,
    entries: Vec<Entry>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// What leaves the project while nothing is kept on the disk.
    lost: BTreeMap<String, Vec<u8>>,
}

impl fmt::Debug for History {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("History")
            .field("entries", &self.entries.len())
            .field("undo", &self.undo.len())
            .field("redo", &self.redo.len())
            .finish_non_exhaustive()
    }
}

fn contents(texts: &Texts) -> Contents {
    let contents = texts.iter();
    contents
        .map(|(path, bytes)| (path.clone(), Content::of(bytes)))
        .collect()
}

fn is_text(content: Content) -> bool {
    content.blob().is_none()
}

/// What is text in there.
fn texts_of(contents: &Contents) -> Texts {
    let texts = contents.iter().filter_map(|(path, content)| match content {
        Content::Text(text) => Some((path.clone(), text.clone().into_bytes())),
        Content::Blob(_) => None,
    });
    texts.collect()
}

/// The entries in the state that they lead to. What is no text is not in the base, so that a
/// change of it is taken as it is.
fn follow(state: &mut Contents, changes: &[Change]) -> Result<(), String> {
    for change in changes {
        let known = state.contains_key(&change.path);
        match &change.edit {
            Edit::Whole {
                old: Some(_),
                new: Some(new),
            } if !known => {
                state.insert(change.path.clone(), new.clone());
            }
            Edit::Whole {
                old: Some(_),
                new: None,
            } if !known => {}
            _ => apply_all(state, std::slice::from_ref(change))?,
        }
    }
    Ok(())
}

/// Which steps can be taken back and done again after all these entries.
fn steps(entries: &[Entry]) -> (Vec<Step>, Vec<Step>) {
    let (mut undo, mut redo): (Vec<Step>, Vec<Step>) = (Vec::new(), Vec::new());
    for (at, entry) in entries.iter().enumerate() {
        match entry.kind {
            Kind::Point => {}
            Kind::Undo => redo.extend(undo.pop()),
            Kind::Redo => undo.extend(redo.pop()),
            Kind::Failed => {
                if let Some(step) = undo.last_mut() {
                    step.entries.pop();
                }
                undo.pop_if(|step| step.entries.is_empty());
            }
            Kind::Change | Kind::Outside | Kind::Thinned => {
                redo.clear();
                match undo.last_mut() {
                    Some(step) if step.number == entry.step => step.entries.push(at),
                    _ => undo.push(Step {
                        number: entry.step,
                        entries: vec![at],
                    }),
                }
            }
        }
    }
    (undo, redo)
}

fn name(path: &str) -> Result<RelPath, HistoryError> {
    RelPath::new(path).map_err(|_| HistoryError::Name(path.to_owned()))
}

/// Between two states of some files.
fn differences(old: &BTreeMap<String, Option<Content>>, new: &Contents) -> Vec<Change> {
    let changes = old.iter();
    changes
        .filter_map(|(path, old)| Change::between(path, old.clone(), new.get(path).cloned()))
        .collect()
}

/// In which hour or day something belongs, seen from `now`; `None` when it is kept as it is.
fn span(now: u64, at: u64) -> Option<(u8, u64)> {
    match now.saturating_sub(at) {
        age if age < DAY => None,
        age if age < 7 * DAY => Some((0, at / HOUR)),
        age if age < 30 * DAY => Some((1, at / DAY)),
        _ => Some((2, 0)),
    }
}

impl History {
    /// The history of a project whose texts are now `texts`. `clock` tells the milliseconds since
    /// 1970.
    pub fn open(
        storage: Arc<dyn Storage>,
        texts: &Texts,
        clock: Box<dyn Fn() -> u64 + Send>,
    ) -> Result<(Self, Found), HistoryError> {
        let mut found = Found::default();
        let mut history = Self {
            storage: Arc::clone(&storage),
            store: None,
            clock,
            now: contents(texts),
            entries: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            lost: BTreeMap::new(),
        };
        let Some((mut store, saved)) = Store::open(storage)? else {
            found.shared = true;
            return Ok((history, found));
        };
        let replayed = saved.and_then(|Saved { base, entries }| {
            let mut state = contents(&base);
            let followed = entries
                .iter()
                .try_for_each(|entry| follow(&mut state, &entry.changes));
            followed.ok().map(|()| (state, entries))
        });
        let Some((state, entries)) = replayed else {
            found.damaged = store.begun();
            if store.begun() {
                // From here on, so that the damaged one is not looked at again.
                store.begin(texts, &[])?;
            }
            history.store = Some(store);
            return Ok((history, found));
        };
        (history.undo, history.redo) = steps(&entries);
        (history.store, history.entries) = (Some(store), entries);
        let disk = std::mem::replace(&mut history.now, state);
        history.catch_up(&disk, &mut found)?;
        Ok((history, found))
    }

    /// Brings together what the journal and what the disk says.
    fn catch_up(&mut self, disk: &Contents, found: &mut Found) -> Result<(), HistoryError> {
        let mut different = Vec::new();
        let paths: BTreeSet<String> = self.now.keys().chain(disk.keys()).cloned().collect();
        for path in paths {
            let content = match disk.get(&path) {
                Some(content) => Some(content.clone()),
                None => self.look(&path)?.map(|bytes| Content::of(&bytes)),
            };
            if self.now.get(&path) == content.as_ref() {
                continue;
            }
            match content {
                // The base does not know these.
                Some(content @ Content::Blob(_)) if !self.now.contains_key(&path) => {
                    self.now.insert(path, content);
                }
                content => different.push((path, content)),
            }
        }
        if different.is_empty() {
            return Ok(());
        }
        // When only a part of the last change is there, the program ended in the middle of it.
        // When nothing of it is there, somebody may have gone back with another program.
        let last = self.entries.last().map(|entry| entry.changes.clone());
        let last = last.unwrap_or_default();
        let missing = |(path, content): &(String, Option<Content>)| {
            let change = last.iter().find(|change| change.path == *path);
            change.is_some_and(|change| {
                change.apply(content.as_ref()).ok().as_ref() == Some(&self.now.get(path).cloned())
            })
        };
        let unfinished: Vec<_> = different
            .iter()
            .filter(|file| missing(file))
            .cloned()
            .collect();
        if unfinished.len() < last.len() && unfinished.len() == different.len() {
            let mut lost = Vec::new();
            let mut bring = Vec::new();
            for (path, content) in unfinished {
                match self.now.get(&path) {
                    Some(new) => match self.bytes(&path, new)? {
                        Some(bytes) => bring.push((path, Some(bytes))),
                        None => lost.push((path, content)),
                    },
                    None => bring.push((path, None)),
                }
            }
            // Pictures come to the disk first. So one of them never arrived, and the rest of the
            // change would not be right without it.
            if !lost.is_empty() && !bring.is_empty() {
                return self.back_out(&last);
            }
            for (path, bytes) in bring {
                self.put(&path, bytes.as_deref())?;
                found.finished.push(path);
            }
            if lost.is_empty() {
                return Ok(());
            }
            // Somebody took it away later.
            different = lost;
        }
        found.outside = different.iter().map(|(path, _)| path.clone()).collect();
        self.note_outside(different)
    }

    /// Makes the last change undone that did not come to an end.
    fn back_out(&mut self, changes: &[Change]) -> Result<(), HistoryError> {
        let changes: Vec<Change> = changes.iter().rev().map(Change::back).collect();
        for change in &changes {
            let old = change.apply(self.now.get(&change.path));
            let old = old.map_err(|()| HistoryError::Damaged(change.path.clone()))?;
            let bytes = match &old {
                Some(old) => self.bytes(&change.path, old)?,
                None => None,
            };
            if old.is_none() || bytes.is_some() {
                self.put(&change.path, bytes.as_deref())?;
            }
        }
        self.enter(Kind::Failed, None, Act::default(), changes)
    }

    fn note_outside(&mut self, files: Vec<(String, Option<Content>)>) -> Result<(), HistoryError> {
        let changes: Vec<Change> = files
            .into_iter()
            .filter_map(|(path, new)| Change::between(&path, self.now.get(&path).cloned(), new))
            .collect();
        if changes.is_empty() {
            return Ok(());
        }
        self.begin()?;
        self.enter(Kind::Outside, None, Act::default(), changes)
    }

    /// Tells that another program changed files. It is a step like any other.
    pub fn outside(&mut self, files: &Writes) -> Result<(), HistoryError> {
        let files = files.iter();
        let files = files.map(|(path, bytes)| (path.clone(), bytes.as_deref().map(Content::of)));
        self.note_outside(files.collect())
    }

    /// Writes the texts as they are now, unless there is something to go on from.
    fn begin(&mut self) -> Result<(), HistoryError> {
        if self.store.as_ref().is_none_or(Store::begun) {
            return Ok(());
        }
        let base = texts_of(&self.now);
        match &mut self.store {
            Some(store) => store.begin(&base, &[]),
            None => Ok(()),
        }
    }

    fn look(&self, path: &str) -> Result<Option<Vec<u8>>, HistoryError> {
        match self.storage.read(&name(path)?, MAX_FILE) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == FileErrorKind::NotFound => Ok(None),
            // A folder where a file was.
            Err(error) if error.kind() == FileErrorKind::NotAFile => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn put(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), HistoryError> {
        let path = name(path)?;
        match bytes {
            Some(bytes) => Ok(self.storage.write(&path, bytes)?),
            None => match self.storage.remove(&path) {
                Err(error) if error.kind() == FileErrorKind::NotFound => Ok(()),
                done => Ok(done?),
            },
        }
    }

    fn kept(&self, hash: &str) -> Result<Option<Vec<u8>>, HistoryError> {
        match (&self.store, self.lost.get(hash)) {
            (_, Some(bytes)) => Ok(Some(bytes.clone())),
            (Some(store), None) => store.kept(hash),
            (None, None) => Ok(None),
        }
    }

    fn keep(&mut self, bytes: &[u8]) -> Result<(), HistoryError> {
        match &self.store {
            Some(store) => store.keep(bytes),
            None => {
                self.lost.insert(hash(bytes), bytes.to_vec());
                Ok(())
            }
        }
    }

    /// The bytes behind a content that `path` has or had; `None` when another program took them
    /// away.
    fn bytes(&self, path: &str, content: &Content) -> Result<Option<Vec<u8>>, HistoryError> {
        let wanted = match content {
            Content::Text(text) => return Ok(Some(text.clone().into_bytes())),
            Content::Blob(wanted) => wanted,
        };
        if let Some(bytes) = self.kept(wanted)? {
            return Ok(Some(bytes));
        }
        Ok(self.look(path)?.filter(|bytes| hash(bytes) == *wanted))
    }

    fn entry(&self, kind: Kind, step: Option<u64>, act: Act<'_>, changes: Vec<Change>) -> Entry {
        let number = self.entries.last().map_or(1, |entry| entry.number + 1);
        Entry {
            number,
            at: (self.clock)(),
            kind,
            step: step.unwrap_or(number),
            label: act.label.to_owned(),
            about: act.about.to_owned(),
            changes,
        }
    }

    /// Writes an entry down whose files are on the disk already.
    fn enter(
        &mut self,
        kind: Kind,
        step: Option<u64>,
        act: Act<'_>,
        changes: Vec<Change>,
    ) -> Result<(), HistoryError> {
        let entry = self.entry(kind, step, act, changes);
        if let Some(store) = &self.store {
            store.append(&entry)?;
        }
        self.accept(entry)
    }

    /// Takes over an entry that is on the disk.
    fn accept(&mut self, entry: Entry) -> Result<(), HistoryError> {
        for change in &entry.changes {
            let new = change.apply(self.now.get(&change.path));
            match new.map_err(|()| HistoryError::Damaged(change.path.clone()))? {
                Some(new) => self.now.insert(change.path.clone(), new),
                None => self.now.remove(&change.path),
            };
        }
        self.entries.push(entry);
        (self.undo, self.redo) = steps(&self.entries);
        Ok(())
    }

    /// Changes files as one step; `false` when all of them are like that already. Either all of
    /// them change or none.
    pub fn run(&mut self, act: Act<'_>, writes: &Writes) -> Result<bool, HistoryError> {
        let same = |last: &Entry| last.kind == Kind::Change && last.about == act.about;
        let last = self.entries.last().filter(|last| act.join && same(last));
        let step = last.map(|last| last.step);
        let new = writes.iter();
        let new = new.map(|(path, bytes)| (path.clone(), bytes.as_deref().map(Content::of)));
        self.change(Kind::Change, step, act, new.collect(), writes)
    }

    /// `given` has the bytes of what is new here.
    fn change(
        &mut self,
        kind: Kind,
        step: Option<u64>,
        act: Act<'_>,
        new: BTreeMap<String, Option<Content>>,
        given: &Writes,
    ) -> Result<bool, HistoryError> {
        let mut changes = Vec::new();
        let mut files = Vec::new();
        for (path, new) in new {
            let before = self.look(&path)?;
            let old = before.as_deref().map(Content::of);
            let known = self.now.get(&path);
            // A file that nobody told of may only be changed anew.
            if old.as_ref() != known && !(known.is_none() && kind == Kind::Change) {
                return Err(HistoryError::Changed(path));
            }
            let first = known.is_none() && old.is_some();
            let change = match first && old != new {
                // The base does not have it, so all of it is written down.
                true => Some(Change {
                    path: path.clone(),
                    edit: Edit::Whole {
                        old: old.clone(),
                        new: new.clone(),
                    },
                }),
                false => Change::between(&path, old, new.clone()),
            };
            let Some(change) = change else { continue };
            let after = match (&new, given.get(&path)) {
                (None, _) => None,
                (Some(_), Some(Some(bytes))) => Some(bytes.clone()),
                (Some(content), _) => match self.bytes(&path, content)? {
                    Some(bytes) => Some(bytes),
                    None => continue,
                },
            };
            changes.push(change);
            files.push(File {
                path,
                before,
                after,
            });
        }
        // A step that was taken back is so, even if there was nothing left of it.
        if changes.is_empty() && kind == Kind::Change {
            return Ok(false);
        }
        self.begin()?;
        for (change, file) in changes.iter().zip(&files) {
            let gone = match &change.edit {
                Edit::Whole { old: Some(old), .. } => old.blob().is_some(),
                _ => false,
            };
            if let (true, Some(bytes)) = (gone, &file.before) {
                self.keep(bytes)?;
            }
        }
        let entry = self.entry(kind, step, act, changes);
        if let Some(store) = &self.store {
            store.append(&entry)?;
        }
        // What is no text cannot be made again from the journal, so it goes first.
        files.sort_by_key(|file| file.after.as_deref().map(Content::of).is_none_or(is_text));
        for (at, file) in files.iter().enumerate() {
            let Err(error) = self.put(&file.path, file.after.as_deref()) else {
                continue;
            };
            for file in &files[..=at] {
                // If this does not work either, it is found when the project is opened again.
                let _ = self.put(&file.path, file.before.as_deref());
            }
            self.failed(entry)?;
            return Err(error);
        }
        self.know(&entry);
        self.accept(entry)?;
        Ok(true)
    }

    /// Files that were not known are so from now on.
    fn know(&mut self, entry: &Entry) {
        for change in &entry.changes {
            if let Edit::Whole { old: Some(old), .. } = &change.edit {
                self.now
                    .entry(change.path.clone())
                    .or_insert_with(|| old.clone());
            }
        }
    }

    fn failed(&mut self, entry: Entry) -> Result<(), HistoryError> {
        self.know(&entry);
        let back = entry.changes.iter().rev().map(Change::back).collect();
        self.accept(entry)?;
        self.enter(Kind::Failed, None, Act::default(), back)
    }

    fn act_of(&self, step: &Step) -> (String, String) {
        let first = step.entries.first().and_then(|at| self.entries.get(*at));
        first.map_or_else(Default::default, |entry| {
            (entry.label.clone(), entry.about.clone())
        })
    }

    /// Takes the last step back; `None` when there is none.
    pub fn undo(&mut self) -> Result<Option<Turned>, HistoryError> {
        self.turn(Kind::Undo)
    }

    /// Does again what was taken back.
    pub fn redo(&mut self) -> Result<Option<Turned>, HistoryError> {
        self.turn(Kind::Redo)
    }

    fn turn(&mut self, kind: Kind) -> Result<Option<Turned>, HistoryError> {
        let steps = match kind {
            Kind::Undo => &self.undo,
            _ => &self.redo,
        };
        let Some(step) = steps.last().cloned() else {
            return Ok(None);
        };
        let entries = step.entries.iter().filter_map(|at| self.entries.get(*at));
        let mut changes: Vec<Change> = entries.flat_map(|entry| entry.changes.clone()).collect();
        if kind == Kind::Undo {
            changes = changes.iter().rev().map(Change::back).collect();
        }
        let mut files = Contents::new();
        for change in &changes {
            if let Some(content) = self.now.get(&change.path) {
                files.insert(change.path.clone(), content.clone());
            }
        }
        for change in &changes {
            let new = match &change.edit {
                // It may be another one than it was, when another program took a picture away.
                Edit::Whole { new, .. } => new.clone(),
                Edit::Piece { .. } => {
                    let new = change.apply(files.get(&change.path));
                    new.map_err(|()| HistoryError::Damaged(change.path.clone()))?
                }
            };
            match new {
                Some(new) => files.insert(change.path.clone(), new),
                None => files.remove(&change.path),
            };
        }
        let new = changes
            .into_iter()
            .map(|change| (change.path.clone(), files.get(&change.path).cloned()))
            .collect();
        let (label, about) = self.act_of(&step);
        let act = Act {
            label: &label,
            about: &about,
            join: false,
        };
        self.change(kind, Some(step.number), act, new, &Writes::new())?;
        let last = self.entries.last().into_iter();
        let files = last.flat_map(|entry| &entry.changes);
        let files = files.map(|change| change.path.clone()).collect();
        Ok(Some(Turned {
            label,
            about,
            files,
        }))
    }

    /// How many steps can be taken back, and how many done again.
    pub fn steps(&self) -> [usize; 2] {
        [self.undo.len(), self.redo.len()]
    }

    /// Gives this moment a name.
    pub fn point(&mut self, label: &str) -> Result<u64, HistoryError> {
        self.begin()?;
        let act = Act {
            label,
            ..Act::default()
        };
        self.enter(Kind::Point, None, act, Vec::new())?;
        Ok(self.entries.last().map_or(0, |entry| entry.number))
    }

    /// A text of the project as it is now.
    pub fn text(&self, path: &str) -> Option<&str> {
        match self.now.get(path) {
            Some(Content::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// Everything that happened, the newest first.
    pub fn moments(&self) -> impl Iterator<Item = Moment> + '_ {
        let mut hidden = false;
        let entries = self.entries.iter().rev().filter(move |entry| {
            let failed = entry.kind == Kind::Failed;
            !std::mem::replace(&mut hidden, failed) && !failed
        });
        entries.map(|entry| {
            let only = |which: fn(&Change) -> bool| {
                let changes = entry.changes.iter().filter(|change| which(change));
                changes.map(|change| change.path.clone()).collect()
            };
            Moment {
                number: entry.number,
                at: entry.at,
                kind: entry.kind,
                label: entry.label.clone(),
                about: entry.about.clone(),
                files: only(|_| true),
                came: only(|change| matches!(change.edit, Edit::Whole { old: None, .. })),
                went: only(|change| matches!(change.edit, Edit::Whole { new: None, .. })),
                step: entry.step,
            }
        })
    }

    /// Right after a moment: the files that are not as they are now.
    fn state_at(&self, number: u64) -> Result<BTreeMap<String, Option<Content>>, HistoryError> {
        let known = self.entries.iter().any(|entry| entry.number == number);
        if !known {
            return Err(HistoryError::NoMoment(number));
        }
        let mut files: BTreeMap<String, Option<Content>> = BTreeMap::new();
        let later = self.entries.iter().rev();
        for entry in later.take_while(|entry| entry.number > number) {
            for change in entry.changes.iter().rev() {
                let file = files.entry(change.path.clone());
                let file = file.or_insert_with(|| self.now.get(&change.path).cloned());
                let old = change.back().apply(file.as_ref());
                *file = old.map_err(|()| HistoryError::Damaged(change.path.clone()))?;
            }
        }
        files.retain(|path, content| self.now.get(path) != content.as_ref());
        Ok(files)
    }

    /// What a file was until a moment that took it away.
    pub fn text_before(&self, number: u64, path: &str) -> Option<&str> {
        let entry = self.entries.iter().find(|entry| entry.number == number)?;
        let change = entry.changes.iter().find(|change| change.path == path)?;
        match &change.edit {
            Edit::Whole {
                old: Some(Content::Text(text)),
                ..
            } => Some(text),
            _ => None,
        }
    }

    /// Whether a file is there now, as far as it was ever changed.
    pub fn has(&self, path: &str) -> bool {
        self.now.contains_key(path)
    }

    /// The files that are not now as they were right after a moment, with what they were.
    pub fn files_at(&self, number: u64) -> Result<BTreeMap<String, Past>, HistoryError> {
        let files = self.state_at(number)?.into_iter();
        let files = files.map(|(path, content)| {
            let was = match content {
                None => Past::Nothing,
                Some(Content::Text(text)) => Past::Text(text.into_bytes()),
                Some(Content::Blob(_)) => Past::Other,
            };
            (path, was)
        });
        Ok(files.collect())
    }

    /// The texts of the project right after a moment.
    pub fn texts_at(&self, number: u64) -> Result<Texts, HistoryError> {
        let mut state = self.now.clone();
        for (path, content) in self.state_at(number)? {
            match content {
                Some(content) => state.insert(path, content),
                None => state.remove(&path),
            };
        }
        Ok(texts_of(&state))
    }

    /// Makes the project, or only one of its files, what it was right after a moment. This is a
    /// step like any other, so nothing that came later is lost. A picture that another program
    /// took away stays away.
    pub fn back_to(
        &mut self,
        number: u64,
        only: Option<&str>,
        act: Act<'_>,
    ) -> Result<bool, HistoryError> {
        let mut files = self.state_at(number)?;
        files.retain(|path, _| only.is_none_or(|only| only == path));
        self.change(Kind::Change, None, act, files, &Writes::new())
    }

    /// The first entry that has to stay as it is when all that are `young` do: a step is not cut
    /// in two, and what takes a step back needs it.
    fn oldest_needed(&self, young: impl Fn(&Entry) -> bool) -> usize {
        let mut first_of = BTreeMap::new();
        for (at, entry) in self.entries.iter().enumerate() {
            first_of.entry(entry.step).or_insert(at);
        }
        let first = self.entries.iter().position(young);
        let mut split = first.unwrap_or(self.entries.len());
        for (at, entry) in self.entries.iter().enumerate().rev() {
            if at < split {
                break;
            }
            let needed = match entry.kind {
                Kind::Failed => at.saturating_sub(1),
                _ => first_of[&entry.step],
            };
            split = split.min(needed);
        }
        split
    }

    /// Puts old entries together: everything of the last day stays, then what an hour did, after
    /// a week what a day did, and after a month only moments with a name. Tells whether there
    /// was something to do.
    pub fn thin(&mut self) -> Result<bool, HistoryError> {
        let now = (self.clock)();
        let split = self.oldest_needed(|entry| span(now, entry.at).is_none());
        let (old, new) = self.entries.split_at(split);
        let done = |pair: &[Entry]| {
            let point = pair.iter().any(|entry| entry.kind == Kind::Point);
            point || span(now, pair[0].at) != span(now, pair[1].at)
        };
        let thinned = |entry: &Entry| matches!(entry.kind, Kind::Thinned | Kind::Point);
        // The first one of all goes into the base after a month.
        let first = old.first().filter(|entry| entry.kind == Kind::Thinned);
        let first = first.is_none_or(|entry| span(now, entry.at) != Some((2, 0)));
        if first && old.iter().all(thinned) && old.windows(2).all(done) {
            return Ok(false);
        }
        let Some(store) = &mut self.store else {
            return Ok(false);
        };

        // The state before the oldest entry.
        let mut state = self.now.clone();
        for entry in self.entries.iter().rev() {
            for change in entry.changes.iter().rev() {
                let old = change.back().apply(state.get(&change.path));
                match old.map_err(|()| HistoryError::Damaged(change.path.clone()))? {
                    Some(old) => state.insert(change.path.clone(), old),
                    None => state.remove(&change.path),
                };
            }
        }
        let mut entries: Vec<Entry> = Vec::new();
        let mut base = None;
        let mut before: BTreeMap<String, Option<Content>> = BTreeMap::new();
        for (at, entry) in old.iter().enumerate() {
            for change in &entry.changes {
                let first = before.entry(change.path.clone());
                first.or_insert_with(|| state.get(&change.path).cloned());
            }
            apply_all(&mut state, &entry.changes).map_err(HistoryError::Damaged)?;
            let next = old.get(at + 1);
            let own = span(now, entry.at);
            let more =
                next.is_some_and(|next| span(now, next.at) == own && next.kind != Kind::Point);
            if more && entry.kind != Kind::Point {
                continue;
            }
            let changes = differences(&std::mem::take(&mut before), &state);
            if entry.kind == Kind::Point {
                entries.push(entry.clone());
            } else if own == Some((2, 0)) && entries.is_empty() {
                base = Some(state.clone());
            } else if !changes.is_empty() {
                entries.push(Entry {
                    number: entry.number,
                    at: entry.at,
                    kind: Kind::Thinned,
                    step: entry.number,
                    label: String::new(),
                    about: String::new(),
                    changes,
                });
            }
        }
        let base = match base {
            Some(base) => base,
            None => {
                let mut state = state;
                for change in entries
                    .iter()
                    .rev()
                    .flat_map(|entry| entry.changes.iter().rev())
                {
                    let old = change.back().apply(state.get(&change.path));
                    match old.map_err(|()| HistoryError::Damaged(change.path.clone()))? {
                        Some(old) => state.insert(change.path.clone(), old),
                        None => state.remove(&change.path),
                    };
                }
                state
            }
        };
        entries.extend_from_slice(new);
        store.begin(&texts_of(&base), &entries)?;
        store.forget_last()?;
        let mut wanted = BTreeSet::new();
        for change in entries.iter().flat_map(|entry| &entry.changes) {
            if let Edit::Whole { old, new } = &change.edit {
                let blobs = [old, new].into_iter().flatten().filter_map(Content::blob);
                wanted.extend(blobs.map(str::to_owned));
            }
        }
        store.only(|hash| wanted.contains(hash))?;
        self.entries = entries;
        (self.undo, self.redo) = steps(&self.entries);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_older_the_longer() {
        let now = 1_000 * DAY;
        let at = |age: u64| span(now, now - age);
        assert_eq!([at(0), at(DAY - 1)], [None; 2]);
        // A new hour begins at each full one.
        assert_eq!(at(DAY), Some((0, 999 * 24)));
        assert_eq!(at(DAY + 1), Some((0, 999 * 24 - 1)));
        assert_eq!(at(7 * DAY - 1), Some((0, 993 * 24)));
        assert_eq!(at(7 * DAY), Some((1, 993)));
        assert_eq!(at(7 * DAY + 1), Some((1, 992)));
        assert_eq!(at(30 * DAY - 1), Some((1, 970)));
        assert_eq!([at(30 * DAY), at(400 * DAY)], [Some((2, 0)); 2]);
        // The clock was set back.
        assert_eq!(span(now, now + DAY), None);
    }
}
