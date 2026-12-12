//! Realtime mixer. The cpal data callback only pops pre-decoded samples and
//! applies per-sample gain ramps: no locks, no allocation on that thread.
//! Commands in, finished voices out, latency probes out: all lock-free rings.

use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// Process-wide monotonic epoch shared by the player (mouse press), the
/// control thread (`apply`) and the realtime mixer.
static TRACE_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Counters shared between the control thread and the audio callback.
pub struct Shared {
    pub epoch: Instant,
    pub underruns: AtomicU64,
    pub xruns: AtomicU64,
    pub frames_rendered: AtomicU64,
    pub last_callback_frames: AtomicU32,
    pub music_queued_frames: AtomicUsize,
    /// Last playback-callback output latency from the cpal callback, ns.
    pub output_latency_ns: AtomicU64,
    /// Trace probe for the latest sfx first sample: voice id, mixer
    /// moment and latency snapshot (realtime thread writes atomics only).
    pub trace_voice_id: AtomicU32,
    pub trace_mixer_ns: AtomicU64,
    pub trace_output_latency_ns: AtomicU64,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            epoch: trace_epoch(),
            underruns: AtomicU64::new(0),
            xruns: AtomicU64::new(0),
            frames_rendered: AtomicU64::new(0),
            last_callback_frames: AtomicU32::new(0),
            music_queued_frames: AtomicUsize::new(0),
            output_latency_ns: AtomicU64::new(0),
            trace_voice_id: AtomicU32::new(0),
            trace_mixer_ns: AtomicU64::new(0),
            trace_output_latency_ns: AtomicU64::new(0),
        }
    }

    pub fn now_ns(&self) -> u64 {
        self.epoch.elapsed().as_nanos() as u64
    }
}

pub fn trace_epoch() -> Instant {
    TRACE_EPOCH.get_or_init(Instant::now).clone()
}

pub fn trace_now_ns() -> u64 {
    trace_epoch().elapsed().as_nanos() as u64
}

/// Linear per-sample gain ramp, so gain changes never click.
#[derive(Clone, Copy)]
pub struct Smooth {
    cur: f32,
    target: f32,
    step: f32,
    left: u32,
}

impl Smooth {
    pub fn new(v: f32) -> Self {
        Self { cur: v, target: v, step: 0.0, left: 0 }
    }

