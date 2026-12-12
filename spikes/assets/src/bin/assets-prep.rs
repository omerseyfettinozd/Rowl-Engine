//! K14 test-set producer (PC only). Deterministic: fixed sizes, a fixed
//! LCG for the synthetic UI asset, no randomness, no timestamps in files.
//!
//! basis-universal 0.3.1 API used (docs.rs, crate not in local registry):
//! `Compressor::new(thread_count)`, `unsafe Compressor::init(&[params])`,
//! `unsafe Compressor::process()`, `Compressor::basis_file()`;
//! `CompressorParams::{set_basis_format, set_rdo_uastc,
//! set_etc1s_quality_level, set_generate_mipmaps,
//! set_mipmap_smallest_dimension, set_color_space, source_image_mut}`;
//! `CompressorImageRef::init(data, w, h, channels)`;
//! `BasisTextureFormat::{UASTC4x4, ETC1S}`.
//!
//! Output: results/set/<asset>.<variant>.<ext>, <asset>.rgba references
//! and set.json (file, size, production time per variant).
//!
//! T1/K14 extension: every UASTC variant (RDO on/off, mip/no-mip) is
//! additionally written with zstd supercompression at levels 3, 9 and
//! 19 via `write_ktx2_uastc_zstd` (scheme = 2, level byteLength =
//! compressed, uncompressedByteLength = blob length) from the SAME
//! `.basis` blob as the plain file, so any decoded difference is a
//! container/zstd bug, never an encoder difference. File names:
//! <asset>-ktx2-uastc-<rdooff|rdoon>-<nomip|mip>-zstd<level>.ktx2 and
//! format = "ktx2-uastc-zstd" with zstd_level = Some(level).
//!
//! AVIF (K14 second round): every asset also gets a ravif AVIF
//! variant (<asset>-avif.avif, format = "avif", see
//! `encode_avif_rgba` in lib.rs: 8-bit 4:4:4, q80, speed 4). The
//! alpha-carrying characters write a monochrome alpha AV1 item
//! (ravif omits it for the opaque background/ui), which
//! `decode_avif_rgba` merges back, so the bench measures them
//! on the same path.

use std::path::{Path, PathBuf};
use std::time::Instant;

use assets_spike::{
    AVIF_QUALITY, AVIF_SPEED, KTX2_ZSTD_LEVELS, SetFile, SetManifest, SourceEntry,
    encode_avif_rgba, write_ktx2_basis, write_ktx2_uastc_zstd,
};
use basis_universal::encoding::{ColorSpace, Compressor, CompressorParams};
use basis_universal::transcoding::BasisTextureFormat;
use image::ImageEncoder;

fn err_io(p: &Path, e: std::io::Error) -> String {
    format!("{} yazılamadı/okunamadı: {e}", p.display())
}

fn cover_crop(src: &image::DynamicImage, tw: u32, th: u32) -> image::RgbaImage {
    let (sw, sh) = (src.width(), src.height());
    let scale = (tw as f32 / sw as f32).max(th as f32 / sh as f32);
    let nw = ((sw as f32 * scale).round() as u32).max(tw);
    let nh = ((sh as f32 * scale).round() as u32).max(th);
    let scaled = src.resize_exact(nw, nh, image::imageops::FilterType::CatmullRom);
    scaled.crop_imm((nw - tw) / 2, (nh - th) / 2, tw, th).to_rgba8()
}

/// Soft oval alpha mask, same formula as spikes/render-text/common.
fn oval_alpha(img: &mut image::RgbaImage) {
    let (w, h) = (img.width() as f32, img.height() as f32);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let dx = (x as f32 / w - 0.5) / 0.42;
        let dy = (y as f32 / h - 0.5) / 0.5;
        let d = (dx * dx + dy * dy).sqrt();
        p.0[3] = ((1.0 - d) * 12.0).clamp(0.0, 1.0).mul_add(255.0, 0.0) as u8;
    }
}

fn fill_rect(img: &mut image::RgbaImage, x: u32, y: u32, w: u32, h: u32, c: [u8; 4]) {
    let x1 = (x + w).min(img.width());
    let y1 = (y + h).min(img.height());
    for yy in y..y1 {
        for xx in x..x1 {
            img.put_pixel(xx, yy, image::Rgba(c));
        }
    }
}

