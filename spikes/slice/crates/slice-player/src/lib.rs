//! Slice player (M2 spike): winit 0.30 + wgpu 31 + cosmic-text 0.19.
//! The same `run` path serves the desktop binary and the Android cdylib.
//!
//! API notes verified against the sources under ~/.cargo/registry/src
//! (wgpu-31.0.1, winit-0.30.13, cosmic-text-0.19.0, android-activity-0.6.1,
//! ndk-0.9.0): `InstanceDescriptor::new_with_display_handle_from_env`,
//! `TextureDescriptor::texture_binding_view_dimension`,
//! `Queue::submit -> Option<SubmissionIndex>`, `Queue::present`,
//! `WindowEvent::KeyboardInput { event: KeyEvent { physical_key, state,
//! repeat, .. } }`, `Touch { phase, location, .. }`,
//! `AndroidApp::asset_manager()` returning `ndk::asset::AssetManager`
//! (`open(&CStr) -> Option<Asset>`, `Asset: io::Read`), and
//! `AndroidApp::internal_data_path()`.
//!
//! GPU lifecycle follows spikes/render-text/wgpu-app (K19/K26): on Android
//! auto mode a surfaceless Vulkan probe picks a single-backend instance so
//! a window is never connected to two backends; an empty surface capability
//! list counts as adapter failure and falls back to GL once. By default the
//! device is kept across suspend (only surface+window are dropped) and the
//! surface is renewed on resume; SLICE_KEEP_DEVICE=0 restores full reinit.

pub mod demo;

#[cfg(target_arch = "wasm32")]
mod web_assets;

pub use demo::DemoGame;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

// Web Luau (feature `web-luau`, wasm32 only): the Luau C++ runtime links
// against the wasi-sdk libc, so Rust and the C runtime must share one
// allocator and the C++ static constructors must run exactly once
// (mlua 0.12.3 `tests/wasm` recipe, same as spikes/script/web/src/lib.rs).
#[cfg(all(target_arch = "wasm32", feature = "web-luau"))]
mod wasi_allocator {
    use std::alloc::{GlobalAlloc, Layout};
    use std::ffi::c_void;

    struct WasiAllocator;

    unsafe extern "C" {
        fn posix_memalign(ptr: *mut *mut c_void, align: usize, size: usize) -> i32;
        fn free(ptr: *mut c_void);
    }

    unsafe impl GlobalAlloc for WasiAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let mut ptr = std::ptr::null_mut();
            let align = layout.align().max(size_of::<usize>());
            if unsafe { posix_memalign(&mut ptr, align, layout.size()) } != 0 {
                return std::ptr::null_mut();
            }
            ptr.cast()
        }

        unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
            unsafe { free(ptr.cast()) };
        }
    }

    #[global_allocator]
    static ALLOCATOR: WasiAllocator = WasiAllocator;
}

#[cfg(all(target_arch = "wasm32", feature = "web-luau"))]
unsafe extern "C" {
    fn __wasm_call_ctors();
}

#[cfg(all(target_arch = "wasm32", feature = "web-luau"))]
#[wasm_bindgen]
extern "C" {
    // Constructors query the clock; the WASI shim must know the memory first.
    #[wasm_bindgen(js_namespace = globalThis, js_name = __wasiSetMemory)]
    fn set_wasi_memory(memory: JsValue);
}

/// Runs the C++ static constructors exactly once. Without this explicit
/// reference wasm-ld wraps every export as a command and the constructors
/// rerun on every (nested) call, looping Luau forever.
#[cfg(all(target_arch = "wasm32", feature = "web-luau"))]
#[wasm_bindgen(start)]
fn start() {
    set_wasi_memory(wasm_bindgen::memory());
    // SAFETY: module just instantiated, before any other C++ code runs.
    unsafe { __wasm_call_ctors() };
}

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
// std Instant::now() panics on wasm32-unknown-unknown, and winit's web
// ControlFlow::WaitUntil takes web_time::Instant there; web-time wraps
// performance.now() on wasm and re-exports std::time elsewhere.
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent,
    Wrap, fontdb,
};
use slice_frame::{AssetSource, Frame, Game, Input, MusicReq, DESIGN_H, DESIGN_W};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

/// Factory the chief wires to slice-core later: given the asset source and
/// the save directory, build the core game. Returns `Err(error_text)` when
/// the game cannot be loaded; the caller shows an `ErrorGame` instead of
/// exiting the process.
pub type GameFactory = Box<dyn Fn(Arc<dyn AssetSource>, PathBuf) -> Result<Box<dyn Game>, String>>;

/// Options for `run`. The audio callback receives the current music request
/// and the SFX ids taken from the core on every frame change; slice-audio
/// is owned by the chief and plugged in here.
pub struct PlayerOptions {
    pub title: String,
    /// Save directory (desktop: chosen by the binary; Android:
    /// `internal_data_path`).
    pub save_dir: PathBuf,
    pub game_factory: Option<GameFactory>,
    /// Game already built by `wire_slice` (if any). `build_game` takes it
    /// without calling the factory a second time.
    pub built_game: Option<Box<dyn Game>>,
    /// The pre-built game failed to load (`ErrorGame` is shown). The
    /// desktop binary turns this into exit code 3 after the window closes.
    pub game_load_failed: bool,
    pub audio: Option<Box<dyn FnMut(Option<&MusicReq>, &[String])>>,
    /// Arka plan bildirimi: `true` = askıya alındı, `false` = geri geldi.
    pub audio_lifecycle: Option<Box<dyn FnMut(bool)>>,
    /// Returns the current audio stats; the player polls it until the
    /// first callback lands, then reports `audio_output` telemetry once.
    pub audio_stats: Option<Box<dyn FnMut() -> Option<slice_audio::AudioStats>>>,
}

impl PlayerOptions {
    pub fn new(save_dir: PathBuf) -> Self {
        Self {
            title: "Rowl - Dilim Oyuncu".to_string(),
            save_dir,
            game_factory: None,
            built_game: None,
            game_load_failed: false,
            audio: None,
            audio_lifecycle: None,
            audio_stats: None,
        }
    }
}

/// Placeholder game shown when the real game cannot be loaded: the error
/// text is the frame notice and the game reports `ended`, so the player
/// opens normally instead of the process exiting (exiting while the
/// AAudio callback thread runs destroyed mutexes under it on Android).
pub struct ErrorGame {
    frame: Frame,
}

impl ErrorGame {
    pub fn new(error: String) -> Self {
        Self {
            frame: Frame {
                revision: 1,
                notice: Some(error),
                ended: true,
                ..Default::default()
            },
        }
    }
}

impl Game for ErrorGame {
    fn frame(&self) -> &Frame {
        &self.frame
    }

    fn input(&mut self, _input: Input) -> Result<(), String> {
        Ok(())
    }

    fn tick(&mut self, _dt: f32) {}

    fn take_sfx(&mut self) -> Vec<String> {
        std::mem::take(&mut self.frame.sfx)
    }
}

/// Single wiring point for slice-core. The chief replaces this body with
/// the real loader, e.g.
/// `Some(Box::new(|assets, save| slice_core::load_game(assets, save)))`.
pub fn core_factory() -> Option<GameFactory> {
    Some(Box::new(|assets, save: PathBuf| {
        let telemetry = save.join("telemetry");
        slice_core::SliceGame::from_source(assets, save, Some(telemetry))
            .map(|g| Box::new(g) as Box<dyn Game>)
    }))
}

/// Çekirdeği ve sesi bağlar. Ses cihazı yoksa oyun sessiz sürer.
///
/// Önce oyun kurulur; ses yalnız oyun başarıyla yüklendikten sonra
/// açılır. Yükleme başarısız olursa `ErrorGame` hazırlanır ve ses hiç
/// açılmaz — süreçten çıkılmaz, hata oyuncuda gösterilir.
pub fn wire_slice(opts: &mut PlayerOptions, assets: &Arc<dyn AssetSource>) {
    use std::cell::RefCell;
    use std::rc::Rc;
    opts.game_factory = core_factory();
    opts.built_game = None;
    opts.game_load_failed = false;
    let (game, load_failed) = build_game(opts, assets.clone());
    opts.built_game = Some(game);
    opts.game_load_failed = load_failed;
    if load_failed {
        return;
    }
    if cfg_var("SLICE_MUTE").is_some_and(|v| v == "1") {
        return;
    }
    match slice_audio::Audio::new(assets.clone()) {
        Ok(a) => {
            let a = Rc::new(RefCell::new(a));
            let a2 = a.clone();
            let a3 = a.clone();
            opts.audio = Some(Box::new(move |m, sfx| a.borrow_mut().apply(m, sfx)));
            opts.audio_stats = Some(Box::new(move || Some(a3.borrow_mut().stats())));
            opts.audio_lifecycle = Some(Box::new(move |suspend| {
                let mut a = a2.borrow_mut();
                if suspend {
                    a.suspend();
                } else if let Err(e) = a.resume() {
                    log::warn!("ses geri açılamadı: {e}");
                }
            }));
        }
        Err(e) => {
            log::warn!("ses yok, sessiz devam: {e}");
            eprintln!("SLICE_UYARI ses yok, sessiz devam: {e}");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BackendChoice {
    Auto,
    Vulkan,
    Gl,
}

impl BackendChoice {
    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Self::Auto),
            "vulkan" | "vk" => Some(Self::Vulkan),
            "gl" | "gles" | "opengl" => Some(Self::Gl),
            _ => None,
        }
    }

    fn backends(self) -> wgpu::Backends {
        match self {
            Self::Auto => wgpu::Backends::PRIMARY | wgpu::Backends::GL,
            Self::Vulkan => wgpu::Backends::VULKAN,
            Self::Gl => wgpu::Backends::GL,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Vulkan => "vulkan",
            Self::Gl => "gl",
        }
    }
}

/// Setting lookup: environment variable first (`SLICE_BACKEND`), then on
/// Android the system property (`debug.slice.backend`) set with
/// `adb shell setprop debug.slice.backend <value>`.
#[cfg(target_arch = "wasm32")]
fn web_url_param(name: &str) -> Option<String> {
    // ?autoplay=3 enables autoplay with 3 loops (existing env semantics:
    // SLICE_AUTOPLAY=1 + SLICE_LOOPS=3). ?loops=N overrides the loop count.
    let search = web_sys::window()?.location().search().ok()?;
    let query = search.strip_prefix('?').unwrap_or(&search);
    // ?loops wins over ?autoplay=N regardless of parameter order.
    let mut autoplay: Option<String> = None;
    let mut loops: Option<String> = None;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match (name, k) {
                ("SLICE_AUTOPLAY", "autoplay") => {
                    autoplay = Some(if v == "0" { "0".to_string() } else { "1".to_string() });
                }
                ("SLICE_LOOPS", "loops") => loops = Some(v.to_string()),
                ("SLICE_LOOPS", "autoplay") => autoplay = Some(v.to_string()),
                _ => {}
            }
        } else if name == "SLICE_AUTOPLAY" && pair == "autoplay" {
            autoplay = Some("1".to_string());
        }
    }
    loops.or(autoplay)
}

