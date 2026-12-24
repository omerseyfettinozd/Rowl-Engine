use crate::curve::Curve;

/// What of an object changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Pixels to the right of its place.
    X,
    /// Pixels below its place.
    Y,
    /// So many times as large.
    Scale,
    /// Degrees more than it is turned.
    Rotation,
    /// So many times as solid.
    Opacity,
}

impl Channel {
    /// Reads `x`, `y`, `scale`, `rotation` or `opacity`.
    pub fn read(text: &str) -> Option<Self> {
        Some(match text {
            "x" => Channel::X,
            "y" => Channel::Y,
            "scale" => Channel::Scale,
            "rotation" => Channel::Rotation,
            "opacity" => Channel::Opacity,
            _ => return None,
        })
    }
}

/// A value at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    /// In seconds from the beginning.
    pub at: f32,
    /// The value then.
    pub value: f32,
    /// How it is reached from the key before.
    pub curve: Curve,
}

/// How one thing about an object changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// What changes.
    pub channel: Channel,
    /// In the order of their moments. Before the first and after the last one nothing changes.
    pub keys: Vec<Key>,
}

impl Track {
    fn at(&self, time: f32) -> Option<f32> {
        let after = self.keys.partition_point(|key| key.at <= time);
        let Some(next) = self.keys.get(after) else {
            return Some(self.keys.last()?.value);
        };
        let Some(before) = after.checked_sub(1).map(|at| self.keys[at]) else {
            return Some(next.value);
        };
        let part = next.curve.at((time - before.at) / (next.at - before.at));
        Some(before.value + (next.value - before.value) * part)
    }
}

/// What comes after the end of an animation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    /// It stays as it is then.
    #[default]
    Once,
    /// It begins again.
    Again,
    /// It goes back and forth.
    BackAndForth,
}

/// Where an object is, compared with its place in the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Pixels away from its place.
    pub shift: [f32; 2],
    /// Times its size.
    pub scale: f32,
    /// Degrees more.
    pub rotation: f32,
    /// Times as solid.
    pub opacity: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            shift: [0.0; 2],
            scale: 1.0,
            rotation: 0.0,
            opacity: 1.0,
        }
    }
}

/// An animation as its author made it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Animation {
    /// Seconds before it begins.
    pub delay: f32,
    /// Twice as fast with 2.
    pub speed: f32,
    /// What comes after the end.
    pub repeat: Repeat,
    /// What changes. Of two for the same thing the last one counts.
    pub tracks: Vec<Track>,
}

impl Animation {
    /// How long it goes on once, in seconds at the usual speed.
    fn length(&self) -> f32 {
        let ends = self.tracks.iter().filter_map(|track| track.keys.last());
        ends.map(|key| key.at).fold(0.0, f32::max)
    }

    /// How far it is, in the time of its keys.
    fn inner(&self, time: f32) -> f32 {
        let (length, time) = (self.length(), (time - self.delay).max(0.0) * self.speed);
        if length <= 0.0 || time.is_nan() {
            return 0.0;
        }
        // What is faster than numbers can tell is at least somewhere.
        let time = time.min(f32::MAX);
        match self.repeat {
            Repeat::Once => time.min(length),
            Repeat::Again => time % length,
            Repeat::BackAndForth => {
                let there = time % (2.0 * length);
                there.min(2.0 * length - there)
            }
        }
    }

    /// Where the object is after so many seconds.
    pub fn at(&self, time: f32) -> Pose {
        self.pose(self.inner(time))
    }

    /// Where it is at a time of its keys.
    fn pose(&self, time: f32) -> Pose {
        let mut pose = Pose::default();
        for track in &self.tracks {
            let Some(value) = track.at(time) else {
                continue;
            };
            match track.channel {
                Channel::X => pose.shift[0] = value,
                Channel::Y => pose.shift[1] = value,
                Channel::Scale => pose.scale = value.max(0.0),
                Channel::Rotation => pose.rotation = value,
                Channel::Opacity => pose.opacity = value.clamp(0.0, 1.0),
            }
        }
        pose
    }

    /// Whether nothing changes any more after so many seconds.
    pub fn is_over(&self, time: f32) -> bool {
        let length = self.length();
        let still = length <= 0.0 || self.speed <= 0.0;
        still || (self.repeat == Repeat::Once && (time - self.delay) * self.speed >= length)
    }

    /// Whether it never ends.
    pub fn is_endless(&self) -> bool {
        self.repeat != Repeat::Once && !self.is_over(0.0)
    }

    /// Where the object is when it is over. One that never ends rests at its place.
    pub fn rest(&self) -> Pose {
        match self.repeat {
            Repeat::Once if self.speed > 0.0 => self.pose(self.length()),
            _ => Pose::default(),
        }
    }
}
