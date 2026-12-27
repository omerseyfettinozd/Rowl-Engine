//! Desk and mixer together, without speakers: what comes out is looked at sample by sample.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use rowl_platform::RandomRead;

use crate::desk::{Desk, Shared, Speeches, playhead};
use crate::mixer::{Mixer, Numbers, VOICES};
use crate::order::{Bed, Change, Channel, Duck, Filter, Music, Order, Sound};
use crate::output::{Message, Report, Service, Then, pretend};
use crate::wave::wave;

const RATE: u32 = 48_000;
/// Frames that the speakers ask for at a time.
const CALL: usize = 480;

/// A WAV file of frames.
fn wav(frames: impl Iterator<Item = [f32; 2]>) -> Vec<u8> {
    let data: Vec<u8> = frames
        .flatten()
        .flat_map(|one| ((one * 32_767.0).round() as i16).to_le_bytes())
        .collect();
    let mut file = b"RIFF".to_vec();
    file.extend((36 + data.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 4).to_le_bytes());
    file.extend(b"\x04\0\x10\0data");
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(data);
    file
}

fn tone(hertz: f32, size: f32, seconds: f32) -> Vec<u8> {
    let frames = (seconds * RATE as f32) as usize;
    let one =
        move |at: usize| size * (std::f32::consts::TAU * hertz * at as f32 / RATE as f32).sin();
    wav((0..frames).map(move |at| [one(at); 2]))
}

/// `low` and `high` are tones, `flat` is always 0.5, `count` tells its time, `none` is empty,
/// `film` is a video with a tone.
fn read(name: &str) -> Result<Vec<u8>, String> {
    let flat = |frames: usize| wav((0..frames).map(|_| [0.5, 0.25]));
    Ok(match name {
        "low" => tone(200.0, 0.4, 2.0),
        "high" => tone(330.0, 0.4, 2.0),
        "shrill" => tone(9000.0, 0.4, 2.0),
        "loud" => tone(200.0, 1.0, 1.0),
        "flat" => flat(96_000),
        "short" => flat(1000),
        "tiny" => flat(100),
        "none" => flat(0),
        "film" => include_bytes!("../../rowl-video/tests/videos/clear.webm").to_vec(),
        "count" => wav((0..48_000).map(|at| [at as f32 / 48_000.0; 2])),
        _ => return Err("there is no such file".to_owned()),
    })
}

fn open(name: &str) -> Result<Box<dyn RandomRead>, String> {
    Ok(Box::new(read(name)?))
}

struct Room {
    desk: Desk,
    mixer: Mixer,
    place: Shared,
    speeches: Speeches,
    numbers: Arc<Numbers>,
}

impl Room {
    fn new() -> Self {
        let place = Shared::default();
        let speeches = Speeches::default();
        let mut desk = Desk::new(Box::new(open), Arc::clone(&place), Arc::clone(&speeches));
        let numbers = Arc::<Numbers>::default();
        let mixer = desk.connect(RATE, Arc::clone(&numbers));
        Self {
            desk,
            mixer,
            place,
            speeches,
            numbers,
        }
    }

    /// So many seconds of the left side.
    fn hear(&mut self, seconds: f32) -> Vec<f32> {
        self.both(seconds).iter().map(|frame| frame[0]).collect()
    }

    fn both(&mut self, seconds: f32) -> Vec<[f32; 2]> {
        let calls = (seconds * RATE as f32) as usize / CALL;
        let mut heard = Vec::new();
        for _ in 0..calls {
            self.desk.work();
            let mut out = [f32::NAN; CALL * 2];
            self.mixer.render(&mut out, 2);
            heard.extend_from_slice(out.as_chunks().0);
        }
        heard
    }

    fn gaps(&self) -> u64 {
        self.numbers.gaps.load(Ordering::Relaxed)
    }
}

fn music(asset: &str) -> Music {
    Music {
        asset: asset.to_owned(),
        from: 0.0,
        gain: 1.0,
        looped: true,
        filter: Filter::None,
    }
}

fn sound(asset: &str) -> Sound {
    Sound {
        asset: asset.to_owned(),
        channel: Channel::Sound,
        gain: 1.0,
        pitch: 1.0,
        delay: 0.0,
        from: 0.0,
        speaks: false,
        slot: None,
    }
}

