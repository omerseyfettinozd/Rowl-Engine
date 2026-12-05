//! tracing → OpenTelemetry-model JSONL (docs/design/telemetri.md §8).
//!
//! Every record is formatted once on the calling thread and copied into:
//! 1. an mmap'd ring file — survives panic, abort and segfault without any handler, because the
//!    kernel keeps the dirty pages of a shared file mapping after the process dies;
//! 2. a pending buffer that a writer thread flushes to size-rotated JSONL files.
//!
//! Record kinds: `resource` (once), `span` (on close, with duration and parent), `event`.

use memmap2::MmapMut;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;

const MAGIC: u32 = 0x314C_5752; // "RWL1"
const HEADER: usize = 64;
const SEQ_DIGITS: usize = 20;

/// Spike-only cost probe: 0 = full, 1 = format + lock only, 2 = skip the ring and pending copies.
pub static PROBE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

struct State {
    map: MmapMut,
    cap: usize,
    write_pos: u64,
    seq: u64,
    pending: Vec<u8>,
    dropped: u64,
}

pub struct Shared {
    state: Mutex<State>,
    stop: AtomicBool,
    pub written_bytes: AtomicU64,
}

pub struct Config {
    pub dir: PathBuf,
    pub ring_bytes: usize,
    pub file_max_bytes: u64,
    pub files_kept: usize,
    pub flush_every: Duration,
    pub pending_max: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            dir: PathBuf::from("telemetry"),
            ring_bytes: 4 << 20,
            file_max_bytes: 50 << 20,
            files_kept: 4,
            flush_every: Duration::from_millis(20),
            pending_max: 64 << 20,
        }
    }
}

pub struct JsonlLayer {
    shared: Arc<Shared>,
    session: u64,
    span_counter: AtomicU64,
}

pub struct Guard {
    shared: Arc<Shared>,
    writer: Option<std::thread::JoinHandle<()>>,
}

impl Guard {
    pub fn dropped(&self) -> u64 {
        self.shared.state.lock().unwrap().dropped
    }
    pub fn seq(&self) -> u64 {
        self.shared.state.lock().unwrap().seq
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(w) = self.writer.take() {
            let _ = w.join();
        }
    }
}

fn now_ns() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
}

/// Appends `s` JSON-escaped (no quotes). Copies clean runs in one go.
fn json_escape(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let esc: &[u8] = match b {
            b'"' => b"\\\"",
            b'\\' => b"\\\\",
            b'\n' => b"\\n",
            b'\r' => b"\\r",
            b'\t' => b"\\t",
            0..=0x1f => b"",
            _ => continue,
        };
        out.extend_from_slice(&bytes[start..i]);
        if esc.is_empty() {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.extend_from_slice(&[b'\\', b'u', b'0', b'0', HEX[(b >> 4) as usize], HEX[(b & 15) as usize]]);
        } else {
            out.extend_from_slice(esc);
        }
        start = i + 1;
    }
    out.extend_from_slice(&bytes[start..]);
}

fn json_str(out: &mut Vec<u8>, s: &str) {
    out.push(b'"');
    json_escape(out, s);
    out.push(b'"');
}

fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(itoa::Buffer::new().format(v).as_bytes());
}

fn put_hex16(out: &mut Vec<u8>, v: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut b = [0u8; 16];
    for (i, c) in b.iter_mut().enumerate() {
        *c = HEX[((v >> ((15 - i) * 4)) & 15) as usize];
    }
    out.extend_from_slice(&b);
}

struct Buf<'a>(&'a mut Vec<u8>);
impl std::fmt::Write for Buf<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

/// fmt::Write that JSON-escapes as it goes (Debug values without a temporary String).
struct EscBuf<'a>(&'a mut Vec<u8>);
impl std::fmt::Write for EscBuf<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        json_escape(self.0, s);
        Ok(())
    }
}

