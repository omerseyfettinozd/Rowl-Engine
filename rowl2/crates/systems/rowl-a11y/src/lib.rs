//! Finds pictures that flash so that they can harm: players with photosensitive epilepsy can get a
//! seizure from them.
//!
//! It measures what is really shown, so it does not matter what makes the light: an effect, a
//! script, an image that changes, or a scene after the other. The rule is that of the web, WCAG 2.2
//! success criterion 2.3.1, "three flashes or below threshold". A flash is light that gets brighter
//! by a tenth of the brightest there is and darker again, or the other way around, where the darker
//! of the two is not bright itself; or the same with a full red. More than three in a second are
//! too many, unless they cover less than a quarter of what the middle of the eye sees.
//!
//! This is a help for authors and no certificate: those come from laboratories with tools of their
//! own.
#![deny(unsafe_code)]

use std::sync::LazyLock;
use std::time::Duration;

/// The picture is looked at in so many places, across and down. Larger ones count as a whole when
/// only an edge in them moves, and then each picture that shakes a little is a danger.
const GRID: [usize; 2] = [192, 108];
/// What the middle of the eye sees is a third of the picture each way; the rule says 341 by 256 of
/// 1024 by 768 pixels.
const EYE: [usize; 2] = [64, 36];
/// So many places of these are a quarter.
const QUARTER: usize = EYE[0] * EYE[1] / 4;
/// Each place is the middle of so many pixels each way. Finer patterns do not count.
const SAMPLES: usize = 2;
/// How finely the places of the pixels are chosen.
const PARTS: usize = 64;
/// Changes of the light that make a flash, and what the darker side is at most.
const LIGHT: f32 = 0.1;
const DARK: f32 = 0.8;
/// The same for a full red: how much more of it there is than of the other colors, and which part
/// of all light it is at least.
const RED: f32 = 20.0 / 320.0;
const FULL_RED: f32 = 0.8;
/// Three flashes are six changes; the next one is too many.
const CHANGES: usize = 7;
const SECOND: Duration = Duration::from_secs(1);

/// What flashes too often.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Danger {
    /// Light and dark.
    Light,
    /// A full red, which harms sooner.
    Red,
}

impl Danger {
    /// Its name in lower case.
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Red => "red",
        }
    }
}

/// What is seen in one place.
#[derive(Clone, Copy, Debug, Default)]
struct Sight {
    value: f32,
    /// Whether it can be one side of a flash: not too bright, or a full red.
    counts: bool,
}

/// Follows one value of one place.
#[derive(Clone, Copy, Debug, Default)]
struct Trace {
    /// The lowest and the highest one since the last change.
    least: Sight,
    most: Sight,
    /// Whether the last change went up.
    up: Option<bool>,
    /// When the last changes were, the oldest at `next`.
    times: [Option<Duration>; CHANGES],
    next: usize,
}

impl Trace {
    fn begin(sight: Sight) -> Self {
        Self {
            least: sight,
            most: sight,
            ..Self::default()
        }
    }

    /// Takes in the next one. Tells whether this is one change too many.
    fn follow(&mut self, now: Duration, sight: Sight, enough: f32) -> bool {
        let far = |low: Sight, high: Sight| {
            high.value - low.value >= enough && (low.counts || high.counts)
        };
        let rises = far(self.least, sight);
        let falls = far(sight, self.most);
        if sight.value < self.least.value {
            self.least = sight;
        }
        if sight.value > self.most.value {
            self.most = sight;
        }
        let up = match self.up {
            None if rises || falls => rises,
            Some(false) if rises => true,
            Some(true) if falls => false,
            // It goes on the way it went. Only the end of that way counts.
            Some(true) => {
                self.least = self.most;
                return false;
            }
            Some(false) => {
                self.most = self.least;
                return false;
            }
            None => return false,
        };
        self.up = Some(up);
        (self.least, self.most) = (sight, sight);
        self.times[self.next] = Some(now);
        self.next = (self.next + 1) % CHANGES;
        let oldest = self.times[self.next];
        oldest.is_some_and(|oldest| now.saturating_sub(oldest) < SECOND)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Place {
    light: Trace,
    red: Trace,
    /// When it flashed too often the last time.
    light_at: Option<Duration>,
    red_at: Option<Duration>,
}

/// Looks at one picture after the other.
#[derive(Clone, Debug, Default)]
pub struct Flashes {
    places: Vec<Place>,
    last: Duration,
}

/// How much light the numbers of a picture stand for.
static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|at| {
        let part = at as f32 / 255.0;
        match part <= 0.04045 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        }
    })
});

