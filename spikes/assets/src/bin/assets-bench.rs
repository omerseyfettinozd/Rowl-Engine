//! K14 measurement binary (PC + Android, headless wgpu, no window/surface).
//!
//! RT_BACKEND=vulkan|gl|auto selects the backend (Android: same env var
//! through `adb shell`). The target texture format follows adapter
//! features: ASTC 4x4 > ETC2 RGBA8 > BC7 > RGBA8.
//!
//! Per set file: 3 warm-up + 10 measured rounds (--quick: 1 + 3) of
//! disk read, decode (PNG/WebP) or Basis transcode (KTX2), GPU upload
//! (write_texture + poll). Output is one JSON object on stdout and in
//! results/<device>-<backend>.json. Progress goes to stderr (Turkish).
//!
//! T1/K14 extension: ktx2-uastc-zstd files (supercompressionScheme=2)
//! are timed with the zstd decompression split out
//! (`zstd_decompress_ms`, measured inside `basis_blob_timed` around
//! the zstd call only) from the basis transcode (`transcode_ms`);
//! `decode_ms` keeps covering both phases and `total_ms` both of
//! those plus read+upload, so zstd+transcode load time is directly
//! comparable with the plain UASTC entries. Each result also reports
//! the level-index facts (scheme, stored/uncompressed lengths) and,
//! for zstd files, disk-size ratios against the sibling plain UASTC
//! file and the PNG. In the untimed quality pass every zstd file is
//! additionally verified lossless: its zstd-decompressed blob must
//! equal the plain blob byte for byte, and both must sample to
//! bit-identical PNGs (the PNG bytes are written to
//! <out>/png-check/ and hashed with FNV-1a64 in the report).
//!
//! AVIF (K14 second round): `avif` files are decoded by
//! `decode_avif_rgba` (lib.rs: spike-local AV1-item extraction +
//! rav1d 1.1, the pure-Rust dav1d build from spikes/video) to
//! RGBA8, so they take the same upload/quality path as PNG/WebP
//! and report in the same FileResult JSON shape (the KTX2-only
//! fields stay null). The alpha auxiliary item, when present
//! (characters), is merged into the alpha channel, so timing
//! includes both AV1 decodes and the quality pass reports
//! `psnr_rgb_db`, `psnr_a_db` and the combined `psnr_rgba_db`.
//! Decode timing therefore includes the
//! YUV-to-RGBA conversion, exactly like the PNG/WebP timings
//! include their conversion to RGBA8.
//!
//! wgpu 31 API notes (verified in wgpu-31.0.1 / wgpu-types-31.0.1 and in
//! spikes/render-text/wgpu-app usage): `InstanceDescriptor::
//! new_without_display_handle()`, `adapter.features()/limits()/get_info()`,
//! `DeviceDescriptor.required_features`, `device.poll(PollType::
//! wait_indefinitely())`, `TexelCopyTextureInfo { texture, mip_level,
//! origin, aspect }`, `TextureViewDescriptor.mip_level_count: Option<u32>`,
//! `TextureFormat::{block_dimensions, block_copy_size, required_features}`.
//! Queue::write_texture does not require 256-byte row alignment
//! (wgpu-types TexelCopyBufferLayout docs); texture-to-buffer copies do,
//! hence the padded staging buffer in the quality readback.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use assets_spike::{
    Ktx2LevelInfo, SetFile, SetManifest, basis_blob, basis_blob_timed, decode_avif_rgba,
    gpu_texture_bytes, ktx2_level_info, mip_level_count, rss_kb, stats_ms,
};
use basis_universal::transcoding::{
    TranscodeParameters, Transcoder, TranscoderTextureFormat,
};

const SHADER: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = pts[i];
    var o: VsOut;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return o;
}
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, in.uv);
}
"#;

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

fn device_type_str(t: wgpu::DeviceType) -> &'static str {
    match t {
        wgpu::DeviceType::Other => "other",
        wgpu::DeviceType::IntegratedGpu => "integrated_gpu",
        wgpu::DeviceType::DiscreteGpu => "discrete_gpu",
        wgpu::DeviceType::VirtualGpu => "virtual_gpu",
        wgpu::DeviceType::Cpu => "cpu",
    }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect()
}

#[derive(Clone, Copy)]
struct Target {
    format: wgpu::TextureFormat,
    transcoder: TranscoderTextureFormat,
    name: &'static str,
    feature: &'static str,
}

