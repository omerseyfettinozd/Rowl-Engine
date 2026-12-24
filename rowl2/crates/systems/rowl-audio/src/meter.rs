//! How loud it is right now. The sound thread only adds; whoever looks takes it away.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::order::Channel;

/// The peak of a sample that is louder than this is not told any more.
const LOUDEST: f32 = 64.0;
/// The same for the mean, so that the sum has room.
const LOUDEST_MEAN: f32 = 4.0;
/// The sum of the squares is in the lower bits, as a whole number of such parts. The number of frames is
/// above it: whoever looks gets both of the same blocks.
const ONE: f32 = 65_536.0;
const SUM: u32 = 40;
/// If nobody looks for so many frames, the sum begins anew before it is full.
const FULL: u64 = 1 << 19;

/// How loud something was, on the left and on the right. 1 is the loudest that speakers can play.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    /// The highest sample.
    pub peak: [f32; 2],
    /// What an ear takes for the loudness: the root of the mean square.
    pub mean: [f32; 2],
}

/// How loud everything was since somebody looked the last time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    /// All channels together, before what is too loud is pressed together.
    pub all: Level,
    /// In the order of [`Channel::ALL`], with their volumes.
    pub channels: [Level; Channel::ALL.len()],
}

#[derive(Debug, Default)]
struct Side {
    peak: AtomicU32,
    /// See [`SUM`].
    sum: AtomicU64,
}

/// What is measured of a channel.
#[derive(Debug, Default)]
pub(crate) struct Meter {
    sides: [Side; 2],
}

impl Meter {
    /// Adds a block of stereo frames. Only one thread does that.
    pub(crate) fn add(&self, block: &[f32]) {
        let (mut peak, mut squares) = ([0.0_f32; 2], [0.0_f32; 2]);
        for frame in block.as_chunks::<2>().0 {
            for side in 0..2 {
                let size = frame[side].abs().min(LOUDEST);
                peak[side] = peak[side].max(size);
                let size = size.min(LOUDEST_MEAN);
                squares[side] += size * size;
            }
        }
        let frames = (block.len() as u64 / 2).min(FULL);
        for (side, (peak, squares)) in self.sides.iter().zip(peak.into_iter().zip(squares)) {
            // The bits of positive numbers are in the same order as the numbers.
            side.peak.fetch_max(peak.to_bits(), Ordering::Relaxed);
            let new = frames << SUM | (squares * ONE) as u64;
            if side.sum.load(Ordering::Relaxed) >> SUM >= FULL {
                side.sum.store(new, Ordering::Relaxed);
            } else {
                side.sum.fetch_add(new, Ordering::Relaxed);
            }
        }
    }

    /// What was measured since the last time.
    pub(crate) fn take(&self) -> Level {
        let sides = [0, 1].map(|side| {
            let Side { peak, sum } = &self.sides[side];
            let sum = sum.swap(0, Ordering::Relaxed);
            let frames = (sum >> SUM).max(1) as f32;
            let squares = (sum & ((1 << SUM) - 1)) as f32 / ONE;
            let peak = f32::from_bits(peak.swap(0, Ordering::Relaxed));
            // A block may come in between, and the mean is never above the peak.
            (peak, (squares / frames).sqrt().min(peak))
        });
        Level {
            peak: sides.map(|(peak, _)| peak),
            mean: sides.map(|(_, mean)| mean),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_right_however_long_nobody_looks() {
        let meter = Meter::default();
        let second = [0.5, 4.0].repeat(48_000);
        for _ in 0..60 {
            meter.add(&second);
        }
        let Level { peak, mean } = meter.take();
        assert_eq!(peak, [0.5, 4.0]);
        assert!(
            (mean[0] - 0.5).abs() < 0.001 && (mean[1] - 4.0).abs() < 0.01,
            "{mean:?}"
        );
        assert_eq!(meter.take(), Level::default());
    }

    #[test]
    fn what_is_broken_does_not_spoil_the_rest() {
        let meter = Meter::default();
        meter.add(&[f32::INFINITY, 0.25]);
        meter.add(&[0.0, 0.25]);
        let Level { peak, mean } = meter.take();
        assert_eq!((peak, mean[1]), ([LOUDEST, 0.25], 0.25));
        assert!(mean[0] > 2.0 && mean[0] <= LOUDEST_MEAN);
        // `min` takes the number of the two.
        meter.add(&[f32::NAN, 0.0]);
        assert!(meter.take().peak[0].is_finite());
    }
}
