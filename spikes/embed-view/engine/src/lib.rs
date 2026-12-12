//! Rowl Engine K24 — penceresiz wgpu 30 motoru (cdylib).
//! C ABI (ADR 0003): rowl_view_create, rowl_view_resize, rowl_view_set_field,
//! rowl_view_render_copy, rowl_view_adapter_info, rowl_view_destroy, rowl_last_error.
//! Android native kip: rowl_view_create_android_surface, rowl_view_render_present,
//! rowl_view_surface_resize.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use common::{Frame, Scene, Vertex};
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};
use wgpu::util::DeviceExt;

/// wgpu 30'da satır hizalaması 256 bayt.
const COPY_BYTES_PER_ROW_ALIGNMENT: u32 = 256;

/// İşaret karesi boyutu (piksel).
pub const MARKER_SIZE: u32 = 48;

#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowlStatus {
    Ok = 0,
    InvalidHandle = 5,
    InvalidUtf8 = 6,
    BufferTooSmall = 7,
    Panic = 8,
    InvalidArgument = 9,
    GpuError = 10,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowlFrameTimings {
    pub render_ms: f64,
    pub readback_ms: f64,
    pub total_ms: f64,
    pub frame_index: u64,
}

/// ANativeWindow pointer wrapper - Android UI thread'de kullanıldığı için Send/Sync güvenli.
/// Sadece bu modül içinde oluşturulur ve destroy edilir.
struct NativeWindowPtr(*mut c_void);

unsafe impl Send for NativeWindowPtr {}
unsafe impl Sync for NativeWindowPtr {}

impl NativeWindowPtr {
    fn new(ptr: *mut c_void) -> Self {
        Self(ptr)
    }
    fn as_ptr(&self) -> *mut c_void {
        self.0
    }
}

/// Yüzey modu: kopya (CPU okuma) veya yerel (Android SurfaceView vb.).
enum SurfaceMode {
    /// rowl_view_render_copy ile CPU'ya kopyalama.
    Copy {
        target_texture: wgpu::Texture,
        target_view: wgpu::TextureView,
        readback_buffer: wgpu::Buffer,
    },
    /// Masaüstü Linux: dışa aktarılan Vulkan belleğine çizer; Avalonia aynı belleği içe alır (kopya yok).
    #[cfg(all(unix, not(target_os = "android")))]
    Shared {
        target_view: wgpu::TextureView,
        _texture: wgpu::Texture,
    },
    /// rowl_view_render_present ile doğrudan yüzeye present.
    #[cfg(target_os = "android")]
    Native {
        surface: wgpu::Surface<'static>,
        surface_config: wgpu::SurfaceConfiguration,
        native_window: NativeWindowPtr, // ANativeWindow* - destroy'da release için
    },
}

/// GPU tarafı durumu tutan yapı.
struct View {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_groups: Vec<wgpu::BindGroup>,
    vertex_buffer: wgpu::Buffer,
    viewport_buffer: wgpu::Buffer,
    width: u32,
    height: u32,
    marker_x: f32, // 0.0 - 1.0 arası
    frame_index: u64,
    adapter_info: String,
    scene: Scene,
    frame: Frame,
    surface_mode: SurfaceMode,
}

impl View {
    /// Yüzey moduna göre yeniden boyutlandırma.
    fn resize(&mut self, width: u32, height: u32) -> Result<(), RowlStatus> {
        self.width = width;
        self.height = height;

        match &mut self.surface_mode {
            SurfaceMode::Copy {
                target_texture,
                target_view,
                readback_buffer,
            } => {
                // Hedef doku: RENDER_ATTACHMENT | COPY_SRC
                let new_texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("rowl_embed target"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let new_view = new_texture.create_view(&wgpu::TextureViewDescriptor::default());

                // Okuma tamponu: MAP_READ | COPY_DST, satır hizalaması 256 bayt
                let bytes_per_row = width * 4;
                let aligned_bytes_per_row = bytes_per_row.div_ceil(COPY_BYTES_PER_ROW_ALIGNMENT) * COPY_BYTES_PER_ROW_ALIGNMENT;
                let buffer_size = (aligned_bytes_per_row * height) as u64;

                let new_readback_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("rowl_embed readback"),
                    size: buffer_size,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });

                *target_texture = new_texture;
                *target_view = new_view;
                *readback_buffer = new_readback_buffer;
            }
            #[cfg(target_os = "android")]
            SurfaceMode::Native {
                surface,
                surface_config,
                native_window: _,
            } => {
                surface_config.width = width;
                surface_config.height = height;
                surface.configure(&self.device, surface_config);
            }
            #[cfg(all(unix, not(target_os = "android")))]
            SurfaceMode::Shared { .. } => {
                // Paylaşılan bellek boyutu sabit (deneme); yeniden boyut yeni bellek + yeni içe alma ister.
                return Err(RowlStatus::InvalidArgument);
            }
        }

        // Viewport uniform buffer güncelle
        self.queue.write_buffer(&self.viewport_buffer, 0, bytemuck::cast_slice(&[width as f32, height as f32]));

        Ok(())
    }
}

/// Tutamak kayıt defteri: kimlik -> View.
struct Registry {
    views: HashMap<usize, View>,
    next: usize,
}

static POISONED: AtomicBool = AtomicBool::new(false);
const POISONED_MESSAGE: &str = "köprü panik sonrası kapalı; motoru yeniden başlatın";

fn registry() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Registry { views: HashMap::new(), next: 1 }))
}

fn lock_registry() -> MutexGuard<'static, Registry> {
    registry().lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