fn select_target(feats: wgpu::Features) -> Target {
    if feats.contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC) {
        Target {
            format: wgpu::TextureFormat::Astc {
                block: wgpu::AstcBlock::B4x4,
                channel: wgpu::AstcChannel::UnormSrgb,
            },
            transcoder: TranscoderTextureFormat::ASTC_4x4_RGBA,
            name: "astc_4x4_srgb",
            feature: "TEXTURE_COMPRESSION_ASTC",
        }
    } else if feats.contains(wgpu::Features::TEXTURE_COMPRESSION_ETC2) {
        Target {
            format: wgpu::TextureFormat::Etc2Rgba8UnormSrgb,
            transcoder: TranscoderTextureFormat::ETC2_RGBA,
            name: "etc2_rgba8_srgb",
            feature: "TEXTURE_COMPRESSION_ETC2",
        }
    } else if feats.contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
        Target {
            format: wgpu::TextureFormat::Bc7RgbaUnormSrgb,
            transcoder: TranscoderTextureFormat::BC7_RGBA,
            name: "bc7_rgba_srgb",
            feature: "TEXTURE_COMPRESSION_BC",
        }
    } else {
        Target {
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            transcoder: TranscoderTextureFormat::RGBA32,
            name: "rgba8_srgb",
            feature: "none",
        }
    }
}

/// Decoded/transcoded payload ready for upload, tight rows per level.
struct Prepared {
    levels: Vec<Vec<u8>>,
    dims: Vec<(u32, u32)>,
    format: wgpu::TextureFormat,
}

/// Per-call phase timings filled in by `decode_file`: zstd
/// decompression (zstd files only; None otherwise) and basis
/// transcode (KTX2 files only; None for PNG/WebP).
#[derive(Default, Clone, Copy)]
struct DecodeTimings {
    zstd_decompress_ms: Option<f64>,
    transcode_ms: Option<f64>,
}

fn row_bytes(format: wgpu::TextureFormat, w: u32) -> u32 {
    let (bw, _) = format.block_dimensions();
    let bs = format.block_copy_size(None).unwrap_or(4);
    w.div_ceil(bw) * bs
}

/// Transcode an already-extracted `.basis` blob to the target format
/// (the pre-existing K14 path). Blob extraction (including zstd
/// removal for scheme-2 files) happens in the caller so it can be
/// timed separately.
fn transcode_basis_blob(
    entry: &SetFile,
    blob: &[u8],
    target: &Target,
    transcoder: &mut Transcoder,
) -> Result<Prepared, String> {
    if !transcoder.validate_header(blob) {
        return Err(format!("{} basis başlığı geçersiz", entry.file));
    }
    transcoder
        .prepare_transcoding(blob)
        .map_err(|_| format!("{} basis hazırlığı başarısız", entry.file))?;
    let level_count = transcoder.image_level_count(blob, 0);
    if level_count == 0 {
        transcoder.end_transcoding();
        return Err(format!("{} basis içinde düzey yok", entry.file));
    }
    let mut levels = Vec::new();
    let mut dims = Vec::new();
    let mut failure: Option<String> = None;
    for lvl in 0..level_count {
        let desc = transcoder.image_level_description(blob, 0, lvl);
        match desc {
            Some(d) => {
                let params = TranscodeParameters {
                    image_index: 0,
                    level_index: lvl,
                    decode_flags: None,
                    output_row_pitch_in_blocks_or_pixels: None,
                    output_rows_in_pixels: None,
                };
                match transcoder.transcode_image_level(blob, target.transcoder, params) {
                    Ok(data) => {
                        dims.push((d.original_width, d.original_height));
                        levels.push(data);
                    }
                    Err(_) => {
                        failure = Some(format!(
                            "{} düzey {lvl} hedef biçime dönüştürülemedi ({})",
                            entry.file, target.name
                        ));
                        break;
                    }
                }
            }
            None => {
                failure = Some(format!("{} düzey {lvl} tanımı yok", entry.file));
                break;
            }
        }
    }
    transcoder.end_transcoding();
    if let Some(f) = failure {
        return Err(f);
    }
    Ok(Prepared { levels, dims, format: target.format })
}

fn decode_file(
    entry: &SetFile,
    bytes: &[u8],
    target: &Target,
    transcoder: &mut Transcoder,
    timings: &mut DecodeTimings,
) -> Result<Prepared, String> {
    match entry.format.as_str() {
        "png" | "webp-lossless" => {
            let fmt = if entry.format == "png" {
                image::ImageFormat::Png
            } else {
                image::ImageFormat::WebP
            };
            let img = image::load_from_memory_with_format(bytes, fmt)
                .map_err(|e| format!("{} çözülemedi: {e}", entry.file))?
                .to_rgba8();
            let dims = vec![(img.width(), img.height())];
            Ok(Prepared {
                levels: vec![img.into_raw()],
                dims,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
            })
        }
        "avif" => {
            let (raw, dw, dh) = decode_avif_rgba(bytes)?;
            if dw != entry.width || dh != entry.height {
                return Err(format!(
                    "{} çözünürlüğü uyumsuz: {dw}x{dh}, beklenen {}x{}",
                    entry.file, entry.width, entry.height
                ));
            }
            Ok(Prepared {
                levels: vec![raw],
                dims: vec![(dw, dh)],
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
            })
        }
        other if other.starts_with("ktx2") => {
            // For scheme-2 files this removes zstd supercompression
            // (timed inside); for plain files it is a plain copy.
            let (blob, zdec_ms) = basis_blob_timed(bytes)?;
            timings.zstd_decompress_ms = zdec_ms;
            let t = Instant::now();
            let prep = transcode_basis_blob(entry, &blob, target, transcoder);
            timings.transcode_ms = Some(t.elapsed().as_secs_f64() * 1e3);
            prep
        }
        other => Err(format!("bilinmeyen biçim: {other}")),
    }
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, prep: &Prepared) -> wgpu::Texture {
    let (w, h) = prep.dims[0];
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("assets-bench"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: prep.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: prep.format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (i, (data, (lw, lh))) in prep.levels.iter().zip(prep.dims.iter()).enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: i as u32,
                origin: wgpu::Origin3d { x: 0, y: 0, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes(prep.format, *lw)),
                rows_per_image: None,
            },
            // Compressed mips must be copied at their physical (block-rounded) size.
            {
                let (bw, bh) = prep.format.block_dimensions();
                wgpu::Extent3d {
                    width: lw.div_ceil(bw) * bw,
                    height: lh.div_ceil(bh) * bh,
                    depth_or_array_layers: 1,
                }
            },
        );
    }
    // Wait for the writes: an empty submission orders after them on the queue.
    let enc = device.create_command_encoder(&Default::default());
    let _ = queue.submit([enc.finish()]);
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    tex
}

