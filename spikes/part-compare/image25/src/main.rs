//! Resmî Basis Universal 2.5 açıcısı (C++, ince kendi bağımız) ↔ basisu 0.1.1. Kullanım: bench-image25 <klasör>
use basisu::{DecodeFlags, TargetFormat as T, Transcoder as Rs};
use std::hint::black_box;
use std::time::Instant;
unsafe extern "C" {
    fn b25_init();
    fn b25_run(d: *const u8, n: u32, fmt: u32, out: *mut u8, cap: usize) -> usize;
}
fn c25(b: &[u8], f: T) -> Option<Vec<u8>> {
    // SAFETY: işaretçi+uzunluk çiftleri canlı dilimlerden gelir; ilk çağrı yalnız boyutu sorar.
    unsafe {
        let n = b25_run(b.as_ptr(), b.len() as u32, f as u32, std::ptr::null_mut(), 0);
        let mut v = vec![0u8; n];
        (n > 0 && b25_run(b.as_ptr(), b.len() as u32, f as u32, v.as_mut_ptr(), n) == n).then_some(v)
    }
}
fn ms(mut f: impl FnMut()) -> f64 {
    f();
    let mut v: Vec<f64> = (0..9).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f64() * 1e3 }).collect();
    v.sort_by(f64::total_cmp);
    v[4]
}
fn main() {
    unsafe { b25_init() };
    let mut fs: Vec<_> = std::fs::read_dir(std::env::args().nth(1).unwrap()).unwrap().map(|e| e.unwrap().path()).collect();
    fs.sort();
    let mut rows = vec![];
    for f in fs.iter().filter(|f| f.extension().is_some_and(|e| e == "ktx2")) {
        let raw = std::fs::read(f).unwrap();
        let b = &raw[raw.windows(4).position(|w| w == [0x73, 0x42, 0x13, 0x00]).unwrap()..];
        for (n, t) in [("ASTC4x4", T::Astc4x4Rgba), ("BC7", T::Bc7Rgba), ("ETC2", T::Etc2Rgba), ("RGBA32", T::Rgba32)] {
            let c = c25(b, t).expect("C++ 2.5 açamadı");
            let r = Rs::new(b).unwrap().transcode(0, t, DecodeFlags::NONE).unwrap();
            let fark = c.chunks(16).zip(r.chunks(16)).filter(|(a, b)| a != b).count();
            rows.push(format!(
                r#"{{"dosya":"{}","hedef":"{n}","cpp25_ms":{:.2},"rust_ms":{:.2},"boyut_ayni":{},"farkli_blok":{fark}}}"#,
                f.file_stem().unwrap().to_string_lossy(), ms(|| { black_box(c25(b, t)); }),
                ms(|| { black_box(Rs::new(b).unwrap().transcode(0, t, DecodeFlags::NONE).unwrap()); }), c.len() == r.len()
            ));
        }
    }
    println!("[\n{}\n]", rows.join(",\n"));
}