/// The middle of the red, green and blue light in one place of the grid.
fn light([wide, high]: [usize; 2], rgba: &[u8], [column, row]: [usize; 2]) -> [f32; 3] {
    let mut sum = [0.0; 3];
    // Not all at the same distance, or a pattern of lines could hide between them.
    let at = |place: usize, sample: usize, places: usize, side: usize, seed: usize| {
        let samples = places * SAMPLES;
        let part = (seed.wrapping_mul(0x9E37_79B1) >> 8) % PARTS;
        ((place * SAMPLES + sample) * PARTS + part) * side / (samples * PARTS)
    };
    for sample in 0..SAMPLES * SAMPLES {
        let (across, down) = (sample % SAMPLES, sample / SAMPLES);
        let seed = (row * GRID[0] + column) * SAMPLES * SAMPLES + sample;
        let y = at(row, down, GRID[1], high, seed * 2);
        let x = at(column, across, GRID[0], wide, seed * 2 + 1);
        let pixel = (y * wide + x) * 4;
        for (sum, part) in sum.iter_mut().zip(&rgba[pixel..pixel + 3]) {
            *sum += LINEAR[usize::from(*part)];
        }
    }
    sum.map(|sum| sum / (SAMPLES * SAMPLES) as f32)
}

/// Whether so many places flash close to each other that a quarter of what the eye sees does.
fn covers(flashes: impl Fn(usize) -> bool) -> bool {
    // How many there are above and left of each place, that one not counted.
    let mut before = [[0_usize; GRID[0] + 1]; GRID[1] + 1];
    for row in 0..GRID[1] {
        for column in 0..GRID[0] {
            before[row + 1][column + 1] = before[row][column + 1] + before[row + 1][column]
                - before[row][column]
                + usize::from(flashes(row * GRID[0] + column));
        }
    }
    let there = |row: usize, column: usize| {
        let (end, right) = (row + EYE[1], column + EYE[0]);
        before[end][right] + before[row][column] - before[row][right] - before[end][column]
    };
    (0..=GRID[1] - EYE[1])
        .any(|row| (0..=GRID[0] - EYE[0]).any(|column| there(row, column) >= QUARTER))
}

impl Flashes {
    /// Takes in what is shown from `now` on: a picture of this width and height, row by row, with
    /// red, green, blue and how solid it is for each pixel. Tells what flashes too often.
    pub fn see(&mut self, now: Duration, size: [u32; 2], rgba: &[u8]) -> Option<Danger> {
        let size = size.map(|side| side as usize);
        if size.contains(&0) || rgba.len() < size[0] * size[1] * 4 {
            return None;
        }
        // Another game.
        if now < self.last {
            self.places.clear();
        }
        self.last = now;
        let new = self.places.is_empty();
        self.places.resize(GRID[0] * GRID[1], Place::default());
        for (at, place) in self.places.iter_mut().enumerate() {
            let [r, g, b] = light(size, rgba, [at % GRID[0], at / GRID[0]]);
            let bright = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let light = Sight {
                value: bright,
                counts: bright < DARK,
            };
            let red = Sight {
                value: (r - g - b).max(0.0),
                counts: r > 0.0 && r >= FULL_RED * (r + g + b),
            };
            if new {
                (place.light, place.red) = (Trace::begin(light), Trace::begin(red));
                continue;
            }
            if place.light.follow(now, light, LIGHT) {
                place.light_at = Some(now);
            }
            if place.red.follow(now, red, RED) {
                place.red_at = Some(now);
            }
        }
        // Not all of them change in the very same picture.
        let recent = |at: Option<Duration>| at.is_some_and(|at| now - at <= SECOND / 8);
        if covers(|at| recent(self.places[at].red_at)) {
            Some(Danger::Red)
        } else if covers(|at| recent(self.places[at].light_at)) {
            Some(Danger::Light)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [320, 180];

    /// A picture in one color, with a rectangle in another one.
    fn picture(ground: [u8; 3], color: [u8; 3], [wide, high]: [u32; 2]) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..SIZE[1] {
            for x in 0..SIZE[0] {
                let [r, g, b] = if x < wide && y < high { color } else { ground };
                rgba.extend([r, g, b, 255]);
            }
        }
        rgba
    }

    /// Shows two pictures by turns, `times` in a second, for so many seconds.
    fn turns(one: &[u8], other: &[u8], times: u32, seconds: u32) -> Option<Danger> {
        let mut flashes = Flashes::default();
        let mut found = None;
        for frame in 0..60 * seconds {
            let now = Duration::from_secs(1) * frame / 60;
            let picture = if (frame * times * 2 / 60).is_multiple_of(2) {
                one
            } else {
                other
            };
            found = found.max(flashes.see(now, SIZE, picture));
        }
        found
    }

    #[test]
    fn three_flashes_in_a_second_are_allowed_and_four_are_not() {
        let dark = picture([0; 3], [0; 3], [0, 0]);
        let light = picture([255; 3], [0; 3], [0, 0]);
        assert_eq!(turns(&dark, &light, 1, 5), None);
        assert_eq!(turns(&dark, &light, 3, 5), None);
        assert_eq!(turns(&dark, &light, 4, 5), Some(Danger::Light));
        assert_eq!(turns(&dark, &light, 15, 1), Some(Danger::Light));
    }

    #[test]
    fn only_what_is_large_and_strong_counts() {
        let dark = picture([0; 3], [0; 3], [0, 0]);
        let part = |size| picture([0; 3], [255; 3], size);
        // A quarter of a third by a third of the picture.
        assert_eq!(turns(&dark, &part([40, 28]), 10, 2), None);
        assert_eq!(turns(&dark, &part([60, 40]), 10, 2), Some(Danger::Light));
        // Less than a tenth of the light, and both sides bright.
        let gray = |part| picture([part; 3], [0; 3], [0, 0]);
        assert_eq!(turns(&gray(0), &gray(80), 10, 2), None);
        assert_eq!(turns(&gray(0), &gray(100), 10, 2), Some(Danger::Light));
        assert_eq!(turns(&gray(255), &gray(232), 10, 2), None);
    }

    #[test]
    fn a_full_red_is_found_where_the_light_hardly_changes() {
        let red = picture([170, 0, 0], [0; 3], [0, 0]);
        let dark = picture([0; 3], [0; 3], [0, 0]);
        assert_eq!(turns(&red, &dark, 10, 2), Some(Danger::Red));
        assert_eq!(turns(&red, &dark, 3, 3), None);
    }

    #[test]
    fn a_red_that_is_only_nearly_full_does_not_leap() {
        let one = picture([255, 130, 0], [0; 3], [0, 0]);
        let other = picture([255, 140, 0], [0; 3], [0, 0]);
        assert_eq!(turns(&one, &other, 10, 2), None);
    }

    #[test]
    fn lines_do_not_hide_between_the_places() {
        let lines = |wide: usize, at: usize| {
            let mut rgba = picture([0; 3], [0; 3], [0, 0]);
            for (pixel, part) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                if (pixel % SIZE[0] as usize + 10 - at) % 10 < wide {
                    part.fill(255);
                }
            }
            rgba
        };
        let dark = picture([0; 3], [0; 3], [0, 0]);
        for at in 0..10 {
            let found = turns(&dark, &lines(5, at), 10, 1);
            assert_eq!(found, Some(Danger::Light), "{at}");
        }
    }