/// The loudness of a piece.
fn loud(sound: &[f32]) -> f32 {
    let sum: f32 = sound.iter().map(|one| one * one).sum();
    (sum / sound.len() as f32).sqrt()
}

/// The largest step from one frame to the next.
fn step(sound: &[f32]) -> f32 {
    let steps = sound.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    steps.fold(0.0, f32::max)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.002
}

#[test]
fn music_begins_at_once_and_goes_around_without_a_gap() {
    let mut room = Room::new();
    assert_eq!(room.hear(0.1), [0.0; 4800]);
    room.desk
        .order(Order::Music(Some(music("low")), Change::Cut));
    let heard = room.hear(5.0);
    // The second frame of a sine is not 0 any more.
    assert!(heard[0] == 0.0 && heard[1] > 0.0);
    assert!(near(loud(&heard), 0.4 / 2.0_f32.sqrt()), "{}", loud(&heard));
    let most = 0.4 * std::f32::consts::TAU * 200.0 / RATE as f32;
    assert!(step(&heard) < most * 1.02, "{}", step(&heard));
    assert_eq!(room.gaps(), 0);
    let head = playhead(&room.place).unwrap();
    assert!((head.seconds - 1.0).abs() < 1e-6 && !head.over, "{head:?}");
    // Left and right are not mixed up.
    room.desk
        .order(Order::Music(Some(music("flat")), Change::Cut));
    assert_eq!(
        room.both(0.5)
            .last()
            .unwrap()
            .map(|one| (one * 100.0).round()),
        [50.0, 25.0]
    );
}

#[test]
fn music_changes_in_every_way() {
    let mut room = Room::new();
    room.desk
        .order(Order::Music(Some(music("low")), Change::Cut));
    let usual = loud(&room.hear(1.0));
    // Both together stay as loud as one, all the way.
    room.desk
        .order(Order::Music(Some(music("high")), Change::Cross(1.0)));
    let heard = room.hear(1.2);
    for (at, piece) in heard.chunks(4800).enumerate() {
        assert!(
            (loud(piece) / usual - 1.0).abs() < 0.15,
            "{at}: {}",
            loud(piece)
        );
    }
    assert!(step(&heard) < 0.03, "{}", step(&heard));
    // One after the other: silence in the middle.
    room.desk
        .order(Order::Music(Some(music("low")), Change::Fade(1.0)));
    let heard = room.hear(1.2);
    assert!(loud(&heard[23_500..24_500]) < 0.02);
    assert!((loud(&heard[11_000..13_000]) / usual - 0.5).abs() < 0.1);
    assert!((loud(&heard[35_000..37_000]) / usual - 0.5).abs() < 0.1);
    assert!((loud(&heard[50_000..]) / usual - 1.0).abs() < 0.02);
    assert!(step(&heard) < 0.03);
    // At once, but without a click.
    room.desk
        .order(Order::Music(Some(music("flat")), Change::Cut));
    room.hear(0.31);
    room.desk.order(Order::Music(None, Change::Cut));
    let heard = room.hear(0.1);
    assert!(step(&heard) < 0.01, "{}", step(&heard));
    assert_eq!(heard[4000..], [0.0; 800]);
    assert_eq!(playhead(&room.place), None);
    // The first one of all has nothing to wait for.
    room.desk
        .order(Order::Music(Some(music("flat")), Change::Fade(1.0)));
    let heard = room.hear(1.0);
    assert!(near(heard[12_000], 0.25) && near(heard[30_000], 0.5));
    assert_eq!(room.gaps(), 0);
    assert_eq!(room.desk.work(), Some(std::time::Duration::from_millis(50)));
}

#[test]
fn music_goes_on_where_it_was() {
    let mut room = Room::new();
    let mut count = music("count");
    count.from = 0.25;
    room.desk.order(Order::Music(Some(count), Change::Cut));
    let heard = room.hear(0.5);
    assert!(near(heard[4800], 0.35), "{}", heard[4800]);
    assert!((playhead(&room.place).unwrap().seconds - 0.75).abs() < 1e-4);
    // Other speakers with another rate; what was a sound is gone.
    room.desk.order(Order::Volume(Some(Channel::Music), 0.5));
    room.desk.order(Order::Play(sound("flat")));
    room.mixer = room.desk.connect(24_000, Arc::clone(&room.numbers));
    let heard = room.hear(0.1);
    assert!(near(heard[2400], (0.75 + 0.1) / 2.0), "{}", heard[2400]);
    let head = playhead(&room.place).unwrap();
    assert!((head.seconds - 0.95).abs() < 1e-3, "{head:?}");
    // Around the end, and still right.
    room.hear(0.05);
    let head = playhead(&room.place).unwrap();
    assert!((head.seconds - 0.05).abs() < 2e-3, "{head:?}");
}

