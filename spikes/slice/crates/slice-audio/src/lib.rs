//! Dikey dilim ses (M2): cpal 0.18.2 + tiny own mixer + lewton Vorbis.
//! `apply` is called from the game thread with the current `Frame` intent:
//! music changes fade the old track out over 300 ms and start the new one
//! streaming (decoded packet by packet on a worker thread); sfx paths are
//! one-shots, decoded fully on first use and cached. The realtime callback
//! never locks or allocates; only lock-free rings cross that boundary.

pub mod decode;
mod mixer;

#[cfg(target_os = "android")]
mod android_app;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
// std Instant::now() panics on wasm32-unknown-unknown; see web-time.
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use slice_frame::{AssetSource, MusicReq};

use mixer::{Cmd, Mixer, Shared, Smooth, Src, Voice, VoiceKind};

/// Music fade length on track change / stop, in seconds (task spec).
pub const MUSIC_FADE_SECS: f32 = 0.3;

/// Default output-latency threshold in ms above which the output is
/// classified as high latency. Configurable per `Audio` instance (see
/// `Audio::set_high_latency_ms`) and through the
/// `SLICE_AUDIO_HIGH_LATENCY_MS` environment variable.
pub const DEFAULT_HIGH_LATENCY_MS: f64 = 100.0;

/// Runtime output-latency class. Serialized as `"low"` or `"high"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LatencyClass {
    #[default]
    Low,
    High,
}

impl LatencyClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::High => "high",
        }
    }
}

/// Whether the output device looks like a Bluetooth device. This is a
/// name/interface-based estimate only; `Unknown` means the backend did
/// not expose enough information. Serialized as `"bluetooth"`,
/// `"other"`, or `"unknown"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputDeviceKind {
    Bluetooth,
    Other,
    #[default]
    Unknown,
}

