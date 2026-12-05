#![allow(dead_code)] // spike: ids kept for the report format
//! K37 spike: story bot that walks every branch of a K1-format project and writes a coverage report.
//!
//! storybot <project-dir> [--max-states N] [--json out.json] [--md out.md]
//! storybot --synthetic <scenes> [--seed S] [--flags F] [--max-states N] [--json ..] [--md ..]

mod bot;
mod expr;
mod story;
mod synth;

use std::path::PathBuf;

fn markdown(j: &serde_json::Value) -> String {
    let c = &j["coverage"];
    let mut s = String::new();
    s += "# Hikâye botu raporu\n\n";
    s += &format!(
        "- Durum sayısı: {}{}{} ({} ms)\n- Sahne: {}/{} · Seçenek: {}/{} · Kenar: {}/{}\n- Yalnız veri (K25): {}\n\n",
        j["states"], if j["capped_scenes"].as_u64().unwrap_or(0) > 0 { format!(" — {} sahnede durum sınırı: kapsam **örneklemeli**", j["capped_scenes"]) } else { String::new() }, if j["truncated"] == true { " — **SINIRA TAKILDI, kapsam eksik**" } else { "" }, j["elapsed_ms"],
        c["scenes"]["reached"], c["scenes"]["total"], c["options"]["taken"], c["options"]["total"],
        c["edges"]["taken"], c["edges"]["total"], if j["data_only"] == true { "evet" } else { "hayır (betikli koşul var)" }
    );
    let list = |s: &mut String, title: &str, items: &serde_json::Value, f: &dyn Fn(&serde_json::Value) -> String| {
        let a = items.as_array().cloned().unwrap_or_default();
        if a.is_empty() {
            return;
        }
        *s += &format!("## {title} ({})\n\n", a.len());
        for it in a.iter().take(50) {
            *s += &format!("- {}\n", f(it));
        }
        if a.len() > 50 {
            *s += &format!("- … {} tane daha (JSON'da)\n", a.len() - 50);
        }
        *s += "\n";
    };
    let path = |v: &serde_json::Value| {
        v["path"].as_array().map(|p| p.iter().map(|x| x.as_str().unwrap_or("")).collect::<Vec<_>>().join(" ⟶ ")).unwrap_or_default()
    };
    list(&mut s, "Sorunlar", &j["issues"], &|i| format!("**{}** — {} {} · yol: {}", i["kind"].as_str().unwrap_or(""), i["scene"].as_str().unwrap_or(""), i["detail"].as_str().unwrap_or(""), path(i)));
    list(&mut s, "Yükleme sorunları", &j["load_problems"], &|i| format!("{}: {}", i["scene"].as_str().unwrap_or(""), i["what"].as_str().unwrap_or("")));
    list(&mut s, "Betikli koşullar (alt küme dışı)", &j["scripted_conditions"], &|i| format!("{}: {}", i["scene"].as_str().unwrap_or(""), i["what"].as_str().unwrap_or("")));
    list(&mut s, "Ulaşılamayan sahneler", &j["unreachable_scenes"], &|i| i["title"].as_str().unwrap_or("").to_string());
    list(&mut s, "Hiç seçilemeyen seçenekler", &j["never_available_options"], &|i| format!("{} → \"{}\" (koşul: `{}`{})", i["scene"].as_str().unwrap_or(""), i["option"].as_str().unwrap_or(""), i["when"].as_str().unwrap_or("—"), if i["locked_shown"] == true { ", kilitli gösterildi" } else { "" }));
    list(&mut s, "Sonlar", &j["endings"], &|i| format!("**{}** ({} durum) · en kısa yol: {}", i["scene"].as_str().unwrap_or(""), i["states"], path(i)));
    s
}

/// Peak resident memory (Linux/Android `VmHWM`), 0 elsewhere.
fn peak_rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()))
        .map_or(0.0, |kb| (kb / 1024.0 * 10.0).round() / 10.0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let max_states: usize = get("--max-states").and_then(|v| v.parse().ok()).unwrap_or(2_000_000);

    let t0 = std::time::Instant::now();
    let story = if let Some(k) = get("--worst") {
        let tail = get("--tail").and_then(|v| v.parse().ok()).unwrap_or(100);
        let read = get("--read").and_then(|v| v.parse().ok()).unwrap_or(2);
        let (p, v, sc) = synth::worst(k.parse().expect("--worst sayı"), tail, read);
        story::Story::from_json(&p, &v, &sc)
    } else if let Some(n) = get("--synthetic") {
        let seed = get("--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
        let flags = get("--flags").and_then(|v| v.parse().ok()).unwrap_or(6);
        let (p, v, sc) = synth::generate(n.parse().expect("--synthetic sayı"), flags, seed);
        story::Story::from_json(&p, &v, &sc)
    } else {
        let dir = PathBuf::from(args.first().expect("kullanım: storybot <proje-dizini> | --synthetic N"));
        story::Story::load(&dir)
    }
    .unwrap_or_else(|e| {
        eprintln!("yüklenemedi: {e}");
        std::process::exit(2)
    });
    let load_ms = t0.elapsed().as_secs_f64() * 1e3;

    let prune = !args.iter().any(|a| a == "--no-prune");
    let per_scene_cap = get("--per-scene-cap").and_then(|v| v.parse().ok()).unwrap_or(10_000);
    let r = bot::explore(&story, &bot::Limits { max_states, prune, per_scene_cap });
    let mut j = r.to_json(&story);
    j["load_ms"] = serde_json::json!((load_ms * 100.0).round() / 100.0);
    let js = serde_json::to_string_pretty(&j).unwrap();
    let md = markdown(&j);
    match get("--json") {
        Some(p) => std::fs::write(p, &js).unwrap(),
        None => {}
    }
    match get("--md") {
        Some(p) => std::fs::write(p, &md).unwrap(),
        None => print!("{md}"),
    }
    eprintln!(
        "STORYBOT_REPORT {}",
        serde_json::json!({"scenes": story.scenes.len(), "states": r.states, "truncated": r.truncated,
            "load_ms": j["load_ms"], "explore_ms": j["elapsed_ms"], "issues": r.issues.len(), "prune": prune, "capped_scenes": r.capped_scenes, "cov": j["coverage"], "peak_rss_mb": peak_rss_mb()})
    );
    // Non-zero exit when the story has problems, so CI / agents can gate on it.
    let bad = !r.issues.is_empty() || !story.problems.is_empty() || r.truncated;
    std::process::exit(if bad { 1 } else { 0 });
}
