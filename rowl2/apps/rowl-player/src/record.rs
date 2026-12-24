use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::{Builder, JoinHandle};
use std::time::Duration;

use rowl_telemetry::{FileLimits, JsonlFileSink, TelemetryLayer};

/// How often the records go to the disk.
const PAUSE: Duration = Duration::from_millis(250);
/// How much work that may be in one go.
const BUDGET: Duration = Duration::from_millis(100);
/// So many players can write down what they do at the same time.
const PLAYERS: u32 = 16;

/// Writes down what happens in the game until it is dropped, in files on this device.
#[derive(Debug)]
pub struct Records {
    end: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
    /// Nobody else writes to the same files as long as it is open.
    _lock: File,
}

impl Records {
    /// Into `folder`, or into one beside it while another player uses that. The layer has to
    /// be given to `tracing`.
    pub fn open(folder: &Path) -> io::Result<(TelemetryLayer, Self)> {
        let (folder, lock) = free(folder)?;
        let platform = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        let build = concat!("rowl-player ", env!("CARGO_PKG_VERSION"));
        let sink = JsonlFileSink::open(folder, FileLimits::default())?;
        let (layer, handle) = rowl_telemetry::Builder::new(platform, build)
            .sink(sink)
            .build();
        let (end, ended) = channel::<()>();
        let work = move || {
            while ended.recv_timeout(PAUSE) == Err(RecvTimeoutError::Timeout) {
                handle.flush(BUDGET);
            }
            handle.shutdown();
        };
        let thread = Builder::new().name("rowl-records".to_owned()).spawn(work)?;
        let records = Self {
            end: Some(end),
            thread: Some(thread),
            _lock: lock,
        };
        Ok((layer, records))
    }
}

impl Drop for Records {
    fn drop(&mut self) {
        self.end = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn free(folder: &Path) -> io::Result<(std::path::PathBuf, File)> {
    // `..` has no name that a number could be added to.
    std::fs::create_dir_all(folder)?;
    let folder = folder.canonicalize()?;
    let name = folder.file_name().unwrap_or_default().to_os_string();
    for number in 1..=PLAYERS {
        let mut own = name.clone();
        if number > 1 {
            own.push(format!("-{number}"));
        }
        let own = folder.with_file_name(own);
        std::fs::create_dir_all(&own)?;
        let mut lock = File::options();
        let lock = lock.write(true).create(true).truncate(false);
        let lock = lock.open(own.join("lock"))?;
        match lock.try_lock() {
            Ok(()) => return Ok((own, lock)),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(error)) => return Err(error),
        }
    }
    Err(io::Error::other("too many players write here"))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tracing_subscriber::layer::SubscriberExt;

    use super::*;

    #[test]
    fn everything_is_written_when_it_ends() {
        let folder = std::env::temp_dir().join(format!("rowl-records-{}", std::process::id()));
        let root = folder.join("player");
        let written = |folder: &str| {
            fs::read_to_string(root.with_file_name(folder).join("events-001.jsonl"))
                .or_else(|_| {
                    fs::read_to_string(root.with_file_name(folder).join("events-000.jsonl"))
                })
                .unwrap()
        };
        let (first, one) = Records::open(&root).unwrap();
        let (second, two) = Records::open(&root).unwrap();
        for (layer, word) in [(first, "apple"), (second, "pear")] {
            let subscriber = tracing_subscriber::registry().with(layer);
            tracing::subscriber::with_default(subscriber, || tracing::info!("{word}"));
        }
        drop((one, two));
        assert!(written("player").contains("apple") && !written("player").contains("pear"));
        assert!(written("player-2").contains("pear"));
        // Its place is free again.
        let (_, again) = Records::open(&root).unwrap();
        assert!(!root.with_file_name("player-3").exists());
        drop(again);
        fs::remove_dir_all(folder).unwrap();
    }
}