struct Renderer {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl Renderer {
    fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("assets-sample"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SHADER)),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("assets-sample-bgl"),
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
            label: Some("assets-sample-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("assets-sample-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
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
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        Renderer { pipeline, bgl, sampler }
    }

    /// Sample mip level 0 with nearest filtering into RGBA8 bytes.
    #[allow(clippy::too_many_arguments)]
    fn sample_level0(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex: &wgpu::Texture,
        w: u32,
        h: u32,
    ) -> Result<Vec<u8>, String> {
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("assets-quality-target"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let row = w * 4;
        let padded = row.next_multiple_of(256);
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("assets-quality-staging"),
            size: padded as u64 * h as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: 0,
            mip_level_count: Some(1),
            ..Default::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("assets-quality-bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("assets-quality") });
        {
            let tview = target.create_view(&Default::default());
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &tview,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            rp.set_pipeline(&self.pipeline);
            rp.set_bind_group(0, &bind_group, &[]);
            rp.draw(0..3, 0..1);
        }
        enc.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            size,
        );
        let submission = queue.submit([enc.finish()]);

        let (tx, rx) = std::sync::mpsc::channel::<Result<(), wgpu::BufferAsyncError>>();
        staging.slice(..).map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        device
            .poll(wgpu::PollType::Wait { submission_index: submission, timeout: None })
            .map_err(|_| "cihaz poll hatası".to_string())?;
        match rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(_)) => return Err("staging buffer haritalanamadı".to_string()),
            Err(_) => return Err("staging buffer harita geri çağrısı alınamadı".to_string()),
        }

        let mut pixels = Vec::with_capacity((row * h) as usize);
        {
            let mapped = staging
                .slice(..)
                .get_mapped_range()
                .map_err(|_| "haritalı aralık alınamadı".to_string())?;
            for r in 0..h {
                let start = (r * padded) as usize;
                pixels.extend_from_slice(&mapped[start..start + row as usize]);
            }
        }
        staging.unmap();
        Ok(pixels)
    }
}

/// Encode tight RGBA8 pixels as PNG bytes (deterministic for identical
/// pixels within one binary; used only for the bit-identity check).
fn encode_png_rgba(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    use image::ImageEncoder as _;
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::codecs::png::PngEncoder::new(&mut cursor)
        .write_image(pixels, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("PNG kodlanamadı: {e}"))?;
    Ok(cursor.into_inner())
}

