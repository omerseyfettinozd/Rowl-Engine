//! K4 adayı A: wgpu + winit.
//!
//! wgpu 31 API notes (verified against the wgpu-31.0.1 and
//! wgpu-types-31.0.1 sources under ~/.cargo/registry/src):
//! `InstanceDescriptor` has `new_with_display_handle_from_env`
//! and a public `backends` field; `AdapterInfo` exposes name/backend/driver/
//! driver_info/device_type; `TextureFormat::is_srgb()` was renamed to
//! `has_srgb_suffix()`; `TextureDescriptor` gained the
//! `texture_binding_view_dimension` field; `Queue::submit` returns
//! `Option<SubmissionIndex>`; `Device::poll` takes `PollType::Wait`;
//! `BufferSlice::get_mapped_range()` returns `Result<BufferView, MapRangeError>`.
//!
//! K19 surface-only resume (RT_KEEP_DEVICE=1 / debug.rt.keep_device=1):
//! on `suspended` only the surface (and the window handle that owns the
//! ANativeWindow) is dropped; instance, adapter, device, queue, pipelines,
//! bind groups/textures and the vertex buffer are retained in `Gpu`.
//! On `resumed` a new window is created and only `create_surface` +
//! `get_capabilities` compatibility check + `configure` run on the retained
//! adapter/device. If the new surface is incompatible with the retained
//! adapter (empty `get_capabilities` formats/present_modes, or the format
//! the retained pipeline was built for is no longer offered), the retained
//! GPU is dropped and the code falls back to the full `init_gpu` path
//! (including the Android auto Vulkan->GL fallback), reported as
//! `"full_reinit": true` in that lifecycle entry. With keep_device off
//! (the default) the old behaviour is kept verbatim for A/B comparison:
//! `surface_only` and `full_reinit` stay false and `surface_recreate_ms`
//! remains the full init duration.
//!
//! Suspend timing: on Android lifecycle timestamps use CLOCK_BOOTTIME
//! (includes suspend time) instead of `Instant` (CLOCK_MONOTONIC, stops in
//! deep sleep), so `suspended_duration_ms` stays correct across a real
//! suspend. The `libc` crate is not a direct dependency of wgpu-app, so
//! `clock_gettime` is declared with a local FFI block (the same symbol and
//! pattern already used for `__system_property_get` in `cfg_var`); this
//! avoids a Cargo.toml change. CLOCK_BOOTTIME is 7 on Linux/Android.
//! On non-Android targets `Instant` is used unchanged.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use common::{Frame, Recorder, Scene, Vertex};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

/// Backend requested via RT_BACKEND (desktop) or debug.rt.backend (Android).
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

/// Adapter facts written to the JSON report.
struct AdapterReport {
    name: String,
    backend: String,
    driver: String,
    driver_info: String,
    device_type: String,
}

/// One suspend/resume cycle. `suspend_ms` and `resume_ms` are event
/// timestamps in milliseconds since `t_main`; `surface_drop_ms` is the
/// time spent dropping the GPU/surface in `suspended` (in keep_device
/// mode: only the surface/window drop); `surface_recreate_ms` is the
/// duration of the resume path in `resumed` (surface-only path when
/// `surface_only` is true, full `init_gpu` duration otherwise);
/// `first_frame_after_resume_ms` runs from the `resumed` event to the
/// first successfully presented frame after it. `full_reinit` is true
/// only when a keep_device surface-only attempt was made and failed, so
/// the retained GPU was dropped and the full init ran instead.
struct LifecycleEntry {
    suspend_ms: f64,
    surface_drop_ms: f64,
    resume_ms: Option<f64>,
    surface_recreate_ms: Option<f64>,
    surface_only: bool,
    full_reinit: bool,
    first_frame_after_resume_ms: Option<f64>,
    frames_at_suspend: u64,
    frames_while_suspended: u64,
}

struct Gpu {
    // Both are `None` only while suspended in keep_device mode: the
    // surface and its window are dropped, everything below is retained.
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    shot_pipeline: Option<wgpu::RenderPipeline>,
    shot_path: Option<PathBuf>,
    groups: Vec<wgpu::BindGroup>,
    vbuf: wgpu::Buffer,
    adapter_name: String,
    adapter_report: AdapterReport,
}

