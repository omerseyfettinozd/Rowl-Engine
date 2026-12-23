//! How large pictures become and how long they take to write and to read:
//! `cargo run --release -p rowl-basis --features encoder --example measure -- <pictures>`
//! Give a folder with `--keep <folder>` first to get the files.

use std::time::Instant;

use rowl_basis::{Kind, Reader, Target, levels, write};

/// The middle one of nine, in milliseconds.
fn time(mut work: impl FnMut()) -> f64 {
    let mut all: Vec<f64> = (0..9)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    all.sort_by(f64::total_cmp);
    all[4]
}

fn main() {
    let mut paths: Vec<_> = std::env::args().skip(1).collect();
    let keep = (paths.first().is_some_and(|first| first == "--keep"))
        .then(|| paths.drain(..2).nth(1).expect("a folder"));
    println!(
        "picture | size | file KB | kind | KTX2 KB | write ms | dB | BC7 ms | ASTC ms | PNG ms"
    );
    for path in &paths {
        let file = std::fs::read(path).expect("a file");
        let picture = image::load_from_memory(&file)
            .expect("a picture")
            .into_rgba8();
        let size = [picture.width(), picture.height()];
        let png = time(|| {
            let picture = image::load_from_memory(&file)
                .expect("a picture")
                .into_rgba8();
            std::hint::black_box(levels(size, &picture));
        });
        let name = std::path::Path::new(path).file_stem().unwrap_or_default();
        let name = name.to_string_lossy();
        for (label, kind) in [
            ("exact", Kind::Uastc { rdo: 0.0 }),
            ("normal", Kind::default()),
            ("etc1s", Kind::Etc1s),
        ] {
            let start = Instant::now();
            let made = write(size, &picture, kind).expect("a KTX2 file");
            let written = start.elapsed().as_secs_f64() * 1e3;
            let mut reader = Reader::open(&made).expect("our own file");
            let read = reader.level(0, Target::Rgba).expect("the picture");
            let full = reader.size()[0] as usize * 4;
            let wanted = &levels(size, &picture)[0].1;
            let rows = read.chunks(full).zip(wanted.chunks(size[0] as usize * 4));
            let error: f64 = rows
                .flat_map(|(a, b)| a.iter().zip(b))
                .map(|(a, b)| f64::from(a.abs_diff(*b)).powi(2))
                .sum();
            let db = 10.0 * (255.0 * 255.0 * wanted.len() as f64 / error).log10();
            let all = |target| {
                time(|| {
                    let mut reader = Reader::open(&made).expect("our own file");
                    for level in 0..reader.levels() {
                        std::hint::black_box(reader.level(level, target).expect("a copy"));
                    }
                })
            };
            println!(
                "{name} | {}x{} | {} | {label} | {} | {written:.0} | {db:.1} | {:.1} | {:.1} | {png:.1}",
                size[0],
                size[1],
                file.len() / 1024,
                made.len() / 1024,
                all(Target::Bc7),
                all(Target::Astc),
            );
            if let Some(folder) = &keep {
                std::fs::write(format!("{folder}/{name}-{label}.ktx2"), &made).expect("written");
            }
        }
    }
}
