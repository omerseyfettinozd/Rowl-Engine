//! K19 spike driver.
//!   looptest ecs          — bevy_ecs single vs multi-threaded executor, 500 / 5000 entities, 20 systems
//!   looptest pacing       — 60 Hz main loop while a rayon pool decodes large PNGs (pool size sweep)
//!   looptest determinism  — virtual clock + random load delays: logical event hash must not change
//!   looptest idle         — CPU use: continuous 60 Hz loop vs "draw only when something changes"

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{MultiThreadedExecutor, SingleThreadedExecutor};
use runtime_spike::{cpu_seconds, percentile};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- ECS

#[derive(Component, Clone, Copy)]
struct Pos(f32, f32);
#[derive(Component, Clone, Copy)]
struct Vel(f32, f32);
#[derive(Component, Clone, Copy)]
struct Alpha(f32);
#[derive(Component, Clone, Copy)]
struct Anim(u32, f32);
#[derive(Component, Clone, Copy)]
struct Tint([f32; 4]);
#[derive(Component, Clone, Copy)]
struct Scale(f32);
#[derive(Component, Clone, Copy)]
struct Rot(f32);
#[derive(Component, Clone, Copy)]
struct Layer(i32);

#[derive(Resource, Default)]
struct Frame(u64);

fn heavy(x: f32, n: u32) -> f32 {
    let mut v = x;
    for _ in 0..n {
        v = (v * 1.0001 + 0.5).sin();
    }
    v
}

macro_rules! sys {
    ($name:ident, $q:ty, |$it:ident| $body:expr) => {
        fn $name(mut q: Query<$q>) {
            #[allow(unused_mut)]
            for mut $it in q.iter_mut() {
                $body;
            }
        }
    };
}
sys!(move_sys, (&mut Pos, &Vel), |it| { it.0 .0 += it.1 .0; it.0 .1 += it.1 .1 });
sys!(fade_sys, &mut Alpha, |a| { a.0 = heavy(a.0, 4) });
sys!(anim_sys, &mut Anim, |a| { a.1 = heavy(a.1, 4); a.0 = a.0.wrapping_add(1) });
sys!(tint_sys, &mut Tint, |t| { t.0[0] = heavy(t.0[0], 4) });
sys!(scale_sys, &mut Scale, |s| { s.0 = heavy(s.0, 4) });
sys!(rot_sys, &mut Rot, |r| { r.0 = heavy(r.0, 4) });
sys!(layer_sys, &mut Layer, |l| { l.0 = (l.0 + 1) % 7 });
sys!(vel_sys, &mut Vel, |v| { v.0 = heavy(v.0, 2) });

fn read_sys(q: Query<(&Pos, &Alpha, &Scale)>, mut f: ResMut<Frame>) {
    let mut acc = 0.0f32;
    for (p, a, s) in q.iter() {
        acc += p.0 * a.0 * s.0;
    }
    f.0 = f.0.wrapping_add(acc.to_bits() as u64 & 1);
}

fn build_schedule(multi: bool) -> Schedule {
    let mut s = Schedule::default();
    if multi {
        s.set_executor(MultiThreadedExecutor::new());
    } else {
        s.set_executor(SingleThreadedExecutor::new());
    }
    // 20 systems: 8 distinct writers repeated with some chains (story/UI ordering) + readers.
    s.add_systems((move_sys, fade_sys, anim_sys, tint_sys, scale_sys, rot_sys, layer_sys, vel_sys));
    s.add_systems((fade_sys, anim_sys, tint_sys, scale_sys).chain());
    s.add_systems((rot_sys, layer_sys, move_sys, read_sys).chain());
    s.add_systems((read_sys, read_sys, read_sys, read_sys));
    s
}

fn world(n: usize) -> World {
    let mut w = World::new();
    w.insert_resource(Frame::default());
    for i in 0..n {
        let f = i as f32;
        w.spawn((Pos(f, f), Vel(0.1, 0.2), Alpha(0.5), Anim(0, f), Tint([f; 4]), Scale(1.0), Rot(0.0), Layer(0)));
    }
    w
}