fn cfg_var(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name) {
        return Some(v);
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(v) = web_url_param(name) {
        return Some(v);
    }
    #[cfg(target_os = "android")]
    {
        unsafe extern "C" {
            fn __system_property_get(name: *const std::ffi::c_char, value: *mut std::ffi::c_char) -> i32;
        }
        let key = std::ffi::CString::new(format!(
            "debug.slice.{}",
            name.trim_start_matches("SLICE_").to_lowercase()
        ))
        .ok()?;
        let mut buf = [0 as std::ffi::c_char; 92];
        let n = unsafe { __system_property_get(key.as_ptr(), buf.as_mut_ptr()) };
        if n > 0 {
            return Some(
                unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
    None
}

fn stats_json(samples: &[f64]) -> serde_json::Value {
    let round2 = |v: f64| (v * 100.0).round() / 100.0;
    if samples.is_empty() {
        return serde_json::json!({
            "n": 0, "median_ms": null, "p99_ms": null, "min_ms": null, "max_ms": null
        });
    }
    let mut v = samples.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    let median = if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    };
    let p99 = v[((n as f64 * 0.99).ceil() as usize).saturating_sub(1).min(n - 1)];
    serde_json::json!({
        "n": n,
        "median_ms": round2(median),
        "p99_ms": round2(p99),
        "min_ms": round2(v[0]),
        "max_ms": round2(v[n - 1]),
    })
}

/// Warmup samples (loop 0) are dropped when any later sample exists.
fn filtered(samples: &[(u32, f64)]) -> Vec<f64> {
    let warm: Vec<f64> = samples.iter().filter(|(l, _)| *l >= 1).map(|s| s.1).collect();
    if warm.is_empty() {
        samples.iter().map(|s| s.1).collect()
    } else {
        warm
    }
}

fn vm_hwm_mb() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kb: f64 = rest.trim().trim_end_matches("kB").trim().parse().ok()?;
            return Some((kb / 1024.0 * 10.0).round() / 10.0);
        }
    }
    None
}

const MAX_VERTS: usize = 262_144;
const ATLAS: u32 = 1024;
const BOX_RECT: [f32; 4] = [80.0, 790.0, 1760.0, 250.0];
const BODY_TINT: [f32; 4] = [1.0, 0.97, 0.9, 1.0];
const CHOICE_W: f32 = 1100.0;
const CHOICE_H: f32 = 92.0;
const CHOICE_GAP: f32 = 26.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    /// Design-space rect (x, y, w, h); used by the rounded-rect SDF.
    rect: [f32; 4],
    /// Corner radius; negative means a plain textured quad.
    radius: f32,
}

#[derive(Clone, PartialEq)]
enum TexKey {
    Image(String),
    White,
    Atlas,
}

struct BatchOut {
    tex: TexKey,
    first: u32,
    count: u32,
}

fn push_quad(
    verts: &mut Vec<Vertex>,
    batches: &mut Vec<BatchOut>,
    tex: &TexKey,
    rect: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    radius: f32,
) {
    if verts.len() + 6 > MAX_VERTS {
        return;
    }
    let [x, y, w, h] = rect;
    let [u0, v0, u1, v1] = uv;
    let first = verts.len() as u32;
    let v = |px: f32, py: f32, u: f32, vv: f32| Vertex {
        pos: [px, py],
        uv: [u, vv],
        color,
        rect,
        radius,
    };
    verts.extend_from_slice(&[
        v(x, y, u0, v0),
        v(x + w, y, u1, v0),
        v(x, y + h, u0, v1),
        v(x + w, y, u1, v0),
        v(x + w, y + h, u1, v1),
        v(x, y + h, u0, v1),
    ]);
    match batches.last_mut() {
        Some(b) if b.tex == *tex && b.first + b.count == first => b.count += 6,
        _ => batches.push(BatchOut {
            tex: tex.clone(),
            first,
            count: 6,
        }),
    }
}


/// (scale, offset_x, offset_y) mapping design pixels to surface pixels.
fn letterbox_params(sw: u32, sh: u32) -> (f32, f32, f32) {
    let (sw, sh) = (sw.max(1) as f32, sh.max(1) as f32);
    let s = (sw / DESIGN_W).min(sh / DESIGN_H);
    (s, (sw - DESIGN_W * s) / 2.0, (sh - DESIGN_H * s) / 2.0)
}

fn cover_uv(w: u32, h: u32) -> [f32; 4] {
    let (bw, bh) = (w.max(1) as f32, h.max(1) as f32);
    let s = (DESIGN_W / bw).max(DESIGN_H / bh);
    let (vw, vh) = (DESIGN_W / s / bw, DESIGN_H / s / bh);
    [(1.0 - vw) / 2.0, (1.0 - vh) / 2.0, (1.0 + vw) / 2.0, (1.0 + vh) / 2.0]
}

fn choice_rects(frame: &Frame) -> Vec<[f32; 4]> {
    let n = frame.choices.len();
    if n == 0 {
        return Vec::new();
    }
    let gap = if n as f32 * CHOICE_H + (n as f32 - 1.0) * CHOICE_GAP > 960.0 {
        12.0
    } else {
        CHOICE_GAP
    };
    let total = n as f32 * CHOICE_H + (n as f32 - 1.0) * gap;
    let x = (DESIGN_W - CHOICE_W) / 2.0;
    let y0 = ((DESIGN_H - total) / 2.0).max(16.0);
    (0..n)
        .map(|i| [x, y0 + i as f32 * (CHOICE_H + gap), CHOICE_W, CHOICE_H])
        .collect()
}

struct CpuImage {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

#[derive(Clone)]
struct GlyphInst {
    rect: [f32; 4],
    uv: [f32; 4],
    color: bool,
}

/// CPU glyph atlas (shelf packing, like spikes/render-text/common).
/// The GPU texture is re-uploaded whole whenever `dirty` is set; new glyphs
/// only appear on the first sight of a text, i.e. in the warmup loop.
struct Atlas {
    data: Vec<u8>,
    placed: HashMap<CacheKey, Option<([u32; 4], [i32; 2], bool)>>,
    sx: u32,
    sy: u32,
    shelf_h: u32,
    dirty: bool,
    overflow_warned: bool,
}

impl Atlas {
    fn new() -> Self {
        Self {
            data: vec![0u8; (ATLAS * ATLAS * 4) as usize],
            placed: HashMap::new(),
            sx: 4,
            sy: 0,
            shelf_h: 0,
            dirty: false,
            overflow_warned: false,
        }
    }
}

struct CachedTex {
    _tex: wgpu::Texture,
    bind: wgpu::BindGroup,
}

struct Gpu {
    // Both are `None` only while suspended in keep-device mode.
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    vbuf: wgpu::Buffer,
    white: CachedTex,
    atlas_tex: wgpu::Texture,
    atlas_bind: wgpu::BindGroup,
    images: HashMap<String, CachedTex>,
    adapter_backend: String,
    adapter_name: String,
    adapter_driver: String,
    adapter_driver_info: String,
    adapter_device_type: String,
    adapter_pick_reason: String,
}

struct App {
    game: Box<dyn Game>,
    assets: Arc<dyn AssetSource>,
    audio: Option<Box<dyn FnMut(Option<&MusicReq>, &[String])>>,
    audio_lifecycle: Option<Box<dyn FnMut(bool)>>,
    audio_stats: Option<Box<dyn FnMut() -> Option<slice_audio::AudioStats>>>,
    audio_output_reported: bool,
    title: String,
    t_main: Instant,
    instance: wgpu::Instance,
    wanted_backend: BackendChoice,
    auto_fell_back_to_gl: bool,
    keep_device: bool,
    gpu: Option<Gpu>,
    suspended: bool,
    font_system: FontSystem,
    swash: SwashCache,
    font_family: String,
    atlas: Atlas,
    layout_cache: HashMap<String, Vec<GlyphInst>>,
    cpu_images: HashMap<String, Option<Arc<CpuImage>>>,
    verts: Vec<Vertex>,
    pointer_phys: Option<(f64, f64)>,
    hover: Option<usize>,
    pressed_choice: Option<usize>,
    down_choice: Option<usize>,
    mouse_press_sent: bool,
    dirty: bool,
    redraw_requested: bool,
    skip_next: bool,
    local_error: Option<String>,
    last_seen_revision: u64,
    last_presented_revision: Option<u64>,
    last_presented_hover: Option<usize>,
    last_presented_size: Option<(u32, u32)>,
    last_presented_pressed: Option<usize>,
    last_presented_local_error: Option<String>,
    t_first: Option<Instant>,
    startup_ms: f64,
    last_tick: Option<Instant>,
    pending_since: Option<Instant>,
    pending_loop: u32,
    input_samples: Vec<(u32, f64)>,
    draw_samples: Vec<(u32, f64)>,
    frames_presented: u64,
    frames_presented_while_idle: u64,
    idle_suppressed: u64,
    autoplay: bool,
    loops_target: u32,
    completed_loops: u32,
    auto_inputs: u32,
    max_auto_inputs: u32,
    next_auto: Instant,
    finish_after_present: bool,
    autoplay_aborted: bool,
    reported: bool,
    #[cfg(target_arch = "wasm32")]
    pending_gpu: Option<
        std::pin::Pin<
            Box<
                dyn std::future::Future<
                        Output = Result<
                            (
                                wgpu::Instance,
                                Arc<Window>,
                                wgpu::Surface<'static>,
                                wgpu::Adapter,
                                wgpu::Device,
                                wgpu::Queue,
                                String,
                            ),
                            String,
                        >,
                    > + 'static,
            >,
        >,
    >,
}

fn device_type_str(t: wgpu::DeviceType) -> &'static str {
    match t {
        wgpu::DeviceType::Other => "other",
        wgpu::DeviceType::IntegratedGpu => "integrated_gpu",
        wgpu::DeviceType::DiscreteGpu => "discrete_gpu",
        wgpu::DeviceType::VirtualGpu => "virtual_gpu",
        wgpu::DeviceType::Cpu => "cpu",
    }
}

fn create_app_window(el: &ActiveEventLoop, title: &str) -> Result<Arc<Window>, String> {
    #[cfg(not(target_arch = "wasm32"))]
    let attrs = Window::default_attributes()
        .with_title(title.to_string())
        .with_inner_size(winit::dpi::PhysicalSize::new(1920, 1080))
        .with_resizable(true);
    #[cfg(target_arch = "wasm32")]
    let attrs = {
        use wasm_bindgen::JsCast as _;
        use winit::platform::web::WindowAttributesExtWebSys as _;
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("slice-canvas"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        Window::default_attributes()
            .with_title(title.to_string())
            .with_resizable(true)
            .with_canvas(canvas)
    };
    el.create_window(attrs).map(Arc::new).map_err(|e| e.to_string())
}

/// Facts about one surface-supported adapter, kept free of wgpu types so the
/// selection heuristic below can be unit-tested without a GPU.
#[cfg(not(target_os = "android"))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct AdapterCandidateInfo {
    name: String,
    vendor: u32,
    device: u32,
    pci_bus_id: String,
}

/// A DRM card with at least one connector reporting `connected` (Linux sysfs).
#[cfg(not(target_os = "android"))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct ConnectedGpuInfo {
    pci_bus_id: String,
    vendor: u32,
    device: u32,
}

/// Whether an adapter is the card driving a connected display. The exact PCI
/// bus id (wgpu 31 `device_pci_bus_id`, e.g. `0000:01:00.0`) wins; otherwise
/// fall back to the low 16 bits of the PCI vendor/device ids (wgpu docs say
/// higher bits may hold backend-specific data). Zero vendor/device never
/// matches: the GL backend can report both as 0.
#[cfg(not(target_os = "android"))]
fn adapter_matches_connected(
    candidate: &AdapterCandidateInfo,
    connected: &ConnectedGpuInfo,
) -> bool {
    if !candidate.pci_bus_id.is_empty()
        && !connected.pci_bus_id.is_empty()
        && candidate.pci_bus_id.eq_ignore_ascii_case(&connected.pci_bus_id)
    {
        return true;
    }
    candidate.vendor != 0
        && candidate.device != 0
        && (candidate.vendor & 0xffff) == (connected.vendor & 0xffff)
        && (candidate.device & 0xffff) == (connected.device & 0xffff)
}

