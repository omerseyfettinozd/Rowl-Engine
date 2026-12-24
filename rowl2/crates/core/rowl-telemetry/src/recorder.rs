use std::mem;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rowl_util::Id;

use crate::format::{number, string};
use crate::layer::TelemetryLayer;
use crate::sink::Sink;

const MAX_RECORD: usize = 64 * 1024;
const DEFAULT_QUEUE: usize = 4 << 20;
const MAX_LABEL: usize = 128;

// Records are concatenated; `entries` marks where each one ends.
#[derive(Default)]
struct Batch {
    bytes: Vec<u8>,
    entries: Vec<Entry>,
}

struct Entry {
    end: usize,
    // Non-zero only for a drop report: how many records it stands for.
    drops: u64,
}

impl Batch {
    fn with_capacity(bytes: usize) -> Self {
        // Touch the pages now so that recording does not fault on them later.
        let mut buffer = vec![1u8; bytes];
        buffer.clear();
        Self {
            bytes: buffer,
            entries: Vec::with_capacity(bytes / 128),
        }
    }

    fn push(&mut self, record: &[u8], drops: u64) {
        self.bytes.extend_from_slice(record);
        self.entries.push(Entry {
            end: self.bytes.len(),
            drops,
        });
    }

    fn clear(&mut self) {
        self.bytes.clear();
        self.entries.clear();
    }
}

struct State {
    seq: u64,
    line: Vec<u8>,
    queue: Batch,
    #[cfg(not(target_family = "wasm"))]
    ring: Option<crate::ring::CrashRing>,
    unreported_drops: u64,
    dropped: u64,
    oversize: u64,
    closed: bool,
}

struct SinkState {
    sink: Box<dyn Sink>,
    unflushed: u64,
    holds_drop_report: bool,
    unreported_lost: u64,
    lost: u64,
}

impl SinkState {
    fn fail(&mut self) {
        self.unreported_lost += self.unflushed;
        self.lost += self.unflushed;
        self.unflushed = 0;
        self.holds_drop_report = false;
    }
}

struct Drain {
    batch: Batch,
    next: usize,
    start: usize,
    sinks: Vec<SinkState>,
    unconfirmed_drops: u64,
}

pub(crate) struct Core {
    state: Mutex<State>,
    drain: Mutex<Drain>,
    // Bytes taken from the queue but not yet delivered; they still count against the bound.
    draining: AtomicUsize,
    origin: Vec<u8>,
    queue_bytes: usize,
    max_record: usize,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
fn unix_micros() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_micros() as u64)
}

// The bare wasm target has no clock in std; reading it would panic.
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
fn unix_micros() -> u64 {
    0
}

#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
fn new_session() -> String {
    Id::new_v7().to_string()
}

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
fn new_session() -> String {
    String::new()
}

pub(crate) fn head(out: &mut Vec<u8>) {
    out.extend_from_slice(b"{\"ts\":");
    number(out, unix_micros());
    out.extend_from_slice(b",\"seq\":");
}

pub(crate) fn open_tail(out: &mut Vec<u8>, level: &str, kind: &str) {
    out.extend_from_slice(b",\"level\":\"");
    out.extend(level.bytes().map(|byte| byte.to_ascii_lowercase()));
    out.extend_from_slice(b"\",\"kind\":");
    string(out, kind);
    out.extend_from_slice(b",\"data\":{");
}

fn internal_record(kind: &str, data: &[(&str, u64)]) -> (Vec<u8>, Vec<u8>) {
    let mut start = Vec::new();
    head(&mut start);
    let mut tail = Vec::new();
    open_tail(&mut tail, "warn", kind);
    for (index, (name, value)) in data.iter().enumerate() {
        if index > 0 {
            tail.push(b',');
        }
        string(&mut tail, name);
        tail.push(b':');
        number(&mut tail, value);
    }
    tail.extend_from_slice(b"}}");
    (start, tail)
}

impl Core {
    // Assigns the sequence number and copies the record into the ring; `state.line` keeps it.
    fn seal(&self, state: &mut State, head: &[u8], tail: &[u8]) {
        state.seq += 1;
        state.line.clear();
        state.line.extend_from_slice(head);
        number(&mut state.line, state.seq);
        state.line.extend_from_slice(&self.origin);
        state.line.extend_from_slice(tail);
        #[cfg(not(target_family = "wasm"))]
        if let Some(ring) = state.ring.as_mut() {
            ring.write(state.seq, &state.line);
        }
    }

    pub(crate) fn push(&self, head: &[u8], tail: &[u8], kind: &str) {
        // 20 is the longest sequence number.
        let length = head.len() + 20 + self.origin.len() + tail.len();
        let replacement;
        let (head, tail, oversize) = if length > self.max_record {
            replacement = self.oversize_record(length, kind);
            (replacement.0.as_slice(), replacement.1.as_slice(), true)
        } else {
            (head, tail, false)
        };

        let mut state = lock(&self.state);
        let state = &mut *state;
        state.oversize += u64::from(oversize);
        self.seal(state, head, tail);
        if state.closed {
            state.dropped += 1;
            return;
        }
        let held = state.queue.bytes.len() + self.draining.load(Ordering::Relaxed);
        if held + state.line.len() > self.queue_bytes {
            state.dropped += 1;
            state.unreported_drops += 1;
        } else {
            state.queue.push(&state.line, 0);
        }
    }