/// 512x256 synthetic UI piece: sharp edges and text-like glyph runs make
/// compression artefacts most visible here. Deterministic LCG, fixed seed.
fn ui_image() -> image::RgbaImage {
    let (w, h) = (512u32, 256u32);
    let mut img = image::RgbaImage::new(w, h);
    for p in img.pixels_mut() {
        *p = image::Rgba([22, 24, 30, 255]);
    }
    let mut lcg: u32 = 0x2545_F491;
    let mut next = move || {
        lcg = lcg.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (lcg >> 16) as usize
    };

    // Title bar.
    fill_rect(&mut img, 0, 0, w, 28, [38, 44, 58, 255]);
    fill_rect(&mut img, 12, 8, 90, 12, [232, 120, 60, 255]);
    fill_rect(&mut img, 420, 8, 80, 12, [210, 214, 224, 255]);

    // Text-like glyph runs on the left.
    let mut y = 44u32;
    while y < 196 {
        let mut x = 16u32;
        while x < 372 {
            let gw = (4 + next() % 10) as u32;
            let gh = (8 + next() % 5) as u32;
            if next() % 5 != 0 {
                let v = 150 + (next() % 90) as u8;
                fill_rect(&mut img, x, y + (next() % 3) as u32, gw, gh, [v, v, v.wrapping_add(6), 255]);
            }
            x += gw + 3 + (next() % 5) as u32;
        }
        if next() % 3 == 0 {
            fill_rect(&mut img, 16, y + 16, (120 + next() % 200) as u32, 2, [220, 60, 60, 255]);
        }
        y += 24;
    }

    // High-frequency checker tile on the right.
    for cy in 0..8u32 {
        for cx in 0..8u32 {
            let c = if (cx + cy) % 2 == 0 { [240, 240, 240, 255] } else { [10, 10, 10, 255] };
            fill_rect(&mut img, 416 + cx * 12, 44 + cy * 12, 12, 12, c);
        }
    }

    // Diagonal stripes, bottom-left corner.
    for i in 0..40u32 {
        fill_rect(&mut img, i * 2, 232 - i, 2, 2, [80, 200, 120, 255]);
    }

    // Buttons with 1px outlines along the bottom.
    for bx in [16u32, 150, 284] {
        fill_rect(&mut img, bx, 216, 110, 28, [235, 235, 235, 255]);
        fill_rect(&mut img, bx + 2, 218, 106, 24, [52, 58, 72, 255]);
        fill_rect(&mut img, bx + 14, 228, 60, 8, [220, 220, 224, 255]);
    }
    img
}

fn encode_basis(
    img: &image::RgbaImage,
    format: BasisTextureFormat,
    rdo_uastc: Option<f32>,
    etc1s_quality: u32,
    mipmaps: bool,
    threads: u32,
) -> Result<Vec<u8>, String> {
    let (w, h) = (img.width(), img.height());
    let mut compressor = Compressor::new(threads);
    let mut params = CompressorParams::new();
    params.set_color_space(ColorSpace::Srgb);
    params.set_basis_format(format);
    match format {
        BasisTextureFormat::UASTC4x4 => params.set_rdo_uastc(rdo_uastc),
        BasisTextureFormat::ETC1S => params.set_etc1s_quality_level(etc1s_quality),
    }
    params.set_generate_mipmaps(mipmaps);
    if mipmaps {
        params.set_mipmap_smallest_dimension(1);
    }
    params.source_image_mut(0).init(img.as_raw(), w, h, 4);
    // Keep params alive in a named array across init+process.
    let params_arr = [params];
    let ok = unsafe { compressor.init(&params_arr[0]) };
    if !ok {
        return Err("basis sıkıştırıcı başlatılamadı (init)".to_string());
    }
    match unsafe { compressor.process() } {
        Ok(()) => {}
        Err(_) => return Err("basis sıkıştırma başarısız (process)".to_string()),
    }
    let blob = compressor.basis_file().to_vec();
    if blob.is_empty() {
        return Err("basis çıktısı boş".to_string());
    }
    Ok(blob)
}

struct Asset {
    name: &'static str,
    img: image::RgbaImage,
}

