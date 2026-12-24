use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use rowl_telemetry::{Builder, FileLimits, Handle, JsonlFileSink, MemorySink, Sink};
use serde_json::Value;
use tracing::Dispatch;
use tracing_subscriber::layer::SubscriberExt;

fn session(builder: Builder) -> (Dispatch, Handle) {
    let (layer, handle) = builder.build();
    (
        Dispatch::new(tracing_subscriber::registry().with(layer)),
        handle,
    )
}

fn parse(records: &[String]) -> Vec<Value> {
    records
        .iter()
        .map(|r| serde_json::from_str(r).unwrap_or_else(|e| panic!("{e}: {r}")))
        .collect()
}

fn temp_dir(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "rowl-telemetry-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn fields_keep_their_type_and_are_escaped() {
    let sink = MemorySink::default();
    let (dispatch, handle) = session(Builder::new("li\"nux", "1.0").sink(sink.clone()));
    let nasty = "q\" b\\ n\n r\r t\t c\u{1} u ğ 🦉";
    tracing::dispatcher::with_default(&dispatch, || {
        tracing::info!(
            name: "scene.load",
            text = nasty,
            signed = -5i64,
            unsigned = u64::MAX,
            whole = 2.0f64,
            tiny = 1e-300,
            nan = f64::NAN,
            inf = f64::NEG_INFINITY,
            yes = true,
            wide = u128::MAX,
            low = i128::MIN,
            debug = ?Some("x"),
            shown = %"y",
            "hello {}", 1
        );
        tracing::warn!(target: "rowl::audio", "late");
    });
    handle.shutdown();
    let records = parse(&sink.records());
    let data = &records[0]["data"];
    assert_eq!(records[0]["kind"], "scene.load");
    assert_eq!(records[0]["level"], "info");
    assert_eq!(records[0]["platform"], "li\"nux");
    assert_eq!(records[0]["build"], "1.0");
    assert_eq!(records[0]["session"].as_str().unwrap().len(), 36);
    assert!(records[0]["ts"].as_u64().unwrap() > 1_700_000_000_000_000);
    assert_eq!(data["text"], nasty);
    assert_eq!(data["signed"], -5);
    assert_eq!(data["unsigned"].as_u64(), Some(u64::MAX));
    assert!(data["whole"].is_f64());
    assert_eq!(data["tiny"], 1e-300);
    assert_eq!(data["nan"], "NaN");
    assert_eq!(data["inf"], "-inf");
    assert_eq!(data["yes"], Value::Bool(true));
    let line = &sink.records()[0];
    assert!(line.contains(&format!("\"wide\":{}", u128::MAX)));
    assert!(line.contains(&format!("\"low\":{}", i128::MIN)));
    assert_eq!(data["debug"], "Some(\"x\")");
    assert_eq!(data["shown"], "y");
    assert_eq!(data["message"], "hello 1");
    assert_eq!(records[1]["kind"], "rowl::audio");
    assert_eq!(records[1]["seq"], 2);
}

#[test]
fn oversize_records_stay_valid_json() {
    let sink = MemorySink::default();
    let (dispatch, handle) = session(Builder::new("p", "b").sink(sink.clone()));
    let huge = "x".repeat(200_000);
    tracing::dispatcher::with_default(&dispatch, || {
        tracing::info!(name: "big", text = huge.as_str());
        tracing::info!(name: "small", n = 1);
    });
    handle.shutdown();
    let records = parse(&sink.records());
    assert_eq!(records[0]["kind"], "telemetry.oversize");
    assert_eq!(records[0]["data"]["kind"], "big");
    assert!(records[0]["data"]["bytes"].as_u64().unwrap() > 200_000);
    assert_eq!(records[1]["kind"], "small");
    assert_eq!(handle.stats().oversize, 1);
}

#[test]
fn eight_threads_give_a_gapless_sequence_in_order() {
    let sink = MemorySink::default();
    let (dispatch, handle) = session(
        Builder::new("p", "b")
            .queue_bytes(8 << 20)
            .sink(sink.clone()),
    );
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|thread| {
                let dispatch = dispatch.clone();
                scope.spawn(move || {
                    tracing::dispatcher::with_default(&dispatch, || {
                        for n in 0..2000 {
                            tracing::info!(thread, n);
                        }
                    });
                })
            })
            .collect();
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                handle.flush(Duration::from_micros(50));
            }
        });
        for worker in workers {
            worker.join().unwrap();
        }
        done.store(true, Ordering::Relaxed);
    });
    handle.shutdown();
    let records = parse(&sink.records());
    assert_eq!(records.len(), 16_000);
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record["seq"].as_u64(), Some(index as u64 + 1));
    }
}

