//! AVIF -> KTX2 transcode timing (K14, PC + Android).
//!
//! For each AVIF file given on the command line: decode it with
//! `decode_avif_rgba` (lib.rs, rav1d), re-encode the pixels with
//! the same settings assets-prep uses for the RDO-on,
//! no-mipmap UASTC variant (basis-universal, RDO scalar 1.0) and
//! wrap the blob with `write_ktx2_uastc_zstd` at level 3, then
//! report per-file decode/encode/total times (median of --runs
//! runs, default 3), the KTX2 size and the PSNR of the decoded
//! pixels against the source PNG (`<asset>-png.png` next to the
//! AVIF, or in --ref-dir), as one JSON object on stdout.
//! Progress goes to stderr (Turkish).
//!
//! Usage: assets-transcode [--runs N] [--threads N] [--ref-dir DIR]
//!        [--out-dir DIR] <file.avif>...
//! --out-dir additionally writes `<asset>-avif-ktx2-uastc-rdoon-nomip-zstd3.ktx2`
//! per input. Reference lookup: the asset stem is the file name
//! without a trailing "-avif" (character1-avif.avif -> character1),
//! the reference is `<stem>-png.png`, then `<stem>.rgba` (raw,
//! sized from the decoded picture). A missing reference leaves
//! the PSNR fields null instead of failing the timing.

use std::path::{Path, PathBuf};
use std::time::Instant;

use assets_spike::{decode_avif_rgba, stats_ms, write_ktx2_uastc_zstd};
use basis_universal::encoding::{ColorSpace, Compressor, CompressorParams};
use basis_universal::transcoding::BasisTextureFormat;
use serde::Serialize;

const ZSTD_LEVEL: i32 = 3;
const RDO_SCALAR: f32 = 1.0;

#[derive(Serialize)]
struct TranscodeOut {
    file: String,
    width: u32,
    height: u32,
    avif_bytes: u64,
    ktx2_bytes: Option<u64>,
    runs: usize,
    decode_ms_median: Option<f64>,
    encode_ms_median: Option<f64>,
    total_ms_median: Option<f64>,
    decode_ms_samples: Vec<f64>,
    encode_ms_samples: Vec<f64>,
    total_ms_samples: Vec<f64>,
    psnr_rgb_db: Option<f64>,
    psnr_a_db: Option<f64>,
    psnr_rgba_db: Option<f64>,
    error: Option<String>,
}

#[derive(Serialize)]
struct Report {
    runs: usize,
    threads: u32,
    zstd_level: i32,
    rdo: bool,
    mipmaps: bool,
    files: Vec<TranscodeOut>,
}

fn psnr_db(mse: f64) -> Option<f64> {
    if mse <= 0.0 || !mse.is_finite() {
        None
    } else {
        Some(10.0 * (255.0 * 255.0 / mse).log10())
    }
}

/// PSNRs of `got` against `reference` (tight RGBA8, same size);
/// same MSE definitions as assets-bench's `quality_measure`.
fn psnrs(reference: &[u8], got: &[u8]) -> (Option<f64>, Option<f64>, Option<f64>) {
    let n = got.len() / 4;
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
    (
        psnr_db(se_rgb / (3.0 * n as f64)),
        psnr_db(se_a / n as f64),
        psnr_db((se_rgb + se_a) / (4.0 * n as f64)),
    )
}

/// Same UASTC+RDO settings as assets-prep's RDO-on variant
/// (no mipmaps here: this measures the single-level transcode).
fn encode_basis_uastc_rdo(rgba: &[u8], w: u32, h: u32, threads: u32) -> Result<Vec<u8>, String> {
    let mut compressor = Compressor::new(threads);
    let mut params = CompressorParams::new();
    params.set_color_space(ColorSpace::Srgb);
    params.set_basis_format(BasisTextureFormat::UASTC4x4);
    params.set_rdo_uastc(Some(RDO_SCALAR));
    params.set_generate_mipmaps(false);
    params.source_image_mut(0).init(rgba, w, h, 4);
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

fn reference_pixels(avif_path: &Path, ref_dir: &Path, w: u32, h: u32) -> Option<Vec<u8>> {
    let stem = avif_path.file_stem()?.to_str()?.strip_suffix("-avif")?;
    let png = ref_dir.join(format!("{stem}-png.png"));
    if let Ok(bytes) = std::fs::read(&png) {
        if let Ok(img) = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png) {
            let img = img.to_rgba8();
            if img.width() == w && img.height() == h {
                return Some(img.into_raw());
            }
        }
    }
    let raw = std::fs::read(ref_dir.join(format!("{stem}.rgba"))).ok()?;
    if raw.len() == (w * h * 4) as usize {
        Some(raw)
    } else {
        None
    }
}

