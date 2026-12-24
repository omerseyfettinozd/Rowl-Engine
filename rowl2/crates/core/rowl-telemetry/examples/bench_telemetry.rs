//! Latency of one enabled and one disabled event; run with `--release`.

use std::hint::black_box;
use std::time::{Duration, Instant};

use rowl_telemetry::{Builder, CrashRing, FileLimits, JsonlFileSink};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;

const SAMPLES: usize = 200_000;
const WARMUP: usize = 20_000;
const FRAME: usize = 200;
const DISABLED_BATCH: usize = 100;

fn report(name: &str, mut nanos: Vec<f64>) {
    nanos.sort_by(f64::total_cmp);
    let at = |q: f64| nanos[((nanos.len() - 1) as f64 * q) as usize];
    println!(
        "{name}: p50 {:.1} ns, p99 {:.1} ns, p99.9 {:.1} ns, max {:.0} ns",
        at(0.5),
        at(0.99),
        at(0.999),
        at(1.0)
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::temp_dir().join(format!("rowl-telemetry-bench-{}", std::process::id()));
    let (ring, _) = CrashRing::open(&dir.join("ring.bin"), CrashRing::DEFAULT_BYTES)?;
    let sink = JsonlFileSink::open(&dir, FileLimits::default())?;
    let (layer, handle) = Builder::new("bench", "dev").ring(ring).sink(sink).build();
    let subscriber = tracing_subscriber::registry()
        .with(LevelFilter::INFO)
        .with(layer);
    tracing::subscriber::set_global_default(subscriber)?;

    let mut timer = Vec::with_capacity(SAMPLES);
    let mut enabled = Vec::with_capacity(SAMPLES);
    for n in 0..WARMUP + SAMPLES {
        let start = Instant::now();
        tracing::info!(
            frame = black_box(n),
            ms = black_box(16.6),
            scene = "intro",
            ok = true
        );
        let spent = start.elapsed();
        if n >= WARMUP {
            enabled.push(spent.as_nanos() as f64);
            let empty = Instant::now();
            timer.push(empty.elapsed().as_nanos() as f64);
        }
        if n % FRAME == FRAME - 1 {
            handle.flush(Duration::from_millis(2));
        }
    }

    let mut disabled = Vec::with_capacity(SAMPLES);
    for n in 0..SAMPLES {
        let start = Instant::now();
        for _ in 0..DISABLED_BATCH {
            tracing::debug!(frame = black_box(n), ms = black_box(16.6));
        }
        disabled.push(start.elapsed().as_nanos() as f64 / DISABLED_BATCH as f64);
    }

    let stats = handle.stats();
    handle.shutdown();
    println!("{SAMPLES} samples, ring + file sink, flush every {FRAME} events; {stats:?}");
    report("timer alone (included below)", timer);
    report("enabled event", enabled);
    report("disabled event (per event, batches of 100)", disabled);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