/// Index of the first candidate that drives a connected display, if any.
/// Candidate order is wgpu enumeration order within the surface-supported set.
#[cfg(not(target_os = "android"))]
fn connected_display_adapter_index(
    candidates: &[AdapterCandidateInfo],
    connected: &[ConnectedGpuInfo],
) -> Option<usize> {
    candidates
        .iter()
        .position(|c| connected.iter().any(|g| adapter_matches_connected(c, g)))
}

/// Index of the first candidate whose name contains the fragment
/// (case-insensitive), if any.
#[cfg(not(target_os = "android"))]
fn name_fragment_adapter_index(
    candidates: &[AdapterCandidateInfo],
    fragment: &str,
) -> Option<usize> {
    let needle = fragment.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    candidates
        .iter()
        .position(|c| c.name.to_ascii_lowercase().contains(&needle))
}

/// Parsed `SLICE_GPU` value (desktop selection only).
#[cfg(not(target_os = "android"))]
#[derive(Debug, PartialEq, Eq)]
enum SliceGpuPref {
    Auto,
    Low,
    High,
    Name(String),
}

#[cfg(not(target_os = "android"))]
fn parse_slice_gpu(value: Option<&str>) -> SliceGpuPref {
    let Some(value) = value else {
        return SliceGpuPref::Auto;
    };
    let value = value.trim();
    if value.is_empty() {
        return SliceGpuPref::Auto;
    }
    match value.to_ascii_lowercase().as_str() {
        "low" => SliceGpuPref::Low,
        "high" => SliceGpuPref::High,
        "auto" => SliceGpuPref::Auto,
        _ => SliceGpuPref::Name(value.to_string()),
    }
}

#[cfg(target_os = "linux")]
fn read_hex_id(path: &std::path::Path) -> u32 {
    let Ok(text) = std::fs::read_to_string(path) else {
        return 0;
    };
    let trimmed = text.trim();
    let hex = trimmed.strip_prefix("0x").unwrap_or(trimmed);
    u32::from_str_radix(hex, 16).unwrap_or(0)
}

/// Connected DRM cards from sysfs: connectors (`cardN-<name>`) whose `status`
/// reads `connected`, resolved through their `device` symlink to the PCI
/// device directory holding `vendor`/`device` files. One entry per card.
#[cfg(target_os = "linux")]
fn connected_gpus_from_drm_at(root: &std::path::Path) -> Vec<ConnectedGpuInfo> {
    let mut out: Vec<ConnectedGpuInfo> = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Connector entries look like `card1-eDP-1`; card and render nodes do not.
        if !name.starts_with("card") || !name.contains('-') {
            continue;
        }
        let connected = std::fs::read_to_string(entry.path().join("status"))
            .is_ok_and(|s| s.trim() == "connected");
        if !connected {
            continue;
        }
        // connector/device -> ../../cardN; canonicalizing lands on
        // .../<pci-address>/drm/cardN, so the grandparent is the PCI device dir.
        let Ok(card_dir) = std::fs::canonicalize(entry.path().join("device")) else {
            continue;
        };
        let Some(pci_dir) = card_dir
            .parent()
            .and_then(|drm_dir| drm_dir.parent())
        else {
            continue;
        };
        let pci_bus_id = pci_dir
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if pci_bus_id.is_empty()
            || out
                .iter()
                .any(|g| g.pci_bus_id.eq_ignore_ascii_case(&pci_bus_id))
        {
            continue;
        }
        out.push(ConnectedGpuInfo {
            pci_bus_id,
            vendor: read_hex_id(&pci_dir.join("vendor")),
            device: read_hex_id(&pci_dir.join("device")),
        });
    }
    out
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn connected_display_gpus() -> Vec<ConnectedGpuInfo> {
    connected_gpus_from_drm_at(std::path::Path::new("/sys/class/drm"))
}

#[cfg(all(not(target_os = "linux"), not(target_os = "android")))]
fn connected_display_gpus() -> Vec<ConnectedGpuInfo> {
    Vec::new()
}

fn request_adapter_for_power(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'_>,
    power_preference: wgpu::PowerPreference,
) -> Result<wgpu::Adapter, String> {
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference,
        compatible_surface: Some(surface),
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|e| e.to_string())
}

/// Desktop adapter selection. The old default (`request_adapter` with
/// HighPerformance) does not guarantee the GPU wired to the panel: on a
/// MUX-less hybrid laptop whose display is attached to the discrete GPU,
/// presenting from the integrated GPU left a black window under Hyprland
/// (2026-12-12). So enumerate every adapter, keep the ones that can present
/// to this surface, and -- with no `SLICE_GPU` -- prefer the adapter driving
/// a connected display. `SLICE_GPU=low|high` keeps the old power-preference
/// request; any other value is a case-insensitive adapter-name fragment.
/// With no heuristic match the old HighPerformance request is the fallback.
#[cfg(not(target_os = "android"))]
fn select_adapter(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'_>,
) -> Result<(wgpu::Adapter, String), String> {
    match parse_slice_gpu(cfg_var("SLICE_GPU").as_deref()) {
        SliceGpuPref::Low => {
            let adapter = request_adapter_for_power(
                instance,
                surface,
                wgpu::PowerPreference::LowPower,
            )?;
            Ok((
                adapter,
                "env SLICE_GPU=low: request_adapter LowPower".to_string(),
            ))
        }
        SliceGpuPref::High => {
            let adapter = request_adapter_for_power(
                instance,
                surface,
                wgpu::PowerPreference::HighPerformance,
            )?;
            Ok((
                adapter,
                "env SLICE_GPU=high: request_adapter HighPerformance".to_string(),
            ))
        }
        pref => {
            let supported: Vec<wgpu::Adapter> = pollster::block_on(
                instance.enumerate_adapters(wgpu::Backends::PRIMARY | wgpu::Backends::GL),
            )
            .into_iter()
            .filter(|a| a.is_surface_supported(surface))
            .collect();
            let candidates: Vec<AdapterCandidateInfo> = supported
                .iter()
                .map(|a| {
                    let info = a.get_info();
                    AdapterCandidateInfo {
                        name: info.name.clone(),
                        vendor: info.vendor,
                        device: info.device,
                        pci_bus_id: info.device_pci_bus_id.clone(),
                    }
                })
                .collect();
            if let SliceGpuPref::Name(fragment) = &pref {
                if let Some(idx) = name_fragment_adapter_index(&candidates, fragment) {
                    let reason = format!(
                        "env SLICE_GPU name fragment '{fragment}' matched surface-supported adapter '{}'",
                        candidates[idx].name
                    );
                    return Ok((supported[idx].clone(), reason));
                }
                let adapter = request_adapter_for_power(
                    instance,
                    surface,
                    wgpu::PowerPreference::HighPerformance,
                )?;
                return Ok((
                    adapter,
                    format!(
                        "env SLICE_GPU name fragment '{fragment}' matched no surface-supported adapter; fell back to request_adapter HighPerformance"
                    ),
                ));
            }
            if supported.len() == 1 {
                return Ok((
                    supported[0].clone(),
                    "single surface-supported adapter".to_string(),
                ));
            }
            if supported.len() > 1 {
                let connected = connected_display_gpus();
                if let Some(idx) = connected_display_adapter_index(&candidates, &connected) {
                    let matched = connected
                        .iter()
                        .find(|g| adapter_matches_connected(&candidates[idx], g))
                        .map(|g| g.pci_bus_id.clone())
                        .unwrap_or_default();
                    let reason = format!(
                        "connected display on PCI {matched} matched surface-supported adapter '{}' ({} surface-supported adapters enumerated)",
                        candidates[idx].name,
                        supported.len()
                    );
                    return Ok((supported[idx].clone(), reason));
                }
            }
            let adapter = request_adapter_for_power(
                instance,
                surface,
                wgpu::PowerPreference::HighPerformance,
            )?;
            Ok((
                adapter,
                format!(
                    "no connected-display match among {} surface-supported adapters; fell back to request_adapter HighPerformance",
                    supported.len()
                ),
            ))
        }
    }
}

/// Android selection is unchanged: a single `request_adapter` call, with
/// LowPower only for `SLICE_GPU=low` and HighPerformance otherwise.
#[cfg(target_os = "android")]
fn select_adapter(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'_>,
) -> Result<(wgpu::Adapter, String), String> {
    let low = cfg_var("SLICE_GPU").is_some_and(|v| v.trim() == "low");
    let adapter = request_adapter_for_power(
        instance,
        surface,
        if low {
            wgpu::PowerPreference::LowPower
        } else {
            wgpu::PowerPreference::HighPerformance
        },
    )?;
    Ok((
        adapter,
        if low {
            "android request_adapter LowPower (SLICE_GPU=low)".to_string()
        } else {
            "android request_adapter HighPerformance".to_string()
        },
    ))
}

fn surface_and_adapter(
    instance: &wgpu::Instance,
    window: &Arc<Window>,
    force_fail: bool,
) -> Result<(wgpu::Surface<'static>, wgpu::Adapter, String), String> {
    let surface = instance
        .create_surface(window.clone())
        .map_err(|e| e.to_string())?;
    if force_fail {
        return Err("forced failure (SLICE_FORCE_VK_FAIL)".into());
    }
    let (adapter, pick_reason) = select_adapter(instance, &surface)?;
    // An adapter can pass request_adapter yet report no usable formats for
    // this surface; treat that as failure so Android auto can fall back to GL.
    let caps = surface.get_capabilities(&adapter);
    if caps.formats.is_empty() || caps.alpha_modes.is_empty() || caps.present_modes.is_empty() {
        return Err("surface reports empty capabilities for the chosen adapter".into());
    }
    Ok((surface, adapter, pick_reason))
}

fn pick_present_mode(caps: &wgpu::SurfaceCapabilities) -> wgpu::PresentMode {
    // Default: Fifo pacing (AutoVsync). SLICE_VSYNC=0 selects the
    // unthrottled Immediate/AutoNoVsync path for A/B runs.
    if cfg_var("SLICE_VSYNC").is_some_and(|v| v.trim() == "0") {
        if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else {
            wgpu::PresentMode::AutoNoVsync
        }
    } else if caps.present_modes.contains(&wgpu::PresentMode::AutoVsync) {
        wgpu::PresentMode::AutoVsync
    } else if caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
        wgpu::PresentMode::Fifo
    } else {
        caps.present_modes[0]
    }
}

fn write_view(queue: &wgpu::Queue, uniform: &wgpu::Buffer, config: &wgpu::SurfaceConfiguration) {
    let (sw, sh) = (config.width.max(1) as f32, config.height.max(1) as f32);
    let (s, ox, oy) = letterbox_params(config.width, config.height);
    let params: [f32; 4] = [
        2.0 * s / sw,
        2.0 * s / sh,
        -1.0 + 2.0 * ox / sw,
        1.0 - 2.0 * oy / sh,
    ];
    queue.write_buffer(uniform, 0, bytemuck::cast_slice(&params));
}

fn make_bind_group(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    uniform: &wgpu::Buffer,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(uniform.as_entire_buffer_binding()),
            },
        ],
    })
}

fn create_textured(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bgl: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    uniform: &wgpu::Buffer,
    w: u32,
    h: u32,
    rgba: &[u8],
) -> CachedTex {
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        tex.as_image_copy(),
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: None,
        },
        size,
    );
    let view = tex.create_view(&Default::default());
    let bind = make_bind_group(device, bgl, sampler, uniform, &view);
    CachedTex { _tex: tex, bind }
}

