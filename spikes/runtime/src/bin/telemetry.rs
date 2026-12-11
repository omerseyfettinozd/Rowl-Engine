//! K11 spike driver.
//!   telemetry bench <dir>            — per-event cost (off / on / spans / 8 threads), sustained 10k/s
//!   telemetry crashtest <dir>        — child writes events then panics / aborts / segfaults; parent recovers the ring
//!   telemetry query <dir>            — JSONL → SQLite, sample agent queries, ingest speed

use runtime_spike::telemetry::{recover, Config, JsonlLayer};
use runtime_spike::{cpu_seconds, percentile};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tracing::{debug, info, info_span, trace, warn};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::prelude::*;

fn install(dir: &Path, level: LevelFilter) -> runtime_spike::telemetry::Guard {
    let cfg = Config { dir: dir.to_path_buf(), ..Default::default() };
    let (layer, guard) = JsonlLayer::install(cfg, "rowl-spike", std::env::consts::OS, "dev").expect("telemetri");
    tracing_subscriber::registry().with(layer.with_filter(level)).init();
    guard
}

fn per_event_ns(n: u64, f: impl Fn(u64)) -> f64 {
    let mut samples = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        for i in 0..n {
            f(i);
        }
        samples.push(t.elapsed().as_nanos() as f64 / n as f64);
    }
    percentile(&mut samples, 0.5)
}

