use rowl_frame::Rect;

use crate::track::Repeat;

/// Pictures shown one after the other: the cells of one image, or files with numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flipbook {
    /// How many cells stand side by side in the image.
    pub columns: u32,
    /// How many rows of cells there are.
    pub rows: u32,
    /// How many pictures there are; 0 for as many as there are cells.
    pub count: u32,
    /// How many are shown in a second.
    pub fps: f32,
    /// What comes after the last one.
    pub repeat: Repeat,
    /// The picture it begins with, from 0.
    pub start: u32,
}

impl Flipbook {
    fn cells(&self) -> u32 {
        self.columns.max(1).saturating_mul(self.rows.max(1))
    }

    /// Whether all pictures are in one image.
    pub fn is_sheet(&self) -> bool {
        self.cells() > 1
    }

    /// How many pictures there are, at least one.
    pub fn frames(&self) -> u32 {
        match (self.cells(), self.count) {
            (cells, 0) => cells,
            (1, count) => count,
            (cells, count) => count.min(cells),
        }
    }

    /// How many pictures were turned over after so many seconds.
    fn turned(&self, time: f32) -> u64 {
        // Whole pictures do not get lost by rounding.
        (f64::from(time.max(0.0)) * f64::from(self.fps.max(0.0)) + 1e-4) as u64
    }

    /// The picture that is seen after so many seconds.
    pub fn at(&self, time: f32) -> u32 {
        let frames = u64::from(self.frames());
        let turned = self
            .turned(time)
            .saturating_add(u64::from(self.start) % frames);
        let last = frames - 1;
        let at = match self.repeat {
            Repeat::Once => turned.min(last),
            Repeat::Again => turned % frames,
            Repeat::BackAndForth => {
                let there = turned % (2 * last).max(1);
                there.min(2 * last - there)
            }
        };
        at as u32
    }

    /// The picture for those who do not see it move.
    pub fn rest(&self) -> u32 {
        match self.repeat {
            Repeat::Once => self.frames() - 1,
            _ => self.start % self.frames(),
        }
    }

    /// In how many seconds the next picture comes. `None` when there is none.
    pub fn next(&self, time: f32) -> Option<f32> {
        let moves = self.fps > 0.0 && self.frames() > 1;
        let over = self.repeat == Repeat::Once && self.at(time) == self.frames() - 1;
        if !moves || over {
            return None;
        }
        let next = self.turned(time).checked_add(1)? as f64 / f64::from(self.fps);
        Some((next - f64::from(time.max(0.0))).max(0.0) as f32)
    }

    /// The part of an image of so many pixels that holds a picture, from 0 to 1, and the size of
    /// the picture in pixels.
    pub fn cell(&self, frame: u32, [w, h]: [u32; 2]) -> (Rect, [u32; 2]) {
        let (columns, rows) = (self.columns.max(1), self.rows.max(1));
        let size = [(w / columns).max(1), (h / rows).max(1)];
        let frame = frame % self.cells();
        let (x, y) = (frame % columns, frame / columns);
        let (wide, high) = (1.0 / columns as f32, 1.0 / rows as f32);
        // Half a pixel less on every side, or the neighbours would shine through.
        let edge = |cells: u32, pixels: u32| match cells {
            1 => 0.0,
            _ => 0.5 / pixels.max(1) as f32,
        };
        let (dx, dy) = (edge(columns, w), edge(rows, h));
        let uv = Rect::new(
            x as f32 * wide + dx,
            y as f32 * high + dy,
            (wide - 2.0 * dx).max(0.0),
            (high - 2.0 * dy).max(0.0),
        );
        (uv, size)
    }

    /// The file with a picture, if `first` is the one with the first: `walk/0001.png` is followed
    /// by `walk/0002.png`. All pictures are the same without a number in the name.
    pub fn file(&self, first: &str, frame: u32) -> String {
        let folder = first.rfind(['/', ':']).map_or(0, |at| at + 1);
        let end = first[folder..]
            .rfind('.')
            .map_or(first.len(), |at| folder + at);
        let digit = |letter: char| letter.is_ascii_digit();
        let Some(stop) = first[folder..end].rfind(digit).map(|at| folder + at + 1) else {
            return first.to_owned();
        };
        let before = first[folder..stop].trim_end_matches(digit).len();
        let number = &first[folder + before..stop];
        let Some(next) = number
            .parse::<u64>()
            .ok()
            .and_then(|n| n.checked_add(frame.into()))
        else {
            return first.to_owned();
        };
        let wide = number.len();
        format!(
            "{}{next:0wide$}{}",
            &first[..folder + before],
            &first[stop..]
        )
    }
}

/// Eyes that close for a moment now and then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blink {
    /// How many pictures it has.
    pub count: u32,
    /// How many of them are shown in a second.
    pub fps: f32,
    /// How often it happens, in seconds. It never comes quite regularly.
    pub every: f32,
}

impl Blink {
    /// The picture that is seen after so many seconds, `None` while the eyes are open, and in how
    /// many seconds that changes. Two characters with other seeds do not blink together.
    pub fn at(&self, time: f32, seed: u64) -> (Option<u32>, Option<f32>) {
        let times = [self.fps, self.every];
        let good = times.iter().all(|time| time.is_finite() && *time > 0.0);
        if !good || self.count == 0 || !time.is_finite() || time < 0.0 {
            return (None, None);
        }
        let length = self.count as f32 / self.fps;
        let every = self.every.max(length + 0.1);
        let turn = (time / every).floor();
        let begin = |turn: f32| {
            // The numbers of splitmix64: well mixed, and always the same.
            let mut mixed = seed ^ (turn as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            let part = ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1_u64 << 24) as f32;
            turn * every + part * (every - length)
        };
        let since = time - begin(turn);
        if since < 0.0 {
            return (None, Some(-since));
        }
        let frame = (since * self.fps + 1e-4) as u32;
        if frame < self.count {
            let next = (frame + 1) as f32 / self.fps - since;
            return (Some(frame), Some(next.max(0.0)));
        }
        (None, Some((begin(turn + 1.0) - time).max(0.0)))
    }
}
