/// How something gets from one value to the next: from 0 to 1 as the time goes from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Curve {
    /// Always equally fast.
    #[default]
    Linear,
    /// Begins slowly.
    EaseIn,
    /// Ends slowly.
    EaseOut,
    /// Begins and ends slowly.
    EaseInOut,
    /// The same, but more softly.
    SmoothStep,
    /// Stays, and jumps at the end.
    Hold,
    /// Goes a little too far and comes back.
    Back,
    /// Swings like a spring.
    Elastic,
    /// Falls and bounces.
    Bounce,
    /// `bezier(x1, y1, x2, y2)`, as in CSS and in most programs for animation.
    Bezier([f32; 4]),
}

/// Every curve that has a name.
const NAMED: [(&str, Curve); 9] = [
    ("linear", Curve::Linear),
    ("ease_in", Curve::EaseIn),
    ("ease_out", Curve::EaseOut),
    ("ease_in_out", Curve::EaseInOut),
    ("smooth_step", Curve::SmoothStep),
    ("hold", Curve::Hold),
    ("back", Curve::Back),
    ("elastic", Curve::Elastic),
    ("bounce", Curve::Bounce),
];

fn bezier([one, other]: [f32; 2], t: f32) -> f32 {
    let left = 1.0 - t;
    3.0 * left * left * t * one + 3.0 * left * t * t * other + t * t * t
}

impl Curve {
    /// Reads the name of a curve, or `bezier(x1, y1, x2, y2)`.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        if let Some((_, curve)) = NAMED.iter().find(|(name, _)| *name == text) {
            return Some(*curve);
        }
        let numbers = text.strip_prefix("bezier(")?.strip_suffix(')')?;
        let mut numbers = numbers.split(',').map(|number| number.trim().parse().ok());
        let mut next = || numbers.next()?.filter(|number: &f32| number.is_finite());
        let [x1, y1, x2, y2] = [next()?, next()?, next()?, next()?];
        let good = [x1, x2].iter().all(|x| (0.0..=1.0).contains(x));
        (good && numbers.next().is_none()).then_some(Curve::Bezier([x1, y1, x2, y2]))
    }

    /// Where it is after a part of the time, from 0 to 1. It begins at 0 and ends at 1, but it
    /// may go beyond in between.
    pub fn at(self, t: f32) -> f32 {
        // Not a number is no time at all.
        let t = if t > 0.0 { t.min(1.0) } else { return 0.0 };
        if t == 1.0 {
            return 1.0;
        }
        match self {
            Curve::Linear => t,
            Curve::EaseIn => t * t,
            Curve::EaseOut => t * (2.0 - t),
            Curve::EaseInOut if t < 0.5 => 4.0 * t * t * t,
            Curve::EaseInOut => 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0,
            Curve::SmoothStep => t * t * (3.0 - 2.0 * t),
            Curve::Hold => 0.0,
            Curve::Back => {
                let left = t - 1.0;
                1.0 + 2.701_58 * left * left * left + 1.701_58 * left * left
            }
            Curve::Elastic => {
                let turn = (t * 10.0 - 0.75) * std::f32::consts::TAU / 3.0;
                2.0_f32.powf(-10.0 * t) * turn.sin() + 1.0
            }
            Curve::Bounce => {
                // Four falls, each shorter than the one before: where it lands and how high it
                // still is at the turn.
                let falls = [(0.0, 0.0), (1.5, 0.75), (2.25, 0.9375), (2.625, 0.984_375)];
                let at = match t * 2.75 {
                    time if time < 1.0 => 0,
                    time if time < 2.0 => 1,
                    time if time < 2.5 => 2,
                    _ => 3,
                };
                let (middle, high): (f32, f32) = falls[at];
                let away = t - middle / 2.75;
                7.5625 * away * away + high
            }
            Curve::Bezier([x1, y1, x2, y2]) => {
                // The curve only ever goes to the right, so halving finds the place.
                let (mut low, mut high) = (0.0, 1.0);
                for _ in 0..24 {
                    let middle = (low + high) / 2.0;
                    if bezier([x1, x2], middle) < t {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                bezier([y1, y2], (low + high) / 2.0)
            }
        }
    }
}