#[test]
fn full_queue_reports_the_exact_drop_count() {
    let sink = MemorySink::default();
    let (dispatch, handle) = session(Builder::new("p", "b").queue_bytes(4000).sink(sink.clone()));
    tracing::dispatcher::with_default(&dispatch, || {
        for n in 0..100 {
            tracing::info!(n);
        }
    });
    assert!(sink.records().is_empty());
    assert!(handle.flush(Duration::from_secs(1)));
    let records = parse(&sink.records());
    let kept = records.len() - 1;
    let report = &records[kept];
    assert!(kept > 0 && kept < 100);
    assert_eq!(report["kind"], "telemetry.dropped");
    assert_eq!(report["data"]["dropped"].as_u64(), Some(100 - kept as u64));
    assert_eq!(report["seq"], 101);
    assert_eq!(handle.stats().dropped, 100 - kept as u64);
    // The queue has room again and nothing is reported twice.
    tracing::dispatcher::with_default(&dispatch, || tracing::info!(n = 1000));
    handle.shutdown();
    let after = parse(&sink.records());
    assert_eq!(after.len(), records.len() + 1);
    assert_eq!(after.last().unwrap()["data"]["n"], 1000);
}

#[test]
fn a_zero_budget_still_makes_progress() {
    let sink = MemorySink::default();
    let (dispatch, handle) = session(Builder::new("p", "b").sink(sink.clone()));
    tracing::dispatcher::with_default(&dispatch, || {
        for n in 0..3 {
            tracing::info!(n);
        }
    });
    assert!(!handle.flush(Duration::ZERO));
    assert_eq!(sink.records().len(), 1);
    assert!(!handle.flush(Duration::ZERO));
    assert!(handle.flush(Duration::ZERO));
    assert_eq!(sink.records().len(), 3);
}

struct Flaky {
    broken: Arc<AtomicBool>,
    fail_on_flush: bool,
    inner: MemorySink,
}

impl Sink for Flaky {
    fn write(&mut self, record: &str) -> io::Result<()> {
        if self.broken.load(Ordering::Relaxed) && !self.fail_on_flush {
            return Err(io::Error::other("broken"));
        }
        self.inner.write(record)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.broken.load(Ordering::Relaxed) && self.fail_on_flush {
            return Err(io::Error::other("broken"));
        }
        Ok(())
    }
}