struct App {
    t_main: Instant,
    /// CLOCK_BOOTTIME (seconds) captured next to `t_main` on Android;
    /// NaN when unavailable (always NaN-valued on desktop, where the
    /// field is unused and `Instant` drives lifecycle timestamps).
    #[allow(dead_code)]
    boot_start_s: f64,
    scene: Option<Scene>,
    gpu: Option<Gpu>,
    frame: Frame,
    rec: Recorder,
    t_first: Option<Instant>,
    last_present: Option<Instant>,
    startup_ms: f64,
    startup_exec_ms: Option<f64>,
    seconds: f64,
    instance: wgpu::Instance,
    unthrottled: bool,
    scene_ms: f64,
    gpu_ms: f64,
    resumes: u64,
    skip_next: bool,
    frames_after_resume: u64,
    lifecycle: Vec<LifecycleEntry>,
    open_suspend: Option<usize>,
    pending_first_frame: Option<(usize, f64)>,
    suspended: bool,
    frames_presented: u64,
    wanted_backend: BackendChoice,
    auto_fell_back_to_gl: bool,
    keep_device: bool,
    shot_desktop: Option<PathBuf>,
    shot_android: bool,
    shot_time: f32,
    shot_done: bool,
}

const MAX_VERTS: u64 = 64 * 1024;
/// Scene time used for RT_SHOT when RT_FREEZE is not set (full text, as in
/// the existing t2.45 screenshots).
const SHOT_DEFAULT_TIME: f32 = 2.45;

#[cfg(target_os = "android")]
#[repr(C)]
struct Timespec {
    tv_sec: std::ffi::c_long,
    tv_nsec: std::ffi::c_long,
}

/// CLOCK_BOOTTIME from <time.h> on Linux/Android: like CLOCK_MONOTONIC
/// but includes time spent in suspend.
#[cfg(target_os = "android")]
const CLOCK_BOOTTIME: std::ffi::c_int = 7;

/// Seconds since boot on the CLOCK_BOOTTIME clock, or None when the
/// call fails / the platform has no such clock (desktop).
#[cfg(target_os = "android")]
fn boot_time_s() -> Option<f64> {
    unsafe extern "C" {
        fn clock_gettime(clk_id: std::ffi::c_int, tp: *mut Timespec) -> std::ffi::c_int;
    }
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    let rc = unsafe { clock_gettime(CLOCK_BOOTTIME, &mut ts) };
    if rc != 0 {
        return None;
    }
    Some(ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9)
}

#[cfg(not(target_os = "android"))]
fn boot_time_s() -> Option<f64> {
    None
}

/// Milliseconds since `t_main` on the lifecycle clock: CLOCK_BOOTTIME
/// based on Android (so a suspend interval is fully counted), plain
/// `Instant` elapsed everywhere else.
fn lifecycle_now_ms(t_main: Instant, boot_start_s: f64) -> f64 {
    #[cfg(target_os = "android")]
    {
        if boot_start_s.is_finite() {
            if let Some(now) = boot_time_s() {
                return (now - boot_start_s) * 1e3;
            }
        }
    }
    t_main.elapsed().as_secs_f64() * 1e3
}

fn create_app_window(el: &ActiveEventLoop) -> Result<Arc<Window>, String> {
    let attrs = Window::default_attributes()
        .with_title("rt-wgpu")
        .with_inner_size(winit::dpi::PhysicalSize::new(1920, 1080))
        .with_resizable(false);
    el.create_window(attrs).map(Arc::new).map_err(|e| e.to_string())
}

fn surface_and_adapter(
    instance: &wgpu::Instance,
    window: &Arc<Window>,
    force_fail: bool,
) -> Result<(wgpu::Surface<'static>, wgpu::Adapter), String> {
    let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
    if force_fail {
        return Err("forced failure (RT_FORCE_VK_FAIL)".into());
    }
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|e| e.to_string())?;
    // An adapter can pass request_adapter yet report no usable formats for this
    // surface; treat that as a failure so the Android auto path can fall back to GL.
    let caps = surface.get_capabilities(&adapter);
    if caps.formats.is_empty() || caps.alpha_modes.is_empty() || caps.present_modes.is_empty() {
        return Err("surface reports empty capabilities for the chosen adapter".into());
    }
    Ok((surface, adapter))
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

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn opt_ms(value: Option<f64>) -> String {
    match value {
        Some(v) => format!("{v:.2}"),
        None => "null".to_string(),
    }
}

