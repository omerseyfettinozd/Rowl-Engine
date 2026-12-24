//! Tells what is known about the speakers, and how long music needs to begin. Nothing is heard.
#![deny(unsafe_code)]

use std::time::{Duration, Instant};

use rowl_audio::{Audio, Change, Filter, Music, Order, Speaker};

fn main() -> Result<(), String> {
    let file = std::env::args().nth(1).ok_or("name a sound file")?;
    let bytes = std::fs::read(file).map_err(|error| error.to_string())?;
    let mut audio = Audio::open(Box::new(move |_| Ok(Box::new(bytes.clone()) as _)));
    audio.order(Order::Volume(None, 0.0));
    let mut waits = Vec::new();
    for turn in 0..20 {
        std::thread::sleep(Duration::from_millis(250));
        let asset = format!("{turn}");
        let begin = Instant::now();
        let music = Music {
            asset: asset.clone(),
            from: 0.0,
            gain: 1.0,
            looped: true,
            filter: Filter::None,
        };
        audio.order(Order::Music(Some(music), Change::Cut));
        let plays = |head: rowl_audio::Playhead| head.asset == asset && head.seconds > 0.0;
        while !audio.playhead().is_some_and(plays) {
            if begin.elapsed() > Duration::from_secs(5) {
                return Err(format!("no sound: {:?}", audio.speakers()));
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        waits.push(begin.elapsed());
    }
    waits.sort();
    println!("{:#?}", audio.speakers());
    println!(
        "music begins after {:?}, at most {:?}",
        waits[10], waits[19]
    );
    println!("too late: {:?}", audio.gaps());
    Ok(())
}
