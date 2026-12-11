//! K36 history store checks.
//!   hist all <work dir>            every test below, one JSON line each
//!   hist crashchild <dir> <seed>   (internal) edits forever until killed
//! Tests: restart (undo survives closing), trial, revert, crash (SIGKILL at random moments),
//! bench (latency with fsync, history size full vs delta, open time), gc (40 simulated days).

use history_spike::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const SCENES: usize = 200;
const OBJECTS: usize = 100;
const IMAGES: usize = 20;

/// A scene file of ~20 KB in the K1 style: objects with a few fields.
fn scene_json(i: usize, xs: &[i64]) -> Vec<u8> {
    let mut s = format!("{{\n  \"id\": \"sahne-{i}\",\n  \"objects\": [\n");
    for (k, x) in xs.iter().enumerate() {
        s += &format!(
            "    {{\"id\": \"{i}-{k}\", \"name\": \"Nesne {k}\", \"x\": {x}, \"y\": {}, \"visible\": true, \"text\": \"Ayşe kapıyı açtı ve içeri baktı ({k}).\"}}{}\n",
            k * 7,
            if k + 1 < xs.len() { "," } else { "" }
        );
    }
    s += "  ]\n}\n";
    s.into_bytes()
}

fn random_bytes(r: &mut Rng, n: usize) -> Vec<u8> {
    (0..n).map(|_| r.next() as u8).collect()
}

fn fresh(dir: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    dir.to_path_buf()
}

fn make_project(dir: &Path, r: &mut Rng) -> Vec<Vec<i64>> {
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    std::fs::create_dir_all(dir.join("images")).unwrap();
    let mut xs = Vec::new();
    for i in 0..SCENES {
        let v: Vec<i64> = (0..OBJECTS as i64).collect();
        std::fs::write(dir.join(format!("scenes/s{i:03}.json")), scene_json(i, &v)).unwrap();
        xs.push(v);
    }
    for i in 0..IMAGES {
        std::fs::write(dir.join(format!("images/i{i:02}.png")), random_bytes(r, 200_000)).unwrap();
    }
    xs
}

static IMG_EDITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn edit(s: &mut Store, xs: &mut [Vec<i64>], r: &mut Rng) -> u64 {
    if r.below(200) == 0 {
        IMG_EDITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let i = r.below(IMAGES as u64) as usize;
        let img = random_bytes(r, 200_000);
        return s.command("görsel değiştir", vec![(format!("images/i{i:02}.png"), Some(img))]).unwrap();
    }
    let i = r.below(SCENES as u64) as usize;
    let k = r.below(OBJECTS as u64) as usize;
    xs[i][k] += 1 + r.below(50) as i64;
    s.command("alan değiştir", vec![(format!("scenes/s{i:03}.json"), Some(scene_json(i, &xs[i])))]).unwrap()
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let i = ((v.len() as f64 - 1.0) * p).round() as usize;
    (v[i] * 1000.0).round() / 1000.0
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap_or_default()
}

fn w(rel: &str, v: &str) -> Vec<(String, Option<Vec<u8>>)> {
    vec![(rel.to_string(), Some(v.as_bytes().to_vec()))]
}

fn test_restart(base: &Path) -> serde_json::Value {
    let d = fresh(&base.join("restart"));
    let mut ok = true;
    {
        let mut s = Store::open(&d, Opts::default()).unwrap();
        for v in 1..=5 {
            s.command("yaz", w("a.txt", &format!("v{v}"))).unwrap();
        }
    }
    {
        let mut s = Store::open(&d, Opts::default()).unwrap();
        ok &= s.stacks() == (5, 0);
        for _ in 0..3 {
            s.undo().unwrap();
        }
        ok &= read(&d, "a.txt") == "v2";
    }
    let mut s = Store::open(&d, Opts::default()).unwrap();
    ok &= s.stacks() == (2, 3);
    s.redo().unwrap();
    ok &= read(&d, "a.txt") == "v3";
    s.command("yeni", w("a.txt", "x")).unwrap();
    ok &= s.stacks() == (4, 0);
    // Undo past the first command: file goes back to absent (it did not exist at the checkpoint).
    for _ in 0..4 {
        s.undo().unwrap();
    }
    ok &= !d.join("a.txt").exists() && s.undo().unwrap().is_none();
    serde_json::json!({"test": "restart", "ok": ok})
}