#[test]
fn music_without_a_loop_ends() {
    let mut room = Room::new();
    let mut once = music("short");
    once.looped = false;
    room.desk.order(Order::Music(Some(once), Change::Cut));
    let heard = room.hear(0.1);
    assert!(near(heard[999], 0.5));
    assert_eq!(heard[1000..], [0.0; 3800]);
    assert!(room.desk.work().is_none());
    assert!(playhead(&room.place).unwrap().over);
    // An end is no gap, and neither is a file with nothing in it.
    room.desk
        .order(Order::Music(Some(music("none")), Change::Cut));
    assert_eq!(loud(&room.hear(0.1)), 0.0);
    assert_eq!(room.gaps(), 0);
    // A file that cannot be read ends the old music as well.
    room.desk
        .order(Order::Music(Some(music("low")), Change::Cut));
    room.desk
        .order(Order::Music(Some(music("what?")), Change::Cut));
    room.hear(0.1);
    assert_eq!(loud(&room.hear(0.1)), 0.0);
}

#[test]
fn a_loop_can_be_switched_and_needs_some_sound() {
    let mut room = Room::new();
    let sounds = |looped| Order::MusicSound {
        gain: 1.0,
        filter: Filter::None,
        looped,
    };
    room.desk
        .order(Order::Music(Some(music("count")), Change::Cut));
    room.hear(0.1);
    room.desk.order(sounds(false));
    let heard = room.hear(1.5);
    assert!(heard[43_100] > 0.9 && heard[43_300..].iter().all(|one| *one == 0.0));
    // A handful of frames would be opened thousands of times.
    room.desk
        .order(Order::Music(Some(music("tiny")), Change::Cut));
    let heard = room.hear(0.1);
    assert!(near(heard[99], 0.5) && heard[100..].iter().all(|one| *one == 0.0));
    assert!(playhead(&room.place).unwrap().over);
}

#[test]
fn a_change_in_the_middle_of_a_change_does_not_click() {
    for change in [Change::Cut, Change::Fade(1.0), Change::Cross(1.0)] {
        for first in [Change::Fade(1.0), Change::Cross(1.0)] {
            let mut room = Room::new();
            room.desk.order(Order::Music(Some(music("flat")), first));
            let mut heard = room.hear(0.13);
            room.desk.order(Order::Music(None, change));
            heard.extend(room.hear(0.05));
            room.desk.order(Order::Stop(Channel::Music, 0.5));
            heard.extend(room.hear(1.0));
            // The beginning of the root of a fade is steep, but no click.
            assert!(
                step(&heard[480..]) < 0.01,
                "{first:?} {change:?} {}",
                step(&heard[480..])
            );
            assert_eq!(*heard.last().unwrap(), 0.0);
        }
    }
}

#[test]
fn sounds_wait_and_take_the_place_of_others() {
    let mut room = Room::new();
    let late = |delay, slot| Sound {
        delay,
        slot,
        ..sound("short")
    };
    room.desk.order(Order::Play(late(0.05, None)));
    let heard = room.hear(0.1);
    assert_eq!(heard[..2400], [0.0; 2400]);
    assert!(near(heard[2400], 0.5) && near(heard[3399], 0.5) && heard[3400] == 0.0);
    // What waits can be called off; what is heard stays.
    room.desk.order(Order::Play(late(0.05, None)));
    room.desk.order(Order::Play(late(0.0, None)));
    room.hear(0.01);
    room.desk.order(Order::DropWaiting);
    let heard = room.hear(0.1);
    assert!(near(heard[0], 0.5) && loud(&heard[1000..]) == 0.0);
    // One at a time in a slot, any number without.
    let slot = |asset, slot| {
        Order::Play(Sound {
            slot,
            gain: 0.5,
            ..sound(asset)
        })
    };
    room.desk.order(slot("flat", Some(1)));
    room.desk.order(slot("flat", Some(1)));
    room.desk.order(slot("flat", None));
    room.hear(0.05);
    assert!(near(room.hear(0.05)[100], 0.5));
    room.desk.order(Order::Stop(Channel::Sound, 0.1));
    let heard = room.hear(0.2);
    assert!(near(heard[2400], 0.25), "{}", heard[2400]);
    assert_eq!(heard[4900..], [0.0; 4700]);
    assert_eq!(room.gaps(), 0);
}

