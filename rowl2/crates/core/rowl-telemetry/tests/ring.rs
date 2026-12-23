use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use rowl_telemetry::{Builder, CrashRing, Recovered, RingError, recover};
use serde_json::Value;
use tracing::Dispatch;
use tracing_subscriber::layer::SubscriberExt;

const CHILD_PATH: &str = "ROWL_TELEMETRY_CHILD_PATH";
const CHILD_MODE: &str = "ROWL_TELEMETRY_CHILD_MODE";

fn temp_dir(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "rowl-telemetry-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn emit(path: &Path, bytes: usize, count: u64) {
    let (ring, _) = CrashRing::open(path, bytes).unwrap();
    let (layer, handle) = Builder::new("p", "b").ring(ring).build();
    let dispatch = Dispatch::new(tracing_subscriber::registry().with(layer));
    tracing::dispatcher::with_default(&dispatch, || {
        for n in 0..count {
            tracing::info!(n, pad = "abcdefgh".repeat((n % 13) as usize));
        }
    });
    drop(handle);
}

fn check(records: &[Recovered]) {
    for record in records {
        let value: Value = serde_json::from_str(&record.record).unwrap();
        assert_eq!(value["seq"].as_u64(), Some(record.seq));
        assert_eq!(value["data"]["n"].as_u64(), Some(record.seq - 1));
    }
    for pair in records.windows(2) {
        assert_eq!(pair[0].seq + 1, pair[1].seq);
    }
}

#[test]
fn the_ring_wraps_and_keeps_the_newest_records() {
    let dir = temp_dir("wrap");
    let path = dir.join("ring.bin");
    emit(&path, 16 * 1024, 5000);
    let records = recover(&path).unwrap();
    check(&records);
    assert!(records.len() > 20 && records.len() < 200);
    assert_eq!(records.last().unwrap().seq, 5000);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 16 * 1024);

    let (ring, old) = CrashRing::open(&path, 32 * 1024).unwrap();
    assert_eq!(old, records);
    assert!(recover(&path).unwrap().is_empty());
    drop(ring);
    // A second start that recorded nothing must not erase the copy of the crash.
    drop(CrashRing::open(&path, 32 * 1024).unwrap());
    assert_eq!(recover(&CrashRing::previous_path(&path)).unwrap(), records);
    std::fs::remove_dir_all(dir).unwrap();
}

// Runs only when the parent test starts it with the environment set.
#[test]
#[ignore = "helper process"]
fn child_writer() {
    let Some(path) = std::env::var_os(CHILD_PATH) else {
        return;
    };
    let abort = std::env::var(CHILD_MODE).is_ok_and(|mode| mode == "abort");
    let (ring, _) = CrashRing::open(Path::new(&path), 1 << 16).unwrap();
    let (layer, _handle) = Builder::new("p", "b").ring(ring).build();
    let dispatch = Dispatch::new(tracing_subscriber::registry().with(layer));
    tracing::dispatcher::with_default(&dispatch, || {
        for n in 0u64.. {
            tracing::info!(n, pad = "abcdefgh".repeat((n % 13) as usize));
            if n == 3000 {
                if abort {
                    std::process::abort();
                }
                println!("\nROWL_READY");
            }
        }
    });
}

fn spawn_child(path: &Path, mode: &str) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_writer", "--ignored", "--nocapture"])
        .env(CHILD_PATH, path)
        .env(CHILD_MODE, mode)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn records_survive_a_kill_and_a_live_ring_is_refused() {
    let dir = temp_dir("kill");
    let path = dir.join("ring.bin");
    let mut child = spawn_child(&path, "kill");
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    assert!(lines.any(|line| line.unwrap().contains("ROWL_READY")));
    let second = CrashRing::open(&path, 1 << 16);
    // Child::kill is SIGKILL on Unix; it lands while the child is still writing.
    child.kill().unwrap();
    let status = child.wait().unwrap();
    assert!(!status.success());
    assert!(matches!(second, Err(RingError::Locked)));

    let (_ring, records) = CrashRing::open(&path, 1 << 16).unwrap();
    check(&records);
    assert!(records.len() > 100);
    assert!(records.last().unwrap().seq >= 3001);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn records_survive_an_abort() {
    let dir = temp_dir("abort");
    let path = dir.join("ring.bin");
    let status = spawn_child(&path, "abort").wait().unwrap();
    assert!(!status.success());
    let records = recover(&path).unwrap();
    check(&records);
    assert_eq!(records.last().unwrap().seq, 3001);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_second_opener_in_the_same_process_is_refused() {
    let dir = temp_dir("lock");
    let path = dir.join("ring.bin");
    let first = CrashRing::open(&path, 1 << 16).unwrap();
    assert!(matches!(
        CrashRing::open(&path, 1 << 16),
        Err(RingError::Locked)
    ));
    drop(first);
    assert!(CrashRing::open(&path, 1 << 16).is_ok());
    std::fs::remove_dir_all(dir).unwrap();
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }
}

#[test]
fn damaged_rings_never_yield_a_wrong_record() {
    let dir = temp_dir("corrupt");
    let path = dir.join("ring.bin");
    emit(&path, 16 * 1024, 300);
    let clean = std::fs::read(&path).unwrap();
    let original = recover(&path).unwrap();
    let starts: Vec<usize> = (0..clean.len())
        .filter(|&at| clean[at..].starts_with(&[0xFF, b'R', b'L', 0xFE]))
        .collect();
    let mut random = Random(0x2545_F491_4F6C_DD1D);
    let damaged = dir.join("damaged.bin");
    for round in 0..2000 {
        let mut bytes = clean.clone();
        for _ in 0..=random.below(8) {
            let at = random.below(bytes.len());
            match random.below(5) {
                0 => bytes[at] ^= 1 << random.below(8),
                1 => {
                    let end = (at + random.below(600)).min(bytes.len());
                    bytes[at..end].fill_with(|| random.below(256) as u8);
                }
                // Hit the headers on purpose: lengths, sequence numbers, checksums.
                2 => {
                    let at = starts[random.below(starts.len())] + 4 + random.below(20);
                    if let Some(byte) = bytes.get_mut(at) {
                        *byte = random.below(256) as u8;
                    }
                }
                3 => {
                    let from = random.below(bytes.len());
                    let length = random.below(600).min(bytes.len() - from.max(at));
                    bytes.copy_within(from..from + length, at);
                }
                _ => bytes.truncate(at.max(1)),
            }
        }
        if round % 500 == 0 {
            bytes.fill_with(|| random.below(256) as u8);
        }
        std::fs::write(&damaged, &bytes).unwrap();
        let found = recover(&damaged).unwrap();
        for record in &found {
            assert!(original.contains(record), "round {round}: {record:?}");
        }
        assert!(found.windows(2).all(|pair| pair[0].seq < pair[1].seq));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn damaged_lengths_do_not_hide_intact_records() {
    let dir = temp_dir("lengths");
    let path = dir.join("ring.bin");
    emit(&path, 1 << 16, 200);
    let clean = recover(&path).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    let starts: Vec<usize> = (0..bytes.len())
        .filter(|&at| bytes[at..].starts_with(&[0xFF, b'R', b'L', 0xFE]))
        .collect();
    for &at in &starts[..20] {
        bytes[at + 4..at + 8].copy_from_slice(&30_000u32.to_le_bytes());
    }
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(recover(&path).unwrap(), clean[20..]);
    std::fs::remove_dir_all(dir).unwrap();
}