fn set_last_error(msg: impl std::fmt::Display) {
    LAST_ERROR.with(|l| {
        if let Ok(mut l) = l.try_borrow_mut() {
            l.clear();
            let _ = write!(l, "{msg}");
        }
    });
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.as_str()
    } else {
        "bilinmeyen"
    }
}

fn record_panic(payload: Box<dyn std::any::Any + Send>) -> RowlStatus {
    POISONED.store(true, Ordering::SeqCst);
    set_last_error(format_args!("panik: {}", panic_message(payload.as_ref())));
    RowlStatus::Panic
}

fn guard(f: impl FnOnce() -> Result<(), RowlStatus>) -> RowlStatus {
    if POISONED.load(Ordering::SeqCst) {
        set_last_error(POISONED_MESSAGE);
        return RowlStatus::Panic;
    }
    set_last_error("");
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(())) => RowlStatus::Ok,
        Ok(Err(e)) => {
            LAST_ERROR.with(|l| {
                if let Ok(mut l) = l.try_borrow_mut() {
                    if l.is_empty() { *l = format!("{e:?}"); }
                }
            });
            e
        }
        Err(payload) => record_panic(payload),
    }
}

/// # Safety
/// `buf` `cap` bayt yazılabilir olmalı; `out_len` geçerli bir işaretçi olmalı.
unsafe fn write_out(src: &[u8], buf: *mut u8, cap: usize, out_len: *mut usize) -> RowlStatus {
    if out_len.is_null() {
        return RowlStatus::InvalidArgument;
    }
    unsafe { *out_len = src.len() };
    if src.len() > cap || (buf.is_null() && !src.is_empty()) {
        return RowlStatus::BufferTooSmall;
    }
    if !src.is_empty() {
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), buf, src.len()) };
    }
    RowlStatus::Ok
}

/// İşaret karesini çizen ekstra batch'leri Frame'e ekler.
fn add_marker_quad(frame: &mut Frame, marker_x: f32, view_width: u32, view_height: u32) {
    let mx = (marker_x * (view_width as f32)).clamp(0.0, (view_width.saturating_sub(MARKER_SIZE)) as f32);
    let my = ((view_height as f32) * 0.5 - (MARKER_SIZE as f32) * 0.5).max(0.0);
    let rect = [mx, my, MARKER_SIZE as f32, MARKER_SIZE as f32];
    let uv = [0.0, 0.0, 1.0, 1.0];
    let color = [1.0, 1.0, 1.0, 1.0];

    let [x, y, w, h] = rect;
    let [u0, v0, u1, v1] = uv;
    let first = frame.verts.len() as u32;
    let v = |px, py, u, vv| Vertex { pos: [px, py], uv: [u, vv], color };
    frame.verts.extend_from_slice(&[
        v(x, y, u0, v0),
        v(x + w, y, u1, v0),
        v(x, y + h, u0, v1),
        v(x + w, y, u1, v0),
        v(x + w, y + h, u1, v1),
        v(x, y + h, u0, v1),
    ]);
    match frame.batches.last_mut() {
        Some(b) if b.tex == common::TEX_WHITE && b.first + b.count == first => b.count += 6,
        _ => frame.batches.push(common::Batch { tex: common::TEX_WHITE, first, count: 6 }),
    }
}

/// Shader modülü (common/src/quad.wgsl ile aynı: piksel koordinatlarını clip'e çevirir).
const SHADER_SRC: &str = r#"
struct VertexInput {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
}
struct VertexOutput {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}
@group(0) @binding(0) var t_tex: texture_2d<f32>;
@group(0) @binding(1) var s_tex: sampler;
@group(0) @binding(2) var<uniform> viewport: vec2<f32>;
@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.pos = vec4<f32>(in.pos.x / (viewport.x * 0.5) - 1.0, 1.0 - in.pos.y / (viewport.y * 0.5), 0.0, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    return out;
}
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(t_tex, s_tex, in.uv);
    return tex_color * in.color;
}
"#;

/// View oluşturur (GPU cihazı, pipeline, dokular, sahne) — kopyalama modu.
fn create_view_copy(width: u32, height: u32) -> Result<View, RowlStatus> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());

    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;

    let info = adapter.get_info();
    let adapter_info = format!("backend={:?} name={} driver={}", info.backend, info.name, info.driver);

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("rowl_embed device"),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("rowl_embed shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER_SRC.into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("rowl_embed bgl"),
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
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("rowl_embed pipeline layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("rowl_embed pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let viewport_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("rowl_embed viewport"),
        contents: bytemuck::cast_slice(&[width as f32, height as f32]),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });

    let scene = Scene::new();
    let textures = scene.textures();

    let bind_groups = textures
        .iter()
        .map(|t| {
            let size = wgpu::Extent3d {
                width: t.w,
                height: t.h,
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
            });
            queue.write_texture(
                tex.as_image_copy(),
                &t.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(t.w * 4),
                    rows_per_image: None,
                },
                size,
            );
            let view = tex.create_view(&Default::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Buffer(viewport_buffer.as_entire_buffer_binding()),
                    },
                ],
            })
        })
        .collect();

    const MAX_VERTS: u64 = 64 * 1024;
    let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rowl_embed vbuf"),
        size: MAX_VERTS * std::mem::size_of::<Vertex>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    // Hedef doku ve okuma tamponu (kopyalama modu)
    let target_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rowl_embed target"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target_texture.create_view(&wgpu::TextureViewDescriptor::default());

    let bytes_per_row = width * 4;
    let aligned_bytes_per_row = bytes_per_row.div_ceil(COPY_BYTES_PER_ROW_ALIGNMENT) * COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer_size = (aligned_bytes_per_row * height) as u64;

    let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rowl_embed readback"),
        size: buffer_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let view = View {
        device,
        queue,
        pipeline,
        bind_groups,
        vertex_buffer,
        viewport_buffer,
        width,
        height,
        marker_x: 0.5,
        frame_index: 0,
        adapter_info,
        scene,
        frame: Frame::default(),
        surface_mode: SurfaceMode::Copy {
            target_texture,
            target_view,
            readback_buffer,
        },
    };

    Ok(view)
}