fn ecs() {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    if std::env::var("LOOP_POOL").is_err() {
        // The compute pool is global: run each pool size in its own child process (parent only).
        for pool in [2usize, 4, threads] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).arg("ecs").env("LOOP_POOL", pool.to_string()).output().unwrap();
            print!("{}", String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.starts_with("LOOP_ECS")).map(|l| format!("{l}\n")).collect::<String>());
        }
        return;
    }
    if let Ok(p) = std::env::var("LOOP_POOL") {
        let p: usize = p.parse().unwrap();
        bevy_tasks::ComputeTaskPool::get_or_init(|| bevy_tasks::TaskPoolBuilder::new().num_threads(p).build());
        let mut res = serde_json::Map::new();
        res.insert("pool".into(), p.into());
        for n in [500usize, 5000] {
            for multi in [false, true] {
                let mut w = world(n);
                let mut s = build_schedule(multi);
                for _ in 0..30 {
                    s.run(&mut w);
                }
                let mut t = Vec::new();
                for _ in 0..600 {
                    let a = Instant::now();
                    s.run(&mut w);
                    t.push(a.elapsed().as_secs_f64() * 1e6);
                }
                let k = format!("{}_{}", if multi { "multi" } else { "single" }, n);
                res.insert(format!("{k}_p50_us"), (percentile(&mut t, 0.5).round()).into());
                res.insert(format!("{k}_p99_us"), (percentile(&mut t, 0.99).round()).into());
            }
        }
        // Empty-ish schedule overhead: 20 trivial systems on 0 entities.
        for multi in [false, true] {
            let mut w = world(0);
            let mut s = build_schedule(multi);
            s.run(&mut w);
            let a = Instant::now();
            for _ in 0..2000 {
                s.run(&mut w);
            }
            res.insert(format!("{}_empty_us", if multi { "multi" } else { "single" }), ((a.elapsed().as_secs_f64() * 1e6 / 2000.0 * 10.0).round() / 10.0).into());
        }
        println!("LOOP_ECS {}", serde_json::Value::Object(res));
        return;
    }
}

// ---------------------------------------------------------------- PNG decode load

fn make_png(w: u32, h: u32) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut e = png::Encoder::new(&mut buf, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().unwrap();
        let mut px = vec![0u8; (w * h * 4) as usize];
        let mut s = 12345u32;
        for (i, p) in px.iter_mut().enumerate() {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            // Smooth gradient + a little noise: compresses like a painted background.
            *p = ((i / 4) as u32 % w / 8 + (s >> 29)) as u8;
        }
        wr.write_image_data(&px).unwrap();
    }
    buf
}

fn decode(data: &[u8]) -> usize {
    let d = png::Decoder::new(std::io::Cursor::new(data));
    let mut r = d.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size().unwrap()];
    let info = r.next_frame(&mut buf).unwrap();
    info.buffer_size()
}

fn busy(d: Duration) {
    let t = Instant::now();
    while t.elapsed() < d {
        std::hint::spin_loop();
    }
}

