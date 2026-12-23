//! Basis açıcı karşılaştırması: basis-universal 0.3.1 (C++ bağı) ↔ basisu 0.1.1 (saf Rust).
//! Girdi: spikes/assets/assets-prep çıktısı (*.ktx2; içindeki `.basis` bloğu kullanılır) ve <ad>-png.png başvurusu.
//! Kullanım: bench-image <klasör>  → stdout'a JSON.
use basis_universal::transcoding::{TranscodeParameters, Transcoder as Cpp, TranscoderTextureFormat as F};
use basisu::{DecodeFlags, TargetFormat as T, Transcoder as Rs};
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

fn cpp(b: &[u8], f: F) -> Option<Vec<u8>> {
    let mut t = Cpp::new();
    if !t.validate_header(b) {
        return None;
    }
    t.prepare_transcoding(b).ok()?;
    let p = TranscodeParameters { image_index: 0, level_index: 0, ..Default::default() };
    let r = t.transcode_image_level(b, f, p).ok();
    t.end_transcoding();
    r
}
fn rs(b: &[u8], f: T) -> Option<Vec<u8>> {
    Rs::new(b).ok()?.transcode(0, f, DecodeFlags::NONE).ok()
}
fn ms(mut f: impl FnMut()) -> f64 {
    f();
    let mut v: Vec<f64> = (0..9)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    v.sort_by(f64::total_cmp);
    v[4]
}
fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let s: f64 = a.iter().zip(b).map(|(x, y)| (*x as f64 - *y as f64).powi(2)).sum();
    if s == 0.0 { 999.0 } else { 10.0 * (65025.0 * a.len().min(b.len()) as f64 / s).log10() }
}

fn main() {
    basis_universal::transcoder_init();
    let dir = std::env::args().nth(1).expect("klasör");
    let mut fs: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    fs.sort();
    let mut rows = vec![];
    for f in fs.iter().filter(|f| f.extension().is_some_and(|e| e == "ktx2")) {
        let name = f.file_stem().unwrap().to_string_lossy().to_string();
        let raw = std::fs::read(f).unwrap();
        // Denemenin KTX2 kabı `.basis` bloğunu olduğu gibi taşır; imza "sB" + sürüm 0x13.
        let at = raw.windows(4).position(|w| w == [0x73, 0x42, 0x13, 0x00]).expect(".basis imzası yok");
        let b = &raw[at..];
        let img = image::open(format!("{dir}/{}-png.png", name.split('-').next().unwrap())).unwrap().to_rgba8();
        for (n, cf, rf) in [
            ("ASTC4x4", F::ASTC_4x4_RGBA, T::Astc4x4Rgba),
            ("BC7", F::BC7_RGBA, T::Bc7Rgba),
            ("ETC2", F::ETC2_RGBA, T::Etc2Rgba),
            ("RGBA32", F::RGBA32, T::Rgba32),
        ] {
            let (c, r) = (cpp(b, cf).expect("C++ açamadı"), rs(b, rf));
            let Some(r) = r else {
                rows.push(format!(r#"{{"dosya":"{name}","hedef":"{n}","hata":"basisu açamadı"}}"#));
                continue;
            };
            let farkli = c.chunks(16).zip(r.chunks(16)).filter(|(a, b)| a != b).count();
            let (tc, tr) = (ms(|| { black_box(cpp(b, cf)); }), ms(|| { black_box(rs(b, rf)); }));
            let q = if n == "RGBA32" {
                format!(r#","psnr_cpp":{:.2},"psnr_rust":{:.2}"#, psnr(&c, &img), psnr(&r, &img))
            } else { String::new() };
            rows.push(format!(
                r#"{{"dosya":"{name}","hedef":"{n}","cpp_ms":{tc:.2},"rust_ms":{tr:.2},"boyut_ayni":{},"farkli_blok_yuzde":{:.2}{q}}}"#,
                c.len() == r.len(), 100.0 * farkli as f64 / (c.len() / 16) as f64
            ));
        }
        // Bozuk dosya: yalnız Rust (C++ bağı bozuk veride süreci düşürebilir, ayrı süreç ister).
        std::panic::set_hook(Box::new(|i| eprintln!("PANİK {}", i.location().unwrap())));
        let (mut x, mut pan) = (0x9E3779B97F4A7C15u64, 0);
        let n = if b.len() > 500_000 { 60 } else { 300 };
        for i in 0..n {
            let mut c = b.to_vec();
            for _ in 0..12 {
                x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                let span = if i % 2 == 0 { 300.min(c.len()) } else { c.len() };
                c[(x >> 16) as usize % span] = x as u8;
            }
            if i % 5 == 0 { c.truncate((x >> 20) as usize % b.len()); }
            pan += catch_unwind(AssertUnwindSafe(|| rs(&c, T::Bc7Rgba))).is_err() as usize;
        }
        rows.push(format!(r#"{{"dosya":"{name}","hedef":"bozuk dosya","deneme":{n},"rust_panik":{pan}}}"#));
    }
    println!("[\n{}\n]", rows.join(",\n"));
}
