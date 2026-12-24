//! What a file sounds like, as a picture and in numbers.

use std::sync::Arc;

use rowl_platform::RandomRead;

use crate::decode::{Decoder, File};

/// Frames of the smallest part at first; it doubles whenever there are too many parts.
const PART: usize = 256;
/// So many parts are kept at most.
const PARTS: usize = 8192;
/// The rate at which files are looked at. It only matters for the finest details.
const RATE: u32 = 48_000;

/// A file of sound, looked at from its beginning to its end.
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    /// How long it is.
    pub seconds: f64,
    /// The highest sample, where 1 is the loudest that speakers can play.
    pub peak: f32,
    /// The root of the mean square of all of it.
    pub mean: f32,
    /// The highest sample of each of its parts. They are equally long, but the last one may be shorter.
    pub parts: Vec<f32>,
}

/// Unpacks a file and tells what is in it, in at most so many parts. An hour of music takes a few
/// seconds, but no more memory than a second of it.
pub fn wave(file: Box<dyn RandomRead>, parts: usize) -> Result<Wave, String> {
    let mut decoder = Decoder::open(File(Arc::from(file)), 1.0, RATE)?;
    let (mut size, mut found) = (PART, Vec::<f32>::new());
    // The part that is not full yet.
    let (mut now, mut filled) = (0.0_f32, 0);
    let (mut frames, mut squares) = (0_u64, 0.0_f64);
    let mut sound = Vec::new();
    let mut more = true;
    while more {
        sound.clear();
        more = decoder.next(&mut sound);
        if !more {
            decoder.finish(&mut sound);
        }
        for [left, right] in sound.as_chunks::<2>().0 {
            // One broken sample must not hide all others.
            let [left, right] = [left, right].map(|it| if it.is_finite() { *it } else { 0.0 });
            now = now.max(left.abs()).max(right.abs());
            let [one, other] = [left, right].map(f64::from);
            squares += (one * one + other * other) / 2.0;
            filled += 1;
            if filled == size {
                found.push(now);
                (now, filled) = (0.0, 0);
                if found.len() == PARTS {
                    found = found
                        .chunks(2)
                        .map(|two| two.iter().copied().fold(0.0, f32::max))
                        .collect();
                    size *= 2;
                }
            }
        }
        frames += sound.len() as u64 / 2;
    }
    if filled > 0 {
        found.push(now);
    }
    let peak = found.iter().copied().fold(0.0, f32::max);
    let count = parts.clamp(1, PARTS).min(found.len());
    let parts = (0..count).map(|at| {
        let [from, to] = [at, at + 1].map(|at| at * found.len() / count);
        found[from..to].iter().copied().fold(0.0, f32::max)
    });
    Ok(Wave {
        seconds: frames as f64 / f64::from(RATE),
        peak,
        mean: (squares / frames.max(1) as f64).sqrt() as f32,
        parts: parts.collect(),
    })
}