/// Android native yüzey modunda View oluşturur.
#[cfg(target_os = "android")]
fn create_view_android_surface(
    native_window: *mut c_void,
    width: u32,
    height: u32,
) -> Result<View, RowlStatus> {
    // ANativeWindow referansını al (Rust sahiplenir, destroy'da release)
    unsafe { ANativeWindow_acquire(native_window) };
    let native_window_ptr = NativeWindowPtr::new(native_window);

    // Instance: Android'de display handle gerekli
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());

    // Adapter: yüzey uyumluluğu için instance.create_surface_unsafe kullanılacak
    // Önce adapter seç, sonra surface oluştur
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None, // surface henüz yok
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|e| {
        unsafe { ANativeWindow_release(native_window_ptr.as_ptr()) };
        set_last_error(format!("GPU: {e:?}"));
        RowlStatus::GpuError
    })?;

    let info = adapter.get_info();
    let adapter_info = format!("backend={:?} name={} driver={}", info.backend, info.name, info.driver);

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("rowl_embed device"),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .map_err(|e| {
        unsafe { ANativeWindow_release(native_window_ptr.as_ptr()) };
        set_last_error(format!("GPU: {e:?}"));
        RowlStatus::GpuError
    })?;

    // Android NDK window handle ile unsafe surface oluştur
    let window_handle = NonNull::new(native_window_ptr.as_ptr())
        .ok_or_else(|| { unsafe { ANativeWindow_release(native_window_ptr.as_ptr()) }; RowlStatus::InvalidArgument })?;

    let raw_window_handle = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(window_handle));
    let raw_display_handle = Some(RawDisplayHandle::Android(AndroidDisplayHandle::new()));

    // wgpu 30: create_surface_unsafe ile yüzey oluştur
    let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle,
            raw_window_handle,
        })
    }.map_err(|e| {
        unsafe { ANativeWindow_release(native_window_ptr.as_ptr()) };
        set_last_error(format!("Surface: {e:?}"));
        RowlStatus::GpuError
    })?;

    // Surface capabilities - format, present_mode, alpha seç
    let caps = surface.get_capabilities(&adapter);

    // sRGB format tercih et; yoksa (ör. emülatör GLES) yüzeyin ilk biçimi. Bu durumda
    // gölgelendirici doğrusal rengi sRGB'ye çevirmediği için görüntü koyu çıkar (yalnız ölçüm).
    let format = caps.formats.iter()
        .find(|f| f.is_srgb())
        .copied()
        .or_else(|| caps.formats.first().copied())
        .ok_or(RowlStatus::GpuError)?;

    // Present mode: Fifo (vsync) tercih et
    let present_mode = caps.present_modes.iter()
        .find(|&&m| m == wgpu::PresentMode::Fifo)
        .copied()
        .unwrap_or(wgpu::PresentMode::Fifo);

    // Alpha mode: caps'e göre Opaque veya Inherit
    let alpha_mode = if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
        wgpu::CompositeAlphaMode::Opaque
    } else if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Inherit) {
        wgpu::CompositeAlphaMode::Inherit
    } else {
        caps.alpha_modes[0]
    };

    // wgpu 30: SurfaceConfiguration'da color_space alanı zorunlu
    let surface_config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width,
        height,
        present_mode,
        alpha_mode,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
        color_space: wgpu::SurfaceColorSpace::Auto,
    };

    surface.configure(&device, &surface_config);

    // Shader ve pipeline (create_view_copy ile aynı)
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("rowl_embed shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER_SRC.into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("rowl_embed bgl"),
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
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("rowl_embed pipeline layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("rowl_embed pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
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
    });

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let viewport_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("rowl_embed viewport"),
        contents: bytemuck::cast_slice(&[width as f32, height as f32]),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });

    let scene = Scene::new();
    let textures = scene.textures();

    let bind_groups = textures
        .iter()
        .map(|t| {
            let size = wgpu::Extent3d {
                width: t.w,
                height: t.h,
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
            });
            queue.write_texture(
                tex.as_image_copy(),
                &t.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(t.w * 4),
                    rows_per_image: None,
                },
                size,
            );
            let view = tex.create_view(&Default::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Buffer(viewport_buffer.as_entire_buffer_binding()),
                    },
                ],
            })
        })
        .collect();

    const MAX_VERTS: u64 = 64 * 1024;
    let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rowl_embed vbuf"),
        size: MAX_VERTS * std::mem::size_of::<Vertex>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let view = View {
        device,
        queue,
        pipeline,
        bind_groups,
        vertex_buffer,
        viewport_buffer,
        width,
        height,
        marker_x: 0.5,
        frame_index: 0,
        adapter_info,
        scene,
        frame: Frame::default(),
        surface_mode: SurfaceMode::Native {
            surface,
            surface_config,
            native_window: native_window_ptr,
        },
    };

    Ok(view)
}