    pub fn go(&mut self, to: f32, secs: f32, sr: f32) {
        let n = (secs * sr) as u32;
        if n == 0 {
            self.cur = to;
            self.target = to;
            self.left = 0;
            return;
        }
        self.target = to;
        self.left = n;
        self.step = (to - self.cur) / n as f32;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.cur = if self.left == 0 { self.target } else { self.cur + self.step };
        }
        self.cur
    }

    pub fn is_done_at_zero(&self) -> bool {
        self.left == 0 && self.cur == 0.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VoiceKind {
    Music,
    Sfx,
}

pub enum Src {
    Stream { cons: rtrb::Consumer<f32>, finished: Arc<AtomicBool> },
    Clip { data: Arc<[f32]>, pos: usize },
}

pub struct Voice {
    pub id: u32,
    pub kind: VoiceKind,
    pub src: Src,
    pub gain: Smooth,
    pub stop_at_zero: bool,
    /// Control-thread timestamp (ns since `Shared::epoch`) taken at the
    /// `apply` call; 0 means no probe for this voice.
    pub start_ns: u64,
    pub probed: bool,
    /// Trace probe (ns since `trace_epoch()`): player mouse-press moment
    /// for this sfx voice; 0 when tracing is off.
    pub trace_press_ns: u64,
}

pub enum Cmd {
    Play(Box<Voice>),
    Fade { id: u32, to: f32, secs: f32, stop: bool },
}

const MAX_VOICES: usize = 64;
/// Latency ring encoding: top bit set means music, rest is elapsed ns.
pub const LATENCY_MUSIC_BIT: u64 = 1 << 63;

pub struct Mixer {
    voices: Vec<Box<Voice>>,
    cmds: rtrb::Consumer<Cmd>,
    trash: rtrb::Producer<Box<Voice>>,
    latency: rtrb::Producer<u64>,
    shared: Arc<Shared>,
    sr: f32,
}

impl Mixer {
    pub fn new(
        cmds: rtrb::Consumer<Cmd>,
        trash: rtrb::Producer<Box<Voice>>,
        latency: rtrb::Producer<u64>,
        shared: Arc<Shared>,
        sr: f32,
    ) -> Self {
        Self {
            voices: Vec::with_capacity(MAX_VOICES),
            cmds,
            trash,
            latency,
            shared,
            sr,
        }
    }

    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        while let Ok(c) = self.cmds.pop() {
            match c {
                Cmd::Play(v) => {
                    if self.voices.len() < self.voices.capacity() {
                        self.voices.push(v);
                    } else {
                        let _ = self.trash.push(v);
                    }
                }
                Cmd::Fade { id, to, secs, stop } => {
                    for v in self.voices.iter_mut().filter(|v| v.id == id) {
                        v.gain.go(to, secs, self.sr);
                        v.stop_at_zero |= stop;
                    }
                }
            }
        }
        let mut starved = false;
        for frame in out.chunks_mut(channels) {
            let (mut l, mut r) = (0f32, 0f32);
            for v in self.voices.iter_mut() {
                let (a, b) = match &mut v.src {
                    Src::Stream { cons, finished } => {
                        self.shared.music_queued_frames.store(cons.slots() / 2, Ordering::Relaxed);
                        if cons.slots() >= 2 {
                            (cons.pop().unwrap(), cons.pop().unwrap())
                        } else {
                            if !finished.load(Ordering::Relaxed) {
                                starved = true;
                            }
                            (0.0, 0.0)
                        }
                    }
                    Src::Clip { data, pos } => {
                        if *pos + 1 < data.len() {
                            let x = (data[*pos], data[*pos + 1]);
                            *pos += 2;
                            x
                        } else {
                            (0.0, 0.0)
                        }
                    }
                };
                if !v.probed && v.start_ns != 0 && (a != 0.0 || b != 0.0) {
                    v.probed = true;
                    let elapsed = self.shared.now_ns().saturating_sub(v.start_ns);
                    let code = elapsed
                        | if v.kind == VoiceKind::Music { LATENCY_MUSIC_BIT } else { 0 };
                    let _ = self.latency.push(code);
                    if v.kind == VoiceKind::Sfx && v.trace_press_ns != 0 {
                        self.shared.trace_voice_id.store(v.id, Ordering::SeqCst);
                        self.shared.trace_output_latency_ns.store(
                            self.shared.output_latency_ns.load(Ordering::SeqCst),
                            Ordering::SeqCst,
                        );
                        self.shared
                            .trace_mixer_ns
                            .store(v.start_ns + elapsed, Ordering::SeqCst);
                    }
                }
                let k = v.gain.next();
                l += a * k;
                r += b * k;
            }
            if channels == 1 {
                frame[0] = (l + r) * 0.5;
            } else {
                frame[0] = l;
                frame[1] = r;
                for x in frame.iter_mut().skip(2) {
                    *x = 0.0;
                }
            }
        }
        if starved {
            self.shared.underruns.fetch_add(1, Ordering::Relaxed);
        }
        if channels > 0 {
            let frames = (out.len() / channels) as u64;
            self.shared.frames_rendered.fetch_add(frames, Ordering::Relaxed);
            self.shared.last_callback_frames.store(frames as u32, Ordering::Relaxed);
        }
        // Finished voices go back to the control thread via the trash ring.
        let mut i = 0;
        while i < self.voices.len() {
            let v = &self.voices[i];
            let done = match &v.src {
                Src::Clip { data, pos } => *pos + 1 >= data.len(),
                Src::Stream { cons, finished } => {
                    finished.load(Ordering::Relaxed) && cons.slots() == 0
                }
            } || (v.stop_at_zero && v.gain.is_done_at_zero());
            if done {
                let v = self.voices.swap_remove(i);
                let _ = self.trash.push(v);
            } else {
                i += 1;
            }
        }
    }
}