fn make_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x2, 1 => Float32x2, 2 => Float32x4,
                    3 => Float32x4, 4 => Float32
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn load_font(assets: &Arc<dyn AssetSource>) -> (FontSystem, String) {
    let mut db = fontdb::Database::new();
    let mut loaded = false;
    for p in ["assets/fonts/default.ttf", "fonts/default.ttf"] {
        match assets.read(p) {
            Ok(bytes) => {
                db.load_font_data(bytes);
                loaded = true;
                break;
            }
            Err(e) => log::warn!("yazi tipi okunamadi ({p}): {e}"),
        }
    }
    if !loaded {
        eprintln!(
            "SLICE_HATA yazı tipi bulunamadı (assets/fonts/default.ttf); sistem yazı tipleri deneniyor"
        );
        db.load_system_fonts();
    }
    let family = db
        .faces()
        .next()
        .map(|f| f.families[0].0.clone())
        .unwrap_or_else(|| "sans-serif".to_string());
    (
        FontSystem::new_with_locale_and_db("tr-TR".into(), db),
        family,
    )
}

impl App {
    /// Writes the `audio_output` telemetry event once, after the first
    /// audio callback has produced a timestamp-based estimate. Games
    /// without a telemetry sink drop it (trait default).
    fn maybe_report_audio_output(&mut self) {
        if self.audio_output_reported {
            return;
        }
        let Some(cb) = self.audio_stats.as_mut() else { return };
        let Some(stats) = cb() else { return };
        if stats.frames_rendered == 0 {
            return;
        }
        let fields = serde_json::json!({
            "latency_class": stats.latency_class.as_str(),
            "output_latency_ms": (stats.output_latency_ms * 100.0).round() / 100.0,
            "high_latency_threshold_ms": stats.high_latency_threshold_ms,
            "output_device_kind": stats.output_device_kind.as_str(),
        })
        .to_string();
        self.game.telemetry_event_json("audio_output", &fields);
        self.audio_output_reported = true;
    }

    fn fail_adapter(&self, e: &str) -> ! {
        let msg = format!(
            "İstenen arka uç '{}' için uygun GPU adaptörü bulunamadı: {e}",
            self.wanted_backend.as_str()
        );
        eprintln!("SLICE_HATA {msg}");
        log::error!("{msg}");
        panic!("{msg}");
    }

    fn init_gpu(&mut self, el: &ActiveEventLoop) {
        self.init_gpu_with_window(el, None);
    }

