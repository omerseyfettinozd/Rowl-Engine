use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;

use rowl_platform::RandomRead;
use symphonia::core::codecs::audio::{
    AudioDecoder, AudioDecoderOptions, well_known::CODEC_ID_OPUS,
};
use symphonia::core::errors::Error;
use symphonia::core::formats::{
    FormatOptions, FormatReader, SeekMode, SeekTo, TrackType, probe::Hint,
};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, TimeBase};

use crate::opus::{self, Opus};
use crate::resample::Resampler;

/// So many broken packets in a row are the end of a file.
const BROKEN: usize = 100;
/// Opus needs this much sound before a place until it sounds right there, in seconds.
const OPUS_ROLL: f64 = 0.08;

enum Codec {
    Opus(Opus),
    Other(Box<dyn AudioDecoder>),
}

/// The file of a sound. It stays packed, in memory or where it is.
#[derive(Clone)]
pub(crate) struct File(pub(crate) Arc<dyn RandomRead>);

/// Reads a file from a place on.
struct Reader {
    file: File,
    at: u64,
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.file.0.len().saturating_sub(self.at);
        let count = usize::try_from(left).map_or(buf.len(), |left| left.min(buf.len()));
        self.file.0.read_at(self.at, &mut buf[..count])?;
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.file.0.len().checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

impl MediaSource for Reader {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.file.0.len())
    }
}

/// A file at its beginning.
struct Opened {
    format: Box<dyn FormatReader>,
    track: u32,
    base: Option<TimeBase>,
    codec: Codec,
    /// Frames in a second.
    rate: u32,
    /// Frames before the sound that the decoder needs to begin with.
    before: usize,
    /// How many of them the times in the file count.
    counted: usize,
}

/// Unpacks a sound bit by bit, as stereo at the rate of the speakers.
pub(crate) struct Decoder {
    file: File,
    now: Opened,
    resampler: Option<Resampler>,
    /// Frames of the file still to be left out.
    skip: usize,
    /// The time to go on from after a jump, until the first sound tells where it landed.
    wanted: Option<f64>,
    /// One packet as it comes, and as stereo.
    raw: Vec<f32>,
    stereo: Vec<f32>,
}

impl Opened {
    fn new(file: &File) -> Result<Self, String> {
        let file = file.clone();
        let source = MediaSourceStream::new(Box::new(Reader { file, at: 0 }), Default::default());
        let (format, metadata) = (FormatOptions::default(), MetadataOptions::default());
        let format = symphonia::default::get_probe().probe(&Hint::new(), source, format, metadata);
        let format = format.map_err(|error| error.to_string())?;
        let track = format.default_track(TrackType::Audio);
        let track = track.ok_or("it holds no sound")?;
        let sound = track.codec_params.as_ref().and_then(|codec| codec.audio());
        let sound = sound.ok_or("it holds no sound")?;
        let channels = sound.channels.as_ref();
        let (codec, rate, before, counted) = if sound.codec == CODEC_ID_OPUS {
            if channels.is_some_and(|channels| channels.count() > 2) {
                return Err("Opus with more than two channels cannot be played".to_owned());
            }
            let opus = Opus::new().ok_or("there is no memory for it")?;
            // Symphonia leaves these to whoever decodes.
            let told = track.delay.map(|delay| delay as usize);
            // In a video only the head of the sound tells, and its first times are below zero.
            let head = sound.extra_data.as_deref();
            let head = head.filter(|head| head.starts_with(b"OpusHead"));
            let head = head.and_then(|head| Some([*head.get(10)?, *head.get(11)?]));
            let before = told.or(head.map(|two| u16::from_le_bytes(two).into()));
            let before = before.unwrap_or(0);
            (Codec::Opus(opus), opus::RATE, before, told.unwrap_or(0))
        } else {
            let codecs = symphonia::default::get_codecs();
            let codec = codecs.make_audio_decoder(sound, &AudioDecoderOptions::default());
            let codec = codec.map_err(|error| error.to_string())?;
            let rate = sound.sample_rate;
            let rate = rate.filter(|rate| (4_000..=384_000).contains(rate));
            (
                Codec::Other(codec),
                rate.ok_or("its rate is not known")?,
                0,
                0,
            )
        };
        let (track, base) = (track.id, track.time_base);
        Ok(Self {
            format,
            track,
            base,
            codec,
            rate,
            before,
            counted,
        })
    }
}