/// Writes `"name":value` pairs (comma-prefixed) into the buffer.
struct Fields<'a>(&'a mut Vec<u8>);
impl Fields<'_> {
    fn key(&mut self, f: &Field) {
        if !matches!(self.0.last(), None | Some(b'{')) {
            self.0.push(b',');
        }
        json_str(self.0, f.name());
        self.0.push(b':');
    }
}
impl Visit for Fields<'_> {
    fn record_debug(&mut self, f: &Field, v: &dyn std::fmt::Debug) {
        self.key(f);
        self.0.push(b'"');
        let _ = write!(EscBuf(self.0), "{v:?}");
        self.0.push(b'"');
    }
    fn record_str(&mut self, f: &Field, v: &str) {
        self.key(f);
        json_str(self.0, v);
    }
    fn record_i64(&mut self, f: &Field, v: i64) {
        self.key(f);
        self.0.extend_from_slice(itoa::Buffer::new().format(v).as_bytes());
    }
    fn record_u64(&mut self, f: &Field, v: u64) {
        self.key(f);
        put_u64(self.0, v);
    }
    fn record_f64(&mut self, f: &Field, v: f64) {
        self.key(f);
        if v.is_finite() {
            self.0.extend_from_slice(ryu::Buffer::new().format_finite(v).as_bytes());
        } else {
            self.0.extend_from_slice(b"null");
        }
    }
    fn record_bool(&mut self, f: &Field, v: bool) {
        self.key(f);
        self.0.extend_from_slice(if v { b"true" } else { b"false" });
    }
}

struct SpanData {
    start: Instant,
    start_ns: u64,
    trace_id: u64,
    span_id: u64,
    parent: u64,
    attrs: Vec<u8>,
}

thread_local! {
    static SCRATCH: RefCell<Vec<u8>> = RefCell::new(Vec::with_capacity(512));
}

impl Shared {
    /// `rec` must start with `{"seq":` followed by SEQ_DIGITS placeholder digits and end with `}\n`.
    fn push(&self, rec: &mut [u8]) {
        let mut st = self.state.lock().unwrap();
        st.seq += 1;
        let seq = st.seq;
        let mut n = seq;
        for i in (0..SEQ_DIGITS).rev() {
            // Right-aligned, space-padded: leading whitespace keeps the line valid JSON.
            rec[7 + i] = if n == 0 && i != SEQ_DIGITS - 1 { b' ' } else { b'0' + (n % 10) as u8 };
            n /= 10;
        }
        if PROBE.load(Ordering::Relaxed) == 1 {
            return;
        }
        let cap = st.cap;
        let need = 8 + rec.len();
        let mut p = (st.write_pos % cap as u64) as usize;
        if p + need > cap {
            // Wrap: mark the rest of this lap as empty.
            if p + 4 <= cap {
                st.map[HEADER + p..HEADER + p + 4].copy_from_slice(&0u32.to_le_bytes());
            }
            st.write_pos += (cap - p) as u64;
            p = 0;
        }
        let base = HEADER + p;
        if PROBE.load(Ordering::Relaxed) == 2 {
            st.write_pos += need as u64;
            return;
        }
        st.map[base..base + 4].copy_from_slice(&MAGIC.to_le_bytes());
        st.map[base + 4..base + 8].copy_from_slice(&(rec.len() as u32).to_le_bytes());
        st.map[base + 8..base + 8 + rec.len()].copy_from_slice(rec);
        st.write_pos += need as u64;
        let wp = st.write_pos;
        st.map[8..16].copy_from_slice(&wp.to_le_bytes());
        if st.pending.len() + rec.len() <= 64 << 20 {
            st.pending.extend_from_slice(rec);
        } else {
            st.dropped += 1;
        }
    }
}

fn begin(out: &mut Vec<u8>, kind: &str) {
    out.clear();
    out.extend_from_slice(b"{\"seq\":");
    out.extend_from_slice(&[b'0'; SEQ_DIGITS]);
    out.extend_from_slice(b",\"kind\":\"");
    out.extend_from_slice(kind.as_bytes());
    out.push(b'"');
}

