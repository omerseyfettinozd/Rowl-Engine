//! Minimal JSONL telemetry sink (telemetri.md §8 shape, spike scale).
//!
//! One buffered writer; every event returns the time spent formatting + buffering
//! it, so callers and the bot can measure the per-event cost directly.
//! `events.jsonl` rotates to `events.jsonl.1` (replacing the previous
//! backup) at [`MAX_BYTES`], so the file does not grow without bound across
//! sessions (telemetri.md §5: default 50 MB, old files are deleted).

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
// std Instant/SystemTime::now() panics on wasm32-unknown-unknown (see
// web-time); on wasm the web-time replacements are used instead.
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Instant, SystemTime, UNIX_EPOCH};
#[cfg(target_arch = "wasm32")]
use web_time::{Instant, SystemTime, UNIX_EPOCH};

/// Rotation threshold for `events.jsonl` (telemetri.md §5 default).
pub const MAX_BYTES: u64 = 50 * 1024 * 1024;

pub struct Telemetry {
    writer: Option<BufWriter<File>>,
    path: Option<PathBuf>,
    seq: u64,
    bytes: u64,
    max_bytes: u64,
}

fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".1");
    PathBuf::from(s)
}

/// Move `path` to `path.1`, replacing any previous backup.
fn rotate_file(path: &Path) -> std::io::Result<()> {
    let backup = backup_path(path);
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(path, &backup)
}

impl Telemetry {
    pub fn new(dir: Option<&Path>) -> Result<Self, String> {
        #[cfg(target_arch = "wasm32")]
        {
            // No filesystem on the web: telemetry goes to the console
            // (see `event` below), never to a file.
            let _ = dir;
            return Ok(Self::disabled());
        }
        match dir {
            Some(d) => {
                std::fs::create_dir_all(d).map_err(|e| format!("telemetri dizini {}: {e}", d.display()))?;
                let path = d.join("events.jsonl");
                // A previous session may have left an oversized file: rotate
                // it away before appending again.
                let existing = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if existing >= MAX_BYTES {
                    let _ = rotate_file(&path);
                }
                let file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .map_err(|e| format!("telemetri dosyası {}: {e}", path.display()))?;
                let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                Ok(Self {
                    writer: Some(BufWriter::with_capacity(64 * 1024, file)),
                    path: Some(path),
                    seq: 0,
                    bytes,
                    max_bytes: MAX_BYTES,
                })
            }
            None => Ok(Self::disabled()),
        }
    }

    pub fn disabled() -> Self {
        Self { writer: None, path: None, seq: 0, bytes: 0, max_bytes: MAX_BYTES }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn reopen(&mut self, path: &Path) {
        self.writer = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
            .map(|f| BufWriter::with_capacity(64 * 1024, f));
        if self.writer.is_some() {
            self.bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        }
    }

    fn rotate(&mut self) {
        let Some(path) = self.path.clone() else { return };
        if let Some(mut w) = self.writer.take() {
            let _ = w.flush();
            drop(w);
        }
        if rotate_file(&path).is_err() {
            // Rotation failed (e.g. a disk error): keep appending to the same
            // file and stop retrying rotation on every event.
            self.max_bytes = u64::MAX;
            self.reopen(&path);
            return;
        }
        self.reopen(&path);
    }

    /// Writes one JSONL record: {"ts_us":…, "seq":…, "name":…, "fields":{…}}.
    /// Returns the measured cost of formatting and buffering this event.
    pub fn event(&mut self, name: &str, fields: serde_json::Value) -> Duration {
        let t0 = Instant::now();
        self.seq += 1;
        let seq = self.seq;
        let mut line: Vec<u8> = Vec::with_capacity(256);
        line.extend_from_slice(br#"{"ts_us":"#);
        push_u64(&mut line, now_us());
        line.extend_from_slice(br#","seq":"#);
        push_u64(&mut line, seq);
        line.extend_from_slice(br#","name":"#);
        let _ = serde_json::to_writer(&mut line, &name);
        line.extend_from_slice(br#","fields":"#);
        let _ = serde_json::to_writer(&mut line, &fields);
        line.extend_from_slice(b"}\n");
        #[cfg(target_arch = "wasm32")]
        web_sys::console::log_1(&wasm_bindgen::JsValue::from_str(&String::from_utf8_lossy(&line)));
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(w) = &mut self.writer {
            let _ = w.write_all(&line);
            self.bytes += line.len() as u64;
        }
        if self.bytes >= self.max_bytes {
            self.rotate();
        }
        t0.elapsed()
    }

    pub fn flush(&mut self) {
        if let Some(w) = &mut self.writer {
            let _ = w.flush();
        }
    }
}

fn push_u64(out: &mut Vec<u8>, mut v: u64) {
    if v == 0 {
        out.push(b'0');
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 20;
    while v > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    out.extend_from_slice(&buf[i..]);
}

pub fn now_us() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_micros() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_at_limit_and_keeps_backup() {
        let dir = std::env::temp_dir().join(format!("rowl-telemetry-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut t = Telemetry::new(Some(&dir)).expect("telemetry");
        t.max_bytes = 512;
        for _ in 0..40 {
            t.event("probe", serde_json::json!({"v": 1}));
        }
        t.flush();
        let main = dir.join("events.jsonl");
        let backup = backup_path(&main);
        assert!(backup.exists(), "yedek dosya oluşmalı");
        assert!(std::fs::metadata(&backup).expect("backup meta").len() >= 512);
        assert!(std::fs::metadata(&main).expect("main meta").len() < 512 + 4096);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
