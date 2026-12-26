//! Works on a project together with others, while the author goes on.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use rowl_share::{Answers, Journey, Login, ShareError, Shared, Told, get};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::{EditError, Editor};

/// How often somebody else may be faster until it is given up.
const TRIES: usize = 5;
/// So many exchanges are told.
const LAST: usize = 30;
/// What the other side has instead of a picture or sound lies here to be looked at.
const OTHERS: &str = ".rowl/share";

/// `{"share": "send", "who": "Ada", …}`
#[derive(Clone, Deserialize)]
#[serde(tag = "share", rename_all = "snake_case")]
pub enum ShareOrder {
    /// Where the common place is, what waits here, and the last exchanges.
    About,
    /// Says where the common place is.
    Begin {
        /// What a browser or somebody else says; also a folder that all of them get to.
        address: String,
    },
    /// Forgets the common place.
    End,
    /// Asks what the others did, without taking it.
    Look(ShareWith),
    /// Takes what the others did.
    Take(ShareWith),
    /// Does that, and gives them what was done here.
    Send(ShareWith),
    /// How it stands.
    Now,
    /// Ends it.
    Stop,
}

/// Who does it.
#[derive(Clone, Deserialize)]
pub struct ShareWith {
    /// What the others see.
    pub who: String,
    /// The name at the common place.
    #[serde(default)]
    pub name: String,
    /// What lets them in; empty if nobody asks for it.
    #[serde(default)]
    pub secret: String,
    /// What was done, in their words.
    #[serde(default)]
    pub note: String,
    /// What was decided about [`rowl_share::Conflict`]s.
    #[serde(default)]
    pub answers: Answers,
}

/// `{"get": "start", "address": …, "folder": …}`
#[derive(Clone, Deserialize)]
#[serde(tag = "get", rename_all = "snake_case")]
pub enum GetOrder {
    /// Brings a project here that others share.
    Start {
        /// The common place.
        address: String,
        /// Where it goes; empty or not there yet.
        folder: PathBuf,
        /// Who does it.
        #[serde(flatten)]
        with: ShareWith,
    },
    /// How it stands.
    Now,
    /// Ends it.
    Stop,
}

type State = Arc<Mutex<Json>>;

/// One thing that is done while others go on. It is not waited for: a network may never answer.
#[derive(Clone)]
struct Work {
    stop: Arc<AtomicBool>,
    state: State,
}

impl Work {
    fn now(&self) -> Json {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn is_running(&self) -> bool {
        self.now()["running"] == true
    }
}

#[derive(Default)]
struct Works(Mutex<Option<Work>>);

fn set(state: &State, now: Json) {
    *state.lock().unwrap_or_else(PoisonError::into_inner) = now;
}

fn failed(error: &ShareError) -> Json {
    json!({"running": false, "error": {"code": error.code(), "text": error.to_string()}})
}

/// What came of something that is done at once.
fn told(done: Result<Json, ShareError>) -> Json {
    done.unwrap_or_else(|error| failed(&error))
}

impl Works {
    fn start(
        &self,
        with: &ShareWith,
        work: impl FnOnce(&Journey) -> Result<Json, ShareError> + Send + 'static,
    ) -> Result<Json, EditError> {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if now.as_ref().is_some_and(Work::is_running) {
            return Ok(failed(&ShareError::Busy));
        }
        let first = json!({"running": true, "step": "look"});
        let state = Arc::new(Mutex::new(first.clone()));
        let stop = Arc::new(AtomicBool::new(false));
        let (told, own) = (Arc::clone(&state), Arc::clone(&state));
        let secret = with.secret.trim();
        let journey = Journey {
            who: with.who.clone(),
            login: (!secret.is_empty()).then(|| Login {
                name: match with.name.trim() {
                    // Most places know who it is by the secret alone, but want to hear something.
                    "" => "git".to_owned(),
                    name => name.to_owned(),
                },
                secret: secret.to_owned(),
            }),
            stop: Arc::clone(&stop),
            told: Arc::new(move |now| {
                let (step, done, all) = match now {
                    Told::Looks(count) => ("look", count as u64, 0),
                    Told::Takes(done, all) => ("take", done, all),
                    Told::Sends(done, all) => ("send", done, all),
                };
                set(
                    &told,
                    json!({"running": true, "step": step, "done": done, "all": all}),
                );
            }),
        };
        let run = move || {
            let done = catch_unwind(AssertUnwindSafe(|| work(&journey)));
            let done =
                done.unwrap_or_else(|_| Err(ShareError::Git("the engine broke down".into())));
            set(&own, done.unwrap_or_else(|error| failed(&error)));
        };
        let thread = std::thread::Builder::new().name("share".to_owned());
        thread
            .spawn(run)
            .map_err(|error| EditError::Picture(error.to_string()))?;
        *now = Some(Work { stop, state });
        Ok(first)
    }

