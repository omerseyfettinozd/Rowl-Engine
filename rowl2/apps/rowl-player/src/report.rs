//! What is left of a game that stopped by itself: a file that a person can read and pass on.
//!
//! While a game runs, its log goes to a file, and that is removed when the game ends as it should.
//! So whatever stops a game leaves the file behind: a mistake in the engine, a driver of a graphics
//! card, or a system without memory. The next start finds it.

use std::fmt::Display;
use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use rowl_game::Files;
use rowl_platform::file_time;
use tracing_subscriber::fmt::MakeWriter;

/// Of a game that is still running.
const RUNS: &str = "run-";
/// Of one that stopped.
const STOPPED: &str = "stopped-";
const END: &str = ".txt";
/// Nobody sees the program from here on. Phones end those without a word.
const RESTS: &str = "-- in the background --\n";
const SEEN: &str = "-- seen again --\n";
/// Something is wrong, whether anybody sees it or not.
const WRONG: &str = "-- broken --\n";
/// So many reports are kept.
const KEPT: usize = 5;
/// A log gets no larger than this, and then only its beginning and its end are kept.
const LARGEST: u64 = 512 << 10;
/// The time from a new file to its first words, at most.
const BEGINS: std::time::Duration = std::time::Duration::from_secs(10);
const BEGINNING: usize = 16 << 10;
const ENDING: usize = 128 << 10;

struct Log {
    file: File,
    path: PathBuf,
    size: u64,
    /// Is not written, since it may be the name of a person.
    home: Option<String>,
    /// It ends by itself, but not as it should.
    broke: bool,
}

impl Log {
    fn put(&mut self, text: &str) -> io::Result<()> {
        let text = match &self.home {
            Some(home) => text.replace(home.as_str(), "~"),
            None => text.to_owned(),
        };
        if self.size + text.len() as u64 > LARGEST {
            self.shorten()?;
        }
        self.file.write_all(text.as_bytes())?;
        self.size += text.len() as u64;
        Ok(())
    }

    fn shorten(&mut self) -> io::Result<()> {
        let mut all = Vec::new();
        self.file.seek(SeekFrom::Start(0))?;
        let read = self.file.read_to_end(&mut all);
        if read.is_err() {
            self.file.seek(SeekFrom::End(0))?;
        }
        read?;
        let first = all.len().min(BEGINNING);
        let last = all.len().saturating_sub(ENDING).max(first);
        let mut short = all[..first].to_vec();
        short.extend(b"\n...\n");
        if String::from_utf8_lossy(&all[first..last]).contains(WRONG) {
            // Whoever looks for it later has to find it.
            short.extend(WRONG.as_bytes());
        }
        short.extend(&all[last..]);
        // At no time is there less than before.
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&short)?;
        self.file.set_len(short.len() as u64)?;
        self.size = short.len() as u64;
        Ok(())
    }
}

/// What a report begins with.
pub fn about(files: Option<&Files>) -> String {
    let game = files.and_then(|files| files.project().ok());
    let game = game.map_or_else(
        || "a game that cannot be read".to_owned(),
        |game| format!("{} {} ({})", game.name, game.version, game.id),
    );
    format!(
        "{game}\nRowl {}, {} {}\n{}\n\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        file_time()
    )
}

/// Keeps the log of this run. Give it to a layer of `tracing` as its writer.
#[derive(Clone)]
pub struct Report(Arc<Mutex<Option<Log>>>);

impl std::fmt::Debug for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Report").finish_non_exhaustive()
    }
}

/// All with this beginning, the oldest first.
fn all(folder: &Path, begins: &str) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<_> = entries
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with(begins) && name.ends_with(END)
        })
        .map(|entry| entry.path())
        .collect();
    all.sort();
    all
}