#[test]
fn a_pitch_makes_it_faster() {
    let mut room = Room::new();
    room.desk.order(Order::Play(Sound {
        pitch: 2.0,
        ..sound("low")
    }));
    let heard = room.hear(1.5);
    let turns = heard[..48_000]
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0);
    assert!((398..=400).contains(&turns.count()));
    assert_eq!(loud(&heard[48_100..]), 0.0);
    for pitch in [f32::NAN, 0.0, -1.0, f32::INFINITY] {
        room.desk.order(Order::Play(Sound {
            pitch,
            ..sound("short")
        }));
    }
    assert!(room.hear(0.5).iter().all(|one| one.is_finite()));
}

#[test]
fn channels_have_volumes_and_speech_goes_first() {
    let mut room = Room::new();
    room.desk
        .order(Order::Music(Some(music("flat")), Change::Cut));
    room.hear(0.1);
    room.desk.order(Order::Volume(Some(Channel::Music), 0.5));
    let heard = room.hear(0.1);
    assert!(near(heard[4000], 0.25) && step(&heard) < 0.001);
    room.desk.order(Order::Volume(None, 0.5));
    room.desk.order(Order::Volume(Some(Channel::Voice), 0.0));
    room.hear(0.1);
    assert!(near(room.hear(0.05)[0], 0.125));
    // The music makes room for a voice, and comes back.
    let voice = Sound {
        channel: Channel::Voice,
        speaks: true,
        gain: 0.0,
        ..sound("count")
    };
    room.desk.order(Order::Play(voice.clone()));
    let heard = room.hear(0.9);
    assert!(near(heard[20_000], 0.0625) && step(&heard) < 0.001);
    room.hear(0.8);
    assert!(near(room.hear(0.05)[0], 0.125));
    // Letters that tick are no speech.
    room.desk.order(Order::Play(Sound {
        speaks: false,
        ..voice
    }));
    assert!(near(room.hear(0.5)[20_000], 0.125));
    room.desk.order(Order::MusicSound {
        gain: 0.5,
        filter: Filter::None,
        looped: true,
    });
    room.hear(0.1);
    assert!(near(room.hear(0.05)[0], 0.0625));
}

#[test]
fn filters_change_the_music_softly() {
    let filtered = |asset: &str, filter| {
        let mut room = Room::new();
        let mut music = music(asset);
        music.filter = filter;
        room.desk.order(Order::Music(Some(music), Change::Cut));
        loud(&room.hear(1.5)[24_000..]) / (0.4 / 2.0_f32.sqrt())
    };
    assert!(near(filtered("low", Filter::None), 1.0));
    assert!(filtered("shrill", Filter::Underwater) < 0.03);
    assert!(filtered("low", Filter::Underwater) > 0.8);
    assert!(filtered("shrill", Filter::Telephone) < 0.3);
    assert!(filtered("low", Filter::Telephone) < 0.6);
    // The echo comes back after an eighth of a second.
    let mut room = Room::new();
    let mut music = music("flat");
    (music.filter, music.gain) = (Filter::Cave, 0.5);
    room.desk.order(Order::Music(Some(music), Change::Cut));
    let heard = room.hear(0.3);
    assert!(near(heard[5000], 0.25) && near(heard[7000], 0.25 * 1.28));
    // The music began with a step, and that comes back some more times.
    room.hear(1.0);
    let mut worst = 0.0_f32;
    for filter in [
        Filter::Telephone,
        Filter::None,
        Filter::Cave,
        Filter::Underwater,
    ] {
        room.desk.order(Order::MusicSound {
            gain: 0.5,
            filter,
            looped: true,
        });
        // The next one comes in the middle of the change.
        worst = worst.max(step(&room.hear(0.02)));
        room.desk.order(Order::MusicSound {
            gain: 0.5,
            filter: Filter::None,
            looped: true,
        });
        worst = worst.max(step(&room.hear(0.2)));
    }
    assert!(worst < 0.01, "{worst}");
    // A filter still works after there was none for a while.
    room.hear(0.5);
    room.desk.order(Order::MusicSound {
        gain: 0.5,
        filter: Filter::Telephone,
        looped: true,
    });
    room.hear(0.5);
    let last = *room.hear(0.05).last().unwrap();
    assert!(last.abs() < 0.01, "{last}");
    room.desk.order(Order::MusicSound {
        gain: 0.5,
        filter: Filter::None,
        looped: true,
    });
    room.hear(0.2);
    assert!(near(*room.hear(0.05).last().unwrap(), 0.25));
}