impl OutputDeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bluetooth => "bluetooth",
            Self::Other => "other",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct LatencyStats {
    pub count: u64,
    pub min_ms: f64,
    pub median_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct AudioStats {
    pub sample_rate: u32,
    pub channels: u16,
    /// Negotiated device buffer in frames (`StreamTrait::buffer_size`).
    pub device_buffer_frames: u32,
    /// Estimated output latency, ms: the last playback-callback
    /// timestamp latency when one has arrived, otherwise the negotiated
    /// device buffer duration as a lower-bound estimate.
    pub output_latency_ms: f64,
    /// `"low"` when `output_latency_ms` is below the configured
    /// threshold, `"high"` when it is at or above it.
    pub latency_class: LatencyClass,
    /// Threshold in ms used for `latency_class` (configurable, see
    /// `DEFAULT_HIGH_LATENCY_MS`).
    pub high_latency_threshold_ms: f64,
    /// Bluetooth estimate for the output device (`"bluetooth"`,
    /// `"other"`, or `"unknown"` when the backend exposes no usable
    /// device information).
    pub output_device_kind: OutputDeviceKind,
    /// Frames in the most recent data callback.
    pub callback_frames_last: u32,
    /// Music ring capacity in stereo frames (about one second).
    pub music_ring_capacity_frames: usize,
    /// Music ring fill at the last callback (approximate).
    pub music_ring_queued_frames: usize,
    /// Callbacks where a playing music stream starved (decoder underrun).
    pub underrun_callbacks: u64,
    /// Device xruns reported through the cpal error callback.
    pub xruns: u64,
    /// `apply` call to first non-zero music sample written to the device.
    pub music_start: LatencyStats,
    /// `apply` call to first non-zero sfx sample written to the device.
    pub sfx_start: LatencyStats,
    pub sfx_cache_entries: usize,
    pub music_playing: bool,
    pub suspended: bool,
    pub frames_rendered: u64,
}

pub struct Audio {
    assets: Arc<dyn AssetSource>,
    stream: Option<cpal::Stream>,
    cmd_prod: Option<rtrb::Producer<Cmd>>,
    trash_cons: Option<rtrb::Consumer<Box<Voice>>>,
    latency_cons: Option<rtrb::Consumer<u64>>,
    shared: Arc<Shared>,
    sample_rate: u32,
    channels: u16,
    device_buffer_frames: u32,
    ring_capacity_frames: usize,
    next_id: u32,
    current_music: Option<MusicReq>,
    music_id: Option<u32>,
    failed_music: Option<String>,
    sfx_cache: HashMap<String, Arc<[f32]>>,
    sfx_failed: HashSet<String>,
    music_samples: Vec<f64>,
    sfx_samples: Vec<f64>,
    suspended: bool,
    trace_enabled: bool,
    /// voice id -> (press_ns, apply_ns) awaiting the mixer trace probe.
    trace_pending: HashMap<u32, (u64, u64)>,
    latency_high_ms: f64,
    output_device_kind: OutputDeviceKind,
}

fn clamp_volume(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// Last mouse-press moment (ns since `mixer::trace_epoch()`), marked by
/// the player and consumed by the next sfx trigger. 0 = none pending.
static TRACE_PRESS_NS: AtomicU64 = AtomicU64::new(0);

pub fn trace_enabled() -> bool {
    std::env::var("SLICE_AUDIO_TRACE").is_ok_and(|v| v.trim() == "1")
}

pub fn trace_now_ns() -> u64 {
    mixer::trace_now_ns()
}

pub fn trace_mark_press() {
    if trace_enabled() {
        TRACE_PRESS_NS.store(mixer::trace_now_ns(), Ordering::SeqCst);
    }
}

/// High-latency threshold in ms: `SLICE_AUDIO_HIGH_LATENCY_MS` when it
/// parses to a finite positive number, otherwise the default.
fn high_latency_threshold_ms() -> f64 {
    match std::env::var("SLICE_AUDIO_HIGH_LATENCY_MS") {
        Err(_) => DEFAULT_HIGH_LATENCY_MS,
        Ok(v) => match v.trim().parse::<f64>() {
            Ok(n) if n.is_finite() && n > 0.0 => n,
            _ => {
                eprintln!(
                    "SLICE_AUDIO_UYARI geçersiz SLICE_AUDIO_HIGH_LATENCY_MS={v:?}; {DEFAULT_HIGH_LATENCY_MS} ms kullanılıyor"
                );
                DEFAULT_HIGH_LATENCY_MS
            }
        },
    }
}

/// Classify an estimated output latency. An invalid (non-finite or
/// non-positive) threshold falls back to `DEFAULT_HIGH_LATENCY_MS`.
pub fn classify_latency(output_latency_ms: f64, high_threshold_ms: f64) -> LatencyClass {
    let threshold = if high_threshold_ms.is_finite() && high_threshold_ms > 0.0 {
        high_threshold_ms
    } else {
        DEFAULT_HIGH_LATENCY_MS
    };
    if output_latency_ms >= threshold {
        LatencyClass::High
    } else {
        LatencyClass::Low
    }
}

/// Estimate output latency in ms. The last callback timestamp latency
/// wins when present; before the first callback the negotiated device
/// buffer duration is the estimate (a lower bound, not a measurement).
pub fn estimate_output_latency_ms(
    callback_latency_ns: u64,
    device_buffer_frames: u32,
    sample_rate: u32,
) -> f64 {
    if callback_latency_ns > 0 {
        return callback_latency_ns as f64 / 1_000_000.0;
    }
    if sample_rate > 0 && device_buffer_frames > 0 {
        return device_buffer_frames as f64 * 1_000.0 / sample_rate as f64;
    }
    0.0
}

fn contains_bluetooth_token(lower_name: &str) -> bool {
    ["bluetooth", "bluez", "a2dp"].iter().any(|t| lower_name.contains(t))
}

fn is_generic_device_name(name: &str) -> bool {
    matches!(name.trim().to_lowercase().as_str(), "" | "default" | "default device")
}

/// Classify an output device from its name alone. Generic names such
/// as ALSA's `default` hide the real device behind the server (for
/// example PipeWire routing), so they report `Unknown`.
pub fn classify_output_device_name(name: &str) -> OutputDeviceKind {
    if contains_bluetooth_token(&name.to_lowercase()) {
        OutputDeviceKind::Bluetooth
    } else if is_generic_device_name(name) {
        OutputDeviceKind::Unknown
    } else {
        OutputDeviceKind::Other
    }
}

/// Classify an output device from a cpal device description. A known
/// cpal interface type wins (AAudio reports Bluetooth A2DP/SCO/BLE
/// there); otherwise the name/driver/extended text is matched, which
/// is what the ALSA host exposes on Linux.
pub fn output_kind_from_description(desc: &cpal::DeviceDescription) -> OutputDeviceKind {
    match desc.interface_type() {
        cpal::InterfaceType::Bluetooth => OutputDeviceKind::Bluetooth,
        cpal::InterfaceType::Unknown => {
            let mut haystack = desc.name().to_string();
            if let Some(driver) = desc.driver() {
                haystack.push(' ');
                haystack.push_str(driver);
            }
            for line in desc.extended() {
                haystack.push(' ');
                haystack.push_str(line);
            }
            if contains_bluetooth_token(&haystack.to_lowercase()) {
                OutputDeviceKind::Bluetooth
            } else if is_generic_device_name(desc.name()) {
                OutputDeviceKind::Unknown
            } else {
                OutputDeviceKind::Other
            }
        }
        _ => OutputDeviceKind::Other,
    }
}

fn output_kind_of_device<D: DeviceTrait>(device: &D) -> OutputDeviceKind {
    match device.description() {
        Ok(desc) => output_kind_from_description(&desc),
        Err(_) => classify_output_device_name(&device.to_string()),
    }
}

/// Fixed buffer request clamped to the device range for this format;
/// `Default` when the device exposes no range (or no matching format).
#[cfg(not(target_os = "android"))]
fn fixed_buffer_size(sample_rate: u32, channels: u16, requested: u32) -> cpal::BufferSize {
    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        return cpal::BufferSize::Default;
    };
    let Ok(configs) = device.supported_output_configs() else {
        return cpal::BufferSize::Default;
    };
    for range in configs {
        if range.channels() == channels
            && range.min_sample_rate() <= sample_rate
            && sample_rate <= range.max_sample_rate()
        {
            return match range.buffer_size() {
                cpal::SupportedBufferSize::Range { min, max } => {
                    cpal::BufferSize::Fixed(requested.clamp(*min, *max))
                }
                cpal::SupportedBufferSize::Unknown => cpal::BufferSize::Default,
            };
        }
    }
    cpal::BufferSize::Default
}

/// Candidate paths for one requested asset, tried in order. Accepts the
/// contract forms (`asset:audio/x.ogg`, `audio/x.ogg`) and also a path that
/// is already relative to the game root (`assets/audio/x.ogg`).
fn candidate_paths(raw: &str) -> Vec<String> {
    let stripped = raw.strip_prefix("asset:").unwrap_or(raw);
    let mut v: Vec<String> = Vec::new();
    for c in [
        raw.to_string(),
        slice_frame::asset_path(raw),
        stripped.to_string(),
        format!("assets/{stripped}"),
    ] {
        if !c.is_empty() && !v.contains(&c) {
            v.push(c);
        }
    }
    v
}

fn read_asset(assets: &Arc<dyn AssetSource>, raw: &str) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for p in candidate_paths(raw) {
        match assets.read(&p) {
            Ok(b) => return Ok(b),
            Err(e) => last = e,
        }
    }
    Err(format!("varlık okunamadı: {raw} ({last})"))
}