fn test_trial(base: &Path) -> serde_json::Value {
    let d = fresh(&base.join("trial"));
    let mut s = Store::open(&d, Opts::default()).unwrap();
    s.command("başla", vec![("a.txt".into(), Some(b"a0".to_vec())), ("b.txt".into(), Some(b"b0".to_vec()))]).unwrap();
    let before = s.tree().unwrap();
    s.trial_begin().unwrap();
    let mut ok = s.in_trial();
    for i in 0..10 {
        s.command("deneme", w(if i % 2 == 0 { "a.txt" } else { "c.txt" }, &format!("t{i}"))).unwrap();
    }
    let during = s.tree().unwrap();
    s.trial_end(false).unwrap();
    ok &= s.tree().unwrap() == before && !s.in_trial();
    // The discard itself is one undoable command.
    s.undo().unwrap();
    ok &= s.tree().unwrap() == during;
    s.trial_begin().unwrap();
    s.command("deneme 2", w("b.txt", "kabul")).unwrap();
    s.trial_end(true).unwrap();
    ok &= read(&d, "b.txt") == "kabul";
    drop(s);
    let s = Store::open(&d, Opts::default()).unwrap();
    ok &= !s.in_trial();
    serde_json::json!({"test": "trial", "ok": ok})
}

fn test_revert(base: &Path) -> serde_json::Value {
    let d = fresh(&base.join("revert"));
    let mut s = Store::open(&d, Opts::default()).unwrap();
    for f in ["a", "b", "c"] {
        s.command("başla", w(&format!("{f}.txt"), "0")).unwrap();
    }
    let a = s.point("bölüm 3 bitti", true).unwrap();
    let ta = s.get_tree(&a).unwrap();
    for f in ["a", "b", "c"] {
        s.command("değiştir", w(&format!("{f}.txt"), "1")).unwrap();
    }
    s.command("ekle", w("d.txt", "yeni")).unwrap();
    let after = s.tree().unwrap();
    s.revert_to(&a, None, "geri dön").unwrap();
    let mut ok = s.tree().unwrap() == ta;
    s.undo().unwrap();
    ok &= s.tree().unwrap() == after;
    s.revert_to(&a, Some("b.txt"), "yalnız b").unwrap();
    ok &= read(&d, "b.txt") == "0" && read(&d, "a.txt") == "1" && read(&d, "d.txt") == "yeni";
    serde_json::json!({"test": "revert", "ok": ok})
}

fn crash_child(dir: &Path, seed: u64) {
    let mut r = Rng(seed | 1);
    let mut s = Store::open(dir, Opts::default()).unwrap();
    let pad = "ğüşıöç ".repeat(300);
    loop {
        let i = r.below(20);
        let file = |i: u64, r: &mut Rng| (format!("scenes/s{i:02}.json"), Some(format!("{{\"sahne\":{i},\"rev\":{},\"pad\":\"{pad}\"}}", r.next()).into_bytes()));
        match r.below(100) {
            0..=74 => {
                let f = file(i, &mut r);
                s.command("alan", vec![f]).unwrap();
            }
            75..=79 => {
                let fs: Vec<_> = (0..3).map(|k| file((i + k) % 20, &mut r)).collect();
                s.command("çoklu", fs).unwrap();
            }
            80..=81 => {
                s.command("sil", vec![(format!("scenes/s{i:02}.json"), None)]).unwrap();
            }
            82..=89 => {
                s.undo().unwrap();
            }
            90..=94 => {
                s.redo().unwrap();
            }
            95..=96 => {
                s.point("otomatik", false).unwrap();
            }
            _ => {
                if s.in_trial() {
                    s.trial_end(r.below(2) == 0).unwrap();
                } else {
                    s.trial_begin().unwrap();
                }
            }
        }
    }
}