/// Whether nobody writes to it any more.
fn is_left(path: &Path) -> io::Result<bool> {
    let file = File::options().read(true).write(true).open(path)?;
    let about = file.metadata()?;
    if about.len() == 0 && about.modified()?.elapsed().is_ok_and(|age| age < BEGINS) {
        // Somebody is about to lock it.
        return Ok(false);
    }
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Whether the system may have ended it as it does with all programs that nobody sees. Something
/// may still have been told after that began.
fn rested(log: &str) -> bool {
    let [rests, seen] = [RESTS, SEEN].map(|mark| log.rfind(mark));
    rests > seen && !log.contains(WRONG)
}

/// Where the report of a run goes when that has stopped.
fn stopped(run: &Path) -> PathBuf {
    let name = run.file_name().unwrap_or_default().to_string_lossy();
    let time = name.strip_prefix(RUNS).unwrap_or(&name);
    run.with_file_name(format!("{STOPPED}{time}"))
}

impl Report {
    /// Begins one in `folder`, with `about` at its top, and finds what an earlier run left there.
    pub fn open(folder: &Path, about: &str) -> io::Result<(Self, Option<PathBuf>)> {
        fs::create_dir_all(folder)?;
        let mut left = Vec::new();
        for run in all(folder, RUNS) {
            // Another game that starts now may have been faster, and one file that cannot be read
            // is no reason to do without a report.
            let Ok(true) = is_left(&run) else {
                continue;
            };
            let Ok(log) = fs::read(&run) else {
                continue;
            };
            if rested(&String::from_utf8_lossy(&log)) {
                let _ = fs::remove_file(&run);
            } else {
                left.push(run);
            }
        }
        // New ones take the place of old ones, whatever their names are.
        let old = all(folder, STOPPED);
        let many = (old.len() + left.len()).saturating_sub(KEPT);
        for old in old.iter().take(many) {
            let _ = fs::remove_file(old);
        }
        let mut last = None;
        for run in left {
            let report = stopped(&run);
            if fs::rename(&run, &report).is_ok() {
                last = Some(report);
            }
        }
        let time = file_time();
        let mut options = File::options();
        let options = options.read(true).write(true).create_new(true);
        // Another one may have begun in the same second.
        let names = (1..100).map(|number| folder.join(format!("{RUNS}{time} {number}{END}")));
        let names = names.filter(|path| !stopped(path).exists());
        let mut names = names.map(|path| (options.open(&path), path));
        let (file, path) = names.find(|(file, _)| file.is_ok()).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "nothing can be written there",
            )
        })?;
        let file = file?;
        file.try_lock().map_err(io::Error::from)?;
        let home = std::env::home_dir().and_then(|home| home.into_os_string().into_string().ok());
        let mut log = Log {
            file,
            path,
            size: 0,
            home: home.filter(|home| home.len() > 1),
            broke: false,
        };
        log.put(about)?;
        Ok((Self(Arc::new(Mutex::new(Some(log)))), last))
    }

    /// Writes down when the program breaks, before anything else is told.
    pub fn listen(&self) {
        let before = std::panic::take_hook();
        let own = self.clone();
        std::panic::set_hook(Box::new(move |broken| {
            let trace = std::backtrace::Backtrace::force_capture();
            // This may be in the middle of writing to the very same file.
            if let Ok(mut log) = own.0.try_lock()
                && let Some(log) = log.as_mut()
            {
                let _ = log.put(&format!("{WRONG}{broken}\n{trace}\n"));
            }
            before(broken);
        }));
    }

    fn put(&self, text: &str) {
        // Somebody who broke while writing has left the file as good as any other.
        let mut log = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(log) = log.as_mut() {
            // There is nobody to tell when even this cannot be written.
            let _ = log.put(text);
        }
    }

    /// As much of one as other programs take, with its beginning and its end.
    pub fn read(report: &Path) -> io::Result<String> {
        const PART: usize = 30_000;
        let text = String::from_utf8_lossy(&fs::read(report)?).into_owned();
        let count = text.chars().count();
        if count <= 2 * PART {
            return Ok(text);
        }
        let first: String = text.chars().take(PART).collect();
        let last: String = text.chars().skip(count - PART).collect();
        Ok(format!("{first}\n...\n{last}"))
    }

    /// Nobody can see the game any more, or somebody can again.
    pub fn rest(&self, on: bool) {
        self.put(if on { RESTS } else { SEEN });
    }

    /// The game cannot go on, and is about to end.
    pub fn broke(&self, why: &str) {
        self.put(&format!("{WRONG}{why}\n"));
        let mut log = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(log) = log.as_mut() {
            log.broke = true;
        }
    }

    /// The game ended. Nothing is left of the report if that was as it should be.
    pub fn done(&self) {
        let log = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(log) = log
            && !log.broke
        {
            drop(log.file);
            let _ = fs::remove_file(log.path);
        }
    }

    /// The game ended because of this. Tells where that is written.
    pub fn failed(&self, why: &dyn Display) -> Option<PathBuf> {
        self.put(&format!("{why}\n"));
        let mut log = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Log { file, path, .. } = log.take()?;
        drop(file);
        let report = stopped(&path);
        fs::rename(&path, &report).ok()?;
        Some(report)
    }
}

/// One event of the log.
#[derive(Debug)]
pub struct Entry(Report);