fn lifecycle_json(entries: &[LifecycleEntry]) -> String {
    let items: Vec<String> = entries
        .iter()
        .map(|e| {
            let suspended_duration_ms = e.resume_ms.map(|r| r - e.suspend_ms);
            format!(
                "{{\"suspend_ms\": {:.2}, \"resume_ms\": {}, \"surface_drop_ms\": {:.2}, \"surface_recreate_ms\": {}, \"surface_only\": {}, \"full_reinit\": {}, \"first_frame_after_resume_ms\": {}, \"suspended_duration_ms\": {}, \"frames_while_suspended\": {}}}",
                e.suspend_ms,
                opt_ms(e.resume_ms),
                e.surface_drop_ms,
                opt_ms(e.surface_recreate_ms),
                e.surface_only,
                e.full_reinit,
                opt_ms(e.first_frame_after_resume_ms),
                opt_ms(suspended_duration_ms),
                e.frames_while_suspended,
            )
        })
        .collect();
    format!("[{}]", items.join(", "))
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
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4],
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

/// Render one frozen frame to an offscreen Rgba8UnormSrgb texture (same
/// format on both backends), read it back and save it as PNG. The fixed
/// offscreen format keeps Vulkan and GL captures pixel-comparable without
/// depending on the surface format each driver prefers.
#[allow(clippy::too_many_arguments)]
fn capture_shot(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &wgpu::RenderPipeline,
    groups: &[wgpu::BindGroup],
    vbuf: &wgpu::Buffer,
    scene: &Scene,
    t: f32,
    width: u32,
    height: u32,
    path: &Path,
) -> Result<(), String> {
    let mut frame = Frame::default();
    scene.build_frame(t, &mut frame);
    queue.write_buffer(vbuf, 0, bytemuck::cast_slice(&frame.verts));

    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shot-target"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    // Texture-to-buffer copies require 256-byte aligned rows.
    let row_bytes = width * 4;
    let padded = row_bytes.next_multiple_of(256);
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shot-staging"),
        size: (padded * height) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("shot") });
    {
        let view = target.create_view(&Default::default());
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        rp.set_pipeline(pipeline);
        rp.set_vertex_buffer(0, vbuf.slice(..));
        for b in &frame.batches {
            rp.set_bind_group(0, &groups[b.tex], &[]);
            rp.draw(b.first..b.first + b.count, 0..1);
        }
    }
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: None },
        },
        size,
    );
    let submission = queue.submit([enc.finish()]);

    let (tx, rx) = std::sync::mpsc::channel::<Result<(), wgpu::BufferAsyncError>>();
    staging.slice(..).map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = device
        .poll(wgpu::PollType::Wait { submission_index: submission, timeout: None })
        .map_err(|e| format!("cihaz poll hatası: {e:?}"))?;
    match rx.recv() {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(format!("staging buffer haritalanamadı: {e}")),
        Err(_) => return Err("staging buffer harita geri çağrısı alınamadı".to_string()),
    }

    let mut pixels = Vec::with_capacity((row_bytes * height) as usize);
    {
        let mapped = staging
            .slice(..)
            .get_mapped_range()
            .map_err(|e| format!("haritalı aralık alınamadı: {e}"))?;
        for row in 0..height {
            let start = (row * padded) as usize;
            pixels.extend_from_slice(&mapped[start..start + row_bytes as usize]);
        }
    }
    staging.unmap();

    let image = image::RgbaImage::from_raw(width, height, pixels)
        .ok_or_else(|| "piksel boyutu görüntü boyutuyla uyumsuz".to_string())?;
    image::DynamicImage::ImageRgba8(image)
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| format!("PNG yazılamadı ({}): {e}", path.display()))
}

impl App {
    fn fail_adapter(&self, e: &str) -> ! {
        let msg = format!(
            "İstenen arka uç '{}' için uygun GPU adaptörü bulunamadı: {e}",
            self.wanted_backend.as_str()
        );
        eprintln!("RT_HATA {msg}");
        log::error!("{msg}");
        panic!("{msg}");
    }

    fn init_gpu(&mut self, el: &ActiveEventLoop) {
        self.init_gpu_with_window(el, None);
    }