fn bench(dir: &Path) {
    let guard = install(dir, LevelFilter::DEBUG);
    let n = 200_000;
    let off = per_event_ns(n, |i| trace!(i, "kapalı"));
    let on = per_event_ns(n, |i| info!(scene = "yol_ayrimi", frame = i, ms = 1.25, "frame.stats"));
    let on_str = per_event_ns(n, |i| debug!(asset = "images/meadow.jpg", bytes = i, cached = true, "asset.load"));
    let span = per_event_ns(n / 4, |i| {
        let s = info_span!("scene.load", scene = i);
        let _e = s.enter();
        info!(step = "decode", "asset.load");
    }) / 3.0;
    // Cost breakdown: format + lock only, then format + lock + ring bookkeeping without copies.
    let probe = |m: u8| {
        runtime_spike::telemetry::PROBE.store(m, std::sync::atomic::Ordering::Relaxed);
        let v = per_event_ns(n, |i| info!(scene = "yol_ayrimi", frame = i, ms = 1.25, "frame.stats"));
        runtime_spike::telemetry::PROBE.store(0, std::sync::atomic::Ordering::Relaxed);
        v
    };
    let fmt_lock = probe(1);
    let no_copy = probe(2);
    let dispatch_only = probe(3);
    let clock_only = probe(4);
    let raw = |name: &str, f: &dyn Fn() -> u64| {
        let t = Instant::now();
        let mut acc = 0u64;
        for _ in 0..1_000_000 {
            acc = acc.wrapping_add(f());
        }
        std::hint::black_box(acc);
        eprintln!("raw {name}: {:.1} ns", t.elapsed().as_nanos() as f64 / 1e6);
    };
    raw("SystemTime::now", &|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64);
    raw("Instant::now", &|| Instant::now().elapsed().as_nanos() as u64);
    raw("vec 200B append", &|| {
        let mut v = Vec::with_capacity(256);
        v.extend_from_slice(&[7u8; 200]);
        std::hint::black_box(&v);
        v.len() as u64
    });
    for m in 5..=8 {
        eprintln!("probe {m}: {:.1} ns", probe(m));
    }
    eprintln!("variant msg only: {:.1}", per_event_ns(n, |_| info!("x")));
    eprintln!("variant 1 u64: {:.1}", per_event_ns(n, |i| info!(i, "x")));
    eprintln!("variant 1 str: {:.1}", per_event_ns(n, |_| info!(s = "abc", "x")));
    eprintln!("variant 1 f64: {:.1}", per_event_ns(n, |_| info!(f = 1.25, "x")));
    eprintln!("variant name only (no msg): {:.1}", per_event_ns(n, |i| info!(name: "frame.stats", i)));
    // 8 threads at once.
    let t = Instant::now();
    let per = 100_000u64;
    std::thread::scope(|s| {
        for k in 0..8 {
            s.spawn(move || {
                for i in 0..per {
                    info!(thread = k, i, "par");
                }
            });
        }
    });
    let par_ns = t.elapsed().as_nanos() as f64 / (8 * per) as f64;
    std::thread::sleep(Duration::from_millis(200));
    let dropped_burst = guard.dropped();

    // Sustained 10k events/s for 5 s: writer keeps up, CPU cost.
    let cpu0 = cpu_seconds();
    let t = Instant::now();
    let mut i = 0u64;
    while t.elapsed() < Duration::from_secs(5) {
        for _ in 0..100 {
            info!(i, kind = "sustained", "tick");
            i += 1;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let cpu = (cpu_seconds() - cpu0) / t.elapsed().as_secs_f64() * 100.0;
    warn!(code = 7, "bitti");
    let seq = guard.seq();
    drop(guard);
    let bytes: u64 = std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("events-")).map(|e| e.metadata().unwrap().len()).sum();
    println!(
        "TELEMETRY_BENCH {}",
        serde_json::json!({"os": std::env::consts::OS, "arch": std::env::consts::ARCH,
            "off_ns": (off*10.0).round()/10.0, "event_ns": (on*10.0).round()/10.0, "event_str_ns": (on_str*10.0).round()/10.0,
            "probe_format_lock_ns": (fmt_lock*10.0).round()/10.0, "probe_no_copy_ns": (no_copy*10.0).round()/10.0,
            "probe_dispatch_only_ns": (dispatch_only*10.0).round()/10.0, "probe_clock_ns": (clock_only*10.0).round()/10.0,
            "span_plus_event_ns": (span*10.0).round()/10.0, "parallel8_ns_per_event": (par_ns*10.0).round()/10.0,
            "dropped_after_burst": dropped_burst, "sustained_10k_per_s_cpu_pct": (cpu*10.0).round()/10.0,
            "events_total": seq, "jsonl_bytes": bytes, "bytes_per_event": bytes / seq.max(1)})
    );
}

fn child(dir: &Path, mode: &str) {
    let _guard = install(dir, LevelFilter::INFO);
    let span = info_span!("crash.test", mode);
    let _e = span.enter();
    for i in 0..5000u64 {
        info!(i, "before_crash");
    }
    match mode {
        "panic" => panic!("deneme paniği"),
        "abort" => std::process::abort(),
        "segv" => unsafe {
            // SAFETY: deliberately invalid write to provoke SIGSEGV for the test.
            std::ptr::write_volatile(std::ptr::null_mut::<u64>(), 1);
        },
        _ => {}
    }
}

fn crashtest(dir: &Path) {
    let exe = std::env::current_exe().unwrap();
    for mode in ["panic", "abort", "segv"] {
        let d = dir.join(mode);
        let _ = std::fs::remove_dir_all(&d);
        let st = std::process::Command::new(&exe).arg("child").arg(&d).arg(mode).stderr(std::process::Stdio::null()).status().unwrap();
        let recs = recover(&d.join("ring.bin")).unwrap();
        let last_i: Vec<u64> = recs
            .iter()
            .filter_map(|(_, s)| s.split("\"i\":").nth(1).and_then(|x| x.split(|c: char| !c.is_ascii_digit()).next()).and_then(|x| x.parse().ok()))
            .collect();
        let max = last_i.iter().copied().max().unwrap_or(0);
        let tail_ok = (max.saturating_sub(999)..=max).all(|k| last_i.contains(&k));
        let file_lines: usize = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("events-")).map(|e| std::fs::read_to_string(e.path()).unwrap().lines().count()).sum();
        println!(
            "TELEMETRY_CRASH {}",
            serde_json::json!({"mode": mode, "exit": format!("{st}"), "ring_records": recs.len(), "last_i": max,
                "last_1000_intact": tail_ok && max == 4999, "jsonl_lines_flushed": file_lines})
        );
    }
}