/// C ABI: rowl_view_create (kopyalama modu)
/// # Safety
/// `out_handle` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_create(width: u32, height: u32, out_handle: *mut usize) -> RowlStatus {
    guard(|| {
        if out_handle.is_null() {
            return Err(RowlStatus::InvalidArgument);
        }
        if width == 0 || height == 0 {
            return Err(RowlStatus::InvalidArgument);
        }
        let view = create_view_copy(width, height)?;
        let mut reg = lock_registry();
        let handle = reg.next;
        reg.next += 1;
        reg.views.insert(handle, view);
        unsafe { *out_handle = handle };
        Ok(())
    })
}

/// C ABI: rowl_view_create_android_surface (Android native modu)
/// # Safety
/// `native_window` geçerli ANativeWindow* olmalı (çağıran ANativeWindow_fromSurface ile aldı).
/// `out_handle` yazılabilir olmalı.
/// Rust ANativeWindow_acquire ile sahiplenir, destroy'da release eder.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_create_android_surface(
    native_window: *mut c_void,
    width: u32,
    height: u32,
    out_handle: *mut usize,
) -> RowlStatus {
    #[cfg(target_os = "android")]
    {
        guard(|| {
            if out_handle.is_null() || native_window.is_null() {
                return Err(RowlStatus::InvalidArgument);
            }
            if width == 0 || height == 0 {
                return Err(RowlStatus::InvalidArgument);
            }
            let view = create_view_android_surface(native_window, width, height)?;
            let mut reg = lock_registry();
            let handle = reg.next;
            reg.next += 1;
            reg.views.insert(handle, view);
            unsafe { *out_handle = handle };
            Ok(())
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        // Android dışı platformlarda geçersiz argüman
        let _ = native_window;
        let _ = width;
        let _ = height;
        let _ = out_handle;
        RowlStatus::InvalidArgument
    }
}

/// C ABI: rowl_view_resize (her iki mod için de çalışır)
#[unsafe(no_mangle)]
pub extern "C" fn rowl_view_resize(handle: usize, width: u32, height: u32) -> RowlStatus {
    guard(|| {
        if width == 0 || height == 0 {
            return Err(RowlStatus::InvalidArgument);
        }
        let mut reg = lock_registry();
        let view = reg.views.get_mut(&handle).ok_or(RowlStatus::InvalidHandle)?;
        view.resize(width, height)?;
        Ok(())
    })
}

/// C ABI: rowl_view_surface_resize (Android native modu için alias - rowl_view_resize ile aynı işi yapar)
#[unsafe(no_mangle)]
pub extern "C" fn rowl_view_surface_resize(handle: usize, width: u32, height: u32) -> RowlStatus {
    rowl_view_resize(handle, width, height)
}

/// C ABI: rowl_view_set_field
/// # Safety
/// `key` `key_len` bayt boyunca okunabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_set_field(
    handle: usize,
    key: *const u8,
    key_len: usize,
    value: f32,
) -> RowlStatus {
    guard(|| {
        if key_len == 0 {
            return Err(RowlStatus::InvalidArgument);
        }
        if key.is_null() {
            return Err(RowlStatus::InvalidUtf8);
        }
        let key_str = unsafe { std::str::from_utf8(std::slice::from_raw_parts(key, key_len)) }
            .map_err(|_| RowlStatus::InvalidUtf8)?;

        let mut reg = lock_registry();
        let view = reg.views.get_mut(&handle).ok_or(RowlStatus::InvalidHandle)?;

        match key_str {
            "marker_x" => {
                view.marker_x = value.clamp(0.0, 1.0);
                Ok(())
            }
            _ => Err(RowlStatus::InvalidArgument),
        }
    })
}

/// C ABI: rowl_view_render_copy (kopyalama modu)
/// # Safety
/// `dst` `dst_cap` bayt yazılabilir olmalı; `out` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_render_copy(
    handle: usize,
    t_seconds: f32,
    dst: *mut u8,
    dst_stride: usize,
    dst_cap: usize,
    out: *mut RowlFrameTimings,
) -> RowlStatus {
    guard(|| {
        if out.is_null() {
            return Err(RowlStatus::InvalidArgument);
        }
        if dst.is_null() {
            return Err(RowlStatus::InvalidArgument);
        }

        let mut reg = lock_registry();
        let view = reg.views.get_mut(&handle).ok_or(RowlStatus::InvalidHandle)?;

        // Sadece kopyalama modunda çalışır
        let (target_texture, target_view, readback_buffer) = match &view.surface_mode {
            SurfaceMode::Copy { target_texture, target_view, readback_buffer } => {
                (target_texture, target_view, readback_buffer)
            }
            #[cfg(target_os = "android")]
            SurfaceMode::Native { .. } => {
                return Err(RowlStatus::InvalidArgument); // Native modda copy kullanılamaz
            }
            #[cfg(all(unix, not(target_os = "android")))]
            SurfaceMode::Shared { .. } => return Err(RowlStatus::InvalidArgument),
        };

        let width = view.width;
        let height = view.height;

        // Gerekli tampon boyutu: height * stride
        let required = height as usize * dst_stride;
        if dst_cap < required {
            return Err(RowlStatus::BufferTooSmall);
        }

        // 1. Sahne karesini oluştur (işaret karesi dahil)
        view.frame.verts.clear();
        view.frame.batches.clear();
        view.scene.build_frame(t_seconds, &mut view.frame);
        add_marker_quad(&mut view.frame, view.marker_x, width, height);

        // 2. Vertex buffer yaz
        let vert_bytes = bytemuck::cast_slice(&view.frame.verts);
        if vert_bytes.len() > view.vertex_buffer.size() as usize {
            return Err(RowlStatus::BufferTooSmall);
        }
        view.queue.write_buffer(&view.vertex_buffer, 0, vert_bytes);

        // 3. Render pass encode + submit (render_ms ölçümü)
        let render_start = Instant::now();

        let mut encoder = view.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rowl_embed render"),
        });

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rowl_embed render pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            });
            rpass.set_pipeline(&view.pipeline);
            rpass.set_vertex_buffer(0, view.vertex_buffer.slice(..));
            for batch in &view.frame.batches {
                let bind_group = &view.bind_groups[batch.tex];
                rpass.set_bind_group(0, bind_group, &[]);
                rpass.draw(batch.first..batch.first + batch.count, 0..1);
            }
        }

        // Copy texture to buffer
        let bytes_per_row = width * 4;
        let aligned_bytes_per_row = bytes_per_row.div_ceil(COPY_BYTES_PER_ROW_ALIGNMENT) * COPY_BYTES_PER_ROW_ALIGNMENT;

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: target_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: readback_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(aligned_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        view.queue.submit([encoder.finish()]);
        let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;

        // 4. Map async + poll (readback_ms ölçümü)
        let readback_start = Instant::now();

        let buffer_slice = readback_buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |r| sender.send(r).unwrap());
        view.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        receiver.recv().unwrap().map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;

        // 5. Satırları dst'ye kopyala (stride ile)
        {
            let data = buffer_slice.get_mapped_range().map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;
            for y in 0..height as usize {
                let src_offset = y * aligned_bytes_per_row as usize;
                let dst_offset = y * dst_stride;
                let row_bytes = (width * 4) as usize;
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        data.as_ptr().add(src_offset),
                        dst.add(dst_offset),
                        row_bytes,
                    );
                }
            }
        }
        readback_buffer.unmap();

        let readback_ms = readback_start.elapsed().as_secs_f64() * 1000.0;
        let total_ms = render_ms + readback_ms;

        // 6. Timings yaz
        let timings = RowlFrameTimings {
            render_ms,
            readback_ms,
            total_ms,
            frame_index: view.frame_index,
        };
        view.frame_index += 1;

        unsafe {
            std::ptr::write(out, timings);
        }

        Ok(())
    })
}