    fn init_gpu_with_window(&mut self, el: &ActiveEventLoop, window: Option<Arc<Window>>) {
        let window = match window {
            Some(w) => w,
            None => create_app_window(el).unwrap(),
        };
        // Android auto: the probe picked Vulkan without a surface. If the Vulkan
        // surface/adapter still fails, drop it (vkDestroySurfaceKHR disconnects the
        // ANativeWindow) and retry once on a GL-only instance.
        // `debug.rt.force_vk_fail=1` simulates that failure after creating the surface.
        let force_vk_fail = cfg_var("RT_FORCE_VK_FAIL").is_some_and(|v| v.trim() == "1");
        let auto_android = cfg!(target_os = "android") && matches!(self.wanted_backend, BackendChoice::Auto);
        let (surface, adapter) = match surface_and_adapter(&self.instance, &window, force_vk_fail && auto_android) {
            Ok(v) => v,
            Err(first) if auto_android => {
                log::warn!("auto: vulkan surface/adapter failed ({first}); falling back to GL");
                self.auto_fell_back_to_gl = true;
                let mut d = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(el.owned_display_handle()));
                d.backends = wgpu::Backends::GL;
                self.instance = wgpu::Instance::new(d);
                surface_and_adapter(&self.instance, &window, false).unwrap_or_else(|e| self.fail_adapter(&e))
            }
            Err(e) => self.fail_adapter(&e),
        };
        let info = adapter.get_info();
        let adapter_name = format!("{} ({:?})", info.name, info.backend);
        let adapter_report = AdapterReport {
            name: info.name.clone(),
            backend: info.backend.to_str().to_string(),
            driver: info.driver.clone(),
            driver_info: info.driver_info.clone(),
            device_type: device_type_str(info.device_type).to_string(),
        };
        tracing::info!(target: "rowl.render", adapter = %adapter_name, "gpu.adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: None,
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .unwrap();

        // Screenshot output path. On Android the value of RT_SHOT only
        // switches the feature on; the file always lands in the app's
        // internal files directory as shot-<actual-backend>.png.
        #[cfg(target_os = "android")]
        let shot_path: Option<PathBuf> = if self.shot_android {
            use winit::platform::android::ActiveEventLoopExtAndroid;
            let dir = el
                .android_app()
                .internal_data_path()
                .unwrap_or_else(|| PathBuf::from("."));
            Some(dir.join(format!("shot-{}.png", info.backend.to_str())))
        } else {
            self.shot_desktop.clone()
        };
        #[cfg(not(target_os = "android"))]
        let shot_path: Option<PathBuf> = self.shot_desktop.clone();

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| f.has_srgb_suffix()).unwrap_or(caps.formats[0]);
        let vsync = cfg_var("RT_VSYNC").is_some_and(|v| v == "1");
        log::info!("present modes: {:?}", caps.present_modes);
        eprintln!("present modes: {:?}", caps.present_modes);
        let immediate = caps.present_modes.contains(&wgpu::PresentMode::Immediate);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: if vsync { wgpu::PresentMode::AutoVsync } else if immediate { wgpu::PresentMode::Immediate } else { wgpu::PresentMode::AutoNoVsync },
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::include_wgsl!("../../common/src/quad.wgsl"));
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
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = make_pipeline(&device, &layout, &shader, format);
        // Offscreen twin of the surface pipeline, only when a shot was asked for.
        let shot_pipeline = shot_path
            .as_ref()
            .map(|_| make_pipeline(&device, &layout, &shader, wgpu::TextureFormat::Rgba8UnormSrgb));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let scene = self.scene.as_ref().unwrap();
        let groups = scene
            .textures()
            .iter()
            .map(|t| {
                let size = wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 };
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
                    &t.rgba,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(t.w * 4), rows_per_image: None },
                    size,
                );
                let view = tex.create_view(&Default::default());
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    ],
                })
            })
            .collect();
        let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: MAX_VERTS * std::mem::size_of::<Vertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        window.request_redraw();
        self.gpu = Some(Gpu {
            window: Some(window),
            surface: Some(surface),
            adapter,
            device,
            queue,
            config,
            pipeline,
            shot_pipeline,
            shot_path,
            groups,
            vbuf,
            adapter_name,
            adapter_report,
        });
    }

    /// K19 surface-only resume: create a fresh window/surface on the
    /// retained adapter/device and configure it; no new device, queue,
    /// pipeline or texture uploads. Returns the elapsed milliseconds
    /// (window creation + create_surface + capability check + configure).
    /// On failure returns the reason plus the window created here (when
    /// window creation itself succeeded) so the caller can run the full
    /// init on that same window after the failed surface was dropped --
    /// the same disconnect-then-retry order as the auto GL fallback.
    /// Compatibility is verified with `get_capabilities` on the retained
    /// adapter: empty formats/present_modes/alpha_modes, or the retained
    /// pipeline's format no longer being offered, counts as incompatible
    /// (wgpu-types documents empty vectors as the incompatible case).
    fn recreate_surface_only(
        &mut self,
        el: &ActiveEventLoop,
    ) -> Result<f64, (String, Option<Arc<Window>>)> {
        let t0 = Instant::now();
        let window = create_app_window(el).map_err(|e| (e, None))?;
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
                "yeni yüzey tutulan adaptörle uyumsuz (boş yetenk)".to_string(),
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
        let vsync = cfg_var("RT_VSYNC").is_some_and(|v| v == "1");
        let immediate = caps.present_modes.contains(&wgpu::PresentMode::Immediate);
        let mut config = old_config;
        config.width = size.width.max(1);
        config.height = size.height.max(1);
        if !caps.present_modes.contains(&config.present_mode) {
            config.present_mode = if vsync {
                wgpu::PresentMode::AutoVsync
            } else if immediate {
                wgpu::PresentMode::Immediate
            } else {
                wgpu::PresentMode::AutoNoVsync
            };
        }
        if !caps.alpha_modes.contains(&config.alpha_mode) {
            config.alpha_mode = caps.alpha_modes[0];
        }
        surface.configure(&device, &config);
        let g = self
            .gpu
            .as_mut()
            .ok_or_else(|| ("tutulan GPU yok".to_string(), Some(window.clone())))?;
        g.window = Some(window.clone());
        g.surface = Some(surface);
        g.config = config;
        window.request_redraw();
        Ok(t0.elapsed().as_secs_f64() * 1e3)
    }

    fn render(&mut self, el: &ActiveEventLoop) {
        // No drawing while suspended: the presented-frame counter must
        // stay put between `suspended` and `resumed`.
        if self.suspended {
            return;
        }
        let t_work = Instant::now();
        let Some(g) = self.gpu.as_mut() else { return };
        // Surfaceless retained GPU (keep_device, between suspended and
        // resumed) has nothing to present to.
        let (Some(surface), Some(window)) = (&g.surface, &g.window) else { return };
        let scene = self.scene.as_ref().unwrap();
        let t = self.t_first.map_or(0.0, |f| f.elapsed().as_secs_f32());
        scene.build_frame(t, &mut self.frame);

        let st = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(s) | wgpu::CurrentSurfaceTexture::Suboptimal(s) => s,
            _ => {
                surface.configure(&g.device, &g.config);
                window.request_redraw();
                return;
            }
        };
        let view = st.texture.create_view(&Default::default());
        g.queue.write_buffer(&g.vbuf, 0, bytemuck::cast_slice(&self.frame.verts));
        let mut enc = g.device.create_command_encoder(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            rp.set_pipeline(&g.pipeline);
            rp.set_vertex_buffer(0, g.vbuf.slice(..));
            for b in &self.frame.batches {
                rp.set_bind_group(0, &g.groups[b.tex], &[]);
                rp.draw(b.first..b.first + b.count, 0..1);
            }
        }
        let _ = g.queue.submit([enc.finish()]);
        window.pre_present_notify();
        g.queue.present(st);
        let now = Instant::now();
        self.frames_presented += 1;
        // First presented frame after a resume: stamp the lifecycle entry
        // before any report logic below can read it.
        if let Some((idx, resumed_at_ms)) = self.pending_first_frame.take() {
            let first_frame_ms =
                (lifecycle_now_ms(self.t_main, self.boot_start_s) - resumed_at_ms).max(0.0);
            if let Some(entry) = self.lifecycle.get_mut(idx) {
                entry.first_frame_after_resume_ms = Some(first_frame_ms);
            }
        }

        if self.t_first.is_none() {
            self.t_first = Some(now);
            self.startup_ms = (now - self.t_main).as_secs_f64() * 1e3;
            self.startup_exec_ms = common::since_exec_ms();
            tracing::info!(target: "rowl.render", startup_ms = self.startup_ms, "frame.first");
            // One frozen PNG on the first frame: the first frame is not
            // recorded by the Recorder, so the capture poll does not
            // pollute the measurement.
            if !self.shot_done {
                self.shot_done = true;
                if let (Some(path), Some(pipe)) = (&g.shot_path, &g.shot_pipeline) {
                    let (w, h) = (g.config.width, g.config.height);
                    match capture_shot(&g.device, &g.queue, pipe, &g.groups, &g.vbuf, scene, self.shot_time, w, h, path) {
                        Ok(()) => log::info!("RT_SHOT kaydedildi: {} ({}x{})", path.display(), w, h),
                        Err(e) => {
                            eprintln!("RT_HATA ekran görüntüsü kaydedilemedi: {e}");
                            log::error!("RT_SHOT hata: {e}");
                        }
                    }
                }
            }
        } else if self.skip_next {
            // Askıdan dönüşteki ilk kare: aradaki boşluk kare süresi değildir.
            self.skip_next = false;
            log::info!("RT_EVENT first frame after resume #{}", self.resumes);
        } else {
            self.rec.work_ms.push((now - t_work).as_secs_f64() * 1e3);
            self.rec.frames_ms.push((now - self.last_present.unwrap()).as_secs_f64() * 1e3);
            if self.resumes > 0 {
                self.frames_after_resume += 1;
            }
        }
        self.last_present = Some(now);

        if (now - self.t_first.unwrap()).as_secs_f64() >= self.seconds {
            let lifecycle = lifecycle_json(&self.lifecycle);
            let extra = format!(
                ",\n  \"scene_init_ms\": {:.2},\n  \"gpu_window_init_ms\": {:.2},\n  \"present_mode\": \"{:?}\",\n  \"resumes\": {},\n  \"frames_after_resume\": {},\n  \"adapter_backend\": \"{}\",\n  \"adapter_name\": \"{}\",\n  \"adapter_driver\": \"{}\",\n  \"adapter_driver_info\": \"{}\",\n  \"adapter_device_type\": \"{}\",\n  \"requested_backend\": \"{}\",\n  \"auto_fell_back_to_gl\": {},\n  \"keep_device\": {},\n  \"lifecycle\": {}",
                self.scene_ms,
                self.gpu_ms,
                g.config.present_mode,
                self.resumes,
                self.frames_after_resume,
                json_escape(&g.adapter_report.backend),
                json_escape(&g.adapter_report.name),
                json_escape(&g.adapter_report.driver),
                json_escape(&g.adapter_report.driver_info),
                json_escape(&g.adapter_report.device_type),
                self.wanted_backend.as_str(),
                self.auto_fell_back_to_gl,
                self.keep_device,
                lifecycle,
            );
            let rep = self.rec.report(
                "wgpu+winit",
                &g.adapter_name,
                (g.config.width, g.config.height),
                self.startup_ms,
                self.startup_exec_ms,
                &scene.text_stats,
                &extra,
            );
            tracing::info!(target: "rowl.render", frames = self.rec.frames_ms.len(), "run.end");
            emit(&rep);
            el.exit();
            return;
        }
        if !self.unthrottled {
            window.request_redraw();
        }
    }
}

