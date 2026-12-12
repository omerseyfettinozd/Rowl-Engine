//! Desktop binary: `--demo` (default) opens the built-in demo game;
//! `--game <dir>` opens a real game through the factory registered in
//! `slice_player::core_factory` (falls back to the demo on that directory
//! until slice-core is wired). `--save-dir <dir>` overrides the save dir.

use std::path::PathBuf;
use std::sync::Arc;

use slice_frame::{AssetSource, DirSource};
use slice_player::{core_factory, run, run_from_factory, DemoGame, PlayerOptions};

/// Tries several roots in order (cwd may be the repo root, `spikes/slice`,
/// or the crate dir), including the samples tree, so `--demo` works before
/// `spikes/slice/game/` is populated.
struct MultiSource {
    roots: Vec<PathBuf>,
}

impl AssetSource for MultiSource {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let rest = path.strip_prefix("assets/");
        for root in &self.roots {
            if let Ok(b) = std::fs::read(root.join(path)) {
                return Ok(b);
            }
            if let Some(rest) = rest {
                if let Ok(b) = std::fs::read(root.join("Assets").join(rest)) {
                    return Ok(b);
                }
            }
        }
        Err(format!(
            "{path}: hiçbir kökte bulunamadı ({})",
            self.roots
                .iter()
                .map(|r| r.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}

fn demo_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(g) = std::env::var("SLICE_GAME") {
        if !g.is_empty() {
            roots.push(PathBuf::from(g));
        }
    }
    for p in [
        "game",
        "spikes/slice/game",
        "../../game",
        "samples/first_light",
        "../../samples/first_light",
        "../../../../samples/first_light",
    ] {
        roots.push(PathBuf::from(p));
    }
    roots
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut game_dir: Option<PathBuf> = None;
    let mut save_dir: Option<PathBuf> = None;
    let mut demo = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--demo" => demo = true,
            "--game" => {
                i += 1;
                match args.get(i) {
                    Some(d) => game_dir = Some(PathBuf::from(d)),
                    None => {
                        eprintln!("SLICE_HATA --game için dizin gerekli");
                        std::process::exit(2);
                    }
                }
            }
            "--save-dir" => {
                i += 1;
                match args.get(i) {
                    Some(d) => save_dir = Some(PathBuf::from(d)),
                    None => {
                        eprintln!("SLICE_HATA --save-dir için dizin gerekli");
                        std::process::exit(2);
                    }
                }
            }
            other => {
                eprintln!("SLICE_HATA bilinmeyen argüman: {other}");
                eprintln!("Kullanım: slice-player [--demo | --game <dizin>] [--save-dir <dizin>]");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    if let Some(dir) = game_dir {
        let assets: Arc<dyn AssetSource> = Arc::new(DirSource(dir.clone()));
        let save = save_dir.unwrap_or_else(|| {
            std::env::var("SLICE_SAVE_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| dir.join("saves"))
        });
        let mut opts = PlayerOptions::new(save);
        opts.game_factory = core_factory();
        if opts.game_factory.is_some() {
            run_from_factory(assets, opts);
        } else {
            eprintln!(
                "SLICE_UYARI slice-core fabrikası bağlı değil; demo oyun {0} üzerinden açılıyor",
                dir.display()
            );
            run(Box::new(DemoGame::new()), assets, opts);
        }
        return;
    }

    let _ = demo;
    let assets: Arc<dyn AssetSource> = Arc::new(MultiSource {
        roots: demo_roots(),
    });
    let save = save_dir.unwrap_or_else(|| {
        std::env::var("SLICE_SAVE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("saves"))
    });
    run(Box::new(DemoGame::new()), assets, PlayerOptions::new(save));
}