impl JsonlLayer {
    pub fn install(cfg: Config, service: &str, platform: &str, build: &str) -> std::io::Result<(JsonlLayer, Guard)> {
        std::fs::create_dir_all(&cfg.dir)?;
        let ring_path = cfg.dir.join("ring.bin");
        let f = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&ring_path)?;
        f.set_len((HEADER + cfg.ring_bytes) as u64)?;
        // SAFETY: the file is private to this process (truncated on open) and outlives the map.
        let mut map = unsafe { MmapMut::map_mut(&f)? };
        map[0..4].copy_from_slice(&MAGIC.to_le_bytes());
        map[16..24].copy_from_slice(&(cfg.ring_bytes as u64).to_le_bytes());
        let shared = Arc::new(Shared {
            state: Mutex::new(State { map, cap: cfg.ring_bytes, write_pos: 0, seq: 0, pending: Vec::new(), dropped: 0 }),
            stop: AtomicBool::new(false),
            written_bytes: AtomicU64::new(0),
        });
        let session = now_ns() ^ (std::process::id() as u64) << 32;
        let mut r = Vec::new();
        begin(&mut r, "resource");
        let _ = write!(
            Buf(&mut r),
            ",\"ts\":{},\"service.name\":\"{service}\",\"session\":\"{session:016x}\",\"platform\":\"{platform}\",\"build\":\"{build}\",\"pid\":{}}}\n",
            now_ns(),
            std::process::id()
        );
        shared.push(&mut r);
        let w = shared.clone();
        let writer = std::thread::Builder::new().name("telemetry-writer".into()).spawn(move || writer_loop(w, cfg))?;
        Ok((JsonlLayer { shared: shared.clone(), session, span_counter: AtomicU64::new(1) }, Guard { shared, writer: Some(writer) }))
    }
}

fn writer_loop(shared: Arc<Shared>, cfg: Config) {
    let mut idx = 0usize;
    let open = |i: usize| -> File {
        let p = cfg.dir.join(format!("events-{i:03}.jsonl"));
        File::create(p).expect("telemetri dosyası")
    };
    let mut file = open(idx);
    let mut size = 0u64;
    let mut local = Vec::new();
    loop {
        let stop = shared.stop.load(Ordering::Acquire);
        {
            let mut st = shared.state.lock().unwrap();
            std::mem::swap(&mut st.pending, &mut local);
        }
        if !local.is_empty() {
            let _ = file.write_all(&local);
            size += local.len() as u64;
            shared.written_bytes.fetch_add(local.len() as u64, Ordering::Relaxed);
            local.clear();
            if size >= cfg.file_max_bytes {
                idx += 1;
                if idx >= cfg.files_kept {
                    let _ = std::fs::remove_file(cfg.dir.join(format!("events-{:03}.jsonl", idx - cfg.files_kept)));
                }
                file = open(idx);
                size = 0;
            }
        }
        if stop {
            let _ = file.flush();
            return;
        }
        std::thread::sleep(cfg.flush_every);
    }
}

