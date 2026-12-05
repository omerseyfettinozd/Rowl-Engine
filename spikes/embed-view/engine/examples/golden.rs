//! K37 golden-frame determinism probe.
//!
//! golden record <dir> [w h]   — renders the common test scene at fixed times via `rowl_view_snapshot`
//!                               (twice each, to check run-to-run repeatability) and writes raw RGBA.
//! golden compare <dirA> <dirB> — per-frame pixel difference between two recordings (e.g. two GPUs).
//!
//! GPU choice is external: `VK_DRIVER_FILES=…` (NVIDIA / RADV / lavapipe) or `WGPU_BACKEND=gl`.

use rowl_embed::*;
use std::path::Path;

const TIMES: [f32; 5] = [0.0, 0.25, 1.0, 2.5, 7.0];

fn adapter() -> String {
    let mut buf = vec![0u8; 512];
    let mut len = 0usize;
    unsafe { rowl_view_adapter_info(buf.as_mut_ptr(), buf.len(), &mut len) };
    String::from_utf8_lossy(&buf[..len.min(512)]).into_owned()
}

fn record(dir: &Path, w: u32, h: u32) {
    std::fs::create_dir_all(dir).unwrap();
    let mut handle = 0usize;
    let st = unsafe { rowl_view_create(w, h, &mut handle) };
    if st as i32 != 0 {
        let mut buf = vec![0u8; 1024];
        let mut len = 0usize;
        unsafe { rowl_last_error(buf.as_mut_ptr(), buf.len(), &mut len) };
        panic!("create {}: {}", st as i32, String::from_utf8_lossy(&buf[..len.min(1024)]));
    }
    let stride = w as usize * 4;
    let mut a = vec![0u8; stride * h as usize];
    let mut b = vec![0u8; stride * h as usize];
    let mut repeat_diff = 0usize;
    for (i, t) in TIMES.iter().enumerate() {
        let t0 = std::time::Instant::now();
        unsafe { rowl_view_snapshot(handle, *t, a.as_mut_ptr(), stride, a.len()) };
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        unsafe { rowl_view_snapshot(handle, *t, b.as_mut_ptr(), stride, b.len()) };
        let d = a.iter().zip(&b).filter(|(x, y)| x != y).count();
        repeat_diff += d;
        std::fs::write(dir.join(format!("f{i}.rgba")), &a).unwrap();
        eprintln!("frame {i} t={t} snapshot_ms={ms:.2} repeat_diff_bytes={d}");
    }
    std::fs::write(dir.join("info.txt"), format!("{}\n{w} {h}\n", adapter())).unwrap();
    rowl_view_destroy(handle);
    println!("GOLDEN_RECORD {{\"adapter\":{:?},\"w\":{w},\"h\":{h},\"repeat_diff_bytes\":{repeat_diff}}}", adapter());
}

fn compare(a: &Path, b: &Path) {
    let info = |d: &Path| std::fs::read_to_string(d.join("info.txt")).unwrap_or_default().lines().next().unwrap_or("").to_string();
    println!("A: {}\nB: {}", info(a), info(b));
    for i in 0..TIMES.len() {
        let x = std::fs::read(a.join(format!("f{i}.rgba"))).unwrap();
        let y = std::fs::read(b.join(format!("f{i}.rgba"))).unwrap();
        assert_eq!(x.len(), y.len(), "boyut farklı");
        let px = x.len() / 4;
        let (mut max, mut over2, mut over8, mut se) = (0u8, 0usize, 0usize, 0f64);
        for (p, q) in x.chunks_exact(4).zip(y.chunks_exact(4)) {
            let d = (0..4).map(|c| p[c].abs_diff(q[c])).max().unwrap();
            max = max.max(d);
            over2 += (d > 2) as usize;
            over8 += (d > 8) as usize;
            se += (0..3).map(|c| (p[c] as f64 - q[c] as f64).powi(2)).sum::<f64>();
        }
        let mse = se / (px as f64 * 3.0);
        let psnr = if mse == 0.0 { f64::INFINITY } else { 10.0 * (255.0f64 * 255.0 / mse).log10() };
        println!(
            "GOLDEN_DIFF {{\"frame\":{i},\"t\":{},\"identical\":{},\"max\":{max},\"px_over2_pct\":{:.4},\"px_over8_pct\":{:.4},\"psnr_db\":{}}}",
            TIMES[i], x == y, over2 as f64 * 100.0 / px as f64, over8 as f64 * 100.0 / px as f64,
            if psnr.is_finite() { format!("{psnr:.2}") } else { "null".into() }
        );
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("record") => {
            let w = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1280);
            let h = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(720);
            record(Path::new(&a[1]), w, h)
        }
        Some("compare") => compare(Path::new(&a[1]), Path::new(&a[2])),
        _ => eprintln!("kullanım: golden record <dizin> [w h] | golden compare <A> <B>"),
    }
}
