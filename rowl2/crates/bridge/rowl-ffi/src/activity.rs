//! What the engine and the editor do, kept for those who look for a mistake (K11). It stays on this
//! device.
use std::collections::VecDeque;
use std::io;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError, RwLock};
use std::time::Duration;
use std::{fs, thread};

use rowl_telemetry::{
    Builder, CrashRing, FileLimits, Handle, JsonlFileSink, Recovered, Sink, TelemetryLayer,
};
use serde::Deserialize;
use serde_json::{Value as Json, json};
use tracing::level_filters::LevelFilter;
use tracing::subscriber::Interest;
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};

use crate::bridge::{Failure, Outcome, RowlStatus};

/// So many records can be read again without the files.
const RECENT: usize = 2_000;
/// A crash loses nothing by this: the ring has it at once.
const PAUSE: Duration = Duration::from_millis(250);
/// So many editors can keep what they do at the same time.
const EDITORS: usize = 8;
const CRASHES: usize = 5;
/// The last thing that is told before a program ends as it should. A phone ends one that is out of
/// sight without a word.
const ENDS: [&str; 2] = ["watch.end", "app.suspend"];

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The latest records, each with a number.
#[derive(Clone, Default)]
struct Recent(Arc<Mutex<(u64, VecDeque<String>)>>);

impl Sink for Recent {
    fn write(&mut self, record: &str) -> io::Result<()> {
        let (last, records) = &mut *lock(&self.0);
        if records.len() == RECENT {
            records.pop_front();
        }
        records.push_back(record.to_owned());
        *last += 1;
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Recent {
    /// The number of the last record, and those after another one.
    fn after(&self, number: u64) -> (u64, Vec<Json>) {
        let (last, records) = &*lock(&self.0);
        let new = usize::try_from(last.saturating_sub(number)).unwrap_or(usize::MAX);
        let new = records.iter().skip(records.len().saturating_sub(new));
        let new = new.filter_map(|record| serde_json::from_str(record).ok());
        (*last, new.collect())
    }
}

struct Watch {
    layer: TelemetryLayer,
    handle: Handle,
    folder: Option<PathBuf>,
}

/// Records go on with their numbers when somebody watches in another way.
static LATEST: Mutex<Option<Recent>> = Mutex::new(None);
static WATCH: RwLock<Option<Arc<Watch>>> = RwLock::new(None);
/// One after the other.
static CHANGING: Mutex<()> = Mutex::new(());

fn latest() -> Recent {
    lock(&LATEST).get_or_insert_default().clone()
}

fn with_watch<T>(use_it: impl FnOnce(&Watch) -> T) -> Option<T> {
    // Not under the lock: what is told may tell something itself, such as a panic.
    let watch = WATCH.read().unwrap_or_else(PoisonError::into_inner).clone();
    watch.as_deref().map(use_it)
}

/// Gives events to whoever watches now; `tracing` itself can be set up only once.
struct Door;

/// Libraries tell a lot that concerns nobody here.
fn is_wanted(about: &Metadata<'_>) -> bool {
    about.is_event()
        && (about.target().starts_with("rowl") || *about.level() <= tracing::Level::WARN)
}

impl<S: Subscriber> Layer<S> for Door {
    fn register_callsite(&self, about: &'static Metadata<'static>) -> Interest {
        match is_wanted(about) {
            true => Interest::always(),
            false => Interest::never(),
        }
    }

    fn enabled(&self, about: &Metadata<'_>, _: Context<'_, S>) -> bool {
        is_wanted(about)
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(LevelFilter::DEBUG)
    }

    fn on_event(&self, event: &Event<'_>, context: Context<'_, S>) {
        with_watch(|watch| watch.layer.on_event(event, context));
    }
}

/// Where a panic came from is known only while it happens.
fn tell_panic(panic: &PanicHookInfo<'_>) {
    let text = panic.payload_as_str().unwrap_or("for an unknown reason");
    let place = panic.location().map(ToString::to_string);
    let trace = std::backtrace::Backtrace::force_capture().to_string();
    let data = json!({"message": text, "place": place, "trace": trace});
    note_now("error", "panic", &data);
}

fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let all = tracing_subscriber::registry().with(Door);
        // It fails only when a program has its own, and then that one hears everything.
        let _ = tracing::subscriber::set_global_default(all);
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            tell_panic(panic);
            before(panic);
        }));
        let name = "rowl-activity".to_owned();
        let _ = thread::Builder::new().name(name).spawn(|| {
            loop {
                thread::sleep(PAUSE);
                deliver(Duration::from_millis(50));
            }
        });
    });
}