fn query(dir: &Path) {
    // Generate a realistic session if the dir is empty: scenes with nested loads, some errors.
    if !dir.join("events-000.jsonl").exists() {
        let guard = install(dir, LevelFilter::DEBUG);
        for k in 0..20_000u64 {
            let scene = format!("s{:03}", k % 300);
            let s = info_span!("scene.load", scene = scene.as_str());
            let _e = s.enter();
            for a in 0..3 {
                let a = info_span!("asset.decode", asset = a);
                let _x = a.enter();
                std::hint::black_box((0..(k % 50) * 20).sum::<u64>());
            }
            if k % 997 == 0 {
                warn!(scene = scene.as_str(), "script.slow");
            }
            if k % 4999 == 0 {
                tracing::error!(scene = scene.as_str(), code = 3, "script.error");
            }
        }
        drop(guard);
    }
    let t = Instant::now();
    let db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE rec(seq INTEGER, kind TEXT, ts INTEGER, dur_ns INTEGER, name TEXT, level TEXT, scene TEXT, trace TEXT, span TEXT, parent TEXT, json TEXT);",
    )
    .unwrap();
    let mut n = 0u64;
    {
        let tx = db.unchecked_transaction().unwrap();
        {
            let mut ins = tx.prepare("INSERT INTO rec VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)").unwrap();
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).collect();
            files.sort();
            for f in files {
                for line in std::fs::read_to_string(f).unwrap().lines() {
                    let j: serde_json::Value = match serde_json::from_str(line) {
                        Ok(j) => j,
                        Err(_) => continue,
                    };
                    ins.execute(rusqlite::params![
                        j["seq"].as_u64().map(|v| v as i64), j["kind"].as_str(), j["ts"].as_u64().map(|v| v as i64), j["dur_ns"].as_u64().map(|v| v as i64),
                        j["name"].as_str(), j["level"].as_str(), j["attrs"]["scene"].as_str(), j["trace_id"].as_str(), j["span_id"].as_str(),
                        j["parent_span_id"].as_str(), line
                    ])
                    .unwrap();
                    n += 1;
                }
            }
        }
        tx.commit().unwrap();
    }
    let ingest_ms = t.elapsed().as_secs_f64() * 1e3;
    db.execute_batch("CREATE INDEX i1 ON rec(kind, name); CREATE INDEX i2 ON rec(span); CREATE INDEX i3 ON rec(name, scene);").unwrap();
    let q = |sql: &str| -> (f64, Vec<String>) {
        let t = Instant::now();
        let mut st = db.prepare(sql).unwrap();
        let cols = st.column_count();
        let rows: Vec<String> = st
            .query_map([], |r| Ok((0..cols).map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| match v { rusqlite::types::Value::Text(s) => s, rusqlite::types::Value::Integer(n) => n.to_string(), rusqlite::types::Value::Real(f) => format!("{f:.1}"), _ => "-".into() }).unwrap_or_default()).collect::<Vec<_>>().join(" | ")))
            .unwrap()
            .flatten()
            .collect();
        (t.elapsed().as_secs_f64() * 1e3, rows)
    };
    let queries = [
        ("en yavaş 5 sahne yüklemesi", "SELECT p.scene, max(p.dur_ns)/1e3 AS us FROM rec p WHERE p.kind='span' AND p.name='scene.load' GROUP BY p.scene ORDER BY us DESC LIMIT 5"),
        ("hata ve uyarılar", "SELECT level, name, count(*) FROM rec WHERE kind='event' AND level IN ('ERROR','WARN') GROUP BY level, name"),
        ("sahne yüklemesinde decode payı", "SELECT round(100.0*sum(c.dur_ns)/(SELECT sum(dur_ns) FROM rec WHERE name='scene.load'),1) FROM rec c WHERE c.name='asset.decode'"),
        ("bir sahnenin süre geçmişi (s042)", "SELECT count(*), min(dur_ns)/1e3, avg(dur_ns)/1e3, max(dur_ns)/1e3 FROM rec WHERE name='scene.load' AND scene='s042'"),
    ];
    let mut results = Vec::new();
    for (title, sql) in queries {
        let (ms, rows) = q(sql);
        println!("-- {title} ({ms:.2} ms)");
        for r in rows.iter().take(5) {
            println!("   {r}");
        }
        results.push(serde_json::json!({"q": title, "ms": (ms*100.0).round()/100.0}));
    }
    println!("TELEMETRY_QUERY {}", serde_json::json!({"records": n, "ingest_ms": ingest_ms.round(), "per_record_us": (ingest_ms*1e3/n as f64*100.0).round()/100.0, "queries": results}));
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(a.get(1).cloned().unwrap_or_else(|| "telemetry-out".into()));
    match a.first().map(String::as_str) {
        Some("bench") => bench(&dir),
        Some("crashtest") => crashtest(&dir),
        Some("child") => child(&dir, &a[2]),
        Some("query") => query(&dir),
        _ => eprintln!("kullanım: telemetry bench|crashtest|query <dizin>"),
    }
}