    fn init_gpu_with_window(&mut self, el: &ActiveEventLoop, window: Option<Arc<Window>>) {
        let window = match window {
            Some(w) => w,
            None => create_app_window(el, &self.title).unwrap(),
        };
        eprintln!("SLICE_FAZ pencere {:.1} ms", self.t_main.elapsed().as_secs_f64() * 1e3);
        // Android auto: the probe picked Vulkan without a surface. If the
        // Vulkan surface/adapter still fails, drop it (disconnects the
        // ANativeWindow) and retry once on a GL-only instance.
        // SLICE_FORCE_VK_FAIL=1 simulates that failure after surface creation.
        let force_vk_fail = cfg_var("SLICE_FORCE_VK_FAIL").is_some_and(|v| v.trim() == "1");
        let auto_android =
            cfg!(target_os = "android") && matches!(self.wanted_backend, BackendChoice::Auto);
        let (surface, adapter, adapter_pick_reason) =
            match surface_and_adapter(&self.instance, &window, force_vk_fail && auto_android) {
                Ok(v) => v,
                Err(first) if auto_android => {
                    log::warn!("auto: vulkan surface/adapter failed ({first}); falling back to GL");
                    self.auto_fell_back_to_gl = true;
                    let mut d = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(
                        el.owned_display_handle(),
                    ));
                    d.backends = wgpu::Backends::GL;
                    self.instance = wgpu::Instance::new(d);
                    surface_and_adapter(&self.instance, &window, false)
                        .unwrap_or_else(|e| self.fail_adapter(&e))
                }
                Err(e) => self.fail_adapter(&e),
            };
        eprintln!("SLICE_FAZ adaptor {:.1} ms", self.t_main.elapsed().as_secs_f64() * 1e3);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: None,
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .expect("SLICE_HATA GPU cihazı istenemedi");
        eprintln!("SLICE_FAZ cihaz {:.1} ms", self.t_main.elapsed().as_secs_f64() * 1e3);
        self.finish_init_gpu(window, surface, adapter, device, queue, adapter_pick_reason);
    }

    fn finish_init_gpu(
        &mut self,
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        adapter_pick_reason: String,
    ) {
        let info = adapter.get_info();
        eprintln!("SLICE_SECIM adaptor '{}' neden: {adapter_pick_reason}", info.name);
        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.has_srgb_suffix())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: pick_present_mode(&caps),
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);
        eprintln!("SLICE_FAZ yuzey {:.1} ms", self.t_main.elapsed().as_secs_f64() * 1e3);

        let shader = device.create_shader_module(wgpu::include_wgsl!("quad.wgsl"));
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(16),
                    },
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = make_pipeline(&device, &layout, &shader, format);
        eprintln!("SLICE_FAZ boru_hatti {:.1} ms", self.t_main.elapsed().as_secs_f64() * 1e3);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("slice-view"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let white = create_textured(
            &device,
            &queue,
            &bgl,
            &sampler,
            &uniform,
            1,
            1,
            &[255, 255, 255, 255],
        );
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("slice-atlas"),
            size: wgpu::Extent3d {
                width: ATLAS,
                height: ATLAS,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            atlas_tex.as_image_copy(),
            &self.atlas.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ATLAS * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: ATLAS,
                height: ATLAS,
                depth_or_array_layers: 1,
            },
        );
        self.atlas.dirty = false;
        let atlas_view = atlas_tex.create_view(&Default::default());
        let atlas_bind = make_bind_group(&device, &bgl, &sampler, &uniform, &atlas_view);
        let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("slice-verts"),
            size: (MAX_VERTS * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        write_view(&queue, &uniform, &config);
        window.request_redraw();
        self.gpu = Some(Gpu {
            window: Some(window),
            surface: Some(surface),
            adapter,
            device,
            queue,
            config,
            pipeline,
            bgl,
            sampler,
            uniform,
            vbuf,
            white,
            atlas_tex,
            atlas_bind,
            images: HashMap::new(),
            adapter_backend: info.backend.to_str().to_string(),
            adapter_name: info.name.clone(),
            adapter_driver: info.driver.clone(),
            adapter_driver_info: info.driver_info.clone(),
            adapter_device_type: device_type_str(info.device_type).to_string(),
            adapter_pick_reason,
        });
    }

    /// WebGPU/WebGL adapter and device requests are JS promises: they
    /// cannot be blocked on (pollster would park the only thread), so on
    /// wasm the requests run as a future polled from the event loop.
    /// Auto tries PRIMARY|GL first (WebGPU), then GL only (WebGL2).
    #[cfg(target_arch = "wasm32")]
    fn start_gpu_init(&mut self, el: &ActiveEventLoop) {
        if self.pending_gpu.is_some() || self.gpu.is_some() {
            return;
        }
        let window = create_app_window(el, &self.title).unwrap();
        eprintln!("SLICE_FAZ pencere {:.1} ms", self.t_main.elapsed().as_secs_f64() * 1e3);
        let wanted = self.wanted_backend;
        let fut = async move {
            // Creating a WebGPU surface claims the canvas ("webgpu" context),
            // after which WebGL2 can no longer get it. Chrome on Linux exposes
            // navigator.gpu with no adapter, so probe for an adapter first and
            // skip the WebGPU attempt when there is none.
            let attempts: Vec<wgpu::Backends> = match wanted {
                BackendChoice::Auto if !wgpu::util::is_browser_webgpu_supported().await => {
                    vec![wgpu::Backends::GL]
                }
                BackendChoice::Auto => {
                    vec![wgpu::Backends::PRIMARY | wgpu::Backends::GL, wgpu::Backends::GL]
                }
                BackendChoice::Gl => vec![wgpu::Backends::GL],
                BackendChoice::Vulkan => vec![wgpu::Backends::VULKAN],
            };
            let mut last_err = String::new();
            for backends in attempts {
                let inst = wgpu::Instance::new(wgpu::InstanceDescriptor {
                    backends,
                    ..wgpu::InstanceDescriptor::new_without_display_handle()
                });
                let surface = match inst.create_surface(window.clone()) {
                    Ok(s) => s,
                    Err(e) => {
                        last_err = e.to_string();
                        continue;
                    }
                };
                let adapter = match inst
                    .request_adapter(&wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::HighPerformance,
                        compatible_surface: Some(&surface),
                        force_fallback_adapter: false,
                        apply_limit_buckets: false,
                    })
                    .await
                {
                    Ok(a) => a,
                    Err(e) => {
                        last_err = e.to_string();
                        continue;
                    }
                };
                let caps = surface.get_capabilities(&adapter);
                if caps.formats.is_empty() || caps.alpha_modes.is_empty() || caps.present_modes.is_empty() {
                    last_err = "surface reports empty capabilities for the chosen adapter".to_string();
                    continue;
                }
                let device = adapter
                    .request_device(&wgpu::DeviceDescriptor {
                        label: None,
                        required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                            .using_resolution(adapter.limits()),
                        ..Default::default()
                    })
                    .await;
                match device {
                    Ok((device, queue)) => {
                        let pick_reason =
                            format!("web backends {backends:?} request_adapter HighPerformance");
                        return Ok((inst, window, surface, adapter, device, queue, pick_reason));
                    }
                    Err(e) => last_err = e.to_string(),
                }
            }
            Err(last_err)
        };
        self.pending_gpu = Some(Box::pin(fut));
    }

    #[cfg(target_arch = "wasm32")]
    fn poll_pending_gpu(&mut self) {
        struct NoopWake;
        impl std::task::Wake for NoopWake {
            fn wake(self: Arc<Self>) {}
        }
        let Some(mut fut) = self.pending_gpu.take() else {
            return;
        };
        let waker = std::task::Waker::from(Arc::new(NoopWake));
        let mut cx = std::task::Context::from_waker(&waker);
        match fut.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(Ok((inst, window, surface, adapter, device, queue, pick_reason))) => {
                eprintln!("SLICE_FAZ adaptor {:.1} ms", self.t_main.elapsed().as_secs_f64() * 1e3);
                eprintln!("SLICE_FAZ cihaz {:.1} ms", self.t_main.elapsed().as_secs_f64() * 1e3);
                self.instance = inst;
                self.finish_init_gpu(window, surface, adapter, device, queue, pick_reason);
            }
            std::task::Poll::Ready(Err(e)) => self.fail_adapter(&e),
            std::task::Poll::Pending => self.pending_gpu = Some(fut),
        }
    }

    /// Keep-device resume: fresh window/surface on the retained
    /// adapter/device. Empty capabilities or a vanished pipeline format
    /// count as incompatible; the caller then runs the full init path.
    fn recreate_surface_only(
        &mut self,
        el: &ActiveEventLoop,
    ) -> Result<(), (String, Option<Arc<Window>>)> {
        let window = create_app_window(el, &self.title).map_err(|e| (e, None))?;
        let (adapter, device, old_config) = {
            let g = self
                .gpu
                .as_ref()
                .ok_or_else(|| ("tutulan GPU yok".to_string(), Some(window.clone())))?;
            if g.surface.is_some() {
                return Err(("yüzey zaten mevcut".to_string(), Some(window)));
            }
            (g.adapter.clone(), g.device.clone(), g.config.clone())
        };
        let surface = self
            .instance
            .create_surface(window.clone())
            .map_err(|e| (e.to_string(), Some(window.clone())))?;
        let caps = surface.get_capabilities(&adapter);
        if caps.formats.is_empty() || caps.present_modes.is_empty() || caps.alpha_modes.is_empty() {
            return Err((
                "yeni yüzey tutulan adaptörle uyumsuz (boş yetenek)".to_string(),
                Some(window),
            ));
        }
        if !caps.formats.contains(&old_config.format) {
            return Err((
                format!(
                    "yeni yüzey tutulan pipeline biçimini desteklemiyor: {:?}",
                    old_config.format
                ),
                Some(window),
            ));
        }
        let size = window.inner_size();
        let mut config = old_config;
        config.width = size.width.max(1);
        config.height = size.height.max(1);
        if !caps.present_modes.contains(&config.present_mode) {
            config.present_mode = pick_present_mode(&caps);
        }
        if !caps.alpha_modes.contains(&config.alpha_mode) {
            config.alpha_mode = caps.alpha_modes[0];
        }
        surface.configure(&device, &config);
        let g = self
            .gpu
            .as_mut()
            .ok_or_else(|| ("tutulan GPU yok".to_string(), Some(window.clone())))?;
        write_view(&g.queue, &g.uniform, &config);
        g.window = Some(window.clone());
        g.surface = Some(surface);
        g.config = config;
        window.request_redraw();
        Ok(())
    }

    fn design_pos(&self, phys: (f64, f64)) -> Option<(f32, f32)> {
        let g = self.gpu.as_ref()?;
        let (s, ox, oy) = letterbox_params(g.config.width, g.config.height);
        Some((((phys.0 - ox as f64) / s as f64) as f32, ((phys.1 - oy as f64) / s as f64) as f32))
    }

    fn hit_choice(&self, design: (f32, f32)) -> Option<usize> {
        let (x, y) = design;
        choice_rects(self.game.frame())
            .iter()
            .position(|r| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3])
    }

    /// Returns true when the hovered choice changed.
    fn update_hover(&mut self) -> bool {
        let new = match self.pointer_phys {
            Some(p) => self.design_pos(p).and_then(|d| self.hit_choice(d)),
            None => None,
        };
        let changed = new != self.hover;
        self.hover = new;
        changed
    }

    fn choice_input(&self, idx: usize) -> Option<Input> {
        self.game
            .frame()
            .choices
            .get(idx)
            .filter(|c| c.enabled)
            .map(|c| Input::Choose(c.id.clone()))
    }

    fn send_input(&mut self, input: Input) {
        self.pending_since = Some(Instant::now());
        self.pending_loop = self.completed_loops;
        match self.game.input(input) {
            Ok(()) => self.local_error = None,
            Err(e) => {
                self.local_error = Some(format!("Hata: {e}"));
                self.dirty = true;
            }
        }
        self.sync_frame_change();
    }

    /// On a revision change: drain SFX, notify the audio callback, redraw.
    fn sync_frame_change(&mut self) {
        let (rev, music) = {
            let f = self.game.frame();
            (f.revision, f.music.clone())
        };
        if rev != self.last_seen_revision {
            self.last_seen_revision = rev;
            let sfx = self.game.take_sfx();
            if let Some(cb) = self.audio.as_mut() {
                cb(music.as_ref(), &sfx);
            }
            self.dirty = true;
        }
    }

    fn handle_release(&mut self) {
        // Mouse already fired on press; touch never sets this flag.
        if self.mouse_press_sent {
            self.mouse_press_sent = false;
            self.down_choice = None;
            self.pressed_choice = None;
            return;
        }
        let down = self.down_choice.take();
        self.pressed_choice = None;
        match down {
            Some(di) if Some(di) == self.hover => {
                if let Some(inp) = self.choice_input(di) {
                    self.send_input(inp);
                }
            }
            Some(_) => {}
            None => self.send_input(Input::Advance),
        }
    }

    /// Mouse press fires immediately; the matching release is then
    /// swallowed by `handle_release` via `mouse_press_sent`.
    fn handle_mouse_press(&mut self) {
        slice_audio::trace_mark_press();
        let input = match self.hover {
            Some(di) => self.choice_input(di),
            None => Some(Input::Advance),
        };
        match input {
            Some(inp) => {
                self.send_input(inp);
                self.mouse_press_sent = true;
                self.down_choice = None;
                self.pressed_choice = None;
            }
            None => self.mouse_press_sent = false,
        }
    }

    fn do_autoplay_input(&mut self) {
        let (ended, first_enabled) = {
            let f = self.game.frame();
            (
                f.ended,
                f.choices.iter().find(|c| c.enabled).map(|c| c.id.clone()),
            )
        };
        let input = if ended {
            Input::Restart
        } else if let Some(id) = first_enabled {
            Input::Choose(id)
        } else {
            Input::Advance
        };
        // Send before counting the finished loop so this input's latency
        // sample stays tagged with the finishing (warmup) loop.
        self.send_input(input);
        self.auto_inputs += 1;
        if ended {
            self.completed_loops += 1;
            if self.completed_loops >= self.loops_target {
                self.finish_after_present = true;
            }
        }
        if self.auto_inputs > self.max_auto_inputs {
            self.autoplay_aborted = true;
            self.finish_after_present = true;
        }
    }

    fn ensure_image_cpu(&mut self, path: &str) -> Option<Arc<CpuImage>> {
        if let Some(v) = self.cpu_images.get(path) {
            return v.clone();
        }
        let res = match self.assets.read(path) {
            Ok(bytes) => match image::load_from_memory(&bytes) {
                Ok(dyn_img) => {
                    let rgba = dyn_img.to_rgba8();
                    Some(Arc::new(CpuImage {
                        w: rgba.width(),
                        h: rgba.height(),
                        rgba: rgba.into_raw(),
                    }))
                }
                Err(e) => {
                    eprintln!("SLICE_HATA görsel çözülemedi ({path}): {e}");
                    None
                }
            },
            Err(e) => {
                eprintln!("SLICE_HATA görsel okunamadı ({path}): {e}");
                None
            }
        };
        self.cpu_images.insert(path.to_string(), res.clone());
        res
    }

    fn atlas_place(&mut self, key: CacheKey) -> Option<([u32; 4], [i32; 2], bool)> {
        if let Some(v) = self.atlas.placed.get(&key) {
            return *v;
        }
        let img = self.swash.get_image_uncached(&mut self.font_system, key)?;
        let (w, h) = (img.placement.width, img.placement.height);
        let result = if w == 0 || h == 0 {
            None
        } else {
            if self.atlas.sx + w + 1 > ATLAS {
                self.atlas.sx = 0;
                self.atlas.sy += self.atlas.shelf_h + 1;
                self.atlas.shelf_h = 0;
            }
            if self.atlas.sy + h >= ATLAS {
                if !self.atlas.overflow_warned {
                    self.atlas.overflow_warned = true;
                    eprintln!("SLICE_HATA glif atlası doldu; bazı harfler atlanacak");
                }
                None
            } else {
                let color = matches!(img.content, SwashContent::Color);
                let (sx, sy) = (self.atlas.sx, self.atlas.sy);
                for yy in 0..h {
                    for xx in 0..w {
                        let d = (((sy + yy) * ATLAS + sx + xx) * 4) as usize;
                        let px = match img.content {
                            SwashContent::Mask => {
                                let a = img.data[(yy * w + xx) as usize];
                                [255, 255, 255, a]
                            }
                            SwashContent::Color => {
                                let s = ((yy * w + xx) * 4) as usize;
                                [img.data[s], img.data[s + 1], img.data[s + 2], img.data[s + 3]]
                            }
                            SwashContent::SubpixelMask => {
                                let s = ((yy * w + xx) * 4) as usize;
                                [255, 255, 255, img.data[s + 1]]
                            }
                        };
                        self.atlas.data[d..d + 4].copy_from_slice(&px);
                    }
                }
                self.atlas.sx += w + 1;
                self.atlas.shelf_h = self.atlas.shelf_h.max(h);
                self.atlas.dirty = true;
                Some(([sx, sy, w, h], [img.placement.left, img.placement.top], color))
            }
        };
        self.atlas.placed.insert(key, result);
        result
    }

    fn glyphs_for(&mut self, text: &str, font_px: f32, width: f32) -> Vec<GlyphInst> {
        let key = format!("{font_px:.0}|{width:.0}|{text}");
        if let Some(v) = self.layout_cache.get(&key) {
            return v.clone();
        }
        let mut buf = Buffer::new(&mut self.font_system, Metrics::new(font_px, font_px * 1.3));
        buf.set_wrap(Wrap::WordOrGlyph);
        buf.set_size(Some(width), None);
        {
            let attrs = Attrs::new().family(Family::Name(&self.font_family));
            buf.set_text(text, &attrs, Shaping::Advanced, None);
        }
        buf.shape_until_scroll(&mut self.font_system, false);
        let mut out = Vec::new();
        for run in buf.layout_runs() {
            for g in run.glyphs {
                let pg = g.physical((0.0, 0.0), 1.0);
                if let Some((r, [left, top], color)) = self.atlas_place(pg.cache_key) {
                    let a = ATLAS as f32;
                    out.push(GlyphInst {
                        rect: [
                            (pg.x + left) as f32,
                            run.line_y + (pg.y - top) as f32,
                            r[2] as f32,
                            r[3] as f32,
                        ],
                        uv: [
                            r[0] as f32 / a,
                            r[1] as f32 / a,
                            (r[0] + r[2]) as f32 / a,
                            (r[1] + r[3]) as f32 / a,
                        ],
                        color,
                    });
                }
            }
        }
        self.layout_cache.insert(key, out.clone());
        out
    }

    fn text_extent(&mut self, text: &str, font_px: f32, width: f32) -> (f32, f32) {
        let insts = self.glyphs_for(text, font_px, width);
        let w = insts.iter().map(|g| g.rect[0] + g.rect[2]).fold(0.0f32, f32::max);
        let h = insts.iter().map(|g| g.rect[1] + g.rect[3]).fold(0.0f32, f32::max);
        (w, h)
    }

    /// Emits wrapped text (shadow pass + main pass). Returns laid-out height.
    #[allow(clippy::too_many_arguments)]
    fn emit_text(
        &mut self,
        batches: &mut Vec<BatchOut>,
        text: &str,
        font_px: f32,
        ox: f32,
        oy: f32,
        width: f32,
        tint: [f32; 4],
        center: bool,
    ) -> f32 {
        let insts = self.glyphs_for(text, font_px, width);
        let text_w = insts.iter().map(|g| g.rect[0] + g.rect[2]).fold(0.0f32, f32::max);
        let text_h = insts.iter().map(|g| g.rect[1] + g.rect[3]).fold(0.0f32, f32::max);
        let start_x = if center {
            ox + ((width - text_w) / 2.0).max(0.0)
        } else {
            ox
        };
        for pass in 0..2 {
            for g in &insts {
                let (off, color) = if pass == 0 {
                    if g.color {
                        continue;
                    }
                    (2.0, [0.0, 0.0, 0.0, 0.8 * tint[3]])
                } else if g.color {
                    (0.0, [1.0, 1.0, 1.0, tint[3]])
                } else {
                    (0.0, tint)
                };
                push_quad(
                    &mut self.verts,
                    batches,
                    &TexKey::Atlas,
                    [
                        start_x + g.rect[0] + off,
                        oy + g.rect[1] + off,
                        g.rect[2],
                        g.rect[3],
                    ],
                    g.uv,
                    color,
                    -1.0,
                );
            }
        }
        text_h
    }

    fn build_vertices(&mut self, frame: &Frame) -> Vec<BatchOut> {
        self.verts.clear();
        let mut batches: Vec<BatchOut> = Vec::new();
        let full = [0.0, 0.0, DESIGN_W, DESIGN_H];

        // Background (cover), or a plain dark design-area quad.
        match &frame.background {
            Some(bg) => {
                let path = slice_frame::asset_path(&bg.asset);
                match self.ensure_image_cpu(&path) {
                    Some(img) => push_quad(
                        &mut self.verts,
                        &mut batches,
                        &TexKey::Image(path),
                        full,
                        cover_uv(img.w, img.h),
                        [1.0, 1.0, 1.0, 1.0],
                        -1.0,
                    ),
                    None => push_quad(
                        &mut self.verts,
                        &mut batches,
                        &TexKey::White,
                        full,
                        [0.0, 0.0, 1.0, 1.0],
                        [0.05, 0.05, 0.08, 1.0],
                        -1.0,
                    ),
                }
            }
            None => push_quad(
                &mut self.verts,
                &mut batches,
                &TexKey::White,
                full,
                [0.0, 0.0, 1.0, 1.0],
                [0.05, 0.05, 0.08, 1.0],
                -1.0,
            ),
        }

        // Sprites, back to front; aspect preserved, flip/tint from the frame.
        for s in &frame.sprites {
            let path = slice_frame::asset_path(&s.image.asset);
            let Some(img) = self.ensure_image_cpu(&path) else {
                continue;
            };
            let h_px = s.height * DESIGN_H;
            let w_px = h_px * (img.w.max(1) as f32 / img.h.max(1) as f32);
            let rect = [
                s.x * DESIGN_W - w_px / 2.0,
                s.y_bottom * DESIGN_H - h_px,
                w_px,
                h_px,
            ];
            let uv = if s.flip_x {
                [1.0, 0.0, 0.0, 1.0]
            } else {
                [0.0, 0.0, 1.0, 1.0]
            };
            push_quad(&mut self.verts, &mut batches, &TexKey::Image(path), rect, uv, s.tint, -1.0);
        }

        // Textbox: translucent rounded box (radius in the shader), speaker
        // name in the frame's speaker color, wrapped body text below.
        if let Some(tb) = &frame.textbox {
            push_quad(
                &mut self.verts,
                &mut batches,
                &TexKey::White,
                BOX_RECT,
                [0.0, 0.0, 1.0, 1.0],
                [0.02, 0.03, 0.06, 0.62],
                18.0,
            );
            let inner_w = BOX_RECT[2] - 80.0;
            let mut body_y = BOX_RECT[1] + 36.0;
            if let Some(name) = &tb.speaker {
                if !name.is_empty() {
                    self.emit_text(
                        &mut batches,
                        name,
                        34.0,
                        BOX_RECT[0] + 40.0,
                        BOX_RECT[1] + 22.0,
                        inner_w,
                        tb.speaker_color,
                        false,
                    );
                    body_y = BOX_RECT[1] + 80.0;
                }
            }
            self.emit_text(
                &mut batches,
                &tb.text,
                40.0,
                BOX_RECT[0] + 40.0,
                body_y,
                inner_w,
                BODY_TINT,
                false,
            );
        }

        // Choice buttons: normal / hovered / pressed / locked (+ hint).
        let rects = choice_rects(frame);
        for (i, c) in frame.choices.iter().enumerate() {
            let r = rects[i];
            let color = if !c.enabled {
                [0.16, 0.16, 0.18, 0.72]
            } else if Some(i) == self.pressed_choice {
                [0.25, 0.35, 0.55, 0.95]
            } else if Some(i) == self.hover {
                [0.16, 0.22, 0.34, 0.88]
            } else {
                [0.08, 0.10, 0.16, 0.78]
            };
            push_quad(
                &mut self.verts,
                &mut batches,
                &TexKey::White,
                r,
                [0.0, 0.0, 1.0, 1.0],
                color,
                16.0,
            );
            let text_tint = if c.enabled {
                [1.0, 0.98, 0.92, 1.0]
            } else {
                [0.55, 0.55, 0.58, 0.9]
            };
            let hint_text = c
                .hint
                .clone()
                .or_else(|| (!c.enabled).then(|| "Kilitli".to_string()));
            let inner_w = r[2] - 80.0;
            let (_, main_h) = self.text_extent(&c.text, 36.0, inner_w);
            let hint_h = match &hint_text {
                Some(h) => self.text_extent(h, 27.0, inner_w).1 + 4.0,
                None => 0.0,
            };
            let mut ty = r[1] + ((r[3] - main_h - hint_h) / 2.0).max(6.0);
            self.emit_text(
                &mut batches,
                &c.text,
                36.0,
                r[0] + 40.0,
                ty,
                inner_w,
                text_tint,
                true,
            );
            ty += main_h + 4.0;
            if let Some(h) = &hint_text {
                self.emit_text(
                    &mut batches,
                    h,
                    27.0,
                    r[0] + 40.0,
                    ty,
                    inner_w,
                    [0.75, 0.78, 0.85, 0.9],
                    true,
                );
            }
        }

        // Notice strip (core notice, or the player's last input error).
        let notice = self.local_error.clone().or_else(|| frame.notice.clone());
        if let Some(text) = &notice {
            let (tw, _) = self.text_extent(text, 30.0, 1600.0);
            let w = (tw + 64.0).clamp(300.0, 1760.0);
            let strip = [(DESIGN_W - w) / 2.0, 28.0, w, 64.0];
            push_quad(
                &mut self.verts,
                &mut batches,
                &TexKey::White,
                strip,
                [0.0, 0.0, 1.0, 1.0],
                [0.05, 0.05, 0.08, 0.82],
                14.0,
            );
            self.emit_text(
                &mut batches,
                text,
                30.0,
                strip[0] + 32.0,
                strip[1] + 16.0,
                strip[2] - 64.0,
                BODY_TINT,
                true,
            );
        }

        // Ended screen.
        if frame.ended {
            push_quad(
                &mut self.verts,
                &mut batches,
                &TexKey::White,
                full,
                [0.0, 0.0, 1.0, 1.0],
                [0.0, 0.0, 0.0, 0.55],
                -1.0,
            );
            let panel = [460.0, 340.0, 1000.0, 400.0];
            push_quad(
                &mut self.verts,
                &mut batches,
                &TexKey::White,
                panel,
                [0.0, 0.0, 1.0, 1.0],
                [0.05, 0.06, 0.10, 0.92],
                24.0,
            );
            self.emit_text(
                &mut batches,
                "Hikâye bitti",
                56.0,
                panel[0] + 40.0,
                panel[1] + 110.0,
                panel[2] - 80.0,
                [0.85, 0.87, 0.92, 1.0],
                true,
            );
            self.emit_text(
                &mut batches,
                "Baştan başlamak için R tuşuna basın.",
                32.0,
                panel[0] + 40.0,
                panel[1] + 240.0,
                panel[2] - 80.0,
                [0.85, 0.87, 0.92, 1.0],
                true,
            );
        }

        batches
    }

    fn render(&mut self, el: &ActiveEventLoop) {
        if self.suspended {
            return;
        }
        if !self.dirty {
            self.idle_suppressed += 1;
            return;
        }
        {
            let Some(g) = self.gpu.as_ref() else { return };
            if g.surface.is_none() || g.window.is_none() {
                return;
            }
        }
        let t_work = Instant::now();
        let frame = self.game.frame().clone();
        let surf_size = {
            let g = self.gpu.as_ref().unwrap();
            (g.config.width, g.config.height)
        };
        let clean = self.last_presented_revision == Some(frame.revision)
            && self.last_presented_hover == self.hover
            && self.last_presented_size == Some(surf_size);
        let clean = clean
            && self.last_presented_pressed == self.pressed_choice
            && self.last_presented_local_error.as_deref() == self.local_error.as_deref();
        if clean && !self.finish_after_present {
            self.idle_suppressed += 1;
            self.dirty = false;
            return;
        }
        let batches = self.build_vertices(&frame);

        // CPU images still missing on the GPU (decoded once, cached).
        let mut seen: Vec<String> = Vec::new();
        for b in &batches {
            if let TexKey::Image(p) = &b.tex {
                if !seen.contains(p) {
                    seen.push(p.clone());
                }
            }
        }
        let missing: Vec<(String, Arc<CpuImage>)> = {
            let g = self.gpu.as_ref().unwrap();
            seen.iter()
                .filter(|p| !g.images.contains_key(*p))
                .filter_map(|p| {
                    self.cpu_images
                        .get(p)
                        .cloned()
                        .flatten()
                        .map(|img| (p.clone(), img))
                })
                .collect()
        };
        let atlas_upload = if self.atlas.dirty {
            Some(self.atlas.data.clone())
        } else {
            None
        };
        let verts = std::mem::take(&mut self.verts);

        let presented = {
            let gpu = self.gpu.as_mut().unwrap();
            for (key, img) in &missing {
                let tex = create_textured(
                    &gpu.device,
                    &gpu.queue,
                    &gpu.bgl,
                    &gpu.sampler,
                    &gpu.uniform,
                    img.w,
                    img.h,
                    &img.rgba,
                );
                gpu.images.insert(key.clone(), tex);
            }
            if let Some(data) = &atlas_upload {
                gpu.queue.write_texture(
                    gpu.atlas_tex.as_image_copy(),
                    data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(ATLAS * 4),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: ATLAS,
                        height: ATLAS,
                        depth_or_array_layers: 1,
                    },
                );
            }
            let window = gpu.window.clone().unwrap();
            let st = match gpu.surface.as_ref().unwrap().get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(s)
                | wgpu::CurrentSurfaceTexture::Suboptimal(s) => s,
                _ => {
                    let cfg = gpu.config.clone();
                    gpu.surface
                        .as_ref()
                        .unwrap()
                        .configure(&gpu.device, &cfg);
                    window.request_redraw();
                    self.dirty = true;
                    self.verts = verts;
                    return;
                }
            };
            gpu.queue
                .write_buffer(&gpu.vbuf, 0, bytemuck::cast_slice(&verts));
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            {
                let view = st.texture.create_view(&Default::default());
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                rp.set_pipeline(&gpu.pipeline);
                rp.set_vertex_buffer(0, gpu.vbuf.slice(..));
                for b in &batches {
                    let bind = match &b.tex {
                        TexKey::Image(p) => &gpu.images[p].bind,
                        TexKey::White => &gpu.white.bind,
                        TexKey::Atlas => &gpu.atlas_bind,
                    };
                    rp.set_bind_group(0, bind, &[]);
                    rp.draw(b.first..b.first + b.count, 0..1);
                }
            }
            let _ = gpu.queue.submit([enc.finish()]);
            window.pre_present_notify();
            gpu.queue.present(st);
            true
        };
        let _ = presented;
        self.verts = verts;
        if atlas_upload.is_some() {
            self.atlas.dirty = false;
        }

        let now = Instant::now();
        self.frames_presented += 1;
        if clean {
            self.frames_presented_while_idle += 1;
        }
        if self.t_first.is_none() {
            self.t_first = Some(now);
            self.startup_ms = (now - self.t_main).as_secs_f64() * 1e3;
        } else if self.skip_next {
            // First frame after a resume: the gap is not a frame cost.
            self.skip_next = false;
        } else {
            self.draw_samples
                .push((self.completed_loops, (now - t_work).as_secs_f64() * 1e3));
        }
        if let Some(since) = self.pending_since.take() {
            self.input_samples
                .push((self.pending_loop, since.elapsed().as_secs_f64() * 1e3));
        }
        self.last_presented_revision = Some(frame.revision);
        self.last_presented_hover = self.hover;
        self.last_presented_size = Some(surf_size);
        self.last_presented_pressed = self.pressed_choice;
        self.last_presented_local_error = self.local_error.clone();
        self.dirty = false;

        if self.finish_after_present {
            self.emit_report(el);
        }
    }

    fn emit_report(&mut self, el: &ActiveEventLoop) {
        if self.reported {
            return;
        }
        self.reported = true;
        self.finish_after_present = false;
        let (
            backend,
            adapter,
            driver,
            driver_info,
            device_type,
            pick_reason,
            present_mode,
            surface,
        ) = match &self.gpu {
            Some(g) => (
                g.adapter_backend.clone(),
                g.adapter_name.clone(),
                g.adapter_driver.clone(),
                g.adapter_driver_info.clone(),
                g.adapter_device_type.clone(),
                g.adapter_pick_reason.clone(),
                format!("{:?}", g.config.present_mode),
                (g.config.width, g.config.height),
            ),
            None => (
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                (0, 0),
            ),
        };
        let report = serde_json::json!({
            "kind": "slice-player-autoplay",
            "requested_backend": self.wanted_backend.as_str(),
            "adapter_backend": backend,
            "adapter_name": adapter,
            "adapter_driver": driver,
            "adapter_driver_info": driver_info,
            "adapter_device_type": device_type,
            "adapter_pick_reason": pick_reason,
            "auto_fell_back_to_gl": self.auto_fell_back_to_gl,
            "keep_device": self.keep_device,
            "present_mode": present_mode,
            "surface": [surface.0, surface.1],
            "startup_to_first_frame_ms": (self.startup_ms * 100.0).round() / 100.0,
            "input_to_present_ms": stats_json(&filtered(&self.input_samples)),
            "frame_work_ms": stats_json(&filtered(&self.draw_samples)),
            "frames_presented": self.frames_presented,
            "frames_presented_while_idle": self.frames_presented_while_idle,
            "idle_redraw_requests_suppressed": self.idle_suppressed,
            "autoplay_loops_completed": self.completed_loops,
            "autoplay_inputs": self.auto_inputs,
            "autoplay_aborted": self.autoplay_aborted,
            "warmup_loops_skipped": if self.loops_target > 1 { 1 } else { 0 },
            "vm_hwm_mb": vm_hwm_mb(),
            "target_arch_wasm32": cfg!(target_arch = "wasm32"),
        });
        let text = serde_json::to_string(&report).unwrap();
        println!("SLICE_REPORT {text}");
        log::info!("SLICE_REPORT {text}");
        #[cfg(target_arch = "wasm32")]
        if let Some(w) = web_sys::window() {
            if let Ok(v) = js_sys::JSON::parse(&text) {
                let _ = js_sys::Reflect::set(
                    &w,
                    &wasm_bindgen::JsValue::from_str("__sliceReport"),
                    &v,
                );
            }
            web_sys::console::log_1(&wasm_bindgen::JsValue::from_str(&format!(
                "SLICE_REPORT {text}"
            )));
        }
        if let Ok(p) = std::env::var("SLICE_OUT") {
            let _ = std::fs::write(&p, &text);
        }
        // Desktop exits so pc-run.sh finishes; on Android the process stays
        // alive for the lifecycle steps of android-run.sh (which then
        // force-stops it).
        if !cfg!(target_os = "android") && !cfg!(target_arch = "wasm32") {
            el.exit();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let surfaceless_retained = matches!(self.gpu.as_ref(), Some(g) if g.surface.is_none());
        let is_resume = self.t_first.is_some();
        if surfaceless_retained && self.keep_device {
            if is_resume {
                self.skip_next = true;
            }
            match self.recreate_surface_only(el) {
                Ok(()) => {}
                Err((reason, window)) => {
                    log::warn!("keep_device surface-only resume failed ({reason}); full reinit");
                    eprintln!("SLICE_HATA keep_device yüzey yenileme başarısız, tam yeniden kurulum: {reason}");
                    self.gpu = None;
                    self.init_gpu_with_window(el, window);
                }
            }
        } else if self.gpu.is_none() || surfaceless_retained {
            if is_resume {
                self.skip_next = true;
            }
            #[cfg(target_arch = "wasm32")]
            {
                self.start_gpu_init(el);
                self.poll_pending_gpu();
            }
            #[cfg(not(target_arch = "wasm32"))]
            self.init_gpu(el);
        }
        if self.suspended {
            if let Some(cb) = self.audio_lifecycle.as_mut() {
                cb(false);
            }
        }
        self.suspended = false;
        self.last_presented_revision = None;
        self.last_presented_hover = None;
        self.last_presented_size = None;
        self.last_presented_pressed = None;
        self.last_presented_local_error = None;
        self.dirty = true;
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        self.poll_pending_gpu();
        if self.suspended {
            el.set_control_flow(ControlFlow::Wait);
            return;
        }
        let now = Instant::now();
        // Tick the core with real elapsed time (capped); drawing stays
        // revision-gated, so an idle screen costs no presents.
        let dt = self
            .last_tick
            .map(|t| now.duration_since(t).as_secs_f32().min(0.1))
            .unwrap_or(0.0);
        self.last_tick = Some(now);
        if dt > 0.0 {
            self.game.tick(dt);
            self.sync_frame_change();
        }
        self.maybe_report_audio_output();
        if self.autoplay && !self.reported && now >= self.next_auto {
            self.do_autoplay_input();
            self.next_auto = Instant::now() + Duration::from_millis(400);
        }
        let mut deadline = now + Duration::from_millis(100);
        if self.autoplay && !self.reported {
            deadline = deadline.min(self.next_auto);
        }
        #[cfg(target_arch = "wasm32")]
        if self.pending_gpu.is_some() {
            deadline = deadline.min(now + Duration::from_millis(16));
        }
        el.set_control_flow(ControlFlow::WaitUntil(deadline));
        if self.dirty && !self.redraw_requested {
            if let Some(g) = self.gpu.as_ref() {
                if let Some(w) = &g.window {
                    w.request_redraw();
                    self.redraw_requested = true;
                }
            }
        }
    }

    fn suspended(&mut self, _el: &ActiveEventLoop) {
        self.suspended = true;
        if let Some(cb) = self.audio_lifecycle.as_mut() {
            cb(true);
        }
        self.redraw_requested = false;
        if self.keep_device {
            // Keep instance/adapter/device/queue/pipelines/textures; drop
            // only surface, then window (surface first disconnects the
            // ANativeWindow).
            if let Some(g) = self.gpu.as_mut() {
                g.surface = None;
                g.window = None;
            }
        } else {
            self.gpu = None;
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        #[cfg(target_arch = "wasm32")]
        self.poll_pending_gpu();
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                if let Some(g) = self.gpu.as_mut() {
                    g.config.width = s.width.max(1);
                    g.config.height = s.height.max(1);
                    if let Some(surf) = &g.surface {
                        surf.configure(&g.device, &g.config);
                    }
                    write_view(&g.queue, &g.uniform, &g.config);
                }
                self.dirty = true;
            }
            WindowEvent::RedrawRequested => {
                self.redraw_requested = false;
                self.render(el);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer_phys = Some((position.x, position.y));
                if self.update_hover() {
                    self.dirty = true;
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer_phys = None;
                self.hover = None;
                self.pressed_choice = None;
                self.dirty = true;
            }
            WindowEvent::MouseInput {
                state, button, ..
            } if button == MouseButton::Left => match state {
                ElementState::Pressed => {
                    self.update_hover();
                    self.down_choice = self.hover;
                    self.pressed_choice = self.hover;
                    self.dirty = true;
                    self.handle_mouse_press();
                }
                ElementState::Released => self.handle_release(),
            },
            WindowEvent::Touch(t) => match t.phase {
                TouchPhase::Started => {
                    self.pointer_phys = Some((t.location.x, t.location.y));
                    self.update_hover();
                    self.down_choice = self.hover;
                    self.pressed_choice = self.hover;
                    self.dirty = true;
                }
                TouchPhase::Moved => {
                    self.pointer_phys = Some((t.location.x, t.location.y));
                    if self.update_hover() {
                        self.dirty = true;
                    }
                }
                TouchPhase::Ended => {
                    self.pointer_phys = Some((t.location.x, t.location.y));
                    self.update_hover();
                    self.handle_release();
                }
                TouchPhase::Cancelled => {
                    self.down_choice = None;
                    self.pressed_choice = None;
                    self.dirty = true;
                }
            },
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                let code = match event.physical_key {
                    PhysicalKey::Code(c) => c,
                    _ => return,
                };
                let choice = |idx: usize, app: &App| app.choice_input(idx);
                let input = match code {
                    KeyCode::Space | KeyCode::Enter | KeyCode::NumpadEnter => {
                        Some(Input::Advance)
                    }
                    KeyCode::Digit1 | KeyCode::Numpad1 => choice(0, self),
                    KeyCode::Digit2 | KeyCode::Numpad2 => choice(1, self),
                    KeyCode::Digit3 | KeyCode::Numpad3 => choice(2, self),
                    KeyCode::Digit4 | KeyCode::Numpad4 => choice(3, self),
                    KeyCode::Digit5 | KeyCode::Numpad5 => choice(4, self),
                    KeyCode::Digit6 | KeyCode::Numpad6 => choice(5, self),
                    KeyCode::Digit7 | KeyCode::Numpad7 => choice(6, self),
                    KeyCode::Digit8 | KeyCode::Numpad8 => choice(7, self),
                    KeyCode::Digit9 | KeyCode::Numpad9 => choice(8, self),
                    KeyCode::F5 => Some(Input::Save(1)),
                    KeyCode::F9 => Some(Input::Load(1)),
                    KeyCode::KeyR => Some(Input::Restart),
                    _ => None,
                };
                if let Some(inp) = input {
                    self.send_input(inp);
                }
            }
            _ => {}
        }
    }
}