/// Adds the frames of a packet with any number of channels as stereo.
fn to_stereo(raw: &[f32], channels: usize, out: &mut Vec<f32>) {
    match channels {
        0 => {}
        1 => out.extend(raw.iter().flat_map(|one| [*one, *one])),
        2 => out.extend_from_slice(raw),
        // Front left, front right, centre, and the last two behind.
        _ => out.extend(raw.chunks_exact(channels).flat_map(|frame| {
            let centre = frame[2] * 0.5;
            let behind = |side: usize| frame.get(side + channels - 2).filter(|_| channels > 3);
            let part = |side: usize| behind(side).map_or(0.0, |one| one * 0.5);
            [0, 1].map(|side| (frame[side] + centre + part(side)) * 0.6)
        })),
    }
}

impl Decoder {
    /// With a pitch of 2 the sound is twice as fast and an octave higher.
    pub(crate) fn open(file: File, pitch: f32, rate: u32) -> Result<Self, String> {
        let now = Opened::new(&file)?;
        let from = (f64::from(now.rate) * f64::from(pitch)).round() as u32;
        Ok(Self {
            file,
            resampler: Resampler::new(from, rate),
            skip: now.before,
            now,
            wanted: None,
            raw: Vec::new(),
            stereo: Vec::new(),
        })
    }

    /// Adds some more sound; `false` at the end.
    pub(crate) fn next(&mut self, out: &mut Vec<f32>) -> bool {
        let mut broken = 0;
        while broken < BROKEN {
            let packet = match self.now.format.next_packet() {
                Ok(Some(packet)) => packet,
                Err(Error::DecodeError(_)) => {
                    broken += 1;
                    continue;
                }
                Ok(None) | Err(_) => return false,
            };
            if packet.track_id != self.now.track {
                continue;
            }
            self.stereo.clear();
            match &mut self.now.codec {
                Codec::Opus(opus) => {
                    let Some(sound) = opus.decode(&packet.data) else {
                        broken += 1;
                        continue;
                    };
                    let frames = sound.len() / 2;
                    let from = (packet.trim_start.get() as usize).min(frames);
                    let to = frames - (packet.trim_end.get() as usize).min(frames - from);
                    self.stereo.extend_from_slice(&sound[from * 2..to * 2]);
                }
                Codec::Other(codec) => match codec.decode(&packet) {
                    Ok(sound) => {
                        let channels = sound.spec().channels().count();
                        sound.copy_to_vec_interleaved(&mut self.raw);
                        to_stereo(&self.raw, channels, &mut self.stereo);
                    }
                    Err(Error::DecodeError(_)) => {
                        broken += 1;
                        continue;
                    }
                    Err(_) => return false,
                },
            }
            if self.stereo.is_empty() {
                // It counts, so that a file of nothing but these comes to an end.
                broken += 1;
                continue;
            }
            if let (Some(wanted), Some(base)) = (self.wanted.take(), self.now.base) {
                let there = base.calc_time_saturating(packet.pts).as_secs_f64();
                self.skip = ((wanted - there).max(0.0) * f64::from(self.now.rate)).round() as usize;
            }
            let skip = self.skip.min(self.stereo.len() / 2);
            self.skip -= skip;
            let sound = &mut self.stereo[skip * 2..];
            // A broken packet may hold anything.
            for one in &mut *sound {
                *one = if one.is_finite() {
                    one.clamp(-2.0, 2.0)
                } else {
                    0.0
                };
            }
            if sound.is_empty() {
                continue;
            }
            match &mut self.resampler {
                Some(resampler) => resampler.push(sound, out),
                None => out.extend_from_slice(sound),
            }
            return true;
        }
        false
    }

    /// The last bit that is still on its way when there is no more.
    pub(crate) fn finish(&mut self, out: &mut Vec<f32>) {
        if let Some(resampler) = &mut self.resampler {
            resampler.finish(out);
        }
    }

    /// Begins again; what comes now follows what came before without a gap.
    pub(crate) fn again(&mut self) -> bool {
        let Ok(now) = Opened::new(&self.file) else {
            return false;
        };
        (self.skip, self.wanted, self.now) = (now.before, None, now);
        true
    }