/// Ayar: önce ortam değişkeni; Android'de `adb shell setprop debug.rt.<ad> <değer>`.
fn cfg_var(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name) {
        return Some(v);
    }
    #[cfg(target_os = "android")]
    {
        unsafe extern "C" {
            fn __system_property_get(name: *const std::ffi::c_char, value: *mut std::ffi::c_char) -> i32;
        }
        let key = std::ffi::CString::new(format!("debug.rt.{}", name.trim_start_matches("RT_").to_lowercase())).ok()?;
        let mut buf = [0 as std::ffi::c_char; 92];
        let n = unsafe { __system_property_get(key.as_ptr(), buf.as_mut_ptr()) };
        if n > 0 {
            return Some(unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned());
        }
    }
    None
}

fn emit(rep: &str) {
    match std::env::var("RT_OUT") {
        Ok(p) => std::fs::write(p, rep).unwrap(),
        Err(_) => print!("{rep}"),
    }
    log::info!("RT_REPORT {}", rep.replace('\n', " "));
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let resume_started_ms = lifecycle_now_ms(self.t_main, self.boot_start_s);
        if self.scene.is_none() {
            let t = Instant::now();
            self.scene = Some(Scene::new());
            self.scene_ms = t.elapsed().as_secs_f64() * 1e3;
        }
        let mut surface_only = false;
        let mut full_reinit = false;
        let mut surface_recreate_ms: Option<f64> = None;
        let surfaceless_retained = matches!(self.gpu.as_ref(), Some(g) if g.surface.is_none());
        let is_resume = self.t_first.is_some();
        if surfaceless_retained && self.keep_device {
            if is_resume {
                self.resumes += 1;
                self.skip_next = true;
                log::info!("RT_EVENT resumed #{}", self.resumes);
                tracing::info!(target: "rowl.render", n = self.resumes, "app.resumed");
            }
            match self.recreate_surface_only(el) {
                Ok(ms) => {
                    surface_only = true;
                    surface_recreate_ms = Some(ms);
                    self.gpu_ms = ms;
                    log::info!(
                        "RT_EVENT surface_only resumed #{} surface_recreate_ms={ms:.2}",
                        self.resumes
                    );
                    tracing::info!(target: "rowl.render", n = self.resumes, surface_recreate_ms = ms, "app.resumed.surface_only");
                }
                Err((reason, window)) => {
                    full_reinit = true;
                    log::warn!(
                        "keep_device: surface-only resume failed ({reason}); falling back to full reinit"
                    );
                    eprintln!("RT_HATA keep_device yüzey yenileme başarısız, tam yeniden kurulum: {reason}");
                    // The failed surface was dropped when recreate_surface_only
                    // returned; now drop the retained device as well and run
                    // the full init (with its auto GL fallback) on the window
                    // created for the attempt, exactly like a fresh resume.
                    self.gpu = None;
                    let t = Instant::now();
                    self.init_gpu_with_window(el, window);
                    let ms = t.elapsed().as_secs_f64() * 1e3;
                    surface_recreate_ms = Some(ms);
                    self.gpu_ms = ms;
                }
            }
        } else if self.gpu.is_none() || surfaceless_retained {
            if is_resume {
                self.resumes += 1;
                self.skip_next = true;
                log::info!("RT_EVENT resumed #{}", self.resumes);
                tracing::info!(target: "rowl.render", n = self.resumes, "app.resumed");
            }
            let t = Instant::now();
            self.init_gpu(el);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            surface_recreate_ms = Some(ms);
            self.gpu_ms = ms;
        }
        if let Some(ms) = surface_recreate_ms {
            if let Some(idx) = self.open_suspend.take() {
                let frames_while_suspended = self
                    .frames_presented
                    .saturating_sub(self.lifecycle[idx].frames_at_suspend);
                if let Some(entry) = self.lifecycle.get_mut(idx) {
                    entry.resume_ms = Some(resume_started_ms);
                    entry.surface_recreate_ms = Some(ms);
                    entry.surface_only = surface_only;
                    entry.full_reinit = full_reinit;
                    entry.frames_while_suspended = frames_while_suspended;
                }
                self.pending_first_frame = Some((idx, resume_started_ms));
            }
        }
        self.suspended = false;
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // Wayland'da winit RedrawRequested'i kare geri çağrısına (ekran tazelemesine) bağlar;
        // gerçek kare maliyetini ölçmek için döngüyü buradan sürüyoruz.
        if self.unthrottled && self.gpu.is_some() && !self.suspended {
            el.set_control_flow(winit::event_loop::ControlFlow::Poll);
            self.render(el);
        }
    }

    fn suspended(&mut self, _el: &ActiveEventLoop) {
        let suspend_ms = lifecycle_now_ms(self.t_main, self.boot_start_s);
        self.suspended = true;
        // A resume that never produced a frame stays null in the report.
        self.pending_first_frame = None;
        let t_drop = Instant::now();
        if self.keep_device {
            // Keep instance/adapter/device/queue/pipelines/textures alive;
            // drop only the surface, then its window (the surface holds a
            // clone of the window handle, so this order disconnects the
            // ANativeWindow before the window object itself goes away).
            if let Some(g) = self.gpu.as_mut() {
                g.surface = None;
                g.window = None;
            }
        } else {
            self.gpu = None;
        }
        let surface_drop_ms = t_drop.elapsed().as_secs_f64() * 1e3;
        if self.open_suspend.is_none() {
            self.lifecycle.push(LifecycleEntry {
                suspend_ms,
                surface_drop_ms,
                resume_ms: None,
                surface_recreate_ms: None,
                surface_only: false,
                full_reinit: false,
                first_frame_after_resume_ms: None,
                frames_at_suspend: self.frames_presented,
                frames_while_suspended: 0,
            });
            self.open_suspend = Some(self.lifecycle.len() - 1);
        }
        log::info!(
            "RT_EVENT suspended suspend_ms={suspend_ms:.2} surface_drop_ms={surface_drop_ms:.2} frames={}",
            self.frames_presented
        );
        tracing::info!(target: "rowl.render", suspend_ms = suspend_ms, surface_drop_ms = surface_drop_ms, keep_device = self.keep_device, "app.suspended");
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                if let Some(g) = self.gpu.as_mut() {
                    g.config.width = s.width.max(1);
                    g.config.height = s.height.max(1);
                    if let Some(surf) = &g.surface {
                        surf.configure(&g.device, &g.config);
                    }
                }
            }
            WindowEvent::RedrawRequested if !self.unthrottled || self.t_first.is_none() => self.render(el),
            _ => {}
        }
    }
}