    fn oversize_record(&self, length: usize, kind: &str) -> (Vec<u8>, Vec<u8>) {
        let mut start = Vec::new();
        head(&mut start);
        let mut tail = Vec::new();
        open_tail(&mut tail, "warn", "telemetry.oversize");
        tail.extend_from_slice(b"\"bytes\":");
        number(&mut tail, length);
        tail.extend_from_slice(b",\"kind\":");
        let mut cut = kind.len().min(MAX_LABEL);
        while !kind.is_char_boundary(cut) {
            cut -= 1;
        }
        string(&mut tail, &kind[..cut]);
        tail.extend_from_slice(b"}}");
        (start, tail)
    }

    // Moves the queue to the drain side, adding the drop report behind everything it follows.
    fn take_queue(&self, drain: &mut Drain, close: bool) {
        drain.batch.clear();
        drain.next = 0;
        drain.start = 0;
        let mut state = lock(&self.state);
        let state = &mut *state;
        if state.unreported_drops > 0 && !state.closed {
            let drops = mem::take(&mut state.unreported_drops);
            let (head, tail) = internal_record(
                "telemetry.dropped",
                &[("dropped", drops), ("dropped_total", state.dropped)],
            );
            self.seal(state, &head, &tail);
            state.queue.push(&state.line, drops);
        }
        state.closed |= close;
        mem::swap(&mut state.queue, &mut drain.batch);
        self.draining
            .store(drain.batch.bytes.len(), Ordering::Relaxed);
    }

    // Delivers from the current batch until it is empty or `expired` says so.
    fn deliver(&self, drain: &mut Drain, expired: &dyn Fn() -> bool) -> bool {
        while let Some(entry) = drain.batch.entries.get(drain.next) {
            let bytes = &drain.batch.bytes[drain.start..entry.end];
            // Only UTF-8 is ever queued, so this borrows.
            let record = String::from_utf8_lossy(bytes);
            drain.unconfirmed_drops += entry.drops;
            for sink in &mut drain.sinks {
                sink.unflushed += 1;
                sink.holds_drop_report |= entry.drops > 0;
                if sink.sink.write(&record).is_err() {
                    sink.fail();
                }
            }
            self.draining.fetch_sub(bytes.len(), Ordering::Relaxed);
            drain.start = entry.end;
            drain.next += 1;
            if expired() {
                break;
            }
        }
        drain.next >= drain.batch.entries.len()
    }

    fn flush_sinks(&self, drain: &mut Drain) {
        let mut confirmed = false;
        let mut recovered = Vec::new();
        for (index, sink) in drain.sinks.iter_mut().enumerate() {
            let wrote = sink.unflushed > 0;
            if sink.sink.flush().is_err() {
                sink.fail();
                continue;
            }
            confirmed |= sink.holds_drop_report;
            sink.holds_drop_report = false;
            sink.unflushed = 0;
            if wrote && sink.unreported_lost > 0 {
                let lost = mem::take(&mut sink.unreported_lost);
                recovered.push((index as u64, lost, sink.lost));
            }
        }
        let drops = mem::take(&mut drain.unconfirmed_drops);
        let mut state = lock(&self.state);
        let state = &mut *state;
        // No sink has the report, so the count is reported again.
        if !confirmed && !drain.sinks.is_empty() {
            state.unreported_drops += drops;
        }
        for (sink, lost, lost_total) in recovered {
            let (head, tail) = internal_record(
                "telemetry.sink_error",
                &[
                    ("sink", sink),
                    ("lost", lost),
                    ("lost_total", lost_total),
                    ("dropped_total", state.dropped),
                ],
            );
            self.seal(state, &head, &tail);
            if !state.closed {
                state.queue.push(&state.line, 0);
            }
        }
    }

    fn flush(&self, expired: &dyn Fn() -> bool) -> bool {
        let mut drain = lock(&self.drain);
        let drain = &mut *drain;
        let leftover = drain.next < drain.batch.entries.len();
        let mut done = self.deliver(drain, expired);
        if done && !(leftover && expired()) {
            self.take_queue(drain, false);
            done = self.deliver(drain, expired);
        }
        self.flush_sinks(drain);
        let state = lock(&self.state);
        done && state.queue.entries.is_empty() && state.unreported_drops == 0
    }

    fn shutdown(&self) {
        let mut drain = lock(&self.drain);
        let drain = &mut *drain;
        let never = || false;
        self.deliver(drain, &never);
        // The second round carries reports that the first one caused.
        for close in [false, true] {
            self.take_queue(drain, close);
            self.deliver(drain, &never);
            self.flush_sinks(drain);
        }
    }
}

/// Collects the settings and destinations of one telemetry session.
pub struct Builder {
    platform: String,
    build: String,
    session: Option<Id>,
    queue_bytes: usize,
    sinks: Vec<Box<dyn Sink>>,
    #[cfg(not(target_family = "wasm"))]
    ring: Option<crate::ring::CrashRing>,
}