fn test_crash(base: &Path, rounds: u32) -> serde_json::Value {
    let d = fresh(&base.join("crash"));
    std::fs::create_dir_all(d.join("scenes")).unwrap();
    let exe = std::env::current_exe().unwrap();
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut bad, mut rolled, mut torn, mut tmp, mut external, mut undo_bad, mut blob_bad) = (0, 0, 0, 0, 0, 0, 0);
    let mut killed_entries = Vec::new();
    for round in 0..rounds {
        let mut child = std::process::Command::new(&exe).arg("crashchild").arg(&d).arg(r.next().to_string()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(30 + r.below(170)));
        child.kill().unwrap(); // SIGKILL
        child.wait().unwrap();
        let mut s = match Store::open(&d, Opts::default()) {
            Ok(s) => s,
            Err(e) => {
                println!("CRASH_OPEN_FAIL round={round} {e}");
                bad += 1;
                continue;
            }
        };
        let st = s.open_stats.clone();
        rolled += st.rolled_forward;
        torn += (st.torn_bytes > 0) as u32;
        tmp += st.tmp_removed;
        external += st.external;
        killed_entries.push(st.entries);
        // Disk must match exactly what the journal says.
        let want = s.journal_tree().unwrap();
        let mut fresh_s = Store::open(&d, Opts::default()).unwrap();
        if fresh_s.tree().unwrap() != want {
            bad += 1;
            println!("CRASH_TREE_MISMATCH round={round}");
        }
        // Every object referenced by the last 300 entries must decode and match its hash.
        let n = s.entries.len();
        for e in &s.entries[n.saturating_sub(300)..] {
            for c in e.changes() {
                for h in [&c.before, &c.after] {
                    if !h.is_empty() && s.get_blob(h).is_err() {
                        blob_bad += 1;
                    }
                }
            }
        }
        // Undo then redo returns to the same tree.
        let t0 = s.tree().unwrap();
        if s.undo().unwrap().is_some() {
            s.redo().unwrap();
            if s.tree().unwrap() != t0 {
                undo_bad += 1;
            }
        }
    }
    let s = Store::open(&d, Opts::default()).unwrap();
    serde_json::json!({"test": "crash", "rounds": rounds, "tree_mismatch_or_open_fail": bad, "undo_redo_mismatch": undo_bad,
        "unreadable_objects": blob_bad, "rolled_forward_files": rolled, "torn_journal_tails": torn, "tmp_files_removed": tmp,
        "external_changes": external, "final_entries": s.entries.len(),
        "ok": bad == 0 && undo_bad == 0 && blob_bad == 0 && external == 0})
}

fn run_edits(dir: &Path, opts: Opts, n: usize, seed: u64) -> (Vec<f64>, Store) {
    let mut r = Rng(seed);
    let mut xs = make_project(dir, &mut r);
    let mut s = Store::open(dir, opts).unwrap();
    let mut lat = Vec::with_capacity(n);
    for _ in 0..n {
        let a = Instant::now();
        edit(&mut s, &mut xs, &mut r);
        lat.push(a.elapsed().as_secs_f64() * 1e3);
    }
    (lat, s)
}

fn test_bench(base: &Path, n: usize) -> serde_json::Value {
    let hist = |d: &Path| dir_size(&d.join(".rowl/history"));
    let d1 = fresh(&base.join("bench-delta"));
    IMG_EDITS.store(0, std::sync::atomic::Ordering::Relaxed);
    let (_, s) = run_edits(&d1, Opts { sync: false, ..Opts::default() }, n, 7);
    let (objs_delta, bytes_delta) = hist(&d1);
    let img_edits = IMG_EDITS.load(std::sync::atomic::Ordering::Relaxed);
    let img_bytes = (IMAGES as u64 + img_edits) * 200_000;
    let journal = std::fs::metadata(d1.join(".rowl/history/journal.log")).unwrap().len();
    drop(s);
    // Flush the unsynced writes first, or the first directory fsync pays for all of them.
    std::process::Command::new("sync").status().unwrap();
    let a = Instant::now();
    let s = Store::open(&d1, Opts::default()).unwrap();
    let open_ms = a.elapsed().as_secs_f64() * 1e3;
    let stacks = s.stacks();
    // Worst read: the most recent version of the most edited scene sits at the end of a delta chain.
    let mut reads = Vec::new();
    for e in s.entries.iter().rev().take(200) {
        for c in e.changes() {
            if !c.after.is_empty() && c.path.ends_with(".json") {
                let a = Instant::now();
                s.get_blob(&c.after).unwrap();
                reads.push(a.elapsed().as_secs_f64() * 1e3);
            }
        }
    }
    let (proj_files, proj_bytes) = dir_size(&d1);
    let d2 = fresh(&base.join("bench-full"));
    let (_, _s2) = run_edits(&d2, Opts { sync: false, delta: false, ..Opts::default() }, n, 7);
    let (_, bytes_full) = hist(&d2);
    let mb = |b: u64| (b as f64 / 1e6 * 10.0).round() / 10.0;
    let d3 = fresh(&base.join("bench-sync"));
    let (mut lat, _s3) = run_edits(&d3, Opts::default(), n.min(2000), 7);
    let d4 = fresh(&base.join("bench-nosync"));
    let (mut lat_ns, _s4) = run_edits(&d4, Opts { sync: false, ..Opts::default() }, n.min(2000), 7);
    serde_json::json!({"test": "bench", "edits": n, "scenes": SCENES, "scene_kb": scene_json(0, &(0..OBJECTS as i64).collect::<Vec<_>>()).len() / 1024,
        "images": IMAGES, "project_mb": ((proj_bytes - bytes_delta) as f64 / 1e6 * 10.0).round() / 10.0, "project_files": proj_files - objs_delta,
        "history_mb_delta": (bytes_delta as f64 / 1e6 * 10.0).round() / 10.0, "history_mb_full": (bytes_full as f64 / 1e6 * 10.0).round() / 10.0,
        "image_edits": img_edits, "history_mb_scenes_delta": mb(bytes_delta - img_bytes), "history_mb_scenes_full": mb(bytes_full - img_bytes),
        "journal_mb": (journal as f64 / 1e6 * 10.0).round() / 10.0, "objects": objs_delta,
        "edit_ms_fsync_p50": pct(&mut lat, 0.5), "edit_ms_fsync_p99": pct(&mut lat, 0.99), "edit_ms_fsync_max": pct(&mut lat, 1.0),
        "edit_ms_nosync_p50": pct(&mut lat_ns, 0.5), "edit_ms_nosync_p99": pct(&mut lat_ns, 0.99),
        "open_ms": (open_ms * 10.0).round() / 10.0, "undo_stack": stacks.0,
        "read_ms_p50": pct(&mut reads, 0.5), "read_ms_max": pct(&mut reads, 1.0)})
}