/// Builds the game: a pre-built game from `wire_slice` if present, else
/// the factory in `opts` (or the demo when no factory is set). The second
/// return value is `true` when loading failed and an `ErrorGame` was
/// built instead; the failure is logged (`SLICE_HATA`) here, once.
fn build_game(opts: &mut PlayerOptions, assets: Arc<dyn AssetSource>) -> (Box<dyn Game>, bool) {
    if let Some(game) = opts.built_game.take() {
        let load_failed = opts.game_load_failed;
        opts.game_load_failed = false;
        return (game, load_failed);
    }
    let save = opts.save_dir.clone();
    if let Err(e) = std::fs::create_dir_all(&save) {
        eprintln!("SLICE_HATA kayıt dizini açılamadı ({}): {e}", save.display());
    }
    match opts.game_factory.take() {
        Some(f) => match f(assets, save) {
            Ok(game) => (game, false),
            Err(e) => {
                log::error!("oyun yüklenemedi: {e}");
                eprintln!("SLICE_HATA oyun yüklenemedi: {e}");
                (Box::new(ErrorGame::new(e)), true)
            }
        },
        None => (Box::new(DemoGame::new()), false),
    }
}

fn run_inner(
    ev: EventLoop<()>,
    game: Box<dyn Game>,
    assets: Arc<dyn AssetSource>,
    opts: PlayerOptions,
) {
    let t_main = Instant::now();
    let wanted_backend = match cfg_var("SLICE_BACKEND").as_deref().map(str::trim) {
        None => BackendChoice::Auto,
        Some(v) => match BackendChoice::parse(v) {
            Some(c) => c,
            None => {
                eprintln!("SLICE_HATA geçersiz SLICE_BACKEND={v:?} (beklenen: vulkan, gl veya auto)");
                std::process::exit(2);
            }
        },
    };
    let keep_device = cfg_var("SLICE_KEEP_DEVICE").is_none_or(|v| v.trim() != "0");
    let autoplay = cfg_var("SLICE_AUTOPLAY").is_some_and(|v| v.trim() == "1");
    let loops_target: u32 = cfg_var("SLICE_LOOPS")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(3)
        .max(1);
    let (font_system, font_family) = load_font(&assets);
    eprintln!("SLICE_FAZ yazi_tipi {:.1} ms", t_main.elapsed().as_secs_f64() * 1e3);

    // The display handle is required for presenting with the GL backend
    // (especially Wayland); SLICE_BACKEND is applied after the env-based
    // descriptor so it wins over any WGPU_BACKEND.
    #[cfg(not(target_arch = "wasm32"))]
    let mut desc =
        wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(ev.owned_display_handle()));
    #[cfg(target_arch = "wasm32")]
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wanted_backend.backends();
    // Android auto probe: a multi-backend instance creates a Vulkan surface
    // first, connecting the ANativeWindow; a later GL surface then fails
    // with EGL_BAD_ALLOC. Probe Vulkan surfaceless and build single-backend.
    #[cfg(target_os = "android")]
    if matches!(wanted_backend, BackendChoice::Auto) {
        let probe = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let has_vk =
            pollster::block_on(probe.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .is_ok();
        desc.backends = if has_vk {
            wgpu::Backends::VULKAN
        } else {
            wgpu::Backends::GL
        };
        log::info!("auto backend probe: vulkan={has_vk} -> {:?}", desc.backends);
    }
    let instance = wgpu::Instance::new(desc);
    eprintln!("SLICE_FAZ instance {:.1} ms", t_main.elapsed().as_secs_f64() * 1e3);

    let mut app = App {
        game,
        assets,
        audio: opts.audio,
        audio_lifecycle: opts.audio_lifecycle,
        audio_stats: opts.audio_stats,
        audio_output_reported: false,
        title: opts.title,
        t_main,
        instance,
        wanted_backend,
        auto_fell_back_to_gl: false,
        keep_device,
        gpu: None,
        suspended: false,
        font_system,
        swash: SwashCache::new(),
        font_family,
        atlas: Atlas::new(),
        layout_cache: HashMap::new(),
        cpu_images: HashMap::new(),
        verts: Vec::new(),
        pointer_phys: None,
        hover: None,
        pressed_choice: None,
        down_choice: None,
        mouse_press_sent: false,
        dirty: true,
        redraw_requested: false,
        skip_next: false,
        local_error: None,
        last_seen_revision: u64::MAX,
        last_presented_revision: None,
        last_presented_hover: None,
        last_presented_size: None,
        last_presented_pressed: None,
        last_presented_local_error: None,
        t_first: None,
        startup_ms: 0.0,
        last_tick: None,
        pending_since: None,
        pending_loop: 0,
        input_samples: Vec::new(),
        draw_samples: Vec::new(),
        frames_presented: 0,
        frames_presented_while_idle: 0,
        idle_suppressed: 0,
        autoplay,
        loops_target,
        completed_loops: 0,
        auto_inputs: 0,
        max_auto_inputs: loops_target.saturating_mul(64).saturating_add(64),
        next_auto: t_main + Duration::from_millis(400),
        finish_after_present: false,
        autoplay_aborted: false,
        reported: false,
        #[cfg(target_arch = "wasm32")]
        pending_gpu: None,
    };
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(e) = ev.run_app(&mut app) {
        eprintln!("SLICE_HATA olay döngüsü hatası: {e}");
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys as _;
        ev.spawn_app(app);
    }
}

