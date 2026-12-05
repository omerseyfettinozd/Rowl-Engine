//! Rowl Engine K24 — penceresiz wgpu 30 motoru (cdylib).
//! C ABI (ADR 0003): rowl_view_create, rowl_view_resize, rowl_view_set_field,
//! rowl_view_render_copy, rowl_view_adapter_info, rowl_view_destroy, rowl_last_error.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use common::{Frame, Scene, Vertex};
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

/// GPU tarafı durumu tutan yapı.
struct View {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_groups: Vec<wgpu::BindGroup>,
    vertex_buffer: wgpu::Buffer,
    target_texture: wgpu::Texture,
    target_view: wgpu::TextureView,
    readback_buffer: wgpu::Buffer,
    viewport_buffer: wgpu::Buffer,
    width: u32,
    height: u32,
    marker_x: f32, // 0.0 - 1.0 arası
    frame_index: u64,
    adapter_info: String,
    scene: Scene,
    frame: Frame,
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
            // Ayrıntılı ileti yazılmadıysa en azından durum adını bırak (sözleşme: hata → ileti).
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

/// Sahne ve GPU kaynaklarını yeniden kurar (yeniden boyutlandırmada kullanılır).
fn rebuild_view_resources(view: &mut View) -> Result<(), RowlStatus> {
    let device = &view.device;
    let queue = &view.queue;
    let width = view.width;
    let height = view.height;

    // Hedef doku: RENDER_ATTACHMENT | COPY_SRC
    let target_texture = device.create_texture(&wgpu::TextureDescriptor {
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
    let target_view = target_texture.create_view(&wgpu::TextureViewDescriptor::default());

    // Okuma tamponu: MAP_READ | COPY_DST, satır hizalaması 256 bayt
    let bytes_per_row = width * 4;
    let aligned_bytes_per_row = bytes_per_row.div_ceil(COPY_BYTES_PER_ROW_ALIGNMENT) * COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer_size = (aligned_bytes_per_row * height) as u64;

    let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rowl_embed readback"),
        size: buffer_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    view.target_texture = target_texture;
    view.target_view = target_view;
    view.readback_buffer = readback_buffer;

    // Viewport uniform buffer güncelle
    queue.write_buffer(&view.viewport_buffer, 0, bytemuck::cast_slice(&[width as f32, height as f32]));

    Ok(())
}

/// İşaret karesini çizen ekstra batch'leri Frame'e ekler.
/// Frame.quad private (common içinde), bu yüzden vertex/batch'leri elle dolduruyoruz.
fn add_marker_quad(frame: &mut Frame, marker_x: f32, view_width: u32, view_height: u32) {
    // marker_x 0..1 aralığındadır; piksel koordinatına çevir
    let mx = (marker_x * (view_width as f32)).clamp(0.0, (view_width.saturating_sub(MARKER_SIZE)) as f32);
    let my = ((view_height as f32) * 0.5 - (MARKER_SIZE as f32) * 0.5).max(0.0);
    let rect = [mx, my, MARKER_SIZE as f32, MARKER_SIZE as f32];
    // UV: 1x1 beyaz doku (TEX_WHITE) tümünü kaplar
    let uv = [0.0, 0.0, 1.0, 1.0];
    // Beyaz opak renk (premultiplied alpha = 1.0)
    let color = [1.0, 1.0, 1.0, 1.0];

    // Frame.quad'ın kopyası (common/src/lib.rs:61-78'den uyarlanmış)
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
    // Piksel [0, width] x [0, height] -> clip [-1, 1] x [-1, 1] (Y ters)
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

/// View oluşturur (GPU cihazı, pipeline, dokular, sahne).
fn create_view(width: u32, height: u32) -> Result<View, RowlStatus> {
    // Instance: başsız (headless), Android'de VULKAN|GL, diğerlerinde PRIMARY
    // wgpu 30: InstanceDescriptor::new_without_display_handle_from_env() kullan
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());

    // Adapter: yüzey uyumluluğu yok (headless), HighPerformance
    // wgpu 30: RequestAdapterOptions'da apply_limit_buckets alanı var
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

    // Shader ve pipeline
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

    // wgpu 30: PipelineLayoutDescriptor'da push_constant_ranges -> immediate_size
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("rowl_embed pipeline layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    // wgpu 30: RenderPipelineDescriptor'da multiview -> multiview_mask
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

    // Viewport uniform buffer (width, height as f32)
    let viewport_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("rowl_embed viewport"),
        contents: bytemuck::cast_slice(&[width as f32, height as f32]),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });

    // Sahne ve dokular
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

    // Vertex buffer
    const MAX_VERTS: u64 = 64 * 1024;
    let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rowl_embed vbuf"),
        size: MAX_VERTS * std::mem::size_of::<Vertex>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    // Hedef doku ve okuma tamponu (geçici, rebuild_view_resources ile dolacak)
    let target_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rowl_embed target temp"),
        size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rowl_embed readback temp"),
        size: 256,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut view = View {
        device,
        queue,
        pipeline,
        bind_groups,
        vertex_buffer,
        target_texture,
        target_view,
        readback_buffer,
        viewport_buffer,
        width,
        height,
        marker_x: 0.5,
        frame_index: 0,
        adapter_info,
        scene,
        frame: Frame::default(),
    };

    rebuild_view_resources(&mut view)?;

    Ok(view)
}

/// C ABI: rowl_view_create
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
        let view = create_view(width, height)?;
        let mut reg = lock_registry();
        let handle = reg.next;
        reg.next += 1;
        reg.views.insert(handle, view);
        unsafe { *out_handle = handle };
        Ok(())
    })
}