fn deliver(budget: Duration) {
    with_watch(|watch| watch.handle.flush(budget));
}

fn no_file(error: impl ToString) -> Failure {
    Failure::new(RowlStatus::File, error.to_string())
}

/// Opens the first folder that no other editor is using.
fn ring(folder: &Path) -> Outcome<(PathBuf, CrashRing, Vec<Recovered>)> {
    let mut last = no_file("too many editors are open");
    for turn in 1..=EDITORS {
        let own = match turn {
            1 => folder.to_owned(),
            turn => folder.join(turn.to_string()),
        };
        match CrashRing::open(&own.join("ring.bin"), CrashRing::DEFAULT_BYTES) {
            Ok((ring, old)) => return Ok((own, ring, old)),
            Err(rowl_telemetry::RingError::Locked) => {}
            Err(error) => last = no_file(error),
        }
    }
    Err(last)
}

/// Keeps what a program did that ended without a word. Gives the name of the file.
fn keep_crash(folder: &Path, old: &[Recovered]) -> io::Result<Option<String>> {
    let Some(last) = old.last() else {
        return Ok(None);
    };
    let last: Json = serde_json::from_str(&last.record).unwrap_or_default();
    if ENDS.iter().any(|end| last["kind"] == *end) {
        return Ok(None);
    }
    let name = format!(
        "crash-{:020}.jsonl",
        last["ts"].as_u64().unwrap_or_default()
    );
    let lines: Vec<&str> = old.iter().map(|one| one.record.as_str()).collect();
    fs::write(folder.join(&name), lines.join("\n") + "\n")?;
    let mut crashes: Vec<String> = fs::read_dir(folder)?
        .filter_map(|one| one.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("crash-") && name.ends_with(".jsonl"))
        .collect();
    crashes.sort();
    for old in crashes.iter().rev().skip(CRASHES) {
        fs::remove_file(folder.join(old))?;
    }
    Ok(Some(name))
}

/// Begins to keep what is done in files of a folder, or with an empty one only in memory. What was
/// begun before ends with this.
pub(crate) fn watch(folder: &str, build: &str) -> Outcome<()> {
    let _alone = lock(&CHANGING);
    install();
    end();
    let new = || Builder::new(std::env::consts::OS, build).sink(latest());
    let mut crash = None;
    let mut wrong = None;
    let mut own = None;
    let mut builder = new();
    if !folder.is_empty() {
        let files = ring(Path::new(folder)).and_then(|(folder, ring, old)| {
            crash = keep_crash(&folder, &old).map_err(no_file)?;
            let sink = JsonlFileSink::open(&folder, FileLimits::default()).map_err(no_file)?;
            Ok((folder, ring, sink))
        });
        match files {
            Ok((folder, ring, sink)) => {
                builder = builder.ring(ring).sink(sink);
                own = Some(folder);
            }
            Err(error) => wrong = Some(error),
        }
    }
    let (layer, handle) = builder.build();
    let now = Watch {
        layer,
        handle,
        folder: own,
    };
    *WATCH.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(now));
    tracing::info!(name: "watch.begin", files = wrong.is_none() && !folder.is_empty());
    if let Some(file) = crash {
        tracing::warn!(name: "app.crashed", file);
    }
    wrong.map_or(Ok(()), Err)
}

