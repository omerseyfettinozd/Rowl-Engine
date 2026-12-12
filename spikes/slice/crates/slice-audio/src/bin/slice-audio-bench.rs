//! Desktop bench: slice-audio-bench --assets <game dir>
//! Starts music, plays 10 s, triggers sfx 20 times at intervals, changes
//! the music, suspends and resumes, then prints `AUDIO_REPORT {json}`.

use std::path::PathBuf;
use std::sync::Arc;

use slice_audio::{bench_sequence, pick_bench_assets, Audio};
use slice_frame::DirSource;

fn print_error_report(msg: &str) {
    let line = serde_json::json!({ "ok": false, "error": msg }).to_string();
    println!("AUDIO_REPORT {line}");
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    let mut assets: Option<PathBuf> = None;
    let mut music_a: Option<String> = None;
    let mut music_b: Option<String> = None;
    let mut sfx: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        let arg = args[i].as_str();
        let mut value = |i: &mut usize| -> Option<String> {
            *i += 1;
            args.get(*i).cloned()
        };
        match arg {
            "--assets" => assets = value(&mut i).map(PathBuf::from),
            "--music-a" => music_a = value(&mut i),
            "--music-b" => music_b = value(&mut i),
            "--sfx" => sfx = value(&mut i),
            "--out" => out = value(&mut i).map(PathBuf::from),
            "--help" | "-h" => {
                println!("kullanım: slice-audio-bench --assets <oyun dizini> [--music-a <yol>] [--music-b <yol>] [--sfx <yol>] [--out <dosya>]");
                return 0;
            }
            _ => {
                eprintln!("bilinmeyen argüman: {arg}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(root) = assets else {
        eprintln!("kullanım: slice-audio-bench --assets <oyun dizini> [--music-a <yol>] [--music-b <yol>] [--sfx <yol>] [--out <dosya>]");
        return 2;
    };
    if music_a.is_none() || music_b.is_none() || sfx.is_none() {
        match pick_bench_assets(&root) {
            Ok((a, b, s)) => {
                if music_a.is_none() {
                    music_a = Some(a);
                }
                if music_b.is_none() {
                    music_b = Some(b);
                }
                if sfx.is_none() {
                    sfx = Some(s);
                }
            }
            Err(e) => {
                print_error_report(&e);
                return 1;
            }
        }
    }
    let mut audio = match Audio::new(Arc::new(DirSource(root))) {
        Ok(a) => a,
        Err(e) => {
            print_error_report(&e);
            return 1;
        }
    };
    let report = bench_sequence(
        &mut audio,
        music_a.as_deref().unwrap_or_default(),
        music_b.as_deref().unwrap_or_default(),
        sfx.as_deref().unwrap_or_default(),
    );
    let json = match serde_json::to_string(&report) {
        Ok(j) => j,
        Err(e) => {
            print_error_report(&format!("rapor yazılamadı: {e}"));
            return 1;
        }
    };
    println!("AUDIO_REPORT {json}");
    eprintln!("SLICE_AUDIO_BENCH output_latency_ms={:.3}", report.stats.output_latency_ms);
    if let Some(p) = out {
        if let Err(e) = std::fs::write(&p, format!("{json}\n")) {
            eprintln!("sonuç dosyası yazılamadı: {e}");
            return 1;
        }
    }
    if report.ok { 0 } else { 1 }
}

fn main() {
    std::process::exit(run());
}