#[test]
fn the_music_gives_way_as_much_as_the_author_wants() {
    let mut room = Room::new();
    let duck = |to, down, up| Order::Duck(Duck { to, down, up });
    room.desk.order(duck(0.2, 0.05, 0.1));
    room.desk
        .order(Order::Music(Some(music("flat")), Change::Cut));
    let voice = |gain| Sound {
        channel: Channel::Voice,
        speaks: true,
        gain,
        ..sound("count")
    };
    room.desk.order(Order::Play(voice(0.0)));
    let heard = room.hear(0.5);
    assert!(near(heard[2400], 0.1) && step(&heard) < 0.001);
    // While somebody speaks as well, and with other speakers.
    room.desk.order(duck(0.6, f32::NAN, 0.1));
    room.hear(0.1);
    assert!(near(room.hear(0.05)[0], 0.3));
    room.hear(0.6);
    assert!(near(room.hear(0.05)[0], 0.5));
    room.mixer = room.desk.connect(RATE, Arc::clone(&room.numbers));
    room.desk.order(Order::Play(voice(0.0)));
    room.hear(0.3);
    assert!(near(room.hear(0.05)[0], 0.3));
}

#[test]
fn it_is_known_how_loud_it_is() {
    let mut room = Room::new();
    room.hear(0.1);
    assert_eq!(room.numbers.levels(), Default::default());
    room.desk
        .order(Order::Music(Some(music("low")), Change::Cut));
    room.desk.order(Order::Play(sound("flat")));
    room.desk.order(Order::Volume(Some(Channel::Sound), 0.5));
    room.hear(0.1);
    room.numbers.levels();
    room.hear(0.5);
    let levels = room.numbers.levels();
    let [music, sound, voice, ..] = levels.channels;
    // A tone, with the loudness that its size has.
    assert!(near(music.peak[0], 0.4) && near(music.mean[1], 0.4 / 2.0_f32.sqrt()));
    assert!(near(sound.peak[0], 0.25) && near(sound.peak[1], 0.125));
    assert!(near(sound.mean[0], 0.25) && near(sound.mean[1], 0.125));
    assert_eq!(voice, Default::default());
    assert!(near(levels.all.peak[0], 0.65));
    // Whoever looked has seen it.
    assert_eq!(room.numbers.levels(), Default::default());
    // Too much is seen, although nobody hears it.
    for _ in 0..4 {
        room.desk.order(Order::Play(self::sound("loud")));
    }
    room.desk.order(Order::Volume(None, 1.0));
    room.hear(0.2);
    assert!(room.numbers.levels().all.peak[0] > 1.5);
}

#[test]
fn a_file_is_seen_from_its_beginning_to_its_end() {
    let found = |name, parts| wave(open(name).unwrap(), parts).unwrap();
    let count = found("count", 10);
    assert!((count.seconds - 1.0).abs() < 0.001 && near(count.peak, 1.0));
    assert!(near(count.mean, 1.0 / 3.0_f32.sqrt()));
    assert_eq!(count.parts.len(), 10);
    for (at, part) in count.parts.iter().enumerate() {
        assert!((part - (at + 1) as f32 / 10.0).abs() < 0.01, "{at}: {part}");
    }
    // Less than one part, nothing at all, and more parts than anybody can see.
    assert_eq!(found("tiny", 10).parts.len(), 1);
    let none = found("none", 10);
    assert_eq!((none.seconds, none.peak, none.parts.len()), (0.0, 0.0, 0));
    assert_eq!(found("count", 0).parts.len(), 1);
    // So long that parts were put together on the way.
    let long = wav((0..3_000_000).map(|at| [at as f32 / 3_000_000.0, 0.0]));
    let long = wave(Box::new(long), 100).unwrap();
    assert!((long.seconds - 62.5).abs() < 0.001 && long.parts.len() == 100);
    assert!((long.parts[49] - 0.5).abs() < 0.01);
    assert!(wave(Box::new(b"no sound".to_vec()), 10).is_err());
}

