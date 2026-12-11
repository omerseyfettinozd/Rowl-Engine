//! ADR 0001 format spike: JSON, RON, TOML, postcard, MessagePack.
//! Prints exactly one JSON report to stdout and mirrors it to
//! results/<cihaz>.json (or --out PATH).

mod codec;
mod diff;
mod generate;
mod measure;
mod model;

use codec::Format;
use generate::{generate_project, generate_save, uuid_v7, ProjectSize, Rng};
use measure::FormatMetrics;
use model::Scene;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
struct ProjectReport {
    size: String,
    scenes: usize,
    formats: Vec<FormatMetrics>,
}

#[derive(Debug, Serialize)]
struct SaveReport {
    variables: usize,
    trail: usize,
    history: usize,
    formats: Vec<FormatMetrics>,
}

#[derive(Debug, Serialize)]
struct Report {
    spike: String,
    device: String,
    quick: bool,
    warmup: usize,
    reps: usize,
    projects: Vec<ProjectReport>,
    save: SaveReport,
    git_diff: Vec<diff::GitDiffEntry>,
    hand_edit: Vec<diff::HandEditEntry>,
}

fn export_one<T: Serialize>(dir: &Path, stem: &str, fmt: Format, value: &T) -> Result<(), String> {
    let bytes = codec::encode(fmt, value)?;
    let path = dir.join(format!("{stem}.{}", fmt.ext()));
    std::fs::write(&path, bytes)
        .map_err(|e| format!("dışa aktarım yazılamadı ({}): {e}", path.display()))
}

fn run() -> Result<(), String> {
    let mut quick = false;
    let mut device = "pc".to_string();
    let mut out: Option<PathBuf> = None;
    let mut workdir: Option<PathBuf> = None;
    let mut export: Option<PathBuf> = None;

    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--quick" => quick = true,
            "--device" => {
                device = it
                    .next()
                    .ok_or_else(|| "--device değeri eksik".to_string())?
            }
            "--out" => {
                out = Some(PathBuf::from(
                    it.next().ok_or_else(|| "--out değeri eksik".to_string())?,
                ))
            }
            "--workdir" => {
                workdir = Some(PathBuf::from(
                    it.next().ok_or_else(|| "--workdir değeri eksik".to_string())?,
                ))
            }
            "--export" => {
                export = Some(PathBuf::from(
                    it.next().ok_or_else(|| "--export değeri eksik".to_string())?,
                ))
            }
            _ => {
                return Err(format!(
                    "bilinmeyen argüman: {arg} (kullanım: --quick --device <ad> --out <yol> --workdir <dizin> --export <dizin>)"
                ))
            }
        }
    }

    let (warmup, reps) = if quick { (2, 5) } else { (5, 15) };
    let sizes: Vec<ProjectSize> = if quick {
        vec![ProjectSize::Small]
    } else {
        ProjectSize::ALL.to_vec()
    };

    let mut projects = Vec::new();
    let mut diff_scenes: Vec<Scene> = Vec::new();
    let mut first_scene: Option<Scene> = None;
    for size in sizes {
        let scenes = generate_project(size);
        if size == ProjectSize::Small {
            first_scene = scenes.first().cloned();
            diff_scenes = scenes.clone();
        }
        let disk_dir: Option<PathBuf> = workdir
            .as_ref()
            .filter(|_| size != ProjectSize::Large)
            .map(|w| w.join(size.label()));
        let formats: Vec<FormatMetrics> = Format::ALL
            .iter()
            .map(|f| measure::measure(*f, &scenes, warmup, reps, disk_dir.as_deref()))
            .collect();
        projects.push(ProjectReport {
            size: size.label().to_string(),
            scenes: scenes.len(),
            formats,
        });
    }

    let mut pool_rng = Rng::new(0x5A11_E0001);
    let pool: Vec<String> = (0..200).map(|_| uuid_v7(&mut pool_rng)).collect();
    let save = generate_save(&pool);
    let save_disk: Option<PathBuf> = workdir.as_ref().map(|w| w.join("save"));
    let save_report = SaveReport {
        variables: save.variables.len(),
        trail: save.trail.len(),
        history: save.history.len(),
        formats: Format::ALL
            .iter()
            .map(|f| {
                measure::measure(*f, &[save.clone()], warmup, reps, save_disk.as_deref())
            })
            .collect(),
    };

    if let Some(dir) = &export {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("export dizini açılamadı: {e}"))?;
        let scene0 = first_scene
            .as_ref()
            .ok_or_else(|| "export için sahne üretilemedi".to_string())?;
        for fmt in [Format::Json, Format::MessagePack, Format::Toml] {
            export_one(dir, "scene", fmt, scene0)?;
            export_one(dir, "save", fmt, &save)?;
        }
    }

    let report = Report {
        spike: "format".to_string(),
        device: device.clone(),
        quick,
        warmup,
        reps,
        projects,
        save: save_report,
        git_diff: diff::git_diff(&diff_scenes),
        hand_edit: diff::hand_edit(&diff_scenes),
    };
    let json = serde_json::to_string_pretty(&report)
        .map_err(|e| format!("rapor json çevirimi: {e}"))?;
    println!("{json}");

    match &out {
        Some(path) => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("çıktı dizini açılamadı: {e}"))?;
                }
            }
            std::fs::write(path, &json)
                .map_err(|e| format!("sonuç yazılamadı ({}): {e}", path.display()))?;
        }
        None => {
            let path = PathBuf::from("results").join(format!("{device}.json"));
            if std::fs::create_dir_all("results").is_ok() {
                if let Err(e) = std::fs::write(&path, &json) {
                    eprintln!("uyarı: sonuç dosyası yazılamadı ({}): {e}", path.display());
                }
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("hata: {e}");
        std::process::exit(1);
    }
}
