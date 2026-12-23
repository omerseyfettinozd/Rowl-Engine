//! Brings sound from the rate of its file to that of the speakers.

use std::f64::consts::PI;

/// Frames of the file on each side of a new one that count, when the rate does not go down.
const REACH: usize = 16;
/// Steps between two frames of the file that the table knows; between them it is a straight line.
const STEPS: usize = 256;
/// How sharp the filter is at its end.
const BETA: f64 = 9.0;

/// Turns stereo sound of one rate into another with a windowed sinc.
pub(crate) struct Resampler {
    /// Frames in a second of the file, and of what comes out.
    rates: [u64; 2],
    /// The filter from its middle to its end, `STEPS` values for each frame of the file.
    filter: Vec<f32>,
    reach: usize,
    /// What is still needed of the file, left and right by turns.
    kept: Vec<f32>,
    /// Where the next new frame is in `kept`: whole frames, and parts of which `rates[1]` make one.
    /// Nothing is ever rounded, so that it stays exact however long the music is.
    at: (usize, u64),
}

/// The modified Bessel function of order 0.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..40 {
        term *= (x / (2.0 * f64::from(k))).powi(2);
        sum += term;
    }
    sum
}

impl Resampler {
    /// `None` when there is nothing to do.
    pub(crate) fn new(from: u32, to: u32) -> Option<Self> {
        if from == to || from == 0 || to == 0 {
            return None;
        }
        let step = f64::from(from) / f64::from(to);
        // Going down, what the lower rate cannot hold has to be left out.
        let cut = (1.0 / step).min(1.0) * 0.95;
        let reach = (REACH as f64 * step.max(1.0)).ceil() as usize;
        let filter = (0..=reach * STEPS + 1).map(|index| {
            let x = index as f64 / STEPS as f64;
            let part = (x / reach as f64).min(1.0);
            let window = bessel(BETA * (1.0 - part * part).sqrt()) / bessel(BETA);
            let wave = PI * x * cut;
            let sinc = if index == 0 { 1.0 } else { wave.sin() / wave };
            (sinc * cut * window) as f32
        });
        Some(Self {
            rates: [from, to].map(u64::from),
            filter: filter.collect(),
            reach,
            // Silence before the beginning.
            kept: vec![0.0; reach * 2],
            at: (reach, 0),
        })
    }

    /// Forgets the sound so far.
    pub(crate) fn reset(&mut self) {
        self.kept.clear();
        self.kept.resize(self.reach * 2, 0.0);
        self.at = (self.reach, 0);
    }

    /// Takes sound of the file and adds what comes of it.
    pub(crate) fn push(&mut self, sound: &[f32], out: &mut Vec<f32>) {
        self.kept.extend_from_slice(sound);
        let frames = self.kept.len() / 2;
        let [from, to] = self.rates;
        while self.at.0 + self.reach < frames {
            let first = self.at.0 + 1 - self.reach;
            let last = self.at.0 + self.reach;
            let at = (self.reach - 1) as f64 + self.at.1 as f64 / to as f64;
            let (mut left, mut right) = (0.0, 0.0);
            for (index, frame) in self.kept[first * 2..=last * 2 + 1]
                .as_chunks::<2>()
                .0
                .iter()
                .enumerate()
            {
                let far = (index as f64 - at).abs() * STEPS as f64;
                let part = far.fract() as f32;
                let (near, next) = (self.filter[far as usize], self.filter[far as usize + 1]);
                let weight = near + (next - near) * part;
                left += frame[0] * weight;
                right += frame[1] * weight;
            }
            out.extend([left, right]);
            let parts = self.at.1 + from;
            self.at = (self.at.0 + (parts / to) as usize, parts % to);
        }
        let done = (self.at.0 - self.reach).min(frames);
        self.kept.drain(..done * 2);
        self.at.0 -= done;
    }

    /// The end of the sound, as if silence came after it.
    pub(crate) fn finish(&mut self, out: &mut Vec<f32>) {
        self.push(&vec![0.0; self.reach * 2], out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, hertz: f64, seconds: f64) -> Vec<f32> {
        let frames = (f64::from(rate) * seconds) as usize;
        let wave = |at: usize| (2.0 * PI * hertz * at as f64 / f64::from(rate)).sin() as f32;
        (0..frames).flat_map(|at| [wave(at), 0.5]).collect()
    }

    fn through(from: u32, to: u32, sound: &[f32], piece: usize) -> Vec<f32> {
        let mut resampler = Resampler::new(from, to).unwrap();
        let mut out = Vec::new();
        for piece in sound.chunks(piece * 2) {
            resampler.push(piece, &mut out);
        }
        resampler.finish(&mut out);
        out
    }

    #[test]
    fn a_tone_stays_the_same_tone() {
        for (from, to) in [
            (44_100, 48_000),
            (48_000, 44_100),
            (22_050, 48_000),
            (96_000, 48_000),
        ] {
            let out = through(from, to, &tone(from, 1000.0, 0.5), 1000);
            let expected = tone(to, 1000.0, 0.5);
            assert!(out.len().abs_diff(expected.len()) <= 4, "{from} {to}");
            // Away from both ends, where silence is mixed in.
            let far = out
                .iter()
                .zip(&expected)
                .skip(400)
                .take(expected.len() - 1000);
            let most = far.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(most < 0.002, "{from} {to}: {most}");
        }
    }

    #[test]
    fn what_the_lower_rate_cannot_hold_is_gone() {
        let out = through(48_000, 22_050, &tone(48_000, 15_000.0, 0.2), 500);
        let left = out
            .chunks(2)
            .skip(100)
            .take(4000)
            .map(|frame| frame[0].abs());
        assert!(left.fold(0.0, f32::max) < 0.01);
    }

    #[test]
    fn pieces_of_any_length_give_the_same() {
        let sound = tone(44_100, 440.0, 0.05);
        let whole = through(44_100, 48_000, &sound, 1 << 20);
        for piece in [1, 77] {
            let pieces = through(44_100, 48_000, &sound, piece);
            assert!(pieces == whole);
        }
        assert!(Resampler::new(48_000, 48_000).is_none());
    }
}