/// History bytes split by object kind: images (raw size 200 000) vs scenes and manifests.
fn split_bytes(dir: &Path) -> (u64, u64) {
    let mut v = Vec::new();
    walk(&dir.join(".rowl/history/objects"), &mut v).unwrap();
    let (mut img, mut rest) = (0, 0);
    for p in v {
        let b = std::fs::read(&p).unwrap();
        let raw = u32::from_le_bytes(b[1..5].try_into().unwrap());
        if raw == 200_000 { img += b.len() as u64 } else { rest += b.len() as u64 }
    }
    (img, rest)
}

fn test_gc(base: &Path, n: usize) -> serde_json::Value {
    let d = fresh(&base.join("gc"));
    let mut r = Rng(11);
    let mut xs = make_project(&d, &mut r);
    let mut s = Store::open(&d, Opts { sync: false, ..Opts::default() }).unwrap();
    let start: u64 = 1_800_000_000_000;
    let span = 40 * DAY;
    let mut named = 0;
    for k in 0..n {
        s.now = Some(start + span * k as u64 / n as u64);
        edit(&mut s, &mut xs, &mut r);
        if k % 1000 == 999 {
            s.point(&format!("isimli {k}"), true).unwrap();
            named += 1;
        }
        if k % 97 == 0 {
            s.undo().unwrap();
            s.redo().unwrap();
        }
    }
    let now = start + span;
    s.now = Some(now);
    let before_tree = s.tree().unwrap();
    let (img_b, rest_b) = split_bytes(&d);
    let cs = s.compact(now).unwrap();
    let (img_a, rest_a) = split_bytes(&d);
    // After compaction: files untouched, journal still explains the disk, every kept point restorable.
    let mut ok = s.tree().unwrap() == before_tree && s.journal_tree().unwrap() == before_tree;
    let mut points = 0;
    let mut named_kept = 0;
    for e in &s.entries {
        if let Entry::Point { tree, named, .. } = e {
            points += 1;
            named_kept += *named as usize;
            match s.get_tree(tree) {
                Ok(t) => ok &= t.values().all(|h| s.get_blob(h).is_ok()),
                Err(_) => ok = false,
            }
        }
    }
    let undo_after = s.stacks().0;
    ok &= s.undo().unwrap().is_some();
    drop(s);
    ok &= Store::open(&d, Opts::default()).is_ok();
    serde_json::json!({"test": "gc", "edits": n, "simulated_days": 40, "named_points": named, "named_kept": named_kept, "points_after": points,
        "undo_stack_after": undo_after, "stats": cs, "image_mb_before": (img_b as f64 / 1e5).round() / 10.0, "image_mb_after": (img_a as f64 / 1e5).round() / 10.0,
        "other_kb_before": rest_b / 1000, "other_kb_after": rest_a / 1000, "ok": ok && named_kept == named})
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("crashchild") => crash_child(Path::new(&a[1]), a[2].parse().unwrap()),
        Some("bench") => println!("HISTORY {}", test_bench(Path::new(&a[1]), 10_000)),
        Some("gc") => println!("HISTORY {}", test_gc(Path::new(&a[1]), 20_000)),
        Some("all") => {
            let base = PathBuf::from(a.get(1).expect("çalışma dizini"));
            let rounds: u32 = std::env::var("CRASH_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
            let n: usize = std::env::var("EDITS").ok().and_then(|v| v.parse().ok()).unwrap_or(10_000);
            for v in [test_restart(&base), test_trial(&base), test_revert(&base)] {
                println!("HISTORY {v}");
            }
            println!("HISTORY {}", test_crash(&base, rounds));
            println!("HISTORY {}", test_bench(&base, n));
            println!("HISTORY {}", test_gc(&base, 2 * n));
        }
        _ => eprintln!("kullanım: hist all <çalışma dizini>"),
    }
}