pub fn run(ev: EventLoop<()>) {
    let t_main = Instant::now();
    let boot_start_s = boot_time_s().unwrap_or(f64::NAN);
    common::init_tracing();
    // RT_SECONDS on desktop; on Android debug.rt.seconds via cfg_var.
    let seconds = cfg_var("RT_SECONDS").and_then(|s| s.parse().ok()).unwrap_or(10.0);

    // RT_BACKEND (or debug.rt.backend on Android): vulkan | gl | auto.
    let wanted_backend = match cfg_var("RT_BACKEND").as_deref().map(str::trim) {
        None => BackendChoice::Auto,
        Some(v) => match BackendChoice::parse(v) {
            Some(c) => c,
            None => {
                eprintln!("RT_HATA geçersiz RT_BACKEND={v:?} (beklenen: vulkan, gl veya auto)");
                std::process::exit(2);
            }
        },
    };

    // K19: RT_KEEP_DEVICE (or debug.rt.keep_device on Android) = 1 keeps
    // the device across suspend and renews only the surface on resume.
    // Unset/0 keeps the old full-reinit behaviour so A/B runs differ
    // only by this flag.
    let keep_device = cfg_var("RT_KEEP_DEVICE").is_some_and(|v| v.trim() == "1");

    // RT_SHOT: desktop takes the PNG path from the value; on Android any
    // non-empty value (e.g. "1") enables shot-<backend>.png in files dir.
    let shot_raw = cfg_var("RT_SHOT").filter(|v| !v.trim().is_empty() && v.trim() != "0");
    #[cfg(target_os = "android")]
    let (shot_desktop, shot_android): (Option<PathBuf>, bool) = (None, shot_raw.is_some());
    #[cfg(not(target_os = "android"))]
    let (shot_desktop, shot_android): (Option<PathBuf>, bool) = (shot_raw.map(PathBuf::from), false);
    // Frozen scene time for the shot; RT_FREEZE wins, else full-text time.
    let shot_time = cfg_var("RT_FREEZE")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(SHOT_DEFAULT_TIME);

    // The display handle is required for presenting with the GL backend
    // (especially Wayland); RT_BACKEND is applied after the env-based
    // descriptor so it wins over any WGPU_BACKEND.
    let mut desc = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(ev.owned_display_handle()));
    desc.backends = wanted_backend.backends();
    // Android: a multi-backend instance creates a Vulkan surface first, and the
    // Android Vulkan loader connects the ANativeWindow in vkCreateAndroidSurfaceKHR.
    // If the GL adapter is then chosen, eglCreateWindowSurface fails with
    // EGL_BAD_ALLOC ("already connected"). So in auto mode probe Vulkan without a
    // surface and build a single-backend instance.
    #[cfg(target_os = "android")]
    if matches!(wanted_backend, BackendChoice::Auto) {
        let probe = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let has_vk = pollster::block_on(probe.request_adapter(&wgpu::RequestAdapterOptions::default())).is_ok();
        desc.backends = if has_vk { wgpu::Backends::VULKAN } else { wgpu::Backends::GL };
        log::info!("auto backend probe: vulkan={has_vk} -> {:?}", desc.backends);
    }
    let instance = wgpu::Instance::new(desc);

    let mut app = App {
        t_main,
        boot_start_s,
        scene: None,
        gpu: None,
        frame: Frame::default(),
        rec: Recorder::default(),
        t_first: None,
        last_present: None,
        startup_ms: 0.0,
        startup_exec_ms: None,
        seconds,
        instance,
        scene_ms: 0.0,
        gpu_ms: 0.0,
        resumes: 0,
        skip_next: false,
        frames_after_resume: 0,
        lifecycle: Vec::new(),
        open_suspend: None,
        pending_first_frame: None,
        suspended: false,
        frames_presented: 0,
        unthrottled: !cfg_var("RT_VSYNC").is_some_and(|v| v == "1"),
        wanted_backend,
        auto_fell_back_to_gl: false,
        keep_device,
        shot_desktop,
        shot_android,
        shot_time,
        shot_done: false,
    };
    ev.run_app(&mut app).unwrap();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("rt"));
    let ev = EventLoop::builder().with_android_app(app).build().unwrap();
    run(ev);
}