    fn now(&self) -> Json {
        let work = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        work.as_ref()
            .map_or_else(|| json!({"running": false}), Work::now)
    }

    fn stop(&self) {
        if let Some(work) = &*self.0.lock().unwrap_or_else(PoisonError::into_inner) {
            work.stop.store(true, Ordering::SeqCst);
        }
    }
}

/// See [`ShareOrder`].
pub struct Sharing {
    folder: PathBuf,
    editor: Arc<Mutex<Editor>>,
    works: Works,
}

impl fmt::Debug for Sharing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sharing").finish_non_exhaustive()
    }
}

impl Drop for Sharing {
    fn drop(&mut self) {
        self.works.stop();
        // Who is writing comes to an end first.
        drop(self.editor.lock());
    }
}

/// What the other side has, as files that can be looked at.
fn others(
    folder: &Path,
    others: &BTreeMap<String, Vec<u8>>,
) -> std::io::Result<BTreeMap<String, PathBuf>> {
    let place = folder.join(OTHERS);
    if fs::exists(&place)? {
        fs::remove_dir_all(&place)?;
    }
    fs::create_dir_all(&place)?;
    let files = others.iter().enumerate().map(|(number, (key, bytes))| {
        let name = key.trim_end_matches('#').rsplit('/').next().unwrap_or("x");
        let file = place.join(format!("{number}-{name}"));
        fs::write(&file, bytes)?;
        Ok((key.clone(), file))
    });
    files.collect()
}

/// Everything that is done here is one step that can be taken back.
fn exchange(
    folder: &Path,
    editor: &Mutex<Editor>,
    with: &ShareWith,
    sends: bool,
    journey: &Journey,
) -> Result<Json, ShareError> {
    let shared = Shared::open(folder)?.ok_or(ShareError::NoPlace)?;
    shared.prepare(journey)?;
    let (mut files, mut from) = (0, Vec::new());
    // Somebody decided about what they saw, and not about what came since then.
    let mut answers = with.answers.clone();
    for _ in 0..TRIES {
        if answers.is_empty() {
            shared.fetch(journey)?;
        }
        {
            // Nobody writes meanwhile.
            let mut editor = editor.lock().unwrap_or_else(PoisonError::into_inner);
            let taken = shared.take(journey, &with.note, &answers)?;
            if !taken.conflicts.is_empty() {
                let places = others(folder, &taken.others)?;
                return Ok(
                    json!({"running": false, "conflicts": taken.conflicts, "others": places,
                        "from": taken.from}),
                );
            }
            if journey.stop.load(Ordering::SeqCst) {
                return Err(ShareError::Stopped);
            }
            let write = editor.bring(&taken.writes);
            write.map_err(|error| ShareError::File(error.to_string()))?;
            shared.settle(&taken)?;
            answers.clear();
            files += taken.writes.len();
            from.extend(taken.from);
        }
        if !sends || shared.send(journey)? {
            from.sort();
            from.dedup();
            return Ok(json!({"running": false, "files": files, "from": from, "sent": sends}));
        }
    }
    Err(ShareError::Busy)
}