impl<S> Layer<S> for JsonlLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let span = ctx.span(id).expect("span");
        let (trace_id, parent) = match span.parent() {
            Some(p) => p.extensions().get::<SpanData>().map_or((0, 0), |d| (d.trace_id, d.span_id)),
            None => (self.session ^ self.span_counter.fetch_add(1, Ordering::Relaxed).rotate_left(17), 0),
        };
        let mut a = Vec::new();
        attrs.record(&mut Fields(&mut a));
        span.extensions_mut().insert(SpanData {
            start: Instant::now(),
            start_ns: now_ns(),
            trace_id,
            span_id: self.span_counter.fetch_add(1, Ordering::Relaxed),
            parent,
            attrs: a,
        });
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        if let Some(span) = ctx.span(id) {
            if let Some(d) = span.extensions_mut().get_mut::<SpanData>() {
                values.record(&mut Fields(&mut d.attrs));
            }
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        match PROBE.load(Ordering::Relaxed) {
            3 => return,
            4 => {
                std::hint::black_box(now_ns());
                return;
            }
            _ => {}
        }
        SCRATCH.with(|b| {
            let mut out = b.borrow_mut();
            begin(&mut out, "event");
            let meta = event.metadata();
            let (trace, span) = ctx
                .event_span(event)
                .and_then(|s| s.extensions().get::<SpanData>().map(|d| (d.trace_id, d.span_id)))
                .unwrap_or((0, 0));
            if PROBE.load(Ordering::Relaxed) == 5 {
                return;
            }
            out.extend_from_slice(b",\"ts\":");
            put_u64(&mut out, now_ns());
            out.extend_from_slice(b",\"level\":\"");
            out.extend_from_slice(meta.level().as_str().as_bytes());
            out.extend_from_slice(b"\",\"name\":");
            if PROBE.load(Ordering::Relaxed) == 6 {
                return;
            }
            json_str(&mut out, meta.name());
            out.extend_from_slice(b",\"target\":");
            json_str(&mut out, meta.target());
            if span != 0 {
                out.extend_from_slice(b",\"trace_id\":\"");
                put_hex16(&mut out, trace);
                out.extend_from_slice(b"\",\"span_id\":\"");
                put_hex16(&mut out, span);
                out.push(b'"');
            }
            out.extend_from_slice(b",\"attrs\":{");
            if PROBE.load(Ordering::Relaxed) == 8 {
                return;
            }
            event.record(&mut Fields(&mut out));
            out.extend_from_slice(b"}}\n");
            if PROBE.load(Ordering::Relaxed) == 7 {
                return;
            }
            self.shared.push(&mut out);
        });
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(&id) else { return };
        let ext = span.extensions();
        let Some(d) = ext.get::<SpanData>() else { return };
        let dur = d.start.elapsed().as_nanos() as u64;
        SCRATCH.with(|b| {
            let mut out = b.borrow_mut();
            begin(&mut out, "span");
            let _ = write!(
                Buf(&mut out),
                ",\"ts\":{},\"dur_ns\":{dur},\"name\":\"{}\",\"trace_id\":\"{:016x}\",\"span_id\":\"{:016x}\",\"parent_span_id\":\"{:016x}\",\"attrs\":{{",
                d.start_ns,
                span.name(),
                d.trace_id,
                d.span_id,
                d.parent
            );
            out.extend_from_slice(&d.attrs);
            out.extend_from_slice(b"}}\n");
            self.shared.push(&mut out);
        });
    }
}

/// Reads every intact record left in a ring file (after a crash), sorted by `seq`.
pub fn recover(ring: &Path) -> std::io::Result<Vec<(u64, String)>> {
    let data = std::fs::read(ring)?;
    let cap = u64::from_le_bytes(data[16..24].try_into().unwrap()) as usize;
    let body = &data[HEADER..HEADER + cap];
    let mut out = Vec::new();
    let mut i = 0;
    while i + 8 <= cap {
        if u32::from_le_bytes(body[i..i + 4].try_into().unwrap()) != MAGIC {
            i += 1;
            continue;
        }
        let len = u32::from_le_bytes(body[i + 4..i + 8].try_into().unwrap()) as usize;
        if len < 30 || i + 8 + len > cap {
            i += 1;
            continue;
        }
        let rec = &body[i + 8..i + 8 + len];
        if rec.starts_with(b"{\"seq\":") && rec.ends_with(b"}\n") {
            if let Ok(s) = std::str::from_utf8(rec) {
                if let Ok(seq) = s[7..7 + SEQ_DIGITS].trim_start().parse::<u64>() {
                    out.push((seq, s.trim_end().to_string()));
                    i += 8 + len;
                    continue;
                }
            }
        }
        i += 1;
    }
    out.sort_by_key(|r| r.0);
    out.dedup_by_key(|r| r.0);
    Ok(out)
}
