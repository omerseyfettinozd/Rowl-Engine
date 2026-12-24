use std::f32::consts::{PI, TAU};

/// The picture shakes, less and less.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    /// How far, in pixels of the picture.
    pub intensity: f32,
    /// How long, in seconds.
    pub duration: f32,
    /// How often in a second.
    pub frequency: f32,
    /// How soon it calms down.
    pub damping: f32,
    /// How much of it goes sideways and up and down, from 0 to 1.
    pub direction: [f32; 2],
    /// Beats like a heart.
    pub beats: bool,
}

impl Shake {
    /// How far the picture is away from its place after so many seconds.
    pub fn at(&self, time: f32) -> [f32; 2] {
        let [across, down] = self.direction;
        let real = [
            self.intensity,
            self.duration,
            self.frequency,
            self.damping,
            across,
            down,
        ];
        let running = time >= 0.0 && time < self.duration;
        if !running || real.iter().any(|number| !number.is_finite()) {
            return [0.0; 2];
        }
        let left = 1.0 - time / self.duration;
        let far = self.intensity.clamp(0.0, 1000.0) * left.powf(self.damping.max(0.01));
        let [x, y] = self.direction.map(|part| part.clamp(0.0, 1.0) * far);
        let turns = time * self.frequency.clamp(0.1, 1000.0);
        if self.beats {
            // Two beats close together, the second one weaker, then a rest.
            let pulse = match turns.fract() {
                at if at < 0.22 => (at / 0.22 * PI).sin(),
                at if (0.28..0.48).contains(&at) => 0.65 * ((at - 0.28) / 0.2 * PI).sin(),
                _ => 0.0,
            };
            return [x * pulse * 0.4 * (time * 15.0).sin(), y * pulse];
        }
        [x * (turns * TAU).sin(), y * (turns * 1.5 * PI).cos()]
    }
}