/// One 60 Hz run of `secs` seconds with `pool` decode workers (0 = no load).
fn pace_run(pool: usize, nice: bool, secs: u64, img: &Arc<Vec<u8>>) -> serde_json::Value {
    let stop = Arc::new(AtomicBool::new(false));
    let decoded = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::new();
    if pool > 0 {
        let tp = rayon::ThreadPoolBuilder::new()
            .num_threads(pool)
            .start_handler(move |_| {
                if nice {
                    // SAFETY: lowers this worker thread's priority; no memory is touched.
                    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) };
                }
            })
            .build()
            .unwrap();
        for _ in 0..pool {
            let (img, stop, decoded) = (img.clone(), stop.clone(), decoded.clone());
            let tp_ref = &tp;
            tp_ref.spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    std::hint::black_box(decode(&img));
                    decoded.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        handles.push(tp);
    }
    let mut w = world(2000);
    let mut s = build_schedule(false);
    let period = Duration::from_nanos(16_666_667);
    let start = Instant::now();
    let mut next = start + period;
    let mut frame_ms = Vec::new();
    let mut late = 0u32;
    let mut last = start;
    while start.elapsed() < Duration::from_secs(secs) {
        s.run(&mut w);
        busy(Duration::from_micros(2000)); // stand-in for render submission
        // Sleep until ~1 ms before the deadline, then spin (typical pacing).
        let now = Instant::now();
        if next > now + Duration::from_millis(1) {
            std::thread::sleep(next - now - Duration::from_millis(1));
        }
        while Instant::now() < next {
            std::hint::spin_loop();
        }
        let now = Instant::now();
        frame_ms.push((now - last).as_secs_f64() * 1e3);
        if now > next + Duration::from_millis(2) {
            late += 1;
        }
        last = now;
        next += period;
        if next < now {
            next = now + period;
        }
    }
    stop.store(true, Ordering::Relaxed);
    drop(handles);
    let n = frame_ms.len();
    serde_json::json!({"pool": pool, "nice": nice, "frames": n,
        "p50_ms": (percentile(&mut frame_ms, 0.5)*100.0).round()/100.0,
        "p99_ms": (percentile(&mut frame_ms, 0.99)*100.0).round()/100.0,
        "max_ms": (percentile(&mut frame_ms, 1.0)*100.0).round()/100.0,
        "late_over_2ms": late,
        "decodes_per_s": decoded.load(Ordering::Relaxed) as f64 / secs as f64})
}

fn pacing(secs: u64) {
    let img = Arc::new(make_png(2048, 2048));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let t = Instant::now();
    decode(&img);
    println!("PNG 2048x2048 {} KB, one decode {:.1} ms", img.len() / 1024, t.elapsed().as_secs_f64() * 1e3);
    for (pool, nice) in [(0, false), (2, false), (threads / 2, false), (threads - 1, false), (threads, false), (threads + 4, false), (threads + 4, true)] {
        println!("LOOP_PACING {}", pace_run(pool, nice, secs, &img));
    }
}

// ---------------------------------------------------------------- determinism

/// A toy story runtime. Logical state only moves on virtual time; asset loads complete on
/// worker threads after a random delay. `gate` = the scene waits (virtual clock paused) until
/// its assets are ready, which is what headless/agent runs use.
fn story_run(seed: u64, gate: bool) -> (u64, u32) {
    let (tx, rx) = crossbeam_channel::unbounded::<u32>();
    let mut rng = seed;
    let mut rand = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let dt = 1.0 / 60.0;
    let mut t_virtual = 0.0f64;
    let mut scene = 0u32;
    let mut scene_t = 0.0f64;
    let mut pending = 0u32;
    let mut log = std::collections::hash_map::DefaultHasher::new();
    let mut events = 0u32;
    let start_scene = |s: u32, pending: &mut u32, rand: &mut dyn FnMut() -> u64| {
        for a in 0..3 {
            let tx = tx.clone();
            let delay = rand() % 40; // 0–39 ms wall time
            *pending += 1;
            rayon::spawn(move || {
                std::thread::sleep(Duration::from_millis(delay));
                let _ = tx.send(s * 10 + a);
            });
        }
    };
    start_scene(0, &mut pending, &mut rand);
    let wall = Instant::now();
    while scene < 12 && wall.elapsed() < Duration::from_secs(10) {
        while let Ok(_asset) = rx.try_recv() {
            pending -= 1;
        }
        if gate && pending > 0 {
            std::thread::sleep(Duration::from_millis(1));
            continue; // virtual clock paused while loading
        }
        // Logical rules: a timed line every 0.5 s of scene time; scene ends after 2 s.
        let before = scene_t;
        t_virtual += dt;
        scene_t += dt;
        if (before / 0.5).floor() != (scene_t / 0.5).floor() {
            // A choice whose outcome depends on "is the portrait loaded yet" — only matters ungated.
            let shown = pending == 0;
            (scene, (scene_t * 1000.0).round() as u64, shown).hash(&mut log);
            events += 1;
        }
        if scene_t >= 2.0 {
            scene += 1;
            scene_t = 0.0;
            start_scene(scene, &mut pending, &mut rand);
        }
        std::thread::sleep(Duration::from_micros(500));
    }
    let _ = t_virtual;
    (log.finish(), events)
}