fn summarize(samples: &[f64]) -> LatencyStats {
    if samples.is_empty() {
        return LatencyStats::default();
    }
    let mut v: Vec<f64> = samples.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    let median = if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    };
    let p99_idx = ((0.99 * n as f64).ceil() as usize).saturating_sub(1).min(n - 1);
    LatencyStats {
        count: n as u64,
        min_ms: v[0],
        median_ms: median,
        p99_ms: v[p99_idx],
        max_ms: v[n - 1],
        }
}

impl Audio {
    /// Open the default output device. Returns `Err` when there is no
    /// device (for example headless CI); the player then continues silently.
    pub fn new(assets: Arc<dyn AssetSource>) -> Result<Audio, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "ses çıkış aygıtı yok; oyuncu sessiz devam etmeli".to_string())?;
        let default_sr = device
            .default_output_config()
            .map(|c| c.sample_rate())
            .map_err(|e| format!("varsayılan ses biçimi alınamadı: {e}"))?;
        let mut attempts: Vec<(u32, u16)> = Vec::new();
        for a in [(default_sr, 2u16), (48000, 2), (default_sr, 1)] {
            if !attempts.contains(&a) {
                attempts.push(a);
            }
        }
        let mut audio = Audio {
            assets,
            stream: None,
            cmd_prod: None,
            trash_cons: None,
            latency_cons: None,
            shared: Arc::new(Shared::new()),
            sample_rate: default_sr,
            channels: 0,
            device_buffer_frames: 0,
            ring_capacity_frames: 0,
            next_id: 1,
            current_music: None,
            music_id: None,
            failed_music: None,
            sfx_cache: HashMap::new(),
            sfx_failed: HashSet::new(),
            music_samples: Vec::new(),
            sfx_samples: Vec::new(),
            suspended: false,
            trace_enabled: trace_enabled(),
            trace_pending: HashMap::new(),
            latency_high_ms: high_latency_threshold_ms(),
            output_device_kind: OutputDeviceKind::Unknown,
        };
        let mut last_err = String::new();
        for (sr, ch) in attempts {
            match audio.open_device(sr, ch) {
                Ok(()) => return Ok(audio),
                Err(e) => last_err = e,
            }
        }
        Err(format!("ses aygıtı açılamadı: {last_err}"))
    }

    fn open_device(&mut self, sample_rate: u32, channels: u16) -> Result<(), String> {
        // Android keeps the cpal/AAudio default buffer (realtime mode is
        // requested through the AAudio backend there); elsewhere a small
        // fixed buffer cuts the output latency (D12).
        #[cfg(target_os = "android")]
        let buffer_size = cpal::BufferSize::Default;
        #[cfg(not(target_os = "android"))]
        let buffer_size = match std::env::var("SLICE_AUDIO_BUFFER") {
            Err(_) => fixed_buffer_size(sample_rate, channels, 256),
            Ok(v) if v.trim() == "default" => cpal::BufferSize::Default,
            Ok(v) => match v.trim().parse::<u32>() {
                Ok(n) if n > 0 => fixed_buffer_size(sample_rate, channels, n),
                _ => {
                    eprintln!(
                        "SLICE_AUDIO_UYARI geçersiz SLICE_AUDIO_BUFFER={v:?}; BufferSize::Default kullanılıyor"
                    );
                    cpal::BufferSize::Default
                }
            },
        };
        if let cpal::BufferSize::Fixed(frames) = buffer_size {
            match self.open_device_with_buffer(sample_rate, channels, buffer_size) {
                Ok(()) => Ok(()),
                Err(e) => {
                    eprintln!(
                        "SLICE_AUDIO_UYARI BufferSize::Fixed({frames}) ile akış açılamadı ({e}); BufferSize::Default deneniyor"
                    );
                    self.open_device_with_buffer(
                        sample_rate,
                        channels,
                        cpal::BufferSize::Default,
                    )
                }
            }
        } else {
            self.open_device_with_buffer(sample_rate, channels, buffer_size)
        }
    }

    fn open_device_with_buffer(
        &mut self,
        sample_rate: u32,
        channels: u16,
        buffer_size: cpal::BufferSize,
    ) -> Result<(), String> {
        if self.stream.is_some() {
            return Ok(());
        }
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "ses çıkış aygıtı yok".to_string())?;
        let output_device_kind = output_kind_of_device(&device);
        let config = cpal::StreamConfig {
            channels,
            sample_rate,
            buffer_size,
        };
        let (cmd_prod, cmd_cons) = rtrb::RingBuffer::<Cmd>::new(256);
        let (trash_prod, trash_cons) = rtrb::RingBuffer::<Box<Voice>>::new(256);
        let (latency_prod, latency_cons) = rtrb::RingBuffer::<u64>::new(1024);
        let mut mixer = Mixer::new(
            cmd_cons,
            trash_prod,
            latency_prod,
            self.shared.clone(),
            sample_rate as f32,
        );
        let shared_err = self.shared.clone();
        let shared_cb = self.shared.clone();
        let ch_usize = channels as usize;
        let stream = device
            .build_output_stream::<f32, _, _>(
                config,
                move |out: &mut [f32], info| {
                    let ts = info.timestamp();
                    let latency_ns =
                        ts.playback.saturating_duration_since(ts.callback).as_nanos() as u64;
                    shared_cb.output_latency_ns.store(latency_ns, Ordering::Relaxed);
                    mixer.render(out, ch_usize)
                },
                move |e| {
                    if e.kind() == cpal::ErrorKind::Xrun {
                        shared_err.xruns.fetch_add(1, Ordering::Relaxed);
                    } else {
                        eprintln!("ses hatası: {e}");
                    }
                },
                None,
            )
            .map_err(|e| format!("çıkış akışı kurulamadı (sr={sample_rate}, kanal={channels}): {e}"))?;
        stream.play().map_err(|e| format!("ses akışı başlatılamadı: {e}"))?;
        self.output_device_kind = output_device_kind;
        self.device_buffer_frames = stream.buffer_size().unwrap_or(0);
        self.sample_rate = sample_rate;
        self.channels = channels;
        self.ring_capacity_frames = sample_rate as usize;
        self.cmd_prod = Some(cmd_prod);
        self.trash_cons = Some(trash_cons);
        self.latency_cons = Some(latency_cons);
        self.stream = Some(stream);
        self.suspended = false;
        Ok(())
    }

    fn send(&mut self, cmd: Cmd) {
        self.drain_trash();
        if let Some(p) = self.cmd_prod.as_mut() {
            let _ = p.push(cmd);
        }
    }

    fn drain_trash(&mut self) {
        if let Some(c) = self.trash_cons.as_mut() {
            while let Ok(v) = c.pop() {
                drop(v);
            }
        }
    }

    fn drain_latency(&mut self) {
        let mut arrived: Vec<u64> = Vec::new();
        if let Some(c) = self.latency_cons.as_mut() {
            while let Ok(code) = c.pop() {
                arrived.push(code);
            }
        }
        for code in arrived {
            let ms = (code & !mixer::LATENCY_MUSIC_BIT) as f64 / 1_000_000.0;
            if code & mixer::LATENCY_MUSIC_BIT != 0 {
                self.music_samples.push(ms);
            } else {
                self.sfx_samples.push(ms);
            }
        }
    }

    fn drain_background(&mut self) {
        self.drain_latency();
        self.drain_trash();
        self.drain_trace();
    }

    fn drain_trace(&mut self) {
        if !self.trace_enabled {
            return;
        }
        let mixer_ns = self.shared.trace_mixer_ns.swap(0, Ordering::SeqCst);
        if mixer_ns == 0 {
            return;
        }
        let id = self.shared.trace_voice_id.load(Ordering::SeqCst);
        let latency_ns = self.shared.trace_output_latency_ns.load(Ordering::SeqCst);
        let Some((press_ns, apply_ns)) = self.trace_pending.remove(&id) else {
            return;
        };
        let basma_apply = apply_ns.saturating_sub(press_ns) as f64 / 1_000_000.0;
        let apply_mikser = mixer_ns.saturating_sub(apply_ns) as f64 / 1_000_000.0;
        let cikis = latency_ns as f64 / 1_000_000.0;
        eprintln!(
            "SLICE_AUDIO_TRACE basma→apply {:.2} ms, apply→mikser {:.2} ms, çıkış gecikmesi {:.2} ms, toplam {:.2} ms",
            basma_apply,
            apply_mikser,
            cikis,
            basma_apply + apply_mikser + cikis
        );
    }

    fn fade_out_music(&mut self) {
        if let Some(id) = self.music_id.take() {
            self.send(Cmd::Fade { id, to: 0.0, secs: MUSIC_FADE_SECS, stop: true });
        }
    }

    fn start_music_stream(&mut self, req: &MusicReq) -> Result<u32, String> {
        let start_ns = self.shared.now_ns();
        let bytes: Arc<[u8]> = read_asset(&self.assets, &req.asset)?.into();
        #[cfg(target_arch = "wasm32")]
        {
            // wasm32-unknown-unknown has no thread spawn: decode the whole
            // clip up front and play it as a one-shot clip voice. Looping
            // is not preserved on web.
            let data = decode::decode_clip(bytes, self.sample_rate)?;
            let id = self.next_id;
            self.next_id += 1;
            let mut gain = Smooth::new(0.0);
            gain.go(clamp_volume(req.volume), MUSIC_FADE_SECS, self.sample_rate as f32);
            self.send(Cmd::Play(Box::new(Voice {
                id,
                kind: VoiceKind::Music,
                src: Src::Clip { data, pos: 0 },
                gain,
                stop_at_zero: false,
                start_ns,
                probed: false,
                trace_press_ns: 0,
            })));
            return Ok(id);
        }
        let finished = Arc::new(AtomicBool::new(false));
        let voice_finished = finished.clone();
        let cons = decode::open_music_stream(bytes, req.looped, self.sample_rate, finished)?;
        let id = self.next_id;
        self.next_id += 1;
        let mut gain = Smooth::new(0.0);
        gain.go(clamp_volume(req.volume), MUSIC_FADE_SECS, self.sample_rate as f32);
        self.send(Cmd::Play(Box::new(Voice {
            id,
            kind: VoiceKind::Music,
            src: Src::Stream { cons, finished: voice_finished },
            gain,
            stop_at_zero: false,
            start_ns,
            probed: false,
            trace_press_ns: 0,
        })));
        Ok(id)
    }

    fn trigger_sfx(&mut self, path: &str) {
        if self.sfx_failed.contains(path) {
            return;
        }
        let start_ns = self.shared.now_ns();
        let trace_press_ns = if self.trace_enabled {
            let p = TRACE_PRESS_NS.swap(0, Ordering::SeqCst);
            if p == 0 || p > start_ns { start_ns } else { p }
        } else {
            0
        };
        let data = match self.sfx_cache.get(path) {
            Some(d) => d.clone(),
            None => {
                let decoded = read_asset(&self.assets, path)
                    .and_then(|b| decode::decode_clip(Arc::from(b.as_slice()), self.sample_rate));
                match decoded {
                    Ok(d) => {
                        self.sfx_cache.insert(path.to_string(), d.clone());
                        d
                    }
                    Err(e) => {
                        eprintln!("sfx çalınamadı {path}: {e}");
                        self.sfx_failed.insert(path.to_string());
                        return;
                    }
                }
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        if self.trace_enabled {
            self.trace_pending.insert(id, (trace_press_ns, start_ns));
        }
        self.send(Cmd::Play(Box::new(Voice {
            id,
            kind: VoiceKind::Sfx,
            src: Src::Clip { data, pos: 0 },
            gain: Smooth::new(1.0),
            stop_at_zero: false,
            start_ns,
            probed: false,
            trace_press_ns,
        })));
    }

    /// Apply the current frame intent. Same music as before is a no-op in
    /// steady state; a changed track fades the old one out in 300 ms and
    /// starts the new one streaming; each sfx path is a one-shot trigger.
    /// While suspended, music intent is remembered and sfx is dropped;
    /// `resume` then starts the remembered track.
    pub fn apply(&mut self, music: Option<&MusicReq>, sfx: &[String]) {
        self.drain_background();
        let want: Option<MusicReq> = music.cloned();
        if want != self.current_music {
            if self.suspended || self.stream.is_none() {
                self.current_music = want;
                self.failed_music = None;
                self.music_id = None;
            } else {
                match want {
                    None => {
                        self.fade_out_music();
                        self.current_music = None;
                    }
                    Some(req) => {
                        let same_track = match &self.current_music {
                            Some(cur) => cur.asset == req.asset && cur.looped == req.looped,
                            None => false,
                        };
                        if same_track && self.music_id.is_some() {
                            let id = self.music_id.unwrap();
                            self.send(Cmd::Fade {
                                id,
                                to: clamp_volume(req.volume),
                                secs: MUSIC_FADE_SECS,
                                stop: false,
                            });
                            self.current_music = Some(req);
                        } else {
                            let old_id = self.music_id;
                            match self.start_music_stream(&req) {
                                Ok(new_id) => {
                                    self.music_id = Some(new_id);
                                    self.failed_music = None;
                                    if let Some(old) = old_id {
                                        self.send(Cmd::Fade {
                                            id: old,
                                            to: 0.0,
                                            secs: MUSIC_FADE_SECS,
                                            stop: true,
                                        });
                                    }
                                }
                                Err(e) => {
                                    eprintln!("müzik başlatılamadı {}: {e}", req.asset);
                                    self.failed_music = Some(req.asset.clone());
                                    self.music_id = old_id;
                                }
                            }
                            self.current_music = Some(req);
                        }
                    }
                }
            }
        }
        if !self.suspended && self.stream.is_some() {
            for path in sfx {
                self.trigger_sfx(path);
            }
            if sfx.is_empty() {
                TRACE_PRESS_NS.store(0, Ordering::SeqCst);
            }
        }
    }

    /// Pause and drop the device stream, releasing the device (Android
    /// backgrounding). The remembered music intent is kept for `resume`.
    pub fn suspend(&mut self) {
        self.drain_background();
        if let Some(s) = self.stream.take() {
            let _ = s.pause();
            drop(s);
        }
        self.cmd_prod = None;
        self.trash_cons = None;
        self.latency_cons = None;
        self.music_id = None;
        self.suspended = true;
    }

    /// Reopen the device and restart the remembered music from its start
    /// (spike behavior; position-preserving resume is product work).
    pub fn resume(&mut self) -> Result<(), String> {
        if self.stream.is_some() {
            self.suspended = false;
            return Ok(());
        }
        let mut last_err = String::new();
        let mut opened = false;
        for (sr, ch) in [(self.sample_rate, self.channels), (48000, 2)] {
            match self.open_device(sr, ch) {
                Ok(()) => {
                    opened = true;
                    break;
                }
                Err(e) => last_err = e,
            }
        }
        if !opened {
            return Err(format!("ses aygıtı yeniden açılamadı: {last_err}"));
        }
        if let Some(req) = self.current_music.clone() {
            if self.failed_music.as_deref() != Some(req.asset.as_str()) {
                match self.start_music_stream(&req) {
                    Ok(id) => self.music_id = Some(id),
                    Err(e) => {
                        eprintln!("müzik başlatılamadı {}: {e}", req.asset);
                        self.failed_music = Some(req.asset.clone());
                    }
                }
            }
        }
        Ok(())
    }

    pub fn stats(&mut self) -> AudioStats {
        self.drain_background();
        let output_latency_ms = estimate_output_latency_ms(
            self.shared.output_latency_ns.load(Ordering::Relaxed),
            self.device_buffer_frames,
            self.sample_rate,
        );
        AudioStats {
            sample_rate: self.sample_rate,
            channels: self.channels,
            device_buffer_frames: self.device_buffer_frames,
            output_latency_ms,
            latency_class: classify_latency(output_latency_ms, self.latency_high_ms),
            high_latency_threshold_ms: self.latency_high_ms,
            output_device_kind: self.output_device_kind,
            callback_frames_last: self.shared.last_callback_frames.load(Ordering::Relaxed),
            music_ring_capacity_frames: self.ring_capacity_frames,
            music_ring_queued_frames: self.shared.music_queued_frames.load(Ordering::Relaxed),
            underrun_callbacks: self.shared.underruns.load(Ordering::Relaxed),
            xruns: self.shared.xruns.load(Ordering::Relaxed),
            music_start: summarize(&self.music_samples),
            sfx_start: summarize(&self.sfx_samples),
            sfx_cache_entries: self.sfx_cache.len(),
            music_playing: self.stream.is_some() && self.music_id.is_some(),
            suspended: self.suspended,
            frames_rendered: self.shared.frames_rendered.load(Ordering::Relaxed),
        }
    }

    /// Set the threshold in ms at or above which `AudioStats` reports
    /// `latency_class: "high"`. Invalid values are ignored.
    pub fn set_high_latency_ms(&mut self, ms: f64) {
        if ms.is_finite() && ms > 0.0 {
            self.latency_high_ms = ms;
        }
    }

    /// Clear latency samples and counters (used by the bench to drop the
    /// warm-up phase before measuring).
    pub fn reset_stats(&mut self) {
        self.drain_background();
        self.music_samples.clear();
        self.sfx_samples.clear();
        self.shared.underruns.store(0, Ordering::Relaxed);
        self.shared.xruns.store(0, Ordering::Relaxed);
        self.shared.frames_rendered.store(0, Ordering::Relaxed);
        self.shared.output_latency_ns.store(0, Ordering::Relaxed);
    }
}

/// Start music with a 300 ms fade-in from a fresh decoder thread. Kept as
/// a separate constructor path used by `apply`/`resume` internally.
#[allow(dead_code)]
fn unused_marker() {}

#[derive(Clone, Debug, Serialize)]
pub struct BenchReport {
    pub ok: bool,
    pub error: Option<String>,
    pub music_a: Option<String>,
    pub music_b: Option<String>,
    pub sfx: Option<String>,
    pub music_play_seconds: f64,
    pub sfx_triggers: usize,
    pub suspend_ms: f64,
    pub resume_ms: f64,
    pub stats: AudioStats,
}

fn collect_ogg(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if matches!(name.as_str(), "target" | ".git" | "node_modules") {
                continue;
            }
            if depth < 5 {
                collect_ogg(&path, depth + 1, out);
            }
        } else if ft.is_file()
            && path.extension().map(|e| e.to_string_lossy().eq_ignore_ascii_case("ogg")).unwrap_or(false)
        {
            out.push(path);
        }
    }
}