#[test]
fn nothing_is_louder_than_the_speakers() {
    let mut room = Room::new();
    for _ in 0..100 {
        room.desk.order(Order::Play(sound("loud")));
    }
    let heard = room.hear(0.5);
    assert!(heard.iter().all(|one| one.abs() <= 1.0));
    assert!(heard.iter().any(|one| one.abs() > 0.99));
    // One channel gets both sides, six get silence in the rest.
    let mut room = Room::new();
    room.desk.order(Order::Play(sound("flat")));
    let mut out = [f32::NAN; 1000];
    room.mixer.render(&mut out, 1);
    assert!(near(out[999], 0.375));
    let mut out = [f32::NAN; 600];
    room.mixer.render(&mut out, 6);
    assert!(near(out[594], 0.5) && near(out[595], 0.25) && out[596..] == [0.0; 4]);
}

#[test]
fn whatever_is_ordered_it_never_clicks_or_breaks() {
    // Always the same numbers, so that a failure comes again.
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut random = |below: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % below
    };
    let mut room = Room::new();
    let mut last = 0.0;
    for turn in 0..600 {
        let asset = ["low", "high", "what?", "none"][random(4) as usize];
        let seconds = [0.0, 0.01, 0.3, f32::NAN][random(4) as usize];
        let filters = [
            Filter::None,
            Filter::Cave,
            Filter::Telephone,
            Filter::Underwater,
        ];
        let filter = filters[random(4) as usize];
        let gain = [0.0, 0.2, 0.3, 7.0][random(3) as usize];
        let change = [Change::Cut, Change::Fade(seconds), Change::Cross(seconds)];
        let order = match random(8) {
            0 => {
                let music = Music {
                    from: [0.0, 0.7, 99.0][random(3) as usize],
                    looped: random(2) == 0,
                    gain,
                    filter,
                    ..music(asset)
                };
                let music = (random(4) > 0).then_some(music);
                Order::Music(music, change[random(3) as usize])
            }
            1 => Order::MusicSound {
                gain,
                filter,
                looped: turn % 3 > 0,
            },
            2 => Order::Stop(Channel::ALL[random(5) as usize], seconds),
            3 => Order::DropWaiting,
            4 => Order::Volume(None, gain),
            5 => Order::Volume(Some(Channel::ALL[random(5) as usize]), gain),
            _ => Order::Play(Sound {
                channel: Channel::ALL[random(5) as usize],
                pitch: 1.0,
                delay: seconds,
                from: 0.0,
                slot: (random(2) == 0).then_some(random(3) as u32),
                gain: gain / 4.0,
                speaks: random(2) == 0,
                ..sound(asset)
            }),
        };
        let told = format!("{turn}: {order:?}");
        room.desk.order(order);
        let mut heard = vec![last];
        heard.extend(room.hear(0.03));
        last = heard[heard.len() - 1];
        assert!(
            heard.iter().all(|one| one.is_finite() && one.abs() <= 1.0),
            "{told}"
        );
        assert!(step(&heard) < 0.06, "{told}: {}", step(&heard));
    }
    assert_eq!(room.gaps(), 0);
}

#[test]
fn a_speech_counts_until_it_is_over() {
    let mut room = Room::new();
    let say = |room: &mut Room, asset: &str| {
        // As `Audio` does it.
        room.speeches.fetch_add(1, Ordering::Relaxed);
        room.desk.order(Order::Play(Sound {
            channel: Channel::Voice,
            speaks: true,
            ..sound(asset)
        }));
    };
    let left = |room: &Room| room.speeches.load(Ordering::Relaxed);
    say(&mut room, "count");
    room.hear(0.9);
    assert_eq!(left(&room), 1);
    room.hear(0.3);
    assert_eq!(left(&room), 0);
    // One that is cut off is over, too, and one that cannot be read never began.
    say(&mut room, "count");
    room.hear(0.1);
    room.desk.order(Order::Stop(Channel::Voice, 0.05));
    room.hear(0.2);
    assert_eq!(left(&room), 0);
    say(&mut room, "missing");
    assert_eq!(left(&room), 0);
    // Too many at once, and speakers that go away.
    for _ in 0..VOICES + 3 {
        say(&mut room, "count");
    }
    assert_eq!(left(&room), VOICES);
    room.desk.disconnect();
    assert_eq!(left(&room), 0);
    say(&mut room, "count");
    assert_eq!(left(&room), 0);
}

