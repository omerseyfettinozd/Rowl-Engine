//! Android entry point (NativeActivity, no Java). cpal's AAudio backend
//! needs the `ndk_context` that NativeActivity installs, so a headless
//! `adb shell` binary would panic; this small cdylib is packaged as an APK
//! by scripts/audio-android.sh instead. The bench game directory is pushed
//! to the app external files dir as `game/` and read through `DirSource`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use android_activity::{AndroidApp, MainEvent, PollEvent};
use slice_frame::DirSource;

fn report_error(msg: &str) {
    let line = serde_json::json!({ "ok": false, "error": msg }).to_string();
    log::info!("AUDIO_REPORT {line}");
    log::info!("AUDIO_DONE");
}

fn run_bench(root: PathBuf) {
    let (music_a, music_b, sfx) = match crate::pick_bench_assets(&root) {
        Ok(v) => v,
        Err(e) => {
            report_error(&e);
            return;
        }
    };
    let mut audio = match crate::Audio::new(Arc::new(DirSource(root))) {
        Ok(a) => a,
        Err(e) => {
            report_error(&e);
            return;
        }
    };
    let report = crate::bench_sequence(&mut audio, &music_a, &music_b, &sfx);
    match serde_json::to_string(&report) {
        Ok(json) => log::info!("AUDIO_REPORT {json}"),
        Err(e) => report_error(&format!("rapor yazılamadı: {e}")),
    }
    log::info!("AUDIO_DONE");
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let _ = android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("SliceAudio"),
    );
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = app.external_data_path() {
        candidates.push(p.join("game"));
        candidates.push(p);
    }
    if let Some(p) = app.internal_data_path() {
        candidates.push(p.join("game"));
        candidates.push(p);
    }
    let root = candidates
        .iter()
        .find(|p| !crate::discover_ogg(p).is_empty())
        .cloned()
        .unwrap_or_else(|| candidates.first().cloned().unwrap_or_else(|| PathBuf::from("game")));
    let done = Arc::new(AtomicBool::new(false));
    let done2 = done.clone();
    let worker = std::thread::spawn(move || {
        run_bench(root);
        done2.store(true, Ordering::Relaxed);
    });
    let mut quit = false;
    while !quit {
        app.poll_events(Some(Duration::from_millis(500)), |ev| {
            if let PollEvent::Main(m) = ev {
                match m {
                    MainEvent::Pause => log::info!("LIFECYCLE pause"),
                    MainEvent::Resume { .. } => log::info!("LIFECYCLE resume"),
                    MainEvent::Destroy => quit = true,
                    _ => {}
                }
            }
        });
        if worker.is_finished() && done.load(Ordering::Relaxed) {
            // Bench finished; stay alive until the script force-stops us
            // or the activity is destroyed.
        }
    }
}
