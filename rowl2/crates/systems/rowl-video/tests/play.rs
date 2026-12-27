//! Small videos are played, and their pictures looked at. How they were made is in README.md.
#![cfg(not(target_arch = "wasm32"))]

use std::time::{Duration, Instant};

use rowl_video::{Film, Reel};

const STEPS: &[u8] = include_bytes!("videos/steps.webm");
const CLEAR: &[u8] = include_bytes!("videos/clear.webm");
const LONG: Duration = Duration::from_secs(20);

fn reel(file: &[u8], again: bool) -> Reel {
    Reel::new(Film::open(file).unwrap(), again, 0.0).unwrap()
}

/// Which picture of `steps.webm` is seen: each is brighter than the one before. `None` if it is
/// the same as before.
fn step(reel: &mut Reel, time: f64) -> Option<usize> {
    let frame = reel.show(time, LONG)?;
    assert_eq!(frame.size, [64, 36]);
    let bright = f32::from(frame.rgba[(18 * 64 + 32) * 4]);
    Some((bright / (20.0 * 255.0 / 219.0)).round() as usize)
}

#[test]
fn files_tell_what_is_in_them() {
    let film = Film::open(STEPS).unwrap();
    assert_eq!(
        (film.size, film.clear, film.sound),
        ([64, 36], false, false)
    );
    assert!((film.seconds - 1.0).abs() < 0.002, "{}", film.seconds);
    let film = Film::open(CLEAR).unwrap();
    assert_eq!((film.size, film.clear, film.sound), ([64, 32], true, true));
    let why = Film::open(include_bytes!("videos/other.webm")).unwrap_err();
    assert!(why.contains("VP9"), "{why}");
    assert!(Film::open(b"no video").is_err());
    assert!(Film::open(&[]).is_err());
}

#[test]
fn every_picture_comes_at_its_time() {
    let mut reel = reel(STEPS, false);
    for at in 0..10 {
        let time = f64::from(at) / 10.0;
        assert_eq!(step(&mut reel, time + 0.01), Some(at as usize));
        assert_eq!(step(&mut reel, time + 0.09), None);
    }
    // The last one stays.
    assert_eq!(step(&mut reel, 5.0), None);
    assert_eq!(reel.next(), None);
    assert_eq!(reel.problem(), None);
}

#[test]
fn it_goes_back_and_far_ahead() {
    let mut reel = reel(STEPS, false);
    // Those between are left out.
    for (time, seen) in [(0.75, 7), (0.25, 2), (0.05, 0), (99.0, 9), (0.35, 3)] {
        assert_eq!(step(&mut reel, time), Some(seen), "{time}");
    }
}

#[test]
fn it_begins_again_without_an_end() {
    let mut reel = reel(STEPS, true);
    let long = reel.film().seconds;
    let mut seen = Vec::new();
    for at in 0..25 {
        seen.extend(step(&mut reel, f64::from(at) / 10.0 + 0.05));
    }
    let wanted: Vec<usize> = (0..25).map(|at| at % 10).collect();
    assert_eq!(seen, wanted);
    assert_eq!(step(&mut reel, 1000.0 * long + 0.45), Some(4));
    // From any place on.
    let film = Film::open(STEPS).unwrap();
    let mut late = Reel::new(film, true, 7.0 * long + 0.65).unwrap();
    assert_eq!(step(&mut late, 7.0 * long + 0.65), Some(6));
}

#[test]
fn nobody_waits_without_patience() {
    let mut reel = reel(STEPS, false);
    let begun = std::time::Instant::now();
    while reel.show(0.0, Duration::ZERO).is_none() {
        assert!(begun.elapsed() < LONG);
        assert!(reel.next().is_some());
    }
    assert!(reel.next().unwrap() <= 0.1);
}

#[test]
fn something_can_be_seen_behind_it() {
    let mut reel = reel(CLEAR, false);
    let frame = reel.show(0.0, LONG).unwrap();
    assert_eq!(frame.size, [64, 32]);
    let pixel = |x: usize| &frame.rgba[(16 * 64 + x) * 4..][..4];
    let [r, g, b, a] = pixel(10) else { panic!() };
    assert!(
        *r > 245 && *g < 10 && *b < 10 && *a > 250,
        "{:?}",
        pixel(10)
    );
    assert!(pixel(54).iter().all(|part| *part < 5), "{:?}", pixel(54));
}

/// Whatever a file holds, the player goes on.
#[test]
fn broken_files_do_no_harm() {
    for at in (300..STEPS.len()).step_by(31) {
        let mut broken = STEPS.to_vec();
        for byte in &mut broken[at..(at + 6).min(STEPS.len())] {
            *byte ^= 0x5a;
        }
        for file in [&broken[..], &STEPS[..at]] {
            let Ok(film) = Film::open(file) else { continue };
            let Ok(mut reel) = Reel::new(film, false, 0.0) else {
                continue;
            };
            for time in [0.0, 0.5, 0.95] {
                reel.show(time, LONG);
            }
            reel.problem();
        }
    }
}

/// On a slow device a video jumps, but it is never dark.
#[test]
fn something_is_seen_even_when_all_comes_too_late() {
    let film = Film::open(STEPS).unwrap();
    let mut reel = Reel::new(film, true, 0.0).unwrap();
    let begun = Instant::now();
    let (mut time, mut seen) = (0.0, 0);
    while seen < 3 {
        // Nobody can unpack that fast.
        time += 1.7;
        seen += usize::from(reel.show(time, Duration::ZERO).is_some());
        assert!(begun.elapsed() < Duration::from_secs(20), "{seen}");
    }
}