/// FNV-1a 64-bit hash, lowercase hex. Reporting only (not cryptographic).
fn fnv1a64_hex(data: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Result of the lossless check for one zstd file (see module header).
struct VerifyOut {
    blob_bit_identical: bool,
    png_bit_identical: bool,
    png_fnv1a64: String,
    plain_png_fnv1a64: String,
}

/// Verify one zstd file against its plain UASTC sibling: blobs must be
/// byte-identical after zstd removal, and both must transcode+sample
/// to bit-identical PNGs. `got_zstd` is the already-sampled level-0
/// pixels of the zstd file from the caller's quality pass. The two
/// PNG byte strings are written to `png_out_dir` when given
/// (<asset>-uastc-<rdo>-<mip>-zstd<level>.png / -plain.png); a write
/// failure there is reported on stderr but does not fail the check,
/// because the comparison itself already happened in memory.
#[allow(clippy::too_many_arguments)]
fn verify_png_identical(
    entry: &SetFile,
    manifest: &SetManifest,
    set_dir: &Path,
    zstd_bytes: &[u8],
    got_zstd: &[u8],
    target: &Target,
    transcoder: &mut Transcoder,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &Renderer,
    png_out_dir: Option<&Path>,
) -> Result<VerifyOut, String> {
    let plain_entry = manifest
        .files
        .iter()
        .find(|f| {
            f.asset == entry.asset
                && f.format == "ktx2-uastc"
                && f.mipmaps == entry.mipmaps
                && f.rdo == entry.rdo
                && f.zstd_level.is_none()
        })
        .ok_or_else(|| {
            format!("{} için sıkıştırmasız UASTC karşılığı bulunamadı", entry.file)
        })?;
    let plain_bytes = std::fs::read(set_dir.join(&plain_entry.file))
        .map_err(|e| format!("{} okunamadı: {e}", plain_entry.file))?;

    let blob_same = basis_blob(zstd_bytes)? == basis_blob(&plain_bytes)?;

    let mut dummy = DecodeTimings::default();
    let prep_plain = decode_file(plain_entry, &plain_bytes, target, transcoder, &mut dummy)?;
    let tex_plain = upload(device, queue, &prep_plain);
    let got_plain = renderer.sample_level0(
        device,
        queue,
        &tex_plain,
        plain_entry.width,
        plain_entry.height,
    )?;
    drop(tex_plain);

    let png_zstd = encode_png_rgba(got_zstd, entry.width, entry.height)?;
    let png_plain = encode_png_rgba(&got_plain, plain_entry.width, plain_entry.height)?;
    let png_same = png_zstd == png_plain;

    if let Some(dir) = png_out_dir {
        let rdo_s = if entry.rdo == Some(true) { "rdoon" } else { "rdooff" };
        let mip_s = if entry.mipmaps { "mip" } else { "nomip" };
        let stem = format!("{}-uastc-{rdo_s}-{mip_s}", entry.asset);
        let zpath = dir.join(format!("{stem}-zstd{}.png", entry.zstd_level.unwrap_or(0)));
        let ppath = dir.join(format!("{stem}-plain.png"));
        if let Err(e) = std::fs::create_dir_all(dir)
            .and_then(|_| std::fs::write(&zpath, &png_zstd))
            .and_then(|_| std::fs::write(&ppath, &png_plain))
        {
            eprintln!("UYARI: PNG-bit-bit dosyaları yazılamadı: {e}");
        }
    }

    Ok(VerifyOut {
        blob_bit_identical: blob_same,
        png_bit_identical: png_same,
        png_fnv1a64: fnv1a64_hex(&png_zstd),
        plain_png_fnv1a64: fnv1a64_hex(&png_plain),
    })
}

fn psnr_db(mse: f64) -> Option<f64> {
    if mse <= 0.0 || !mse.is_finite() {
        None
    } else {
        Some(10.0 * (255.0 * 255.0 / mse).log10())
    }
}

#[derive(serde::Serialize)]
struct QualityOut {
    /// null = lossless (MSE 0, PSNR infinite).
    psnr_rgb_db: Option<f64>,
    psnr_a_db: Option<f64>,
    /// MSE over all four channels (alpha included); null = lossless.
    psnr_rgba_db: Option<f64>,
    ssim_gray: f64,
    /// Worst 8x8 block RGB PSNR; only reported for the ui asset.
    worst8_psnr_rgb_db: Option<f64>,
}

fn quality_measure(reference: &[u8], got: &[u8], w: u32, h: u32, worst_block: bool) -> QualityOut {
    let gray = |buf: &[u8]| -> Vec<f64> {
        buf.chunks_exact(4)
            .map(|p| 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64)
            .collect()
    };
    let (gr, gg) = (gray(reference), gray(got));
    let n = (w * h) as usize;

    let (mut se_rgb, mut se_a) = (0.0f64, 0.0f64);
    for i in 0..n {
        let (a, b) = (&reference[i * 4..i * 4 + 4], &got[i * 4..i * 4 + 4]);
        for c in 0..3 {
            let d = a[c] as f64 - b[c] as f64;
            se_rgb += d * d;
        }
        let da = a[3] as f64 - b[3] as f64;
        se_a += da * da;
    }
    let psnr_rgb = psnr_db(se_rgb / (3.0 * n as f64));
    let psnr_a = psnr_db(se_a / n as f64);

    // SSIM over non-overlapping 8x8 windows (grayscale).
    let c1 = (0.01 * 255.0f64).powi(2);
    let c2 = (0.03 * 255.0f64).powi(2);
    let (mut ssim_sum, mut blocks) = (0.0f64, 0usize);
    let mut worst: Option<f64> = None;
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            let bw = 8.min(w - bx);
            let bh = 8.min(h - by);
            let cnt = (bw * bh) as f64;
            let (mut mx, mut my) = (0.0f64, 0.0f64);
            for yy in by..by + bh {
                for xx in bx..bx + bw {
                    let i = (yy * w + xx) as usize;
                    mx += gr[i];
                    my += gg[i];
                }
            }
            mx /= cnt;
            my /= cnt;
            let (mut vx, mut vy, mut cov, mut se) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for yy in by..by + bh {
                for xx in bx..bx + bw {
                    let i = (yy * w + xx) as usize;
                    let dx = gr[i] - mx;
                    let dy = gg[i] - my;
                    vx += dx * dx;
                    vy += dy * dy;
                    cov += dx * dy;
                    let (a, b) = (&reference[i * 4..i * 4 + 4], &got[i * 4..i * 4 + 4]);
                    for c in 0..3 {
                        let d = a[c] as f64 - b[c] as f64;
                        se += d * d;
                    }
                }
            }
            vx /= cnt;
            vy /= cnt;
            cov /= cnt;
            let ssim = ((2.0 * mx * my + c1) * (2.0 * cov + c2))
                / ((mx * mx + my * my + c1) * (vx + vy + c2));
            if ssim.is_finite() {
                ssim_sum += ssim.clamp(-1.0, 1.0);
                blocks += 1;
            }
            if worst_block {
                let bp = psnr_db(se / (3.0 * cnt));
                worst = Some(match (worst, bp) {
                    (None, b) => b.unwrap_or(f64::INFINITY),
                    (Some(cur), Some(b)) => cur.min(b),
                    (Some(cur), None) => cur,
                });
            }
        }
    }

    QualityOut {
        psnr_rgb_db: psnr_rgb,
        psnr_a_db: psnr_a,
        psnr_rgba_db: psnr_db((se_rgb + se_a) / (4.0 * n as f64)),
        ssim_gray: if blocks > 0 { ssim_sum / blocks as f64 } else { 0.0 },
        worst8_psnr_rgb_db: if worst_block {
            worst.map(|v| if v.is_finite() { Some(v) } else { None }).unwrap_or(None)
        } else {
            None
        },
    }
}