fn bed(asset: &str, gain: f32) -> Bed {
    Bed {
        asset: asset.to_owned(),
        gain,
        filter: Filter::None,
    }
}

fn lay(name: &str, bed: Option<Bed>, seconds: f32) -> Order {
    Order::Bed(name.to_owned(), bed, seconds)
}

#[test]
fn beds_go_around_beside_the_music_and_each_other() {
    let mut room = Room::new();
    room.desk.order(lay("rain", Some(bed("short", 0.2)), 0.0));
    room.desk.order(lay("wind", Some(bed("flat", 0.4)), 0.0));
    let heard = room.hear(5.0);
    // Files of 0.02 and 2 seconds, without any gap: 0.5 * (0.2 + 0.4).
    assert!(heard[480..].iter().all(|one| near(*one, 0.3)), "{heard:?}");
    // Another one of the same name takes its place, and the sum of both is never quieter.
    room.desk.order(lay("rain", Some(bed("flat", 0.6)), 1.0));
    let change = room.hear(1.5);
    assert!(change.iter().all(|one| *one > 0.29 && *one < 0.62));
    assert!(near(change[change.len() - 1], 0.5));
    // Louder, without beginning again.
    room.desk
        .order(Order::BedSound("rain".to_owned(), bed("flat", 0.2)));
    assert!(near(*room.hear(0.5).last().unwrap(), 0.3));
    // One of them ends.
    room.desk.order(lay("wind", None, 0.2));
    assert!(near(*room.hear(0.5).last().unwrap(), 0.1));
    assert_eq!(room.gaps(), 0);
    // The end of the music is not theirs.
    room.desk.order(Order::Music(None, Change::Cut));
    assert!(near(*room.hear(0.5).last().unwrap(), 0.1));
    room.desk.order(Order::Stop(Channel::Ambience, 0.1));
    assert!(near(*room.hear(0.5).last().unwrap(), 0.0));
}

#[test]
fn beds_go_on_with_other_speakers() {
    let mut room = Room::new();
    room.desk.disconnect();
    // Ordered while there are none.
    room.desk.order(lay("", Some(bed("flat", 1.0)), 1.0));
    room.desk.order(lay("bad", Some(bed("missing", 1.0)), 1.0));
    room.mixer = room.desk.connect(RATE, Arc::clone(&room.numbers));
    assert!(near(*room.hear(0.5).last().unwrap(), 0.5));
    // It plays below the music and does not move its place.
    room.desk
        .order(Order::Music(Some(music("none")), Change::Cut));
    assert!(near(*room.hear(0.5).last().unwrap(), 0.5));
    room.mixer = room.desk.connect(RATE, Arc::clone(&room.numbers));
    assert!(near(*room.hear(0.5).last().unwrap(), 0.5));
    let head = playhead(&room.place).unwrap();
    assert_eq!((head.asset.as_str(), head.over), ("none", true));
}

/// An hour of sound that nobody ever wrote down: 660 MB as a file.
struct Hour(Arc<AtomicU64>);

const HOUR: u64 = 3600 * RATE as u64 * 4;