/// C ABI: rowl_view_render_present (Android native modu)
/// Çizer ve present eder. render_ms = encode+submit, readback_ms = present çağrısı süresi, total_ms.
/// # Safety
/// `out` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_render_present(
    handle: usize,
    t_seconds: f32,
    out: *mut RowlFrameTimings,
) -> RowlStatus {
    #[cfg(target_os = "android")]
    {
        guard(|| {
            if out.is_null() {
                return Err(RowlStatus::InvalidArgument);
            }

            let mut reg = lock_registry();
            let view = reg.views.get_mut(&handle).ok_or(RowlStatus::InvalidHandle)?;

            // Sadece native modunda çalışır
            let (surface, width, height) = match &view.surface_mode {
                SurfaceMode::Native { surface, surface_config, native_window: _ } => {
                    (surface, surface_config.width, surface_config.height)
                }
                SurfaceMode::Copy { .. } => {
                    return Err(RowlStatus::InvalidArgument); // Copy modda present kullanılamaz
                }
            };

            // 1. Sahne karesini oluştur (işaret karesi dahil)
            view.frame.verts.clear();
            view.frame.batches.clear();
            view.scene.build_frame(t_seconds, &mut view.frame);
            add_marker_quad(&mut view.frame, view.marker_x, width, height);

            // 2. Vertex buffer yaz
            let vert_bytes = bytemuck::cast_slice(&view.frame.verts);
            if vert_bytes.len() > view.vertex_buffer.size() as usize {
                return Err(RowlStatus::BufferTooSmall);
            }
            view.queue.write_buffer(&view.vertex_buffer, 0, vert_bytes);

            // 3. Surface'ten güncel texture al (wgpu 30: CurrentSurfaceTexture enum)
            let frame = match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                wgpu::CurrentSurfaceTexture::Timeout => {
                    set_last_error("Surface: timeout");
                    return Err(RowlStatus::GpuError);
                }
                wgpu::CurrentSurfaceTexture::Outdated => {
                    set_last_error("Surface: outdated");
                    return Err(RowlStatus::GpuError);
                }
                wgpu::CurrentSurfaceTexture::Lost => {
                    set_last_error("Surface: lost");
                    return Err(RowlStatus::GpuError);
                }
                other => {
                    set_last_error(format!("Surface: {:?}", other));
                    return Err(RowlStatus::GpuError);
                }
            };
            let view_texture = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

            // 4. Render pass encode + submit (render_ms ölçümü)
            let render_start = Instant::now();

            let mut encoder = view.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rowl_embed render present"),
            });

            {
                let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("rowl_embed render pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view_texture,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    ..Default::default()
                });
                rpass.set_pipeline(&view.pipeline);
                rpass.set_vertex_buffer(0, view.vertex_buffer.slice(..));
                for batch in &view.frame.batches {
                    let bind_group = &view.bind_groups[batch.tex];
                    rpass.set_bind_group(0, bind_group, &[]);
                    rpass.draw(batch.first..batch.first + batch.count, 0..1);
                }
            }

            view.queue.submit([encoder.finish()]);
            let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;

            // 5. Present (readback_ms = present çağrısı süresi)
            // wgpu 30: sunum Queue::present ile (SurfaceTexture::present yok). GPU'yu beklemez;
            // kare SurfaceFlinger'a kuyruklanır.
            let readback_start = Instant::now();
            view.queue.present(frame);
            let readback_ms = readback_start.elapsed().as_secs_f64() * 1000.0;

            let total_ms = render_ms + readback_ms;

            // 6. Timings yaz
            let timings = RowlFrameTimings {
                render_ms,
                readback_ms,
                total_ms,
                frame_index: view.frame_index,
            };
            view.frame_index += 1;

            unsafe {
                std::ptr::write(out, timings);
            }

            Ok(())
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = handle;
        let _ = t_seconds;
        let _ = out;
        RowlStatus::InvalidArgument
    }
}