fn measure(
    path: &Path,
    ref_dir: &Path,
    out_dir: Option<&Path>,
    runs: usize,
    threads: u32,
) -> TranscodeOut {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = TranscodeOut {
        file: name.clone(),
        width: 0,
        height: 0,
        avif_bytes: 0,
        ktx2_bytes: None,
        runs,
        decode_ms_median: None,
        encode_ms_median: None,
        total_ms_median: None,
        decode_ms_samples: Vec::new(),
        encode_ms_samples: Vec::new(),
        total_ms_samples: Vec::new(),
        psnr_rgb_db: None,
        psnr_a_db: None,
        psnr_rgba_db: None,
        error: None,
    };
    let work = |out: &mut TranscodeOut| -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{} okunamadı: {e}", path.display()))?;
        out.avif_bytes = bytes.len() as u64;
        let mut first_decoded: Option<(Vec<u8>, u32, u32)> = None;
        for _ in 0..runs {
            let t_all = Instant::now();
            let t = Instant::now();
            let (rgba, w, h) = decode_avif_rgba(&bytes)?;
            let decode_ms = t.elapsed().as_secs_f64() * 1e3;
            let t = Instant::now();
            let blob = encode_basis_uastc_rdo(&rgba, w, h, threads)?;
            let ktx2 = write_ktx2_uastc_zstd(&blob, w, h, ZSTD_LEVEL)?;
            let encode_ms = t.elapsed().as_secs_f64() * 1e3;
            let total_ms = t_all.elapsed().as_secs_f64() * 1e3;
            out.decode_ms_samples.push(decode_ms);
            out.encode_ms_samples.push(encode_ms);
            out.total_ms_samples.push(total_ms);
            out.width = w;
            out.height = h;
            if out.ktx2_bytes.is_none() {
                out.ktx2_bytes = Some(ktx2.len() as u64);
                if let Some(dir) = out_dir {
                    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("asset");
                    let ktx_name = format!("{stem}-avif-ktx2-uastc-rdoon-nomip-zstd{ZSTD_LEVEL}.ktx2");
                    std::fs::create_dir_all(dir)
                        .and_then(|()| std::fs::write(dir.join(&ktx_name), &ktx2))
                        .map_err(|e| format!("{ktx_name} yazılamadı: {e}"))?;
                }
            }
            if first_decoded.is_none() {
                first_decoded = Some((rgba, w, h));
            }
        }
        if let Some((rgba, w, h)) = &first_decoded {
            if let Some(reference) = reference_pixels(path, ref_dir, *w, *h) {
                let (rgb, a, rgba_psnr) = psnrs(&reference, rgba);
                out.psnr_rgb_db = rgb;
                out.psnr_a_db = a;
                out.psnr_rgba_db = rgba_psnr;
            } else {
                eprintln!("UYARI: {name} için kaynak PNG bulunamadı, PSNR null");
            }
        }
        Ok(())
    };
    if let Err(e) = work(&mut out) {
        out.error = Some(e);
    }
    out.decode_ms_median = out.decode_ms_samples.first().map(|_| stats_ms(&out.decode_ms_samples).0);
    out.encode_ms_median = out.encode_ms_samples.first().map(|_| stats_ms(&out.encode_ms_samples).0);
    out.total_ms_median = out.total_ms_samples.first().map(|_| stats_ms(&out.total_ms_samples).0);
    out
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut runs, mut threads, mut ref_dir, mut out_dir, mut files) =
        (3usize, 0u32, None::<PathBuf>, None::<PathBuf>, Vec::new());
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--runs" => {
                i += 1;
                runs = args.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
                if runs == 0 {
                    return Err("--runs pozitif bir sayı olmalı".to_string());
                }
            }
            "--threads" => {
                i += 1;
                threads = args.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
                if threads == 0 {
                    return Err("--threads pozitif bir sayı olmalı".to_string());
                }
            }
            "--ref-dir" => {
                i += 1;
                ref_dir = args.get(i).map(PathBuf::from);
                if ref_dir.is_none() {
                    return Err("--ref-dir değeri yok".to_string());
                }
            }
            "--out-dir" => {
                i += 1;
                out_dir = args.get(i).map(PathBuf::from);
                if out_dir.is_none() {
                    return Err("--out-dir değeri yok".to_string());
                }
            }
            other if other.starts_with("--") => {
                return Err(format!("bilinmeyen seçenek: {other}"));
            }
            other => files.push(PathBuf::from(other)),
        }
        i += 1;
    }
    if files.is_empty() {
        return Err("kullanım: assets-transcode [--runs N] [--threads N] [--ref-dir DIR] [--out-dir DIR] <avif...>".to_string());
    }
    if threads == 0 {
        threads = std::thread::available_parallelism()
            .map(|n| (n.get() as u32).clamp(2, 8))
            .unwrap_or(4);
    }

    let mut results = Vec::new();
    for path in &files {
        eprintln!("dönüştürülüyor: {} ({} koşu)", path.display(), runs);
        let dir = ref_dir
            .clone()
            .or_else(|| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        results.push(measure(path, &dir, out_dir.as_deref(), runs, threads));
    }
    let any_error = results.iter().any(|r| r.error.is_some());
    let report = Report {
        runs,
        threads,
        zstd_level: ZSTD_LEVEL,
        rdo: true,
        mipmaps: false,
        files: results,
    };
    let text = serde_json::to_string_pretty(&report)
        .map_err(|e| format!("rapor serileştirilemedi: {e}"))?;
    println!("{text}");
    if any_error {
        return Err("bir veya daha çok dosya dönüştürülemedi (ayrıntı JSON error alanında)".to_string());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("HATA: {e}");
        std::process::exit(1);
    }
}
