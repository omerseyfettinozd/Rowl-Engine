//! K6 Android ölçüm uygulaması (NativeActivity, Java yok).
//! Açılışta APK içindeki sesleri iç depoya çıkarır, `plan.txt`teki adımları sırayla koşar,
//! sonuçları logcat'e yazar (etiket RowlAudio). Ölçümler sessizdir (ROWL_MUTE eşdeğeri).
//! plan.txt yeri: /sdcard/Android/data/com.rowl.audiospike/files/plan.txt  (yoksa varsayılan plan)
//! Satır biçimi: `<aday> <kip> [arg]`  aday: kira|rodio|cpal|ma  kip: latency|latency-sfx|memory|soak|flow

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use android_activity::{AndroidApp, MainEvent, PollEvent};

const ASSETS: &[&str] = &[
    "music_a.ogg", "music_b.ogg", "music_a.opus", "music_b.opus", "voice.ogg", "ui.ogg", "ambience.ogg",
    "sfx_0.ogg", "sfx_1.ogg", "sfx_2.ogg", "sfx_3.ogg", "sfx_4.ogg", "sfx_5.ogg", "sfx_6.ogg", "sfx_7.ogg",
    "gen/long_30s.ogg", "gen/long_30s.opus", "gen/long_10min.ogg", "gen/long_10min.opus",
];

const DEFAULT_PLAN: &str = "\
kira latency gen/long_10min.opus
kira latency gen/long_10min.ogg
kira latency-sfx
rodio latency gen/long_10min.opus
rodio latency gen/long_10min.ogg
rodio latency-sfx
cpal latency gen/long_10min.opus
cpal latency gen/long_10min.ogg
cpal latency-sfx
ma latency gen/long_10min.opus
ma latency gen/long_10min.ogg
ma latency-sfx
kira memory gen/long_10min.opus
rodio memory gen/long_10min.opus
cpal memory gen/long_10min.opus
ma memory gen/long_10min.opus
";

type Make = fn(bool) -> (Box<dyn common::Audio>, Option<common::TapReader>);
fn maker(name: &str) -> Option<Make> {
    Some(match name {
        "kira" => kira_spike::make,
        "rodio" => rodio_spike::make,
        "cpal" => cpal_spike::make,
        "ma" => ma_spike::make,
        _ => return None,
    })
}

fn extract(app: &AndroidApp, dir: &std::path::Path) {
    let am = app.asset_manager();
    for name in ASSETS {
        let dst = dir.join(name);
        if dst.exists() { continue; }
        let _ = std::fs::create_dir_all(dst.parent().unwrap());
        let c = std::ffi::CString::new(*name).unwrap();
        match am.open(&c) {
            Some(mut a) => match a.buffer() {
                Ok(b) => { let _ = std::fs::write(&dst, b); }
                Err(e) => log::error!("varlık okunamadı {name}: {e}"),
            },
            None => log::error!("varlık yok: {name}"),
        }
    }
}

fn run_plan(plan: String, stop: Arc<AtomicBool>) {
    for line in plan.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let w: Vec<&str> = line.split_whitespace().collect();
        if w[0] == "set" && w.get(1) == Some(&"buf") {
            common::set_buf(w.get(2).and_then(|v| v.parse().ok()).unwrap_or(0));
            common::emit(format!("STEP {line}"));
            continue;
        }
        let Some(make) = maker(w[0]) else { log::error!("bilinmeyen aday: {line}"); continue };
        let mode = w.get(1).copied().unwrap_or("latency");
        let arg = w.get(2).copied();
        common::emit(format!("STEP {line}"));
        let want_tap = matches!(mode, "soak" | "flow");
        let (mut a, tap) = make(want_tap);
        match mode {
            "latency" => common::mode_latency(a.as_mut(), 20, "bgm", arg.unwrap_or("gen/long_10min.opus")),
            "latency-sfx" => common::mode_latency(a.as_mut(), 20, "sfx", ""),
            "memory" => common::mode_memory(a.as_mut(), arg.unwrap_or("gen/long_10min.opus")),
            "soak" => common::mode_soak(a.as_mut(), tap.unwrap(), arg.and_then(|s| s.parse().ok()).unwrap_or(600.0),
                                        w.get(3).copied().unwrap_or("gen/long_10min.opus")),
            "flow" => common::mode_flow_watch(a.as_mut(), tap.unwrap(), &stop, arg.and_then(|s| s.parse().ok()).unwrap_or(40.0)),
            _ => log::error!("bilinmeyen kip: {line}"),
        }
        if w[0] == "cpal" { common::emit(format!("DIAG {}", cpal_spike::cb_report())); }
        drop(a);
        std::thread::sleep(Duration::from_millis(300));
    }
    common::emit("PLAN_DONE".into());
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("RowlAudio"));
    let dir = app.internal_data_path().expect("iç depo yok").join("audio");
    extract(&app, &dir);
    common::configure(dir, true);
    let plan = app.external_data_path()
        .and_then(|p| std::fs::read_to_string(p.join("plan.txt")).ok())
        .unwrap_or_else(|| DEFAULT_PLAN.to_string());
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    let worker = std::thread::spawn(move || run_plan(plan, s2));
    let mut quit = false;
    while !quit {
        app.poll_events(Some(Duration::from_millis(500)), |ev| {
            if let PollEvent::Main(m) = ev {
                match m {
                    MainEvent::Pause => common::emit("LIFECYCLE pause".into()),
                    MainEvent::Resume { .. } => common::emit("LIFECYCLE resume".into()),
                    MainEvent::Stop => common::emit("LIFECYCLE stop".into()),
                    MainEvent::Start => common::emit("LIFECYCLE start".into()),
                    MainEvent::Destroy => { quit = true; }
                    _ => {}
                }
            }
        });
        if worker.is_finished() && !quit { /* plan bitti; uygulama açık kalır */ }
    }
    stop.store(true, Ordering::Relaxed);
}