/// C ABI: rowl_view_adapter_info
/// # Safety
/// `buf` `cap` bayt yazılabilir olmalı; `out_len` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_adapter_info(
    buf: *mut u8,
    cap: usize,
    out_len: *mut usize,
) -> RowlStatus {
    guard(|| {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;
        let info = adapter.get_info();
        let s = format!("backend={:?} name={} driver={}", info.backend, info.name, info.driver);
        unsafe { write_out(s.as_bytes(), buf, cap, out_len); }
        Ok(())
    })
}

/// C ABI: rowl_view_destroy
#[unsafe(no_mangle)]
pub extern "C" fn rowl_view_destroy(handle: usize) -> RowlStatus {
    guard(|| {
        let mut reg = lock_registry();
        if let Some(_view) = reg.views.remove(&handle) {
            // Native moddaysa ANativeWindow_release çağır
            #[cfg(target_os = "android")]
            if let SurfaceMode::Native { native_window, .. } = &_view.surface_mode {
                unsafe { ANativeWindow_release(native_window.as_ptr()) };
            }
            Ok(())
        } else {
            Err(RowlStatus::InvalidHandle)
        }
    })
}

/// C ABI: rowl_last_error
/// # Safety
/// `buf` `cap` bayt yazılabilir olmalı; `out_len` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_last_error(
    buf: *mut u8,
    cap: usize,
    out_len: *mut usize,
) -> RowlStatus {
    match catch_unwind(AssertUnwindSafe(|| {
        LAST_ERROR.with(|l| unsafe { write_out(l.borrow().as_bytes(), buf, cap, out_len) })
    })) {
        Ok(status) => status,
        Err(payload) => record_panic(payload),
    }
}

// Android NDK ANativeWindow fonksiyonları (libandroid.so'dan)
// Bu bildirimler ndk crate kullanmadan doğrudan extern "C" ile yapılır.
#[cfg(target_os = "android")]
unsafe extern "C" {
    fn ANativeWindow_acquire(window: *mut c_void);
    fn ANativeWindow_release(window: *mut c_void);
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
}

// ---------------------------------------------------------------------------
// Masaüstü Linux "shared" kipi: GPU belleği paylaşımı (kopya yok)
// ---------------------------------------------------------------------------

/// Dışa aktarılan hedef: Avalonia'nın içe alması için gereken bilgiler.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RowlSharedImage {
    /// VK_EXTERNAL_MEMORY_HANDLE_TYPE_OPAQUE_FD; sahipliği çağırana geçer (içe alan kapatır).
    pub fd: i32,
    /// Bellek boyutu (bayt).
    pub memory_size: u64,
    /// Vulkan fiziksel aygıt UUID'si (içe alan aynı GPU'da mı denetimi).
    pub device_uuid: [u8; 16],
}