fn determinism() {
    for gate in [true, false] {
        let mut hashes = std::collections::BTreeSet::new();
        let mut ev = 0;
        let t = Instant::now();
        for run in 0..12u64 {
            let (h, e) = story_run(0x9E37_79B9_7F4A_7C15 ^ (run * 7919), gate);
            hashes.insert(h);
            ev = e;
        }
        println!(
            "LOOP_DETERMINISM {}",
            serde_json::json!({"gate_virtual_clock": gate, "runs": 12, "distinct_hashes": hashes.len(), "events_per_run": ev, "wall_s": (t.elapsed().as_secs_f64()*10.0).round()/10.0})
        );
    }
}

// ---------------------------------------------------------------- idle CPU

fn idle(secs: u64) {
    let mut w = world(500);
    let mut s = build_schedule(false);
    // Continuous: run the schedule + a 1 ms "render" every vsync whether or not anything changed.
    let c0 = cpu_seconds();
    let t = Instant::now();
    let mut frames = 0;
    while t.elapsed() < Duration::from_secs(secs) {
        s.run(&mut w);
        busy(Duration::from_millis(1));
        std::thread::sleep(Duration::from_micros(15_600));
        frames += 1;
    }
    let cont = (cpu_seconds() - c0) / t.elapsed().as_secs_f64() * 100.0;
    // On change: a still scene with a text cursor blinking every 0.5 s and one input per 2 s.
    let (tx, rx) = crossbeam_channel::unbounded::<()>();
    let input = std::thread::spawn(move || {
        for _ in 0..secs / 2 {
            std::thread::sleep(Duration::from_secs(2));
            let _ = tx.send(());
        }
    });
    let c0 = cpu_seconds();
    let t = Instant::now();
    let mut drawn = 0;
    let mut next_blink = Instant::now() + Duration::from_millis(500);
    while t.elapsed() < Duration::from_secs(secs) {
        let timeout = next_blink.saturating_duration_since(Instant::now());
        let woke = match rx.recv_timeout(timeout) {
            Ok(()) => true,
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => false,
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                std::thread::sleep(timeout);
                false
            }
        };
        if !woke {
            next_blink += Duration::from_millis(500);
        }
        s.run(&mut w);
        busy(Duration::from_millis(1));
        drawn += 1;
    }
    let lazy = (cpu_seconds() - c0) / t.elapsed().as_secs_f64() * 100.0;
    let _ = input.join();
    println!(
        "LOOP_IDLE {}",
        serde_json::json!({"continuous_cpu_pct": (cont*10.0).round()/10.0, "continuous_frames": frames,
            "on_change_cpu_pct": (lazy*10.0).round()/10.0, "on_change_frames": drawn, "secs": secs})
    );
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let secs = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(5);
    println!("# {} {} threads={}", std::env::consts::OS, std::env::consts::ARCH, std::thread::available_parallelism().map_or(0, |n| n.get()));
    match a.first().map(String::as_str) {
        Some("ecs") => ecs(),
        Some("pacing") => pacing(secs),
        Some("determinism") => determinism(),
        Some("idle") => idle(secs),
        Some("all") => {
            ecs();
            pacing(secs);
            determinism();
            idle(secs);
        }
        _ => eprintln!("kullanım: looptest ecs|pacing|determinism|idle|all [saniye]"),
    }
}