fn label(text: String) -> String {
    text.chars().take(MAX_LABEL).collect()
}

impl Builder {
    /// Starts a session for the given platform and build names.
    pub fn new(platform: impl Into<String>, build: impl Into<String>) -> Self {
        Self {
            platform: label(platform.into()),
            build: label(build.into()),
            session: None,
            queue_bytes: DEFAULT_QUEUE,
            sinks: Vec::new(),
            #[cfg(not(target_family = "wasm"))]
            ring: None,
        }
    }

    /// Uses a given session id instead of a new one.
    pub fn session(mut self, id: Id) -> Self {
        self.session = Some(id);
        self
    }

    /// Bounds the bytes waiting for a flush; the memory for twice this is reserved.
    pub fn queue_bytes(mut self, bytes: usize) -> Self {
        self.queue_bytes = bytes;
        self
    }

    /// Adds a destination for flushed records.
    pub fn sink(mut self, sink: impl Sink + 'static) -> Self {
        self.sinks.push(Box::new(sink));
        self
    }

    /// Also copies every record into a crash ring at record time.
    #[cfg(not(target_family = "wasm"))]
    pub fn ring(mut self, ring: crate::ring::CrashRing) -> Self {
        self.ring = Some(ring);
        self
    }

    /// Returns the layer to install and the handle that drains it.
    pub fn build(self) -> (TelemetryLayer, Handle) {
        let mut origin = b",\"session\":".to_vec();
        match self.session {
            Some(id) => string(&mut origin, &id.to_string()),
            None => string(&mut origin, &new_session()),
        }
        origin.extend_from_slice(b",\"platform\":");
        string(&mut origin, &self.platform);
        origin.extend_from_slice(b",\"build\":");
        string(&mut origin, &self.build);

        #[cfg(not(target_family = "wasm"))]
        let ring_limit = self.ring.as_ref().map(|ring| ring.max_record());
        #[cfg(target_family = "wasm")]
        let ring_limit: Option<usize> = None;
        let max_record = ring_limit.map_or(MAX_RECORD, |limit| limit.min(MAX_RECORD));

        let core = Arc::new(Core {
            state: Mutex::new(State {
                seq: 0,
                line: Vec::with_capacity(1024),
                queue: Batch::with_capacity(self.queue_bytes),
                #[cfg(not(target_family = "wasm"))]
                ring: self.ring,
                unreported_drops: 0,
                dropped: 0,
                oversize: 0,
                closed: false,
            }),
            drain: Mutex::new(Drain {
                batch: Batch::with_capacity(self.queue_bytes),
                next: 0,
                start: 0,
                sinks: self
                    .sinks
                    .into_iter()
                    .map(|sink| SinkState {
                        sink,
                        unflushed: 0,
                        holds_drop_report: false,
                        unreported_lost: 0,
                        lost: 0,
                    })
                    .collect(),
                unconfirmed_drops: 0,
            }),
            draining: AtomicUsize::new(0),
            origin,
            queue_bytes: self.queue_bytes,
            max_record,
        });
        (TelemetryLayer { core: core.clone() }, Handle { core })
    }
}

/// Running totals since the session started.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Stats {
    /// Records created, including telemetry's own reports.
    pub records: u64,
    /// Records that never reached the queue.
    pub dropped: u64,
    /// Records replaced because they were too large.
    pub oversize: u64,
    /// Failed deliveries, summed over all sinks.
    pub sink_lost: u64,
}

/// Drains the session; dropping it shuts the session down.
pub struct Handle {
    core: Arc<Core>,
}

impl Handle {
    /// Delivers on this thread for about `budget`, at least one record; true if nothing is left.
    pub fn flush(&self, budget: Duration) -> bool {
        #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
        {
            let start = std::time::Instant::now();
            self.core.flush(&|| start.elapsed() >= budget)
        }
        #[cfg(all(target_family = "wasm", target_os = "unknown"))]
        {
            let _ = budget;
            self.core.flush(&|| false)
        }
    }

    /// Records something that was not made by `tracing`, such as what the editor tells.
    ///
    /// `level` is one such as `info`, and `data` the JSON of an object in one line.
    pub fn note(&self, level: &str, kind: &str, data: &str) {
        let (mut start, mut tail) = (Vec::new(), Vec::new());
        head(&mut start);
        open_tail(&mut tail, level, kind);
        // The brace of the object is there already.
        let members = data.trim().trim_start_matches('{');
        tail.extend_from_slice(members.as_bytes());
        tail.push(b'}');
        self.core.push(&start, &tail, kind);
    }

    /// Delivers everything and stops queueing; later events only reach the ring.
    pub fn shutdown(&self) {
        self.core.shutdown();
    }

    /// Returns the running totals; waits for a flush in progress.
    pub fn stats(&self) -> Stats {
        let sink_lost = lock(&self.core.drain).sinks.iter().map(|s| s.lost).sum();
        let state = lock(&self.core.state);
        Stats {
            records: state.seq,
            dropped: state.dropped,
            oversize: state.oversize,
            sink_lost,
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.core.shutdown();
    }
}