#[cfg(all(unix, not(target_os = "android")))]
fn create_shared_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> Result<(wgpu::Texture, wgpu::TextureView, RowlSharedImage), RowlStatus> {
    use ash::vk;
    use wgpu::hal;

    let vk_err = |what: &str, e: vk::Result| {
        set_last_error(format!("Vulkan {what}: {e:?}"));
        RowlStatus::GpuError
    };

    let hal_dev = unsafe { device.as_hal::<hal::api::Vulkan>() }.ok_or_else(|| {
        set_last_error("shared kip yalnız Vulkan arka ucunda");
        RowlStatus::GpuError
    })?;
    let raw = hal_dev.raw_device();
    let inst = hal_dev.shared_instance().raw_instance();
    let pd = hal_dev.raw_physical_device();

    let mut id_props = vk::PhysicalDeviceIDProperties::default();
    let mut props2 = vk::PhysicalDeviceProperties2::default().push_next(&mut id_props);
    unsafe { inst.get_physical_device_properties2(pd, &mut props2) };
    let device_uuid = id_props.device_uuid;

    // Depolama UNORM (Avalonia R8G8B8A8UNorm olarak içe alır); çizim sRGB görünümüyle
    // (kopya kipiyle aynı baytlar) → MUTABLE_FORMAT + biçim listesi.
    let formats = [vk::Format::R8G8B8A8_UNORM, vk::Format::R8G8B8A8_SRGB];
    let mut fmt_list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
    let mut ext_info = vk::ExternalMemoryImageCreateInfo::default()
        .handle_types(vk::ExternalMemoryHandleTypeFlags::OPAQUE_FD);
    let image_info = vk::ImageCreateInfo::default()
        .flags(vk::ImageCreateFlags::MUTABLE_FORMAT)
        .image_type(vk::ImageType::TYPE_2D)
        .format(vk::Format::R8G8B8A8_UNORM)
        .extent(vk::Extent3D { width, height, depth: 1 })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
        )
        .sharing_mode(vk::SharingMode::EXCLUSIVE)
        .initial_layout(vk::ImageLayout::UNDEFINED)
        .push_next(&mut ext_info)
        .push_next(&mut fmt_list);
    let image = unsafe { raw.create_image(&image_info, None) }.map_err(|e| vk_err("create_image", e))?;

    let req = unsafe { raw.get_image_memory_requirements(image) };
    let mem_props = unsafe { inst.get_physical_device_memory_properties(pd) };
    let Some(type_index) = (0..mem_props.memory_type_count).find(|&i| {
        req.memory_type_bits & (1 << i) != 0
            && mem_props.memory_types[i as usize]
                .property_flags
                .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
    }) else {
        unsafe { raw.destroy_image(image, None) };
        set_last_error("uygun DEVICE_LOCAL bellek türü yok");
        return Err(RowlStatus::GpuError);
    };

    let mut export = vk::ExportMemoryAllocateInfo::default()
        .handle_types(vk::ExternalMemoryHandleTypeFlags::OPAQUE_FD);
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
    let alloc = vk::MemoryAllocateInfo::default()
        .allocation_size(req.size)
        .memory_type_index(type_index)
        .push_next(&mut export)
        .push_next(&mut dedicated);
    let memory = match unsafe { raw.allocate_memory(&alloc, None) } {
        Ok(m) => m,
        Err(e) => {
            unsafe { raw.destroy_image(image, None) };
            return Err(vk_err("allocate_memory", e));
        }
    };
    let cleanup = || unsafe {
        raw.destroy_image(image, None);
        raw.free_memory(memory, None);
    };
    if let Err(e) = unsafe { raw.bind_image_memory(image, memory, 0) } {
        cleanup();
        return Err(vk_err("bind_image_memory", e));
    }
    let fd_fn = ash::khr::external_memory_fd::Device::new(inst, raw);
    let fd = match unsafe {
        fd_fn.get_memory_fd(
            &vk::MemoryGetFdInfoKHR::default()
                .memory(memory)
                .handle_type(vk::ExternalMemoryHandleTypeFlags::OPAQUE_FD),
        )
    } {
        Ok(fd) => fd,
        Err(e) => {
            cleanup();
            return Err(vk_err("get_memory_fd", e));
        }
    };

    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let hal_desc = hal::TextureDescriptor {
        label: Some("rowl_embed shared"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUses::COLOR_TARGET | wgpu::TextureUses::RESOURCE | wgpu::TextureUses::COPY_SRC | wgpu::TextureUses::COPY_DST,
        memory_flags: hal::MemoryFlags::empty(),
        view_formats: vec![wgpu::TextureFormat::Rgba8UnormSrgb],
    };
    // wgpu-hal görüntünün ve belleğin sahipliğini alır (Dedicated → yok edilirken serbest bırakır).
    let hal_tex = unsafe {
        hal_dev.texture_from_raw(image, &hal_desc, None, hal::vulkan::TextureMemory::Dedicated(memory))
    };
    drop(hal_dev);

    let desc = wgpu::TextureDescriptor {
        label: Some("rowl_embed shared"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
    };
    let texture = unsafe {
        device.create_texture_from_hal::<hal::api::Vulkan>(hal_tex, &desc, wgpu::TextureUses::UNINITIALIZED)
    };
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
        ..Default::default()
    });
    Ok((texture, view, RowlSharedImage { fd, memory_size: req.size, device_uuid }))
}

/// C ABI: rowl_view_create_shared (masaüstü Linux, GPU belleği paylaşımı).
/// Başarıda `out_image.fd` çağırana geçer.
/// # Safety
/// `out_handle` ve `out_image` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_create_shared(
    width: u32,
    height: u32,
    out_handle: *mut usize,
    out_image: *mut RowlSharedImage,
) -> RowlStatus {
    #[cfg(all(unix, not(target_os = "android")))]
    {
        guard(|| {
            if out_handle.is_null() || out_image.is_null() || width == 0 || height == 0 {
                return Err(RowlStatus::InvalidArgument);
            }
            let mut view = create_view_copy(width, height)?;
            let (texture, target_view, image) = create_shared_target(&view.device, width, height)?;
            view.surface_mode = SurfaceMode::Shared { target_view, _texture: texture };
            let mut reg = lock_registry();
            let handle = reg.next;
            reg.next += 1;
            reg.views.insert(handle, view);
            unsafe {
                *out_handle = handle;
                *out_image = image;
            }
            Ok(())
        })
    }
    #[cfg(not(all(unix, not(target_os = "android"))))]
    {
        let _ = (width, height, out_handle, out_image);
        RowlStatus::InvalidArgument
    }
}