impl Write for Entry {
    fn write(&mut self, text: &[u8]) -> io::Result<usize> {
        self.0.put(&String::from_utf8_lossy(text));
        Ok(text.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Report {
    type Writer = Entry;

    fn make_writer(&'a self) -> Entry {
        Entry(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use tracing_subscriber::layer::SubscriberExt;

    use super::*;

    struct Desk(PathBuf);

    impl Desk {
        fn new(name: &str) -> Self {
            let name = format!("rowl-report-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            Self(folder)
        }

        fn open(&self) -> (Report, Option<String>) {
            let (report, last) = Report::open(&self.0, "Lantern 1.0\n").unwrap();
            (report, last.map(|last| fs::read_to_string(last).unwrap()))
        }

        fn count(&self) -> [usize; 2] {
            [RUNS, STOPPED].map(|kind| all(&self.0, kind).len())
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_a_game_that_stopped_leaves_a_report() {
        let desk = Desk::new("left");
        let (first, last) = desk.open();
        assert_eq!(last, None);
        first.done();
        first.put("too late");
        assert_eq!(desk.count(), [0, 0]);

        // The process is gone without a word: the file is closed, and nothing else happens.
        let (second, last) = desk.open();
        assert_eq!(last, None);
        let layer = tracing_subscriber::fmt::layer().with_ansi(false);
        let layer = layer.with_writer(second.clone());
        let log = tracing_subscriber::registry().with(layer);
        tracing::subscriber::with_default(log, || tracing::warn!("the lamp is out"));
        // Another one that still runs is no report.
        let (other, last) = desk.open();
        assert_eq!((last, desk.count()), (None, [2, 0]));
        drop(second);
        let (third, last) = desk.open();
        let last = last.unwrap();
        assert!(last.starts_with("Lantern 1.0\n") && last.contains("the lamp is out"));
        assert_eq!(desk.count(), [2, 1]);
        other.done();
        third.done();
        // It is told only once, and stays.
        let (fourth, last) = desk.open();
        assert_eq!(last, None);
        fourth.done();
        assert_eq!(desk.count(), [0, 1]);
    }

    #[test]
    fn a_phone_may_end_what_nobody_sees() {
        let desk = Desk::new("rests");
        let (first, _) = desk.open();
        first.rest(true);
        first.put("the speakers are quiet\n");
        drop(first);
        let (second, last) = desk.open();
        assert_eq!((last, desk.count()), (None, [1, 0]));
        second.rest(true);
        second.rest(false);
        drop(second);
        let (third, last) = desk.open();
        assert!(last.is_some());
        third.rest(true);
        third.put(WRONG);
        drop(third);
        assert!(desk.open().1.is_some());
    }

    #[test]
    fn a_game_that_could_not_go_on_leaves_a_report_though_it_ended() {
        let desk = Desk::new("broke");
        let (report, _) = desk.open();
        report.broke("nothing can be drawn");
        report.rest(true);
        report.done();
        assert!(desk.open().1.unwrap().contains("nothing can be drawn\n"));
    }

    #[test]
    fn why_it_failed_is_the_last_word() {
        let desk = Desk::new("failed");
        let (report, _) = desk.open();
        let home = std::env::home_dir().unwrap();
        let file = report.failed(&home.join("lamp.png").display()).unwrap();
        let text = fs::read_to_string(file).unwrap();
        // The name of the player is nobody's business.
        let end = format!("~{}lamp.png\n", std::path::MAIN_SEPARATOR);
        assert!(text.ends_with(&end), "{text}");
        assert_eq!((report.failed(&"again"), desk.count()), (None, [0, 1]));
        assert_eq!(desk.open().1, None);
    }

    #[test]
    fn there_are_never_many_or_large_ones() {
        let desk = Desk::new("many");
        for number in 0..KEPT + 2 {
            let (report, _) = desk.open();
            report.failed(&number);
        }
        let (report, _) = desk.open();
        assert_eq!(desk.count(), [1, KEPT]);
        for number in 0..80_000 {
            report.put(&format!("line {number}\n"));
        }
        drop(report);
        let (_, last) = Report::open(&desk.0, "").unwrap();
        let last = last.unwrap();
        let short = Report::read(&last).unwrap();
        assert_eq!(short.len(), 60_000 + "\n...\n".len());
        let last = fs::read_to_string(last).unwrap();
        assert!(short.starts_with("Lantern 1.0\n") && short.ends_with("line 79999\n"));
        assert!(last.len() as u64 <= LARGEST, "{}", last.len());
        assert!(last.starts_with("Lantern 1.0\nline 0\n"));
        assert!(last.contains("\n...\n") && last.ends_with("\nline 79999\n"));
    }
}