impl Sharing {
    /// For the project in this folder, which `editor` has open.
    pub fn new(folder: impl Into<PathBuf>, editor: Arc<Mutex<Editor>>) -> Self {
        Self {
            folder: folder.into(),
            editor,
            works: Works::default(),
        }
    }

    fn about(&self) -> Result<Json, ShareError> {
        let shared = Shared::open(&self.folder)?;
        let Some((shared, address)) = shared.and_then(|one| {
            let address = one.address()?;
            Some((one, address))
        }) else {
            return Ok(json!({"address": null}));
        };
        // What is at work now changes what there is to tell.
        if self.works.now()["running"] == true {
            return Ok(json!({"address": address}));
        }
        let (files, unsent) = shared.waiting()?;
        Ok(json!({"address": address, "files": files, "unsent": unsent,
            "last": shared.exchanges(LAST)?}))
    }

    fn begin(&self, address: &str) -> Result<Json, ShareError> {
        self.rests()?;
        Shared::begin(&self.folder, address)?;
        self.about()
    }

    /// Nobody goes to another place on the way.
    fn rests(&self) -> Result<(), ShareError> {
        match self.works.now()["running"] == true {
            true => Err(ShareError::Busy),
            false => Ok(()),
        }
    }

    fn end(&self) -> Result<Json, ShareError> {
        self.rests()?;
        if let Some(shared) = Shared::open(&self.folder)? {
            shared.end()?;
        }
        self.about()
    }

    fn exchange(&self, with: ShareWith, sends: bool) -> Result<Json, EditError> {
        let (folder, editor) = (self.folder.clone(), Arc::clone(&self.editor));
        let own = with.clone();
        self.works.start(&with, move |journey| {
            exchange(&folder, &editor, &own, sends, journey)
        })
    }

    /// Does what is wanted and tells how it stands: `running` with its `step` (`look`, `take` or
    /// `send`), or how many `files` came `from` whom, or what is `coming`, or an `error`, or the `conflicts` that
    /// somebody has to decide first.
    pub fn order(&self, order: ShareOrder) -> Result<Json, EditError> {
        match order {
            ShareOrder::About => return Ok(told(self.about())),
            ShareOrder::Begin { address } => return Ok(told(self.begin(&address))),
            ShareOrder::End => return Ok(told(self.end())),
            ShareOrder::Look(with) => {
                let folder = self.folder.clone();
                return self.works.start(&with, move |journey| {
                    let shared = Shared::open(&folder)?.ok_or(ShareError::NoPlace)?;
                    shared.fetch(journey)?;
                    Ok(json!({"running": false, "coming": shared.coming(LAST)?}))
                });
            }
            ShareOrder::Take(with) => return self.exchange(with, false),
            ShareOrder::Send(with) => return self.exchange(with, true),
            ShareOrder::Now => {}
            ShareOrder::Stop => self.works.stop(),
        }
        Ok(self.works.now())
    }
}

/// See [`GetOrder`].
#[derive(Default)]
pub struct Getting(Works);

impl fmt::Debug for Getting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Getting").finish_non_exhaustive()
    }
}

impl Getting {
    /// Does what is wanted and tells how it stands: `running` with its `step`, or the `folder`, or
    /// an `error`.
    pub fn order(&self, order: GetOrder) -> Result<Json, EditError> {
        match order {
            GetOrder::Start {
                address,
                folder,
                with,
            } => {
                return self.0.start(&with, move |journey| {
                    get(&address, &folder, journey)?;
                    Ok(json!({"running": false, "folder": folder.to_string_lossy()}))
                });
            }
            GetOrder::Now => {}
            GetOrder::Stop => self.0.stop(),
        }
        Ok(self.0.now())
    }
}