/// All `.ogg` files under `root`, as absolute paths, sorted.
pub fn discover_ogg(root: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    collect_ogg(root, 0, &mut v);
    v.sort();
    v
}

fn rel_string(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// Pick bench assets under a game dir: music prefers a file whose name
/// contains "music" (else the largest file), sfx prefers "sfx"/"ui"/"click"
/// in the name (else the smallest file). Returns paths relative to `root`.
pub fn pick_bench_assets(root: &Path) -> Result<(String, String, String), String> {
    let files = discover_ogg(root);
    if files.is_empty() {
        return Err(format!("oyun dizininde .ogg bulunamadı: {}", root.display()));
    }
    let size = |p: &PathBuf| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let by_size_desc: Vec<PathBuf> = {
        let mut v = files.clone();
        v.sort_by_key(|p| std::cmp::Reverse(size(p)));
        v
    };
    let name_lower = |p: &PathBuf| {
        p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
    };
    let music_a = files
        .iter()
        .find(|p| name_lower(p).contains("music"))
        .cloned()
        .unwrap_or_else(|| by_size_desc[0].clone());
    let music_b = files
        .iter()
        .find(|p| name_lower(p).contains("music") && **p != music_a)
        .cloned()
        .or_else(|| by_size_desc.iter().find(|p| **p != music_a).cloned())
        .unwrap_or_else(|| music_a.clone());
    let sfx = files
        .iter()
        .find(|p| {
            let n = name_lower(p);
            n.contains("sfx") || n.contains("ui") || n.contains("click")
        })
        .cloned()
        .unwrap_or_else(|| by_size_desc.last().cloned().unwrap());
    Ok((rel_string(root, &music_a), rel_string(root, &music_b), rel_string(root, &sfx)))
}

/// Shared bench sequence used by the desktop binary and the Android app:
/// warm-up (excluded), music start, 10 s of playback with 20 spaced sfx
/// triggers, a music change, then suspend/resume.
pub fn bench_sequence(audio: &mut Audio, music_a: &str, music_b: &str, sfx: &str) -> BenchReport {
    let make_req = |asset: &str| MusicReq { asset: asset.to_string(), looped: true, volume: 0.8 };
    let req_a = make_req(music_a);
    let req_b = make_req(music_b);
    let sfx_once: Vec<String> = vec![sfx.to_string()];
    let sleep = |ms: u64| std::thread::sleep(Duration::from_millis(ms));

    // Warm-up: first decode and first stream open are excluded.
    audio.apply(Some(&req_a), &sfx_once);
    sleep(350);
    audio.apply(Some(&req_a), &[]);
    sleep(350);
    audio.reset_stats();

    // Measured phase: start music, play 10 s, trigger sfx 20 times.
    audio.apply(Some(&req_a), &[]);
    let t0 = Instant::now();
    for _ in 0..20 {
        sleep(500);
        audio.apply(Some(&req_a), &sfx_once);
    }
    let play_seconds = t0.elapsed().as_secs_f64();

    // Music change: 300 ms fade-out of A, B starts streaming.
    audio.apply(Some(&req_b), &[]);
    sleep(1200);

    let t = Instant::now();
    audio.suspend();
    let suspend_ms = t.elapsed().as_secs_f64() * 1000.0;
    sleep(300);

    let t = Instant::now();
    let resume_result = audio.resume();
    let resume_ms = t.elapsed().as_secs_f64() * 1000.0;
    sleep(1200);

    audio.apply(None, &[]);
    sleep(400);

    let (ok, error) = match &resume_result {
        Ok(()) => (true, None),
        Err(e) => (false, Some(e.clone())),
    };
    BenchReport {
        ok,
        error,
        music_a: Some(music_a.to_string()),
        music_b: Some(music_b.to_string()),
        sfx: Some(sfx.to_string()),
        music_play_seconds: play_seconds,
        sfx_triggers: 20,
        suspend_ms,
        resume_ms,
        stats: audio.stats(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slice_frame::DirSource;

    #[test]
    fn music_stream_finished_flag_reaches_the_voice() {
        // Regression: the voice used to receive a fresh, never-set
        // AtomicBool, so a finished non-looping stream stayed in the mixer
        // forever (starved on every callback, never removed).
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game");
        let (prod, mut cmd_cons) = rtrb::RingBuffer::<Cmd>::new(16);
        let mut audio = Audio {
            assets: Arc::new(DirSource(root)),
            stream: None,
            cmd_prod: Some(prod),
            trash_cons: None,
            latency_cons: None,
            shared: Arc::new(Shared::new()),
            sample_rate: 48000,
            channels: 2,
            device_buffer_frames: 0,
            ring_capacity_frames: 0,
            next_id: 1,
            current_music: None,
            music_id: None,
            failed_music: None,
            sfx_cache: HashMap::new(),
            sfx_failed: HashSet::new(),
            music_samples: Vec::new(),
            sfx_samples: Vec::new(),
            suspended: false,
            trace_enabled: false,
            trace_pending: HashMap::new(),
            latency_high_ms: DEFAULT_HIGH_LATENCY_MS,
            output_device_kind: OutputDeviceKind::Unknown,
        };
        let req = MusicReq { asset: "asset:audio/music_a.ogg".to_string(), looped: false, volume: 0.8 };
        audio.start_music_stream(&req).expect("music stream");
        let Cmd::Play(voice) = cmd_cons.pop().expect("play cmd") else {
            panic!("Play komutu bekleniyordu");
        };
        let voice = *voice;
        let Src::Stream { cons: mut samples, finished } = voice.src else {
            panic!("stream sesi bekleniyordu");
        };
        // Drain the ring so the decoder thread can reach the end of the file.
        let deadline = Instant::now() + Duration::from_secs(20);
        while !finished.load(Ordering::SeqCst) {
            while samples.pop().is_ok() {}
            assert!(Instant::now() < deadline, "finished işareti 20 sn içinde gelmeli");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn latency_class_uses_the_configurable_threshold() {
        // Documented cases (dikey-dilim.md): speaker about 27 ms total,
        // Bluetooth headset about 290 ms; both use a 100 ms threshold.
        assert_eq!(classify_latency(27.0, 100.0), LatencyClass::Low);
        assert_eq!(classify_latency(290.0, 100.0), LatencyClass::High);
        assert_eq!(classify_latency(100.0, 100.0), LatencyClass::High);
        assert_eq!(classify_latency(50.0, 100.0), LatencyClass::Low);
        assert_eq!(classify_latency(50.0, 40.0), LatencyClass::High);
        assert_eq!(serde_json::to_string(&LatencyClass::Low).unwrap().as_str(), "\"low\"");
        assert_eq!(serde_json::to_string(&LatencyClass::High).unwrap().as_str(), "\"high\"");
    }

    #[test]
    fn output_latency_estimate_prefers_callback_then_buffer() {
        let from_callback = estimate_output_latency_ms(279_000_000, 256, 48_000);
        assert!((from_callback - 279.0).abs() < 1e-9, "callback değeri kazanmalı");
        let from_buffer = estimate_output_latency_ms(0, 4_800, 48_000);
        assert!((from_buffer - 100.0).abs() < 1e-9, "tampon süresi tahmin olmalı");
        assert_eq!(estimate_output_latency_ms(0, 0, 48_000), 0.0);
        assert_eq!(estimate_output_latency_ms(0, 256, 0), 0.0);
    }

    #[test]
    fn output_device_kind_from_name() {
        assert_eq!(
            classify_output_device_name("bluez_output.70_46_8C_11_22_33"),
            OutputDeviceKind::Bluetooth
        );
        assert_eq!(
            classify_output_device_name("WH-1000XM5 Bluetooth"),
            OutputDeviceKind::Bluetooth
        );
        assert_eq!(classify_output_device_name("default"), OutputDeviceKind::Unknown);
        assert_eq!(classify_output_device_name("Default Device"), OutputDeviceKind::Unknown);
        assert_eq!(classify_output_device_name(""), OutputDeviceKind::Unknown);
        assert_eq!(
            classify_output_device_name("HDA Intel PCH, ALC287 Analog"),
            OutputDeviceKind::Other
        );
        assert_eq!(
            serde_json::to_string(&OutputDeviceKind::Unknown).unwrap().as_str(),
            "\"unknown\""
        );
    }

    #[test]
    fn output_device_kind_from_description_interface_wins() {
        let bt = cpal::DeviceDescriptionBuilder::new("Default Device")
            .interface_type(cpal::InterfaceType::Bluetooth)
            .build();
        assert_eq!(output_kind_from_description(&bt), OutputDeviceKind::Bluetooth);
        let builtin = cpal::DeviceDescriptionBuilder::new("Speaker")
            .interface_type(cpal::InterfaceType::BuiltIn)
            .build();
        assert_eq!(output_kind_from_description(&builtin), OutputDeviceKind::Other);
        let unknown_default = cpal::DeviceDescriptionBuilder::new("default").build();
        assert_eq!(output_kind_from_description(&unknown_default), OutputDeviceKind::Unknown);
    }
}