    /// Goes on from a time; `false`, from its beginning, when it is not that long.
    pub(crate) fn jump(&mut self, seconds: f64) -> bool {
        if let Some(resampler) = &mut self.resampler {
            resampler.reset();
        }
        if seconds.is_nan() || seconds <= 0.0 {
            return self.again();
        }
        let now = &mut self.now;
        let seconds = seconds + now.counted as f64 / f64::from(now.rate);
        let early = match now.codec {
            Codec::Opus(_) => OPUS_ROLL,
            Codec::Other(_) => 0.0,
        };
        let time = Time::try_from_secs_f64((seconds - early).max(0.0));
        let found = time.is_some_and(|time| {
            let to = SeekTo::Time {
                time,
                track_id: Some(now.track),
            };
            now.base.is_some() && now.format.seek(SeekMode::Accurate, to).is_ok()
        });
        if !found {
            self.again();
            return false;
        }
        match &mut now.codec {
            Codec::Opus(opus) => opus.reset(),
            Codec::Other(codec) => codec.reset(),
        }
        self.wanted = Some(seconds);
        self.skip = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    /// One second with 1000 Hz on the left and 500 Hz on the right, half as loud.
    const TONES: [(&str, &[u8]); 5] = [
        ("opus", include_bytes!("../tests/sounds/tone.opus")),
        ("ogg", include_bytes!("../tests/sounds/tone.ogg")),
        ("flac", include_bytes!("../tests/sounds/tone.flac")),
        ("mp3", include_bytes!("../tests/sounds/tone.mp3")),
        ("wav", include_bytes!("../tests/sounds/tone.wav")),
    ];
    const RATE: u32 = 48_000;

    fn decoder(bytes: &[u8]) -> Decoder {
        Decoder::open(File(Arc::new(bytes.to_vec())), 1.0, RATE).unwrap()
    }

    fn rest(decoder: &mut Decoder) -> Vec<f32> {
        let mut out = Vec::new();
        while decoder.next(&mut out) {}
        decoder.finish(&mut out);
        out
    }

    /// The largest distance from the tones, from some time of the file on.
    fn distance(sound: &[f32], from: f32) -> f32 {
        let frames = sound.chunks(2).enumerate();
        let far = frames.map(|(at, frame)| {
            let time = from + at as f32 / RATE as f32;
            let left = 0.5 * (TAU * 1000.0 * time).sin();
            let right = 0.25 * (TAU * 500.0 * time).sin();
            (frame[0] - left).abs().max((frame[1] - right).abs())
        });
        far.fold(0.0, f32::max)
    }

    #[test]
    fn every_kind_of_file_gives_the_same_sound() {
        for (name, file) in TONES {
            let sound = rest(&mut decoder(file));
            let frames = sound.len() / 2;
            // Only mp3 cannot tell where it ends.
            let slack = if name == "mp3" { 3000 } else { 40 };
            assert!(frames.abs_diff(48_000) <= slack, "{name}: {frames}");
            let middle = distance(&sound[2 * 4800..2 * 43_200], 0.1);
            assert!(middle < 0.05, "{name}: {middle}");
        }
    }

    #[test]
    fn one_channel_is_heard_on_both_sides() {
        let sound = rest(&mut decoder(include_bytes!("../tests/sounds/mono.opus")));
        assert_eq!(sound.len(), 96_000);
        assert!(sound.chunks(2).all(|frame| frame[0] == frame[1]));
        let mut out = Vec::new();
        to_stereo(&[0.5, 0.25, 0.1, 1.0, 0.2, 0.0], 6, &mut out);
        assert!((out[0] - 0.39).abs() < 1e-6 && (out[1] - 0.18).abs() < 1e-6);
        out.clear();
        to_stereo(&[0.5, 0.25, 0.1], 3, &mut out);
        assert!((out[0] - 0.33).abs() < 1e-6 && (out[1] - 0.18).abs() < 1e-6);
    }

    #[test]
    fn a_jump_lands_exactly() {
        for (name, file) in TONES {
            if name == "mp3" {
                continue;
            }
            for seconds in [0.0, 0.05, 0.4567, 0.9] {
                let mut decoder = decoder(file);
                let mut some = Vec::new();
                assert!(decoder.next(&mut some));
                assert!(decoder.jump(f64::from(seconds)), "{name} {seconds}");
                let sound = rest(&mut decoder);
                let left = (48_000.0 * (1.0 - seconds)) as usize;
                let frames = sound.len() / 2;
                assert!(frames.abs_diff(left) <= 60, "{name} {seconds}: {frames}");
                let part = &sound[2 * 1000..2 * (left - 2000).min(20_000)];
                let far = distance(part, seconds + 1000.0 / 48_000.0);
                // Half a frame of the file at most.
                assert!(far < 0.08, "{name} {seconds}: {far}");
            }
        }
    }

    #[test]
    fn a_loop_has_no_seam() {
        for (name, file) in TONES {
            if name == "mp3" {
                continue;
            }
            let mut decoder = decoder(file);
            let mut sound = Vec::new();
            while decoder.next(&mut sound) {}
            assert!(decoder.again());
            while decoder.next(&mut sound) {}
            // A sine of 1000 Hz moves this much from one frame to the next, and not more.
            let most = 0.5 * TAU * 1000.0 / RATE as f32;
            let near = &sound[2 * 47_000..2 * 49_000];
            let step = near.windows(3).step_by(2).map(|w| (w[2] - w[0]).abs());
            let step = step.fold(0.0, f32::max);
            assert!(step < most * 1.4, "{name}: {step} {most}");
        }
    }

    #[test]
    fn broken_files_end_or_are_refused() {
        assert!(Decoder::open(File(Arc::new(Vec::new())), 1.0, RATE).is_err());
        assert!(Decoder::open(File(Arc::new(vec![7; 5000])), 1.0, RATE).is_err());
        for (name, file) in TONES {
            for cut in [file.len() / 3, file.len() / 2] {
                if let Ok(mut decoder) =
                    Decoder::open(File(Arc::new(file[..cut].to_vec())), 1.0, RATE)
                {
                    let sound = rest(&mut decoder);
                    assert!(sound.len() < 2 * 48_000, "{name}");
                }
            }
            let mut torn = file.to_vec();
            for at in (400..torn.len()).step_by(97) {
                torn[at] ^= 0x5a;
            }
            if let Ok(mut decoder) = Decoder::open(File(Arc::new(torn)), 1.0, RATE) {
                let sound = rest(&mut decoder);
                assert!(sound.iter().all(|one| one.abs() <= 4.0), "{name}");
                decoder.jump(0.5);
                rest(&mut decoder);
            }
        }
    }

    #[test]
    fn a_jump_behind_the_end_begins_anew() {
        for (name, file) in TONES {
            let mut decoder = decoder(file);
            if !decoder.jump(500.0) {
                assert!(rest(&mut decoder).len() > 80_000, "{name}");
            }
            decoder.jump(f64::NAN);
            assert!(rest(&mut decoder).len() > 80_000, "{name}");
        }
    }

    /// `ROWL_LONG=/path/to/an/hour.ogg cargo test -p rowl-audio hour_long -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a long file, and is there to be looked at"]
    fn hour_long_files_take_little_memory() {
        struct Disk(std::fs::File, u64);
        impl RandomRead for Disk {
            fn len(&self) -> u64 {
                self.1
            }
            fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
                let mut file = &self.0;
                file.seek(SeekFrom::Start(offset))?;
                file.read_exact(buf)
            }
        }
        let most = || {
            let status = std::fs::read_to_string("/proc/self/status").unwrap();
            let line = status
                .lines()
                .find(|line| line.starts_with("VmHWM"))
                .unwrap();
            line.trim_start_matches("VmHWM:").trim().to_owned()
        };
        for path in std::env::var("ROWL_LONG").unwrap().split(',') {
            let file = std::fs::File::open(path).unwrap();
            let size = file.metadata().unwrap().len();
            let (before, start) = (most(), std::time::Instant::now());
            let mut decoder = Decoder::open(File(Arc::new(Disk(file, size))), 1.0, RATE).unwrap();
            let opened = start.elapsed();
            assert!(decoder.jump(3000.0));
            let mut sound = Vec::new();
            decoder.next(&mut sound);
            let jumped = start.elapsed() - opened;
            let mut frames = sound.len() / 2;
            while {
                sound.clear();
                decoder.next(&mut sound)
            } {
                frames += sound.len() / 2;
            }
            let seconds = frames / RATE as usize;
            let whole = start.elapsed();
            println!(
                "{path}: {} MB, opened {opened:?}, jump {jumped:?}, {seconds} s in {whole:?}, \
                 memory {before} -> {}",
                size >> 20,
                most()
            );
        }
    }
}