/// C ABI: rowl_view_render_shared — paylaşılan belleğe çizer ve GPU bitene kadar bekler
/// (deneme: semafor yerine CPU eşitlemesi). render_ms = kodlama+gönderim, readback_ms = GPU bekleme.
/// # Safety
/// `out` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_render_shared(
    handle: usize,
    t_seconds: f32,
    out: *mut RowlFrameTimings,
) -> RowlStatus {
    #[cfg(all(unix, not(target_os = "android")))]
    {
        guard(|| {
            if out.is_null() {
                return Err(RowlStatus::InvalidArgument);
            }
            let mut reg = lock_registry();
            let view = reg.views.get_mut(&handle).ok_or(RowlStatus::InvalidHandle)?;
            let (width, height) = (view.width, view.height);
            view.frame.verts.clear();
            view.frame.batches.clear();
            view.scene.build_frame(t_seconds, &mut view.frame);
            add_marker_quad(&mut view.frame, view.marker_x, width, height);
            let vert_bytes = bytemuck::cast_slice(&view.frame.verts);
            if vert_bytes.len() > view.vertex_buffer.size() as usize {
                return Err(RowlStatus::BufferTooSmall);
            }
            view.queue.write_buffer(&view.vertex_buffer, 0, vert_bytes);

            let SurfaceMode::Shared { target_view, .. } = &view.surface_mode else {
                return Err(RowlStatus::InvalidArgument);
            };
            let render_start = Instant::now();
            let mut encoder = view.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rowl_embed shared"),
            });
            {
                let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("rowl_embed shared pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    ..Default::default()
                });
                rpass.set_pipeline(&view.pipeline);
                rpass.set_vertex_buffer(0, view.vertex_buffer.slice(..));
                for batch in &view.frame.batches {
                    rpass.set_bind_group(0, &view.bind_groups[batch.tex], &[]);
                    rpass.draw(batch.first..batch.first + batch.count, 0..1);
                }
            }
            let index = view.queue.submit([encoder.finish()]);
            let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;
            let wait_start = Instant::now();
            view.device
                .poll(wgpu::PollType::Wait { submission_index: Some(index), timeout: None })
                .map_err(|e| {
                    set_last_error(format!("GPU bekleme: {e:?}"));
                    RowlStatus::GpuError
                })?;
            let readback_ms = wait_start.elapsed().as_secs_f64() * 1000.0;
            let timings = RowlFrameTimings {
                render_ms,
                readback_ms,
                total_ms: render_ms + readback_ms,
                frame_index: view.frame_index,
            };
            view.frame_index += 1;
            unsafe { std::ptr::write(out, timings) };
            Ok(())
        })
    }
    #[cfg(not(all(unix, not(target_os = "android"))))]
    {
        let _ = (handle, t_seconds, out);
        RowlStatus::InvalidArgument
    }
}

/// C ABI: rowl_view_snapshot — her kipte çalışan tek kare yakalama (ekran görüntüsü, test aracı).
/// Yerel/paylaşım kipinde sahne Avalonia'nın dışında çizildiği için Avalonia'nın kendi ekran
/// görüntüsünde siyah görünür; bu işlev sahneyi geçici bir dokuya çizip RGBA8 (sRGB) olarak okur.
/// Görüntülenen kareye dokunmaz; frame_index artmaz.
/// # Safety
/// `dst` `dst_cap` bayt yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_view_snapshot(
    handle: usize,
    t_seconds: f32,
    dst: *mut u8,
    dst_stride: usize,
    dst_cap: usize,
) -> RowlStatus {
    guard(|| {
        if dst.is_null() {
            return Err(RowlStatus::InvalidArgument);
        }
        let mut reg = lock_registry();
        let view = reg.views.get_mut(&handle).ok_or(RowlStatus::InvalidHandle)?;
        let (width, height) = (view.width, view.height);
        if dst_stride < width as usize * 4 || dst_cap < height as usize * dst_stride {
            return Err(RowlStatus::BufferTooSmall);
        }
        // Boru hattı hedef biçime bağlı: yerel kipte yüzey biçimi, diğerlerinde Rgba8UnormSrgb.
        let format = match &view.surface_mode {
            #[cfg(target_os = "android")]
            SurfaceMode::Native { surface_config, .. } => surface_config.format,
            _ => wgpu::TextureFormat::Rgba8UnormSrgb,
        };
        let bgra = matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);

        view.frame.verts.clear();
        view.frame.batches.clear();
        view.scene.build_frame(t_seconds, &mut view.frame);
        add_marker_quad(&mut view.frame, view.marker_x, width, height);
        let vert_bytes = bytemuck::cast_slice(&view.frame.verts);
        if vert_bytes.len() > view.vertex_buffer.size() as usize {
            return Err(RowlStatus::BufferTooSmall);
        }
        view.queue.write_buffer(&view.vertex_buffer, 0, vert_bytes);

        let texture = view.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rowl_embed snapshot"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let tview = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let row = (width * 4).div_ceil(COPY_BYTES_PER_ROW_ALIGNMENT) * COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = view.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rowl_embed snapshot readback"),
            size: (row * height) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = view.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("snapshot") });
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("snapshot pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &tview,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    depth_slice: None,
                })],
                ..Default::default()
            });
            rpass.set_pipeline(&view.pipeline);
            rpass.set_vertex_buffer(0, view.vertex_buffer.slice(..));
            for batch in &view.frame.batches {
                rpass.set_bind_group(0, &view.bind_groups[batch.tex], &[]);
                rpass.draw(batch.first..batch.first + batch.count, 0..1);
            }
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(height) },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        view.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| { let _ = tx.send(r); });
        view.device
            .poll(wgpu::PollType::Wait { submission_index: None, timeout: None })
            .map_err(|e| { set_last_error(format!("GPU bekleme: {e:?}")); RowlStatus::GpuError })?;
        rx.recv()
            .map_err(|_| RowlStatus::GpuError)?
            .map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;
        {
            let data = slice.get_mapped_range().map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;
            for y in 0..height as usize {
                let src = &data[y * row as usize..y * row as usize + width as usize * 4];
                let out = unsafe { std::slice::from_raw_parts_mut(dst.add(y * dst_stride), width as usize * 4) };
                out.copy_from_slice(src);
                if bgra {
                    for px in out.chunks_exact_mut(4) { px.swap(0, 2); }
                }
            }
        }
        buffer.unmap();
        Ok(())
    })
}
