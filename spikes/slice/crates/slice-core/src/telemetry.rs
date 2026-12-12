//! Minimal JSONL telemetry sink (telemetri.md §8 shape, spike scale).
//!
//! One buffered writer; every event returns the time spent formatting + buffering
//! it, so callers and the bot can measure the per-event cost directly.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub struct Telemetry {
    writer: Option<BufWriter<File>>,
    path: Option<PathBuf>,
    seq: u64,
}

impl Telemetry {
    pub fn new(dir: Option<&Path>) -> Result<Self, String> {
        match dir {
            Some(d) => {
                std::fs::create_dir_all(d).map_err(|e| format!("telemetri dizini {}: {e}", d.display()))?;
                let path = d.join("events.jsonl");
                let file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .map_err(|e| format!("telemetri dosyası {}: {e}", path.display()))?;
                Ok(Self { writer: Some(BufWriter::with_capacity(64 * 1024, file)), path: Some(path), seq: 0 })
            }
            None => Ok(Self { writer: None, path: None, seq: 0 }),
        }
    }

    pub fn disabled() -> Self {
        Self { writer: None, path: None, seq: 0 }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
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
        if let Some(w) = &mut self.writer {
            let _ = w.write_all(&line);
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