/// Web entry point called from `web/index.html` after `wasm-bindgen`
/// init. Uses the embedded game files (`web_assets`) and the in-memory
/// save backend; autoplay comes from the `?autoplay=N` URL parameter.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn run_web() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&format!(
            "SLICE_HATA {info}"
        )));
    }));
    let assets: Arc<dyn AssetSource> = Arc::new(web_assets::WebAssetSource);
    let mut opts = PlayerOptions::new(PathBuf::from("saves"));
    wire_slice(&mut opts, &assets);
    let (game, _load_failed) = build_game(&mut opts, assets.clone());
    let ev = EventLoop::new().unwrap();
    run_inner(ev, game, assets, opts);
}

/// Plays `game` with `assets` until the window closes (or autoplay ends).
pub fn run(game: Box<dyn Game>, assets: Arc<dyn AssetSource>, opts: PlayerOptions) {
    let ev = EventLoop::new().unwrap();
    run_inner(ev, game, assets, opts);
}

/// Builds the game through `opts.game_factory` (see `core_factory`), then
/// plays it. Used by the desktop binary for `--game <dir>`. Returns `true`
/// when the game could not be loaded and an `ErrorGame` was shown instead.
/// By the time this returns, `run_inner` has dropped `App` (and with it
/// the audio closures), so the caller may safely exit with code 3.
pub fn run_from_factory(assets: Arc<dyn AssetSource>, mut opts: PlayerOptions) -> bool {
    let (game, load_failed) = build_game(&mut opts, assets.clone());
    run(game, assets, opts);
    load_failed
}