/// C ABI: rowl_view_resize
#[unsafe(no_mangle)]
pub extern "C" fn rowl_view_resize(handle: usize, width: u32, height: u32) -> RowlStatus {
    guard(|| {
        if width == 0 || height == 0 {
            return Err(RowlStatus::InvalidArgument);
        }
        let mut reg = lock_registry();
        let view = reg.views.get_mut(&handle).ok_or(RowlStatus::InvalidHandle)?;
        view.width = width;
        view.height = height;
        rebuild_view_resources(view)?;
        Ok(())
    })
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

/// C ABI: rowl_view_render_copy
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

        let width = view.width;
        let height = view.height;

        // Gerekli tampon boyutu: height * stride (satır başına stride bayt)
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
            return Err(RowlStatus::BufferTooSmall); // vertex buffer yetersiz
        }
        view.queue.write_buffer(&view.vertex_buffer, 0, vert_bytes);

        // 3. Render pass encode + submit (render_ms ölçümü)
        let render_start = Instant::now();

        let mut encoder = view.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rowl_embed render"),
        });

        {
            // wgpu 30: RenderPassDescriptor'de color_attachments array, diğerleri ..Default::default()
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rowl_embed render pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view.target_view,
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
                texture: &view.target_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &view.readback_buffer,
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

        let buffer_slice = view.readback_buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |r| sender.send(r).unwrap());
        view.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
        receiver.recv().unwrap().map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;

        // 5. Satırları dst'ye kopyala (stride ile)
        {
            let data = buffer_slice.get_mapped_range().map_err(|e| { set_last_error(format!("GPU: {e:?}")); RowlStatus::GpuError })?;
            // data uzunluğu: aligned_bytes_per_row * height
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
        view.readback_buffer.unmap();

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
        // Adapter bilgisi için bir view oluşturup yok etmemiz gerekirse de,
        // burada basitlik adına statik bir instance ile adapter sorguluyoruz.
        // Gerçek kullanımda view oluşturulduğunda adapter_info saklanır.
        // Bu fonksiyon view olmadan da çağrılabilmeli; bu yüzden instance oluşturup adapter soruyoruz.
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
        let removed = reg.views.remove(&handle);
        removed.map(|_| ()).ok_or(RowlStatus::InvalidHandle)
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