impl RandomRead for Hour {
    fn len(&self) -> u64 {
        44 + HOUR
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<()> {
        self.0.fetch_add(buf.len() as u64, Ordering::Relaxed);
        let mut head = wav(std::iter::empty());
        head[40..44].copy_from_slice(&(HOUR as u32).to_le_bytes());
        head[4..8].copy_from_slice(&(36 + HOUR as u32).to_le_bytes());
        for (at, out) in (offset..).zip(buf) {
            // Every sample tells its minute.
            let sample = (at.saturating_sub(44) / 4 / u64::from(RATE) / 60) as i16 * 256;
            *out = match head.get(at as usize) {
                Some(byte) => *byte,
                None => sample.to_le_bytes()[(at % 2) as usize],
            };
        }
        Ok(())
    }
}

#[test]
fn an_hour_of_music_is_not_kept_in_memory() {
    let read = Arc::<AtomicU64>::default();
    let count = Arc::clone(&read);
    let mut room = Room::new();
    room.desk = Desk::new(
        Box::new(move |_| Ok(Box::new(Hour(Arc::clone(&count))))),
        Arc::clone(&room.place),
        Arc::clone(&room.speeches),
    );
    room.mixer = room.desk.connect(RATE, Arc::clone(&room.numbers));
    let long = Music {
        from: 50.5 * 60.0,
        ..music("hour")
    };
    room.desk.order(Order::Music(Some(long), Change::Cut));
    let heard = *room.hear(3.0).last().unwrap();
    assert!(near(heard, 50.0 * 256.0 / 32_768.0), "{heard}");
    let read = read.load(Ordering::Relaxed);
    assert!(read < 4 << 20, "{read} bytes were read");
}

#[test]
fn whoever_plugs_speakers_in_again_hears_them_soon() {
    static PLUGGED: AtomicBool = AtomicBool::new(true);
    let (lost, _inbox) = channel();
    let desk = Desk::new(Box::new(open), Shared::default(), Speeches::default());
    let report = Arc::<Report>::default();
    let silent = || report.silent.load(Ordering::Relaxed);
    let mut service =
        Service::new(
            desk,
            lost,
            Arc::clone(&report),
            |desk, report, lost| match PLUGGED.load(Ordering::Relaxed) {
                true => pretend(desk, report, lost),
                false => Err("there are no speakers".to_owned()),
            },
        );
    service.turn();
    assert!(!silent() && report.speakers().is_some());

    // Pulled out, and other ones are there at once.
    service.take(Message::Lost(1));
    assert!(report.speakers().is_none());
    service.turn();
    assert!(!silent() && report.speakers().is_some());

    PLUGGED.store(false, Ordering::Relaxed);
    // Those from before were lost already.
    service.take(Message::Lost(1));
    assert!(report.speakers().is_some());
    service.take(Message::Lost(2));
    let Then::After(wait) = service.turn() else {
        panic!("nobody would look for them again");
    };
    assert!(silent() && wait <= Duration::from_secs(1), "{wait:?}");
    PLUGGED.store(true, Ordering::Relaxed);
    std::thread::sleep(wait);
    service.turn();
    assert!(!silent() && report.speakers().is_some());
}

/// Videos have their sound in the same file. It begins where the picture is.
#[test]
fn the_sound_of_a_video_is_heard_from_any_time_on() {
    let film = |from| {
        Order::Play(Sound {
            from,
            slot: Some(7),
            ..sound("film")
        })
    };
    let mut room = Room::new();
    room.desk.order(film(0.0));
    let whole = room.hear(1.5);
    let last = |heard: &[f32]| heard.iter().rposition(|one| one.abs() > 0.01).unwrap();
    let long = last(&whole) as f32 / RATE as f32;
    assert!((0.98..1.05).contains(&long), "{long}");
    room.desk.order(film(0.6));
    let rest = room.hear(1.0);
    let long = last(&rest) as f32 / RATE as f32;
    assert!((0.38..0.45).contains(&long), "{long}");
    let at = |seconds: f32| (seconds * RATE as f32) as usize;
    // Such files tell the time in thousandths.
    let apart = |shift: usize| {
        let pairs = whole[at(0.649) + shift..at(0.9)]
            .iter()
            .zip(&rest[at(0.05)..]);
        let apart = pairs.map(|(one, other)| (one - other).abs());
        apart.fold(0.0, f32::max)
    };
    let apart = (0..at(0.002)).map(apart).fold(1.0, f32::min);
    assert!(apart < 0.02, "it is another place: {apart}");
    // Only its own slot falls silent.
    room.desk.order(film(0.0));
    room.desk.order(Order::Hush(Channel::Voice, 7));
    assert!(loud(&room.hear(0.2)) > 0.02);
    room.desk.order(Order::Hush(Channel::Sound, 7));
    room.hear(0.05);
    assert_eq!(loud(&room.hear(0.2)), 0.0);
}
