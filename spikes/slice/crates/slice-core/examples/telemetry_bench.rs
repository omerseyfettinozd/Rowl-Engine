 //! Per-event telemetry cost bench: 100k events, prints p50/p99/max (us).
 //!
 //! Run: cargo run --release -p slice-core --example telemetry_bench

 use std::time::Duration;
 use slice_core::telemetry::Telemetry;

 fn percentile(sorted: &[Duration], p: f64) -> Duration {
     let n = sorted.len();
     let idx = ((p * n as f64).ceil() as usize).saturating_sub(1).min(n - 1);
     sorted[idx]
 }

 fn main() {
     let dir = std::env::temp_dir().join(format!("rowl-telemetry-bench-{}", std::process::id()));
     let _ = std::fs::remove_dir_all(&dir);
     let mut t = Telemetry::new(Some(&dir)).expect("telemetry");

     for _ in 0..1_000 {
         let _ = t.event("bench.warmup", serde_json::json!({"i": 0}));
     }

     let mut samples: Vec<Duration> = Vec::with_capacity(100_000);
     for i in 0..100_000i64 {
         samples.push(t.event("bench.measure", serde_json::json!({"i": i})));
     }
     t.flush();
     drop(t);

     samples.sort_unstable();
     let p50 = percentile(&samples, 0.50);
     let p99 = percentile(&samples, 0.99);
     let max = *samples.last().unwrap();
     println!(
         "n={} p50={:.3}us p99={:.3}us max={:.3}us dir={}",
         samples.len(),
         p50.as_secs_f64() * 1e6,
         p99.as_secs_f64() * 1e6,
         max.as_secs_f64() * 1e6,
         dir.display()
     );
     let _ = std::fs::remove_dir_all(&dir);
 }
