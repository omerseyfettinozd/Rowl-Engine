//! Root-cause probe for rare slow telemetry events (Linux only).
//!
//! For every event it records the duration plus, around it, the thread's
//! involuntary/voluntary context switches, minor/major page faults and the CPU
//! it ran on. Slow events (> threshold) are then attributed to the counter that
//! changed during them.
//!
//! Run: cargo run --release -p slice-core --example telemetry_spikes [events] [threshold_us]

use slice_core::telemetry::Telemetry;
use std::time::Instant;

#[derive(Clone, Copy)]
struct Counters {
    nivcsw: i64,
    nvcsw: i64,
    minflt: i64,
    majflt: i64,
}

fn counters() -> Counters {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: valid pointer to a zeroed rusage; RUSAGE_THREAD is Linux-specific.
    unsafe { libc::getrusage(libc::RUSAGE_THREAD, &mut ru) };
    Counters { nivcsw: ru.ru_nivcsw, nvcsw: ru.ru_nvcsw, minflt: ru.ru_minflt, majflt: ru.ru_majflt }
}

fn cpu() -> i32 {
    // SAFETY: no arguments.
    unsafe { libc::sched_getcpu() }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: usize = args.next().and_then(|s| s.parse().ok()).unwrap_or(200_000);
    let thr_us: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(5.0);
    let dir = std::env::temp_dir().join(format!("rowl-telemetry-spikes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut t = Telemetry::new(Some(&dir)).expect("telemetry");
    // Exact BufWriter model: a write that does not fit flushes the buffer first.
    let buf_cap = 64 * 1024usize;
    let mut buffered = 0usize;
    let line_len = |seq: u64, name: &str, i: usize| {
        format!(r#"{{"ts_us":1700000000000000,"seq":{seq},"name":"{name}","fields":{{"i":{i}}}}}"#).len() + 1
    };
    let mut seq = 0u64;
    for _ in 0..1_000 {
        let _ = t.event("probe.warmup", serde_json::json!({"i": 0}));
        seq += 1;
        let l = line_len(seq, "probe.warmup", 0);
        if buffered + l > buf_cap { buffered = 0; }
        buffered += l;
    }

    let (mut slow, mut by_inv, mut by_vol, mut by_flt, mut by_mig, mut by_flush, mut unexplained) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut all: Vec<f64> = Vec::with_capacity(n);
    let mut worst: Vec<(f64, String)> = Vec::new();
    let mut flushes = 0usize;
    for i in 0..n {
        let fields = serde_json::json!({"i": i});
        let (c0, cpu0) = (counters(), cpu());
        let t0 = Instant::now();
        let d = t.event("probe.measure", fields);
        let wall = t0.elapsed();
        let (c1, cpu1) = (counters(), cpu());
        let us = d.as_secs_f64() * 1e6;
        all.push(us);
        seq += 1;
        let l = line_len(seq, "probe.measure", i);
        let flushed = buffered + l > buf_cap;
        if flushed {
            buffered = 0;
            flushes += 1;
        }
        buffered += l;
        if us > thr_us {
            slow += 1;
            let mut why = Vec::new();
            if c1.nivcsw > c0.nivcsw { by_inv += 1; why.push("zorunlu bağlam değişimi"); }
            if c1.nvcsw > c0.nvcsw { by_vol += 1; why.push("gönüllü bağlam değişimi (G/Ç bekleme)"); }
            if c1.minflt > c0.minflt || c1.majflt > c0.majflt { by_flt += 1; why.push("sayfa hatası"); }
            if cpu0 != cpu1 { by_mig += 1; why.push("çekirdek değişti"); }
            if flushed { by_flush += 1; why.push("tampon boşaltma"); }
            if why.is_empty() { unexplained += 1; why.push("sayaçlarda iz yok"); }
            worst.push((us, format!("i={i} {:.2}µs (duvar {:.2}µs) cpu {cpu0}->{cpu1}: {}", us, wall.as_secs_f64() * 1e6, why.join(", "))));
        }
    }
    t.flush();
    drop(t);
    let _ = std::fs::remove_dir_all(&dir);

    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pct = |p: f64| all[((p * all.len() as f64).ceil() as usize).saturating_sub(1).min(all.len() - 1)];
    println!("n={n} p50={:.3}µs p99={:.3}µs p99.9={:.3}µs max={:.3}µs", pct(0.5), pct(0.99), pct(0.999), all[all.len() - 1]);
    println!("tahmini tampon boşaltma: {flushes}");
    println!(
        "yavaş (>{thr_us}µs): {slow} | zorunlu bağlam değişimi {by_inv} | gönüllü {by_vol} | sayfa hatası {by_flt} | çekirdek değişimi {by_mig} | tampon boşaltma {by_flush} | izsiz {unexplained}"
    );
    worst.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for (_, line) in worst.iter().take(10) {
        println!("  {line}");
    }
}