/// APK `assets/` source for Android. `AAssetManager::open` already opens
/// relative to the APK `assets/` root, and the build script packages the
/// whole `game/` directory there with `aapt2 -A`, so game-root-relative
/// paths are passed through unchanged — no `assets/` prefix.
#[cfg(target_os = "android")]
struct AndroidAssetSource {
    mgr: winit::platform::android::activity::ndk::asset::AssetManager,
}

#[cfg(target_os = "android")]
impl AssetSource for AndroidAssetSource {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        use std::io::Read as _;
        let c = std::ffi::CString::new(path)
            .map_err(|_| format!("{path}: geçersiz varlık yolu"))?;
        let mut asset = self
            .mgr
            .open(&c)
            .ok_or_else(|| format!("{path}: APK varlığı bulunamadı"))?;
        let mut buf = Vec::new();
        asset
            .read_to_end(&mut buf)
            .map_err(|e| format!("{path}: {e}"))?;
        Ok(buf)
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("slice"),
    );
    let assets: Arc<dyn AssetSource> = Arc::new(AndroidAssetSource {
        mgr: app.asset_manager(),
    });
    let save_dir = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("."));
    let mut opts = PlayerOptions::new(save_dir);
    // wire_slice builds the game first and opens audio only on success;
    // on failure an ErrorGame is ready and no audio thread exists. The
    // process is never exited here — the error stays on screen.
    wire_slice(&mut opts, &assets);
    let (game, _load_failed) = build_game(&mut opts, assets.clone());
    let ev = EventLoop::builder()
        .with_android_app(app)
        .build()
        .unwrap();
    run_inner(ev, game, assets, opts);
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    fn candidate(name: &str, vendor: u32, device: u32, pci_bus_id: &str) -> AdapterCandidateInfo {
        AdapterCandidateInfo {
            name: name.to_string(),
            vendor,
            device,
            pci_bus_id: pci_bus_id.to_string(),
        }
    }

    fn connected(pci_bus_id: &str, vendor: u32, device: u32) -> ConnectedGpuInfo {
        ConnectedGpuInfo {
            pci_bus_id: pci_bus_id.to_string(),
            vendor,
            device,
        }
    }

    #[test]
    fn connected_bus_id_wins_over_enumeration_order() {
        // Panel wired to the discrete NVIDIA card while the integrated
        // Radeon enumerates first: the bus id must decide.
        let candidates = vec![
            candidate("AMD Radeon(TM) Graphics", 0x1002, 0x164e, "0000:07:00.0"),
            candidate("NVIDIA GeForce RTX 5070", 0x10de, 0x2d18, "0000:01:00.0"),
        ];
        let connected = vec![connected("0000:01:00.0", 0x10de, 0x2d18)];
        assert_eq!(
            connected_display_adapter_index(&candidates, &connected),
            Some(1)
        );
    }

    #[test]
    fn vendor_device_fallback_when_bus_id_missing() {
        // No PCI bus id on the candidate (e.g. GL): low 16 bits decide,
        // higher backend-specific bits are ignored.
        let candidates = vec![
            candidate("AMD Radeon(TM) Graphics", 0x1002, 0x164e, ""),
            candidate("NVIDIA GeForce RTX 5070", 0x1234_10de, 0xaabb_2d18, ""),
        ];
        let connected = vec![connected("0000:01:00.0", 0x10de, 0x2d18)];
        assert_eq!(
            connected_display_adapter_index(&candidates, &connected),
            Some(1)
        );
    }

    #[test]
    fn no_connected_match_returns_none() {
        let candidates = vec![
            candidate("AMD Radeon(TM) Graphics", 0x1002, 0x164e, "0000:07:00.0"),
            candidate("NVIDIA GeForce RTX 5070", 0x1002, 0x164e, "0000:07:00.0"),
        ];
        // No connected display reported.
        assert_eq!(connected_display_adapter_index(&candidates, &[]), None);
        // Connected card is not among the candidates.
        let other = vec![connected("0000:3b:00.0", 0x8086, 0x1234)];
        assert_eq!(
            connected_display_adapter_index(&candidates, &other),
            None
        );
        // Zero vendor/device (GL-style info) never matches.
        let gl = vec![candidate("GL adapter", 0, 0, "")];
        let nvidia = vec![connected("0000:01:00.0", 0x10de, 0x2d18)];
        assert_eq!(connected_display_adapter_index(&gl, &nvidia), None);
    }

    #[test]
    fn slice_gpu_parsing_and_name_fragment() {
        assert_eq!(parse_slice_gpu(None), SliceGpuPref::Auto);
        assert_eq!(parse_slice_gpu(Some("  ")), SliceGpuPref::Auto);
        assert_eq!(parse_slice_gpu(Some(" LOW ")), SliceGpuPref::Low);
        assert_eq!(parse_slice_gpu(Some("High")), SliceGpuPref::High);
        assert_eq!(
            parse_slice_gpu(Some("5070")),
            SliceGpuPref::Name("5070".to_string())
        );
        let candidates = vec![
            candidate("AMD Radeon(TM) Graphics", 0x1002, 0x164e, "0000:07:00.0"),
            candidate("NVIDIA GeForce RTX 5070", 0x10de, 0x2d18, "0000:01:00.0"),
        ];
        assert_eq!(name_fragment_adapter_index(&candidates, "radeon"), Some(0));
        assert_eq!(
            name_fragment_adapter_index(&candidates, "GEFORCE"),
            Some(1)
        );
        assert_eq!(name_fragment_adapter_index(&candidates, ""), None);
        assert_eq!(name_fragment_adapter_index(&candidates, "intel"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn drm_sysfs_connected_connector_yields_its_pci_card() {
        let root = std::env::temp_dir().join(format!("slice-drm-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // NVIDIA card: PCI 0000:01:00.0, connector connected.
        let pci = root.join("pci/0000:01:00.0");
        std::fs::create_dir_all(pci.join("drm/card1")).unwrap();
        std::fs::write(pci.join("vendor"), "0x10de\n").unwrap();
        std::fs::write(pci.join("device"), "0x2d18\n").unwrap();
        let conn = root.join("class/card1-eDP-1");
        std::fs::create_dir_all(&conn).unwrap();
        std::fs::write(conn.join("status"), "connected\n").unwrap();
        std::os::unix::fs::symlink(
            "../../pci/0000:01:00.0/drm/card1",
            conn.join("device"),
        )
        .unwrap();
        // AMD card, connector disconnected: must be ignored.
        let amd = root.join("pci/0000:07:00.0");
        std::fs::create_dir_all(amd.join("drm/card0")).unwrap();
        std::fs::write(amd.join("vendor"), "0x1002\n").unwrap();
        std::fs::write(amd.join("device"), "0x164e\n").unwrap();
        let conn0 = root.join("class/card0-eDP-2");
        std::fs::create_dir_all(&conn0).unwrap();
        std::fs::write(conn0.join("status"), "disconnected\n").unwrap();
        std::os::unix::fs::symlink(
            "../../pci/0000:07:00.0/drm/card0",
            conn0.join("device"),
        )
        .unwrap();

        let got = connected_gpus_from_drm_at(&root.join("class"));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(got, vec![connected("0000:01:00.0", 0x10de, 0x2d18)]);
    }
}