fn build_assets(src_dir: &Path) -> Result<Vec<Asset>, String> {
    let meadow_path = src_dir.join("meadow.jpg");
    let margot_path = src_dir.join("margot.jpg");
    let meadow = image::open(&meadow_path)
        .map_err(|e| format!("{} açılamadı: {e}", meadow_path.display()))?;
    let margot = image::open(&margot_path)
        .map_err(|e| format!("{} açılamadı: {e}", margot_path.display()))?;

    let background = cover_crop(&meadow, 1920, 1080);

    let mut character1 = cover_crop(&margot, 1024, 2048);
    oval_alpha(&mut character1);

    let mut character2 =
        image::imageops::flip_horizontal(&character1);
    oval_alpha(&mut character2);

    // Third character: center-zoom crop of the same source, mild tint.
    let (mw, mh) = (margot.width(), margot.height());
    let zoomed = margot.crop_imm(mw / 5, mh / 5, mw * 3 / 5, mh * 3 / 5);
    let mut character3 = cover_crop(&zoomed, 1024, 2048);
    for p in character3.pixels_mut() {
        p.0[0] = (p.0[0] as f32 * 0.92) as u8;
        p.0[2] = (p.0[2] as f32 * 1.08).min(255.0) as u8;
    }
    oval_alpha(&mut character3);

    Ok(vec![
        Asset { name: "background", img: background },
        Asset { name: "character1", img: character1 },
        Asset { name: "character2", img: character2 },
        Asset { name: "character3", img: character3 },
        Asset { name: "ui", img: ui_image() },
    ])
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out_dir = PathBuf::from(args.first().cloned().unwrap_or_else(|| "results/set".to_string()));
    let src_dir = match args.get(1) {
        Some(s) => PathBuf::from(s),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples/first_light/Assets/images"),
    };
    std::fs::create_dir_all(&out_dir).map_err(|e| err_io(&out_dir, e))?;

    let threads = std::thread::available_parallelism()
        .map(|n| (n.get() as u32).clamp(2, 8))
        .unwrap_or(4);
    eprintln!("kaynak dizini: {}", src_dir.display());
    eprintln!("çıktı dizini:  {} (basis iş parçacığı: {threads})", out_dir.display());

    let assets = build_assets(&src_dir)?;
    let mut sources: Vec<SourceEntry> = Vec::new();
    let mut files: Vec<SetFile> = Vec::new();
    // image 0.25.10 WebP encoder is lossless-only (verified in
    // image-0.25.10/src/codecs/webp/encoder.rs: "only lossless encoding
    // is supported"), so no lossy q90 variants are produced.
    let mut notes: Vec<String> = vec![
        "WebP kayıplı q90 üretilmedi: image crate WebP kodlayıcısı yalnız kayıpsız destekler.".to_string(),
        format!("basis iş parçacığı sayısı: {threads}"),
        "KTX2 kapsayıcısı: vkFormat=0, BasisLZ, tek düzey kaydı içinde .basis blob'u (bkz. src/lib.rs üstbilgisi).".to_string(),
        "KTX2-UASTC-zstd varyantları: aynı .basis blob'u, supercompressionScheme=2 (Zstandard), düzey 3/9/19; byteLength sıkıştırılmış, uncompressedByteLength blob boyutu.".to_string(),
        format!("AVIF (ravif {AVIF_QUALITY:.0}/hız {AVIF_SPEED}, 8 bit 4:4:4): tüm varlıklar için yazılır; alfalı karakterlerde alfa yardımcı öğesi de kodlanır, opak varlıklarda tek öğe kalır."),
    ];

    for asset in &assets {
        let (w, h) = (asset.img.width(), asset.img.height());
        let rgba_name = format!("{}.rgba", asset.name);
        std::fs::write(out_dir.join(&rgba_name), asset.img.as_raw())
            .map_err(|e| err_io(&out_dir.join(&rgba_name), e))?;
        sources.push(SourceEntry {
            asset: asset.name.to_string(),
            rgba_file: rgba_name,
            width: w,
            height: h,
        });

        // PNG (no mipmaps in PNG variants of this set).
        {
            let file = format!("{}-png.png", asset.name);
            let path = out_dir.join(&file);
            let t = Instant::now();
            image::DynamicImage::ImageRgba8(asset.img.clone())
                .save_with_format(&path, image::ImageFormat::Png)
                .map_err(|e| format!("{} PNG yazılamadı: {e}", path.display()))?;
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let bytes = std::fs::metadata(&path).map_err(|e| err_io(&path, e))?.len();
            files.push(SetFile {
                asset: asset.name.to_string(), file, format: "png".to_string(),
                width: w, height: h, mipmaps: false, rdo: None, quality: None,
                zstd_level: None, bytes, encode_ms: ms,
            });
        }

        // WebP lossless.
        {
            let file = format!("{}-webp-lossless.webp", asset.name);
            let path = out_dir.join(&file);
            let t = Instant::now();
            let mut buf: Vec<u8> = Vec::new();
            image::codecs::webp::WebPEncoder::new_lossless(&mut buf)
                .write_image(asset.img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
                .map_err(|e| format!("{} WebP kodlanamadı: {e}", path.display()))?;
            let n = buf.len() as u64;
            std::fs::write(&path, &buf).map_err(|e| err_io(&path, e))?;
            let ms = t.elapsed().as_secs_f64() * 1e3;
            files.push(SetFile {
                asset: asset.name.to_string(), file, format: "webp-lossless".to_string(),
                width: w, height: h, mipmaps: false, rdo: None, quality: None,
                zstd_level: None, bytes: n, encode_ms: ms,
            });
        }

        // AVIF for every asset: ravif writes an alpha item only
        // when some pixel is not opaque (characters), opaque
        // assets (background, ui) stay single-item.
        {
            let file = format!("{}-avif.avif", asset.name);
            let path = out_dir.join(&file);
            eprintln!("üretiliyor: {file} (ravif, uzun sürebilir)");
            let t = Instant::now();
            let buf = encode_avif_rgba(asset.img.as_raw(), w, h)?;
            let n = buf.len() as u64;
            std::fs::write(&path, &buf).map_err(|e| err_io(&path, e))?;
            let ms = t.elapsed().as_secs_f64() * 1e3;
            files.push(SetFile {
                asset: asset.name.to_string(), file, format: "avif".to_string(),
                width: w, height: h, mipmaps: false, rdo: None, quality: None,
                zstd_level: None, bytes: n, encode_ms: ms,
            });
        }

        // KTX2 variants: (suffix, basis format, RDO scalar, ETC1S quality, mipmaps, rdo field)
        let ktx_variants: [(&str, BasisTextureFormat, Option<f32>, u32, bool, Option<bool>); 8] = [
            ("ktx2-uastc-rdooff-nomip", BasisTextureFormat::UASTC4x4, None, 0, false, Some(false)),
            ("ktx2-uastc-rdooff-mip", BasisTextureFormat::UASTC4x4, None, 0, true, Some(false)),
            ("ktx2-uastc-rdoon-nomip", BasisTextureFormat::UASTC4x4, Some(1.0), 0, false, Some(true)),
            ("ktx2-uastc-rdoon-mip", BasisTextureFormat::UASTC4x4, Some(1.0), 0, true, Some(true)),
            ("ktx2-etc1s-q128-nomip", BasisTextureFormat::ETC1S, None, 128, false, None),
            ("ktx2-etc1s-q128-mip", BasisTextureFormat::ETC1S, None, 128, true, None),
            ("ktx2-etc1s-q255-nomip", BasisTextureFormat::ETC1S, None, 255, false, None),
            ("ktx2-etc1s-q255-mip", BasisTextureFormat::ETC1S, None, 255, true, None),
        ];
        for (suffix, bfmt, rdo_scalar, quality, mipmaps, rdo_field) in ktx_variants {
            let fmt_name = match bfmt {
                BasisTextureFormat::UASTC4x4 => "ktx2-uastc",
                BasisTextureFormat::ETC1S => "ktx2-etc1s",
            };
            let file = format!("{}-{suffix}.ktx2", asset.name);
            let path = out_dir.join(&file);
            eprintln!("üretiliyor: {file} (bu uzun sürebilir)");
            let t = Instant::now();
            let blob = encode_basis(&asset.img, bfmt, rdo_scalar, quality, mipmaps, threads)?;
            let wrapped = write_ktx2_basis(&blob, w, h);
            let n = wrapped.len() as u64;
            std::fs::write(&path, &wrapped).map_err(|e| err_io(&path, e))?;
            let ms = t.elapsed().as_secs_f64() * 1e3;
            files.push(SetFile {
                asset: asset.name.to_string(),
                file,
                format: fmt_name.to_string(),
                width: w,
                height: h,
                mipmaps,
                rdo: rdo_field,
                quality: if matches!(bfmt, BasisTextureFormat::ETC1S) { Some(quality) } else { None },
                zstd_level: None,
                bytes: n,
                encode_ms: ms,
            });

            // T1/K14: same UASTC blob, zstd supercompression at 3/9/19.
            // encode_ms here is the marginal compress+wrap+write time;
            // the blob production time is already in the plain entry.
            if matches!(bfmt, BasisTextureFormat::UASTC4x4) {
                for zlevel in KTX2_ZSTD_LEVELS {
                    let zfile = format!("{}-{suffix}-zstd{zlevel}.ktx2", asset.name);
                    let zpath = out_dir.join(&zfile);
                    eprintln!("üretiliyor: {zfile}");
                    let t = Instant::now();
                    let zwrapped = write_ktx2_uastc_zstd(&blob, w, h, zlevel)?;
                    let zn = zwrapped.len() as u64;
                    std::fs::write(&zpath, &zwrapped).map_err(|e| err_io(&zpath, e))?;
                    let zms = t.elapsed().as_secs_f64() * 1e3;
                    files.push(SetFile {
                        asset: asset.name.to_string(),
                        file: zfile,
                        format: "ktx2-uastc-zstd".to_string(),
                        width: w,
                        height: h,
                        mipmaps,
                        rdo: rdo_field,
                        quality: None,
                        zstd_level: Some(zlevel),
                        bytes: zn,
                        encode_ms: zms,
                    });
                }
            }
        }
    }

    let manifest = SetManifest { sources, files, notes };
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("set.json serileştirilemedi: {e}"))?;
    let set_path = out_dir.join("set.json");
    std::fs::write(&set_path, json).map_err(|e| err_io(&set_path, e))?;
    eprintln!("set yazıldı: {} ({} dosya)", set_path.display(), manifest.files.len());
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("HATA: {e}");
        std::process::exit(1);
    }
}