    /// Bright and dark boards side by side that shake, so many pixels each way.
    fn shaken(far: f32) -> Option<Danger> {
        const WIDE: [u32; 2] = [1280, 720];
        let mut flashes = Flashes::default();
        let mut found = None;
        for frame in 0..30_u32 {
            let time = frame as f32 / 60.0;
            let left = 1.0 - time * 2.0;
            let shift = (far * left * (time * 25.0 * std::f32::consts::TAU).sin()) as i32;
            let mut rgba = Vec::new();
            for _ in 0..WIDE[1] {
                for x in 0..WIDE[0] as i32 {
                    let board = (x + shift).div_euclid(120).rem_euclid(2) == 0;
                    let part = if board { 200 } else { 90 };
                    rgba.extend([part, part, part, 255]);
                }
            }
            found = found.max(flashes.see(Duration::from_secs(1) * frame / 60, WIDE, &rgba));
        }
        found
    }

    #[test]
    fn a_picture_that_shakes_a_little_does_not_flash() {
        assert_eq!(shaken(8.0), None);
        assert_eq!(shaken(12.0), None);
        assert_eq!(shaken(60.0), Some(Danger::Light));
    }

    #[test]
    fn slow_light_and_single_cuts_are_no_flashes() {
        let mut flashes = Flashes::default();
        for frame in 0..600_u32 {
            let now = Duration::from_secs(1) * frame / 60;
            // Up and down once in two seconds, and noise on it.
            let wave = (frame as f32 / 60.0 * std::f32::consts::PI).sin().abs();
            let part = (wave * 240.0) as u8 + (frame % 2) as u8 * 8;
            let found = flashes.see(now, SIZE, &picture([part; 3], [0; 3], [0, 0]));
            assert_eq!(found, None, "{frame}");
        }
        // Nothing to look at does no harm, and neither does a clock that begins again.
        assert_eq!(flashes.see(Duration::ZERO, [0, 0], &[]), None);
        assert_eq!(flashes.see(Duration::ZERO, SIZE, &[1, 2]), None);
        let light = picture([255; 3], [0; 3], [0, 0]);
        assert_eq!(flashes.see(Duration::ZERO, SIZE, &light), None);
    }
}