fn end() {
    let before = WATCH.write().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(watch) = before {
        // Those who are just telling something are done soon, and then this is the last word.
        for _ in 0..500 {
            if Arc::strong_count(&watch) == 1 {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
        let data = json!({"message": "as it should"}).to_string();
        watch.handle.note("info", ENDS[0], &data);
        watch.handle.shutdown();
    }
}

#[derive(Deserialize)]
struct Note {
    level: String,
    kind: String,
    #[serde(default)]
    data: serde_json::Map<String, Json>,
}

/// Takes away what is not to be kept, wherever it is.
fn without_private(data: &mut Json) {
    match data {
        Json::Object(map) => {
            map.retain(|name, _| !name.starts_with("private_"));
            map.values_mut().for_each(without_private);
        }
        Json::Array(items) => items.iter_mut().for_each(without_private),
        _ => {}
    }
}

fn note_now(level: &str, kind: &str, data: &Json) {
    with_watch(|watch| watch.handle.note(level, kind, &data.to_string()));
}

/// Something that the editor did.
pub(crate) fn note(text: &str) -> Outcome<()> {
    let note: Note = crate::bridge::read(text)?;
    if !["error", "warn", "info", "debug"].contains(&note.level.as_str()) {
        let text = format!("there is no level {}", note.level);
        return Err(Failure::new(RowlStatus::InvalidArgument, text));
    }
    let mut data = Json::Object(note.data);
    without_private(&mut data);
    note_now(&note.level, &note.kind, &data);
    Ok(())
}

/// What was done since the record with a number, and where it is kept.
pub(crate) fn watched(after: u64) -> String {
    deliver(Duration::from_millis(100));
    let folder = with_watch(|watch| watch.folder.clone()).flatten();
    let (last, records) = latest().after(after);
    json!({"last": last, "records": records, "folder": folder}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests share one watch, so they are one after the other.
    static ALONE: Mutex<()> = Mutex::new(());

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn folder(name: &str) -> Folder {
        let name = format!("rowl-activity-{name}-{}", std::process::id());
        Folder(std::env::temp_dir().join(name))
    }

    /// Other tests are busy meanwhile, so only one kind of record counts.
    fn told(after: u64, kind: &str) -> Vec<Json> {
        let all: Json = serde_json::from_str(&watched(after)).unwrap();
        let all = all["records"].as_array().unwrap().iter();
        all.filter(|one| one["kind"] == kind).cloned().collect()
    }

    fn last() -> u64 {
        let all: Json = serde_json::from_str(&watched(u64::MAX)).unwrap();
        assert_eq!(all["records"], json!([]));
        all["last"].as_u64().unwrap()
    }

    fn text_of(folder: &Path) -> String {
        fs::read_to_string(folder.join("events-000.jsonl")).unwrap()
    }

    #[test]
    fn what_is_done_is_kept() {
        let _alone = lock(&ALONE);
        let own = folder("kept");
        watch(own.0.to_str().unwrap(), "1.2").unwrap();
        let before = last();
        let wanted = json!({"level": "warn", "kind": "test.kept",
            "data": {"text": "a \"b\"\nc", "private_text": "secret",
                "deep": [{"private_name": "secret"}]}});
        note(&wanted.to_string()).unwrap();
        tracing::info!(name: "test.strange", target: "somebody", "nobody wants this");
        tracing::warn!(name: "test.bad", target: "somebody", "but this");
        tracing::debug!(name: "test.ours", "and this");
        let found = told(before, "test.kept");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["level"], "warn");
        assert_eq!(found[0]["build"], "1.2");
        let kept = json!({"text": "a \"b\"\nc", "deep": [{}]});
        assert_eq!(found[0]["data"], kept);
        assert_eq!(told(before, "test.strange"), Vec::<Json>::new());
        assert_eq!(told(before, "test.bad").len(), 1);
        assert_eq!(told(before, "test.ours").len(), 1);
        assert_eq!(told(last(), "test.kept"), Vec::<Json>::new());

        // Whoever comes second has files of their own.
        let (second, ring, _) = ring(&own.0).unwrap();
        assert_eq!(second, own.0.join("2"));
        drop(ring);

        // Without a folder nothing more is written, but it is still told.
        watch("", "1.2").unwrap();
        note(r#"{"level": "info", "kind": "test.memory"}"#).unwrap();
        assert_eq!(told(before, "test.memory").len(), 1);
        assert_eq!(told(before, "test.kept").len(), 1, "the numbers go on");
        let text = text_of(&own.0);
        assert!(text.contains("test.kept") && text.contains("watch.end"));
        assert!(!text.contains("test.memory") && !text.contains("secret"));
        // It ended as it should.
        watch(own.0.to_str().unwrap(), "").unwrap();
        assert_eq!(told(before, "app.crashed"), Vec::<Json>::new());
        watch("", "").unwrap();
    }

    #[test]
    fn a_wrong_note_is_refused() {
        for wrong in [
            "{",
            r#"{"kind": "a"}"#,
            r#"{"level": "loud", "kind": "a"}"#,
            r#"{"level": "info", "kind": "a", "data": []}"#,
        ] {
            assert!(note(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_told() {
        let _alone = lock(&ALONE);
        let own = folder("file");
        fs::write(&own.0, "x").unwrap();
        assert!(matches!(
            watch(own.0.to_str().unwrap(), ""),
            Err(Failure(RowlStatus::File, _))
        ));
        let before = last();
        note(r#"{"level": "info", "kind": "test.still"}"#).unwrap();
        assert_eq!(told(before, "test.still").len(), 1);
        fs::remove_file(&own.0).unwrap();
        watch("", "").unwrap();
    }

    #[test]
    fn a_crash_is_kept_until_there_are_newer_ones() {
        let own = folder("crash");
        fs::create_dir_all(&own.0).unwrap();
        let record = |ts: u64, kind: &str| Recovered {
            seq: ts,
            record: json!({"ts": ts, "kind": kind}).to_string(),
        };
        assert_eq!(keep_crash(&own.0, &[]).unwrap(), None);
        for end in ENDS {
            let old = [record(1, "a"), record(2, end)];
            assert_eq!(keep_crash(&own.0, &old).unwrap(), None);
        }
        fs::write(own.0.join("crash-notes.txt"), "mine").unwrap();
        for ts in 1..=7 {
            let old = [record(0, "watch.end"), record(ts, "a")];
            let name = keep_crash(&own.0, &old).unwrap().unwrap();
            assert_eq!(name, format!("crash-{ts:020}.jsonl"));
            let text = fs::read_to_string(own.0.join(name)).unwrap();
            assert_eq!(text.lines().count(), 2);
        }
        let mut left: Vec<_> = fs::read_dir(&own.0)
            .unwrap()
            .map(|one| one.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left.len(), CRASHES + 1);
        assert_eq!(left[0], format!("crash-{:020}.jsonl", 3));
        assert_eq!(left[CRASHES], "crash-notes.txt");
    }

    #[test]
    fn only_the_latest_stay_in_memory() {
        let mut recent = Recent::default();
        for at in 0..RECENT + 5 {
            recent.write(&at.to_string()).unwrap();
        }
        let (last, all) = recent.after(0);
        assert_eq!(last, RECENT as u64 + 5);
        assert_eq!((all.len(), &all[0]), (RECENT, &json!(5)));
        assert_eq!(recent.after(last - 1).1, [json!(RECENT + 4)]);
        assert_eq!(recent.after(last).1, Vec::<Json>::new());
        assert_eq!(recent.after(last + 9).1, Vec::<Json>::new());
    }

    #[test]
    fn a_panic_tells_where_it_was() {
        let _alone = lock(&ALONE);
        watch("", "").unwrap();
        let before = last();
        let _ = std::panic::catch_unwind(|| panic!("for the test of activity"));
        let found = told(before, "panic");
        let own = found
            .iter()
            .find(|one| one["data"]["message"] == "for the test of activity")
            .unwrap();
        assert_eq!(own["level"], "error");
        let place = own["data"]["place"].as_str().unwrap();
        assert!(place.contains("activity.rs"), "{place}");
        assert!(own["data"]["trace"].as_str().unwrap().len() > 20);
    }
}