#[derive(serde::Serialize)]
struct StatsOut {
    count: usize,
    median_ms: f64,
    p99_ms: f64,
    min_ms: f64,
    max_ms: f64,
}

fn stats_out(samples: &[f64]) -> StatsOut {
    let (median_ms, p99_ms, min_ms, max_ms) = stats_ms(samples);
    StatsOut { count: samples.len(), median_ms, p99_ms, min_ms, max_ms }
}

#[derive(serde::Serialize)]
struct FileResult {
    asset: String,
    file: String,
    format: String,
    width: u32,
    height: u32,
    mipmaps: bool,
    rdo: Option<bool>,
    /// zstd level for ktx2-uastc-zstd files; None otherwise.
    zstd_level: Option<i32>,
    file_bytes: u64,
    gpu_bytes: u64,
    /// KTX2 level-index facts (KTX2 files only).
    supercompression_scheme: Option<u32>,
    level_byte_length: Option<u64>,
    level_uncompressed_byte_length: Option<u64>,
    /// Disk-size comparison siblings (zstd files only; filled in a
    /// post-pass in run()): plain UASTC and PNG byte counts + ratios.
    plain_uastc_bytes: Option<u64>,
    plain_png_bytes: Option<u64>,
    ratio_vs_plain_uastc: Option<f64>,
    ratio_vs_png: Option<f64>,
    read_ms: Option<StatsOut>,
    /// Time inside zstd decompression only (zstd files only).
    zstd_decompress_ms: Option<StatsOut>,
    /// Basis transcode time (KTX2 files only).
    transcode_ms: Option<StatsOut>,
    decode_ms: Option<StatsOut>,
    upload_ms: Option<StatsOut>,
    total_ms: Option<StatsOut>,
    quality: Option<QualityOut>,
    /// Lossless verification against the plain UASTC sibling (zstd
    /// files only): blob equality after zstd removal and sampled
    /// PNG equality (PNG bytes in <out>/png-check/).
    blob_bit_identical_to_plain: Option<bool>,
    png_bit_identical_to_plain: Option<bool>,
    png_fnv1a64: Option<String>,
    plain_png_fnv1a64: Option<String>,
    error: Option<String>,
}

#[derive(serde::Serialize)]
struct BigSceneOut {
    count_background: u32,
    count_character: u32,
    gpu_bytes_target: u64,
    gpu_bytes_rgba8_mip0: u64,
    rss_before_kb: Option<u64>,
    rss_after_kb: Option<u64>,
    created_on_gpu: bool,
    error: Option<String>,
}

#[derive(serde::Serialize)]
struct Report {
    device: String,
    os: String,
    arch: String,
    requested_backend: String,
    quick: bool,
    warmup: usize,
    measured: usize,
    adapter: serde_json::Value,
    target_format: String,
    target_feature: String,
    files: Vec<FileResult>,
    memory: serde_json::Value,
    big_scene: BigSceneOut,
}

