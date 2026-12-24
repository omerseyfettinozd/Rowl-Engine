//! Read speed and open time. `cargo run --release -p rowl-vfs --example bench_vfs`
#![deny(unsafe_code)]

use std::hint::black_box;
use std::time::Instant;

use rowl_platform::RelPath;
use rowl_vfs::{Content, Package, SigningKey, Trust, write_package};

const TOTAL: usize = 64 << 20;
const FILE: usize = 1 << 20;
const MIB: f64 = (1 << 20) as f64;

/// Text-like, table-like and incompressible files in turn.
fn mixed(n: usize) -> Vec<u8> {
    let mut state = n as u64 * 0x9E37_79B9 + 1;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let words = [
        "the ", "night ", "she ", "said ", "nothing ", "rain ", "door ", "slowly ", "and ",
        "again", ". ", "\n",
    ];
    let mut data = Vec::with_capacity(FILE + 16);
    while data.len() < FILE {
        match n % 3 {
            0 => data.extend(words[next() as usize % words.len()].bytes()),
            1 => {
                data.extend((data.len() as u32 / 8).to_le_bytes());
                data.extend((next() as u32 % 100).to_le_bytes());
            }
            _ => data.extend(next().to_le_bytes()),
        }
    }
    data.truncate(FILE);
    data
}

fn path(n: usize) -> RelPath {
    RelPath::new(&format!("assets/{:03}/{n:05}.bin", n / 1000)).expect("valid path")
}

fn pack(count: usize, mut load: impl FnMut(usize) -> Content) -> Vec<u8> {
    let paths: Vec<_> = (0..count).map(path).collect();
    let mut out = Vec::new();
    let key = SigningKey::from_bytes(&[1; 32]);
    write_package(&mut out, &key, paths.clone(), |wanted| {
        Ok(load(paths.binary_search(wanted).expect("known path")))
    })
    .expect("packing");
    out
}

/// Best of five runs.
fn best(mut run: impl FnMut()) -> f64 {
    (0..5)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64()
        })
        .fold(f64::INFINITY, f64::min)
}

fn main() {
    let files: Vec<_> = (0..TOTAL / FILE).map(mixed).collect();
    let frames: Vec<_> = files
        .iter()
        .map(|data| zstd::bulk::compress(data, 9).expect("compress"))
        .collect();
    let speed = |seconds: f64| TOTAL as f64 / MIB / seconds;

    for compressed in [false, true] {
        let bytes = pack(files.len(), |n| Content {
            data: files[n].clone(),
            zstd: compressed.then(|| frames[n].clone()),
        });
        let size = bytes.len() as f64 / MIB;
        let package = Package::open(bytes, &Trust::AnySigner).expect("open");
        let seconds = best(|| {
            for entry in package.entries() {
                black_box(package.read(entry.path(), u64::MAX).expect("read"));
            }
        });
        let name = if compressed { "zstd (ruzstd)" } else { "raw" };
        println!(
            "read all, {name}: {:.0} MB/s ({size:.1} MB package)",
            speed(seconds)
        );
    }

    let seconds = best(|| {
        for frame in &frames {
            black_box(zstd::bulk::decompress(frame, FILE).expect("decompress"));
        }
    });
    println!("decode only, C zstd: {:.0} MB/s", speed(seconds));
    let seconds = best(|| {
        for data in &files {
            black_box(blake3::hash(data));
        }
    });
    println!("hash only, blake3 pure: {:.0} MB/s", speed(seconds));

    let bytes = pack(50_000, |n| Content {
        data: n.to_le_bytes().to_vec(),
        zstd: None,
    });
    println!("50000 entries: {:.1} MB package", bytes.len() as f64 / MIB);
    let mut copies: Vec<_> = (0..5).map(|_| bytes.clone()).collect();
    let seconds = best(|| {
        let bytes = copies.pop().expect("one per run");
        black_box(Package::open(bytes, &Trust::AnySigner).expect("open"));
    });
    println!("open 50000 entries: {:.1} ms", seconds * 1000.0);
}