#[test]
fn a_failing_sink_keeps_its_counts_and_leaves_the_ring_running() {
    for fail_on_flush in [false, true] {
        let dir = temp_dir("flaky");
        let ring_path = dir.join("ring.bin");
        let (ring, _) = rowl_telemetry::CrashRing::open(&ring_path, 1 << 16).unwrap();
        let broken = Arc::new(AtomicBool::new(true));
        let inner = MemorySink::default();
        let (dispatch, handle) = session(Builder::new("p", "b").queue_bytes(1000).ring(ring).sink(
            Flaky {
                broken: broken.clone(),
                fail_on_flush,
                inner: inner.clone(),
            },
        ));
        tracing::dispatcher::with_default(&dispatch, || {
            for n in 0..50 {
                tracing::info!(n);
            }
        });
        let first = handle.flush(Duration::from_secs(1));
        assert!(!first, "the drop report has not reached any sink yet");
        handle.flush(Duration::from_secs(1));
        let lost = handle.stats().sink_lost;
        let dropped = handle.stats().dropped;
        assert!(lost > 0 && dropped > 0);
        assert!(rowl_telemetry::recover(&ring_path).unwrap().len() >= 50);

        let before = inner.records().len();
        broken.store(false, Ordering::Relaxed);
        handle.shutdown();
        let records = parse(&inner.records()[before..]);
        let drop_report = records
            .iter()
            .find(|r| r["kind"] == "telemetry.dropped")
            .expect("the drop count must reach the sink once it works");
        assert_eq!(drop_report["data"]["dropped_total"].as_u64(), Some(dropped));
        assert_eq!(drop_report["data"]["dropped"].as_u64(), Some(dropped));
        let error = records
            .iter()
            .find(|r| r["kind"] == "telemetry.sink_error")
            .expect("the loss must be reported");
        assert!(error["data"]["lost_total"].as_u64().unwrap() >= lost);
        drop(dispatch);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn files_rotate_within_bounds_and_foreign_files_survive() {
    let dir = temp_dir("rotate");
    let foreign = [
        "events-1.jsonl",
        "events-0001.jsonl",
        "events-abc.jsonl",
        "notes.txt",
    ];
    for name in foreign {
        std::fs::write(dir.join(name), "keep").unwrap();
    }
    let limits = FileLimits {
        max_bytes: 2000,
        max_files: 3,
    };
    for round in 0..2 {
        let sink = JsonlFileSink::open(&dir, limits).unwrap();
        let (dispatch, handle) = session(Builder::new("p", "b").sink(sink));
        tracing::dispatcher::with_default(&dispatch, || {
            for n in 0..200 {
                tracing::info!(round, n);
                handle.flush(Duration::from_secs(1));
            }
        });
    }
    let mut own = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if !foreign.contains(&name.as_str()) {
            assert!(entry.metadata().unwrap().len() <= 2000, "{name}");
            own.push(name);
        }
    }
    own.sort();
    assert_eq!(own.len(), 3, "{own:?}");
    for name in foreign {
        assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), "keep");
    }
    let newest = std::fs::read_to_string(dir.join(&own[2])).unwrap();
    let lines: Vec<String> = newest.lines().map(str::to_owned).collect();
    assert_eq!(parse(&lines).last().unwrap()["data"]["n"], 199);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_torn_last_line_is_not_glued_to_the_next_record() {
    let dir = temp_dir("torn");
    std::fs::write(dir.join("events-000.jsonl"), "{\"half").unwrap();
    let mut sink = JsonlFileSink::open(&dir, FileLimits::default()).unwrap();
    sink.write("{}").unwrap();
    sink.flush().unwrap();
    let text = std::fs::read_to_string(dir.join("events-000.jsonl")).unwrap();
    assert_eq!(text, "{\"half\n{}\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_unfinished_line_counts_against_the_file_limit() {
    let dir = temp_dir("torn-limit");
    let limits = FileLimits {
        max_bytes: 100,
        max_files: 2,
    };
    // 91 unfinished bytes, a newline and a 9 byte line would make 101.
    for (used, rotated) in [(91, true), (90, false)] {
        std::fs::write(dir.join("events-000.jsonl"), "x".repeat(used)).unwrap();
        let mut sink = JsonlFileSink::open(&dir, limits).unwrap();
        sink.write("\"123456\"").unwrap();
        sink.flush().unwrap();
        assert_eq!(dir.join("events-001.jsonl").exists(), rotated, "{used}");
        let _ = std::fs::remove_file(dir.join("events-001.jsonl"));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn records_are_written_in_blocks_without_a_flush() {
    let dir = temp_dir("blocks");
    let mut sink = JsonlFileSink::open(&dir, FileLimits::default()).unwrap();
    let record = format!("\"{}\"", "x".repeat(997));
    for _ in 0..65 {
        sink.write(&record).unwrap();
    }
    let path = dir.join("events-000.jsonl");
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
    sink.write(&record).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 66_000);
    sink.write("1").unwrap();
    drop(sink);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 66_002);
    std::fs::remove_dir_all(dir).unwrap();
}

// Every write to /dev/full fails with "no space left on device".
#[cfg(target_os = "linux")]
#[test]
fn a_full_disk_does_not_rotate_old_files_away() {
    let dir = temp_dir("full");
    std::fs::write(dir.join("events-000.jsonl"), "1\n").unwrap();
    std::os::unix::fs::symlink("/dev/full", dir.join("events-001.jsonl")).unwrap();
    let limits = FileLimits {
        max_bytes: 2000,
        max_files: 2,
    };
    let mut sink = JsonlFileSink::open(&dir, limits).unwrap();
    for _ in 0..50 {
        sink.write(&"1".repeat(300)).unwrap();
        assert!(sink.flush().is_err());
    }
    drop(sink);
    assert!(dir.join("events-000.jsonl").exists());
    assert!(!dir.join("events-002.jsonl").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_broken_sink_does_not_affect_the_other_one() {
    let good = MemorySink::default();
    let broken = Arc::new(AtomicBool::new(true));
    let (dispatch, handle) = session(Builder::new("p", "b").sink(good.clone()).sink(Flaky {
        broken: broken.clone(),
        fail_on_flush: false,
        inner: MemorySink::default(),
    }));
    let _guard = tracing::dispatcher::set_default(&dispatch);
    for n in 0..5 {
        tracing::info!(n);
    }
    handle.flush(Duration::from_secs(1));
    assert_eq!(good.records().len(), 5);
    assert_eq!(handle.stats().sink_lost, 5);
    broken.store(false, Ordering::Relaxed);
    tracing::info!(n = 5);
    drop(handle);
    let records = parse(&good.records());
    assert_eq!(records.len(), 7);
    let report = &records[6]["data"];
    assert_eq!((&report["sink"], &report["lost"]), (&1.into(), &5.into()));
}

// Refuses the first drop report and takes everything else.
struct Picky(MemorySink, bool);

impl Sink for Picky {
    fn write(&mut self, record: &str) -> io::Result<()> {
        if !self.1 && record.contains("telemetry.dropped") {
            self.1 = true;
            return Err(io::Error::other("refused"));
        }
        self.0.write(record)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_refused_drop_report_is_sent_again() {
    let sink = MemorySink::default();
    let (dispatch, handle) = session(
        Builder::new("p", "b")
            .queue_bytes(1000)
            .sink(Picky(sink.clone(), false)),
    );
    let _guard = tracing::dispatcher::set_default(&dispatch);
    for n in 0..50 {
        tracing::info!(n);
    }
    let long = Duration::from_secs(1);
    assert!(!handle.flush(long));
    handle.flush(long);
    let dropped = handle.stats().dropped;
    let records = parse(&sink.records());
    let report = records.iter().find(|r| r["kind"] == "telemetry.dropped");
    assert_eq!(report.unwrap()["data"]["dropped"].as_u64(), Some(dropped));
}

#[test]
fn events_after_shutdown_are_counted_and_long_names_are_cut() {
    let sink = MemorySink::default();
    let (dispatch, handle) = session(Builder::new("p", "b").sink(sink.clone()));
    let _guard = tracing::dispatcher::set_default(&dispatch);
    let huge = "x".repeat(70_000);
    // 129 bytes, and byte 128 is in the middle of a letter.
    tracing::info!(target: "ağğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğğ", huge);
    handle.shutdown();
    let records = parse(&sink.records());
    let kind = records[0]["data"]["kind"].as_str().unwrap();
    assert_eq!((kind.len(), kind.chars().count()), (127, 64));
    tracing::info!("late");
    tracing::info!("late");
    assert_eq!(handle.stats().dropped, 2);
    assert_eq!(sink.records().len(), records.len());
}

#[test]
fn what_is_private_is_left_out() {
    let sink = MemorySink::default();
    let (dispatch, handle) = session(Builder::new("p", "b").sink(sink.clone()));
    tracing::dispatcher::with_default(&dispatch, || {
        tracing::info!(
            private_text = "secret",
            private_debug = ?Some("secret"),
            private_number = 7,
            private_float = 7.5,
            kept = 1,
            privately = true,
        );
    });
    handle.shutdown();
    let records = parse(&sink.records());
    let expected = serde_json::json!({"kept": 1, "privately": true});
    assert_eq!(records[0]["data"], expected);
}

#[test]
fn others_can_tell_something_too() {
    let sink = MemorySink::default();
    let (_, handle) = session(Builder::new("p", "b").sink(sink.clone()));
    handle.note(
        "WARN",
        "editor.notice",
        r#"{"text":"a \"b\"","at":{"x":1}}"#,
    );
    handle.note("info", "editor.panel", " {}");
    handle.shutdown();
    let records = parse(&sink.records());
    assert_eq!(records[0]["level"], "warn");
    assert_eq!(records[0]["kind"], "editor.notice");
    let data = serde_json::json!({"text": "a \"b\"", "at": {"x": 1}});
    assert_eq!(records[0]["data"], data);
    assert_eq!(records[1]["data"], serde_json::json!({}));
    assert_eq!(records[1]["seq"], 2);
}