fn measure_file(
    entry: &SetFile,
    manifest: &SetManifest,
    set_dir: &Path,
    png_out_dir: Option<&Path>,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &Renderer,
    target: &Target,
    transcoder: &mut Transcoder,
    warmup: usize,
    measured: usize,
) -> FileResult {
    let path = set_dir.join(&entry.file);
    let mut base = FileResult {
        asset: entry.asset.clone(),
        file: entry.file.clone(),
        format: entry.format.clone(),
        width: entry.width,
        height: entry.height,
        mipmaps: entry.mipmaps,
        rdo: entry.rdo,
        zstd_level: entry.zstd_level,
        file_bytes: entry.bytes,
        gpu_bytes: 0,
        supercompression_scheme: None,
        level_byte_length: None,
        level_uncompressed_byte_length: None,
        plain_uastc_bytes: None,
        plain_png_bytes: None,
        ratio_vs_plain_uastc: None,
        ratio_vs_png: None,
        read_ms: None,
        zstd_decompress_ms: None,
        transcode_ms: None,
        decode_ms: None,
        upload_ms: None,
        total_ms: None,
        quality: None,
        blob_bit_identical_to_plain: None,
        png_bit_identical_to_plain: None,
        png_fnv1a64: None,
        plain_png_fnv1a64: None,
        error: None,
    };

    let work = |transcoder: &mut Transcoder| -> Result<
        (
            Vec<f64>,
            Vec<f64>,
            Vec<f64>,
            Vec<f64>,
            Vec<f64>,
            Vec<f64>,
            u64,
            QualityOut,
            Option<VerifyOut>,
            Option<Ktx2LevelInfo>,
        ),
        String,
    > {
        let (mut reads, mut decodes, mut uploads, mut totals, mut zdecs, mut transs) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for iter in 0..(warmup + measured) {
            let t_all = Instant::now();
            let t = Instant::now();
            let bytes = std::fs::read(&path)
                .map_err(|e| format!("{} okunamadı: {e}", path.display()))?;
            let read_ms = t.elapsed().as_secs_f64() * 1e3;
            let t = Instant::now();
            let mut timings = DecodeTimings::default();
            let prep = decode_file(entry, &bytes, target, transcoder, &mut timings)?;
            let decode_ms = t.elapsed().as_secs_f64() * 1e3;
            let t = Instant::now();
            let tex = upload(device, queue, &prep);
            let upload_ms = t.elapsed().as_secs_f64() * 1e3;
            let total_ms = t_all.elapsed().as_secs_f64() * 1e3;
            drop(tex);
            drop(prep);
            drop(bytes);
            if iter >= warmup {
                reads.push(read_ms);
                decodes.push(decode_ms);
                uploads.push(upload_ms);
                totals.push(total_ms);
                if let Some(v) = timings.zstd_decompress_ms {
                    zdecs.push(v);
                }
                if let Some(v) = timings.transcode_ms {
                    transs.push(v);
                }
            }
        }

        // Quality: one more upload, sampled back at mip level 0.
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("{} kalite turunda okunamadı: {e}", path.display()))?;
        let mut timings = DecodeTimings::default();
        let prep = decode_file(entry, &bytes, target, transcoder, &mut timings)?;
        let gpu = gpu_texture_bytes(prep.format, prep.dims[0].0, prep.dims[0].1, prep.levels.len() as u32);
        let tex = upload(device, queue, &prep);
        let reference = std::fs::read(set_dir.join(format!("{}.rgba", entry.asset)))
            .map_err(|e| format!("referans {} okunamadı: {e}", entry.asset))?;
        let expected = (entry.width * entry.height * 4) as usize;
        if reference.len() != expected {
            return Err(format!("referans boyutu uyumsuz: {} bayt, beklenen {expected}", reference.len()));
        }
        let got = renderer.sample_level0(device, queue, &tex, entry.width, entry.height)?;
        let quality = quality_measure(&reference, &got, entry.width, entry.height, entry.asset == "ui");

        let level_info = if entry.format.starts_with("ktx2") {
            Some(ktx2_level_info(&bytes)?)
        } else {
            None
        };
        // Lossless check (zstd files only): blob + sampled PNG must
        // be bit-identical to the plain UASTC sibling.
        let verify = if entry.zstd_level.is_some() {
            Some(verify_png_identical(
                entry, manifest, set_dir, &bytes, &got, target, transcoder, device, queue,
                renderer, png_out_dir,
            )?)
        } else {
            None
        };
        Ok((reads, decodes, uploads, totals, zdecs, transs, gpu, quality, verify, level_info))
    };

    match work(transcoder) {
        Ok((reads, decodes, uploads, totals, zdecs, transs, gpu, quality, verify, level_info)) => {
            base.read_ms = Some(stats_out(&reads));
            base.zstd_decompress_ms = if zdecs.is_empty() { None } else { Some(stats_out(&zdecs)) };
            base.transcode_ms = if transs.is_empty() { None } else { Some(stats_out(&transs)) };
            base.decode_ms = Some(stats_out(&decodes));
            base.upload_ms = Some(stats_out(&uploads));
            base.total_ms = Some(stats_out(&totals));
            base.gpu_bytes = gpu;
            base.quality = Some(quality);
            if let Some(info) = level_info {
                base.supercompression_scheme = Some(info.scheme);
                base.level_byte_length = Some(info.byte_length);
                base.level_uncompressed_byte_length = Some(info.uncompressed_byte_length);
            }
            if let Some(v) = verify {
                base.blob_bit_identical_to_plain = Some(v.blob_bit_identical);
                base.png_bit_identical_to_plain = Some(v.png_bit_identical);
                base.png_fnv1a64 = Some(v.png_fnv1a64);
                base.plain_png_fnv1a64 = Some(v.plain_png_fnv1a64);
            }
        }
        Err(e) => base.error = Some(e),
    }
    base
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let quick = args.iter().any(|a| a == "--quick");
    let (warmup, measured) = if quick { (1usize, 3usize) } else { (3usize, 10usize) };
    let positional = args.iter().find(|a| !a.starts_with("--")).cloned();
    let set_dir = PathBuf::from(
        std::env::var("ASSETS_SET").ok().or(positional).unwrap_or_else(|| "results/set".to_string()),
    );
    let out_dir = PathBuf::from(std::env::var("ASSETS_OUT").unwrap_or_else(|_| "results".to_string()));
    let png_dir = out_dir.join("png-check");
    let device_label = std::env::var("ASSETS_DEVICE").unwrap_or_else(|_| {
        if cfg!(target_os = "android") { "android" } else { "pc" }.to_string()
    });

    let manifest_path = set_dir.join("set.json");
    let manifest_bytes = std::fs::read(&manifest_path)
        .map_err(|e| format!("{} okunamadı: {e} (önce assets-prep koşulmalı)", manifest_path.display()))?;
    let manifest: SetManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| format!("set.json ayrıştırılamadı: {e}"))?;

    let wanted = match std::env::var("RT_BACKEND") {
        Ok(v) => match BackendChoice::parse(&v) {
            Some(c) => c,
            None => {
                eprintln!("HATA: geçersiz RT_BACKEND={v:?} (beklenen: vulkan, gl veya auto)");
                std::process::exit(2);
            }
        },
        Err(_) => BackendChoice::Auto,
    };

    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wanted.backends();
    let instance = wgpu::Instance::new(desc);
    let adapter = match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    })) {
        Ok(a) => a,
        Err(e) => {
            let msg = format!("İstenen arka uç '{}' için uygun GPU adaptörü bulunamadı: {e}", wanted.as_str());
            eprintln!("HATA: {msg}");
            println!("{}", serde_json::json!({ "error": msg }));
            std::process::exit(2);
        }
    };
    let info = adapter.get_info();
    let actual_backend = info.backend.to_str().to_string();
    let target = select_target(adapter.features());
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: None,
        required_features: target.format.required_features(),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .map_err(|e| format!("cihaz açılamadı: {e}"))?;

    eprintln!(
        "adaptör: {} ({actual_backend}), hedef biçim: {} ({})",
        info.name, target.name, target.feature
    );
    let renderer = Renderer::new(&device);
    let mut transcoder = Transcoder::new();

    let rss_before_set = rss_kb();
    let mut results: Vec<FileResult> = Vec::new();
    for entry in &manifest.files {
        eprintln!("ölçülüyor: {} ({}x{} {})", entry.file, entry.width, entry.height, entry.format);
        results.push(measure_file(
            entry, &manifest, &set_dir, Some(png_dir.as_path()), &device, &queue, &renderer,
            &target, &mut transcoder, warmup, measured,
        ));
    }

    // Size table post-pass: for each zstd file, the sibling plain
    // UASTC and PNG disk sizes and the ratios against them.
    for i in 0..results.len() {
        if results[i].zstd_level.is_none() {
            continue;
        }
        let asset = results[i].asset.clone();
        let mipmaps = results[i].mipmaps;
        let rdo = results[i].rdo;
        let file_bytes = results[i].file_bytes;
        let plain = results
            .iter()
            .find(|r| r.asset == asset && r.format == "ktx2-uastc" && r.mipmaps == mipmaps && r.rdo == rdo)
            .map(|r| r.file_bytes);
        let png = results
            .iter()
            .find(|r| r.asset == asset && r.format == "png")
            .map(|r| r.file_bytes);
        results[i].plain_uastc_bytes = plain;
        results[i].plain_png_bytes = png;
        results[i].ratio_vs_plain_uastc =
            plain.filter(|&p| p > 0).map(|p| file_bytes as f64 / p as f64);
        results[i].ratio_vs_png =
            png.filter(|&p| p > 0).map(|p| file_bytes as f64 / p as f64);
    }

    // Memory: load the whole set once more and keep every texture alive.
    let rss_before_load = rss_kb();
    let mut held: Vec<wgpu::Texture> = Vec::new();
    let mut set_gpu: BTreeMap<String, u64> = BTreeMap::new();
    let mut dummy_timings = DecodeTimings::default();
    for entry in &manifest.files {
        let path = set_dir.join(&entry.file);
        let attempt = std::fs::read(&path)
            .map_err(|e| format!("okunamadı: {e}"))
            .and_then(|bytes| {
                decode_file(entry, &bytes, &target, &mut transcoder, &mut dummy_timings)
            });
        if let Ok(prep) = attempt {
            let group = if entry.format.starts_with("ktx2") {
                target.name.to_string()
            } else {
                "rgba8_srgb".to_string()
            };
            *set_gpu.entry(group).or_insert(0) +=
                gpu_texture_bytes(prep.format, prep.dims[0].0, prep.dims[0].1, prep.levels.len() as u32);
            held.push(upload(&device, &queue, &prep));
        }
    }
    let rss_after_set = rss_kb();
    let held_count = held.len();
    drop(held);
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    eprintln!("bellek: set dokuları {held_count}, RSS {} -> {} KiB", rss_before_load.map_or(0, |v| v), rss_after_set.map_or(0, |v| v));

    // Big scene: 50 backgrounds + 150 characters (character1), KTX2-UASTC
    // mipmapped payload transcoded to the target format.
    let find = |asset: &str| {
        manifest.files.iter().find(|f| {
            f.asset == asset && f.format == "ktx2-uastc" && f.mipmaps
        })
    };
    let mut big = BigSceneOut {
        count_background: 50,
        count_character: 150,
        gpu_bytes_target: 0,
        gpu_bytes_rgba8_mip0: 0,
        rss_before_kb: None,
        rss_after_kb: None,
        created_on_gpu: false,
        error: None,
    };
    match (find("background"), find("character1")) {
        (Some(bg), Some(ch)) => {
            let bg_lv = mip_level_count(bg.width, bg.height, true);
            let ch_lv = mip_level_count(ch.width, ch.height, true);
            big.gpu_bytes_target = 50 * gpu_texture_bytes(target.format, bg.width, bg.height, bg_lv)
                + 150 * gpu_texture_bytes(target.format, ch.width, ch.height, ch_lv);
            big.gpu_bytes_rgba8_mip0 = 50 * (bg.width as u64 * bg.height as u64 * 4)
                + 150 * (ch.width as u64 * ch.height as u64 * 4);
            if quick {
                big.error = Some("--quick: GPU üzerinde oluşturma atlandı (kuramsal baytlar verildi)".to_string());
            } else {
                let mut build = |transcoder: &mut Transcoder| -> Result<(), String> {
                    let mut dummy = DecodeTimings::default();
                    let bg_bytes = std::fs::read(set_dir.join(&bg.file))
                        .map_err(|e| format!("büyük sahne arka planı okunamadı: {e}"))?;
                    let bg_prep = decode_file(bg, &bg_bytes, &target, transcoder, &mut dummy)?;
                    let ch_bytes = std::fs::read(set_dir.join(&ch.file))
                        .map_err(|e| format!("büyük sahne karakteri okunamadı: {e}"))?;
                    let ch_prep = decode_file(ch, &ch_bytes, &target, transcoder, &mut dummy)?;
                    big.rss_before_kb = rss_kb();
                    let mut scene: Vec<wgpu::Texture> = Vec::with_capacity(200);
                    for _ in 0..50 {
                        scene.push(upload(&device, &queue, &bg_prep));
                    }
                    for _ in 0..150 {
                        scene.push(upload(&device, &queue, &ch_prep));
                    }
                    big.rss_after_kb = rss_kb();
                    big.created_on_gpu = true;
                    eprintln!("büyük sahne: {} doku GPU'da", scene.len());
                    drop(scene);
                    let _ = device.poll(wgpu::PollType::wait_indefinitely());
                    Ok(())
                };
                if let Err(e) = build(&mut transcoder) {
                    big.error = Some(e);
                }
            }
        }
        _ => big.error = Some("büyük sahne girdisi bulunamadı (background/character1 ktx2-uastc-mip)".to_string()),
    }

    let report = Report {
        device: device_label.clone(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        requested_backend: wanted.as_str().to_string(),
        quick,
        warmup,
        measured,
        adapter: serde_json::json!({
            "backend": actual_backend,
            "name": info.name,
            "driver": info.driver,
            "driver_info": info.driver_info,
            "device_type": device_type_str(info.device_type),
        }),
        target_format: target.name.to_string(),
        target_feature: target.feature.to_string(),
        files: results,
        memory: serde_json::json!({
            "rss_before_set_kb": rss_before_set,
            "rss_before_load_kb": rss_before_load,
            "rss_after_set_kb": rss_after_set,
            "held_textures": held_count,
            "set_gpu_bytes_by_format": set_gpu,
        }),
        big_scene: big,
    };

    let text = serde_json::to_string_pretty(&report)
        .map_err(|e| format!("rapor serileştirilemedi: {e}"))?;
    println!("{text}");
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("sonuç dizini açılamadı: {e}"))?;
    let out_path = out_dir.join(format!("{}-{}.json", sanitize(&device_label), actual_backend));
    std::fs::write(&out_path, &text)
        .map_err(|e| format!("{} yazılamadı: {e}", out_path.display()))?;
    eprintln!("rapor yazıldı: {}", out_path.display());
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("HATA: {e}");
        std::process::exit(1);
    }
}
