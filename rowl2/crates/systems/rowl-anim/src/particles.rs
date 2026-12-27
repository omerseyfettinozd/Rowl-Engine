//! Many small things that move on their own: rain, snow, sparks and whatever an author makes of
//! them. Where each of them is follows from the time alone, so nothing has to be kept.

use std::f64::consts::TAU;

use rowl_frame::{Blend, Color};

/// The most that one object shows.
const MOST: f32 = 4000.0;
/// The picture that the numbers of the kinds were chosen for has this height.
const HIGH: f32 = 1080.0;
const WIDE: f32 = 1920.0;

/// What a particle looks like when its author has no image for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names say it")]
pub enum Shape {
    Soft,
    Drop,
    Flake,
    Leaf,
    Petal,
    Bubble,
    Star,
    Puff,
}

impl Shape {
    /// All of them, in the order of their numbers.
    pub const ALL: [Shape; 8] = [
        Shape::Soft,
        Shape::Drop,
        Shape::Flake,
        Shape::Leaf,
        Shape::Petal,
        Shape::Bubble,
        Shape::Star,
        Shape::Puff,
    ];
}

/// What falls, rises or floats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs, reason = "the names say it")]
pub enum Kind {
    #[default]
    Rain,
    Snow,
    Dust,
    Leaves,
    Petals,
    Sparks,
    Smoke,
    Fog,
    Bubbles,
    Stars,
    /// Plain dots that fall straight down, for an author who sets everything.
    Own,
}

/// Where particles are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    /// As their kind does it.
    #[default]
    Kind,
    /// In the box of the object, all the time.
    Within,
    /// They begin in the box, leave it and go out.
    From,
}

/// How a kind behaves. Two numbers are for those farthest away and for the nearest.
struct Habit {
    shape: Shape,
    /// Each has a colour between these two.
    colors: [[f32; 3]; 2],
    opacity: [f32; 2],
    /// So many are in a whole picture.
    count: f32,
    /// Pixels in a second.
    speed: [f32; 2],
    /// Where it goes: 0 is down, 90 to the right. The second is how far each differs from that.
    way: [f32; 2],
    /// The longer side in pixels.
    size: [f32; 2],
    /// How far it swings to both sides, and how often in a second.
    sway: [f32; 2],
    /// Degrees in a second.
    spin: f32,
    /// It turns over and over as well.
    tumbles: bool,
    /// It becomes darker and brighter so often in a second.
    twinkle: f32,
    /// How long it lives when it does not stay in its box, in seconds.
    life: [f32; 2],
    /// How much larger it is at the end of its life.
    grows: f32,
    leaves: bool,
    blend: Blend,
}

const PLAIN: Habit = Habit {
    shape: Shape::Soft,
    colors: [[1.0; 3]; 2],
    opacity: [1.0, 1.0],
    count: 60.0,
    speed: [100.0, 100.0],
    way: [0.0, 0.0],
    size: [24.0, 24.0],
    sway: [0.0, 0.2],
    spin: 0.0,
    tumbles: false,
    twinkle: 0.0,
    life: [3.0, 5.0],
    grows: 0.0,
    leaves: false,
    blend: Blend::Normal,
};

impl Kind {
    /// Reads the name of a kind, as `rain`.
    pub fn read(text: &str) -> Option<Self> {
        Some(match text {
            "rain" => Kind::Rain,
            "snow" => Kind::Snow,
            "dust" => Kind::Dust,
            "leaves" => Kind::Leaves,
            "petals" => Kind::Petals,
            "sparks" => Kind::Sparks,
            "smoke" => Kind::Smoke,
            "fog" => Kind::Fog,
            "bubbles" => Kind::Bubbles,
            "stars" => Kind::Stars,
            "own" => Kind::Own,
            _ => return None,
        })
    }

    fn habit(self) -> Habit {
        match self {
            Kind::Rain => Habit {
                shape: Shape::Drop,
                colors: [[0.75, 0.84, 1.0], [0.88, 0.93, 1.0]],
                opacity: [0.18, 0.5],
                count: 260.0,
                speed: [1300.0, 2300.0],
                way: [6.0, 1.0],
                size: [38.0, 105.0],
                ..PLAIN
            },
            Kind::Snow => Habit {
                shape: Shape::Flake,
                opacity: [0.45, 0.95],
                count: 190.0,
                speed: [45.0, 150.0],
                way: [4.0, 6.0],
                size: [5.0, 19.0],
                sway: [26.0, 0.16],
                spin: 25.0,
                ..PLAIN
            },
            Kind::Dust => Habit {
                colors: [[1.0, 0.93, 0.76], [1.0, 0.98, 0.9]],
                opacity: [0.35, 0.9],
                count: 80.0,
                speed: [5.0, 22.0],
                way: [150.0, 180.0],
                size: [6.0, 22.0],
                sway: [18.0, 0.07],
                twinkle: 0.18,
                blend: Blend::Add,
                ..PLAIN
            },
            Kind::Leaves => Habit {
                shape: Shape::Leaf,
                colors: [[0.72, 0.25, 0.1], [0.93, 0.66, 0.2]],
                count: 30.0,
                speed: [80.0, 190.0],
                way: [22.0, 12.0],
                size: [22.0, 50.0],
                sway: [55.0, 0.22],
                spin: 70.0,
                tumbles: true,
                ..PLAIN
            },
            Kind::Petals => Habit {
                shape: Shape::Petal,
                colors: [[1.0, 0.7, 0.8], [1.0, 0.88, 0.93]],
                opacity: [0.75, 1.0],
                count: 45.0,
                speed: [55.0, 130.0],
                way: [28.0, 12.0],
                size: [13.0, 30.0],
                sway: [40.0, 0.2],
                spin: 60.0,
                tumbles: true,
                ..PLAIN
            },
            Kind::Sparks => Habit {
                colors: [[1.0, 0.42, 0.1], [1.0, 0.78, 0.35]],
                opacity: [0.85, 1.0],
                count: 70.0,
                speed: [90.0, 300.0],
                way: [180.0, 22.0],
                size: [8.0, 20.0],
                sway: [14.0, 0.6],
                life: [1.4, 3.2],
                leaves: true,
                blend: Blend::Add,
                ..PLAIN
            },
            Kind::Smoke => Habit {
                shape: Shape::Puff,
                colors: [[0.55, 0.55, 0.58], [0.82, 0.82, 0.85]],
                opacity: [0.14, 0.3],
                count: 26.0,
                speed: [35.0, 85.0],
                way: [178.0, 14.0],
                size: [110.0, 210.0],
                sway: [18.0, 0.1],
                spin: 12.0,
                life: [4.5, 8.0],
                grows: 1.3,
                leaves: true,
                ..PLAIN
            },
            Kind::Fog => Habit {
                shape: Shape::Puff,
                colors: [[0.85, 0.88, 0.92], [0.95, 0.96, 0.98]],
                opacity: [0.1, 0.2],
                count: 48.0,
                speed: [12.0, 38.0],
                way: [90.0, 4.0],
                size: [620.0, 1100.0],
                sway: [20.0, 0.04],
                spin: 2.0,
                ..PLAIN
            },
            Kind::Bubbles => Habit {
                shape: Shape::Bubble,
                colors: [[0.8, 0.93, 1.0], [1.0, 1.0, 1.0]],
                opacity: [0.4, 0.85],
                count: 34.0,
                speed: [35.0, 110.0],
                way: [180.0, 5.0],
                size: [12.0, 48.0],
                sway: [18.0, 0.25],
                ..PLAIN
            },
            Kind::Stars => Habit {
                shape: Shape::Star,
                colors: [[0.8, 0.87, 1.0], [1.0, 0.96, 0.85]],
                opacity: [0.5, 1.0],
                count: 90.0,
                speed: [0.0, 0.0],
                size: [12.0, 44.0],
                twinkle: 0.25,
                blend: Blend::Add,
                ..PLAIN
            },
            Kind::Own => PLAIN,
        }
    }
}

/// The particles of an object. The numbers of the author multiply those of the kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particles {
    /// What they are.
    pub kind: Kind,
    /// How many there are.
    pub amount: f32,
    /// How fast they are.
    pub speed: f32,
    /// How large they are.
    pub size: f32,
    /// How far they swing.
    pub sway: f32,
    /// How fast they turn.
    pub spin: f32,
    /// What carries them all along, in pixels of the picture in a second.
    pub wind: [f32; 2],
    /// Where they are.
    pub reach: Reach,
    /// How they are mixed with what is below, if not as their kind does it.
    pub blend: Option<Blend>,
    /// Two of a kind in one scene are not the same.
    pub seed: u64,
}

impl Default for Particles {
    fn default() -> Self {
        Self {
            kind: Kind::default(),
            amount: 1.0,
            speed: 1.0,
            size: 1.0,
            sway: 1.0,
            spin: 1.0,
            wind: [0.0; 2],
            reach: Reach::Kind,
            blend: None,
            seed: 0,
        }
    }
}

/// Where particles are to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// The size of the box.
    pub size: [f32; 2],
    /// It is the whole picture: they come from beyond its edges. Otherwise they become clear there.
    pub whole: bool,
    /// How far everything is moved; what goes out on one side comes in on the other.
    pub moved: [f32; 2],
    /// The size of the picture of the game.
    pub picture: [f32; 2],
}

/// One particle at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speck {
    /// Its middle, from the left upper corner of the box.
    pub middle: [f32; 2],
    /// The length of its longer side.
    pub size: f32,
    /// How much of its width is seen while it turns over.
    pub width: f32,
    /// In degrees, clockwise.
    pub rotation: f32,
    /// Its colour, with how solid it is.
    pub color: Color,
}

/// A number from 0 to 1 that is always the same for these.
fn chance(seed: u64, one: u64, what: u64, turn: i64) -> f32 {
    let mut mixed = seed
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(one.wrapping_mul(0xbf58_476d_1ce4_e5b9))
        .wrapping_add(what.wrapping_mul(0x94d0_49bb_1331_11eb))
        .wrapping_add((turn as u64).wrapping_mul(0xd6e8_feb8_6659_fd93));
    for factor in [0xbf58_476d_1ce4_e5b9, 0x94d0_49bb_1331_11eb_u64] {
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(factor);
    }
    ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

fn between([from, to]: [f32; 2], part: f32) -> f32 {
    from + (to - from) * part
}

impl Particles {
    /// What they look like without an image.
    pub fn shape(&self) -> Shape {
        self.kind.habit().shape
    }

    /// How they are mixed with what is below.
    pub fn blend(&self) -> Blend {
        self.blend.unwrap_or(self.kind.habit().blend)
    }

    /// Whether the next picture is another one.
    pub fn moves(&self) -> bool {
        self.amount > 0.0
    }

    /// All of them after so many seconds, those far away first. `tint` is the colour of the
    /// author; white leaves them the colours of their kind.
    pub fn at(&self, seconds: f64, space: &Space, tint: Color) -> Vec<Speck> {
        let habit = self.kind.habit();
        let [wide, high] = space.size;
        if !(wide > 0.0 && high > 0.0 && tint[3] > 0.0) {
            return Vec::new();
        }
        let from = match self.reach {
            Reach::Kind => habit.leaves,
            Reach::Within => false,
            Reach::From => true,
        };
        let unit = (space.picture[1] / HIGH).max(0.01);
        // A small window shows less of the rain, but a small fire has as many sparks.
        let part = match from {
            true => 1.0,
            false => (wide * high / (WIDE * HIGH * unit * unit)).min(4.0),
        };
        let count = (habit.count * self.amount * part).ceil().clamp(0.0, MOST) as u64;
        let speck = |one| self.speck(&habit, one, count, seconds, space, unit, from, tint);
        (0..count).filter_map(speck).collect()
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "all of it is the same for each of them"
    )]
    fn speck(
        &self,
        habit: &Habit,
        one: u64,
        count: u64,
        seconds: f64,
        space: &Space,
        unit: f32,
        from: bool,
        tint: Color,
    ) -> Option<Speck> {
        let any = |what| chance(self.seed, one, what, 0);
        // The nearest ones are drawn last.
        let near = (one as f32 + any(0)) / count as f32;
        let size = between(habit.size, near) * self.size * unit;
        let way = (habit.way[0] + habit.way[1] * (any(1) * 2.0 - 1.0)).to_radians();
        let speed = between(habit.speed, near) * self.speed * unit;
        let carried = 0.6 + 0.4 * near;
        let fast = [
            way.sin() * speed + self.wind[0] * carried,
            way.cos() * speed + self.wind[1] * carried,
        ];
        let phase = f64::from(any(2));
        let swing = |often: f32| (seconds * f64::from(often) + phase).fract() * TAU;
        let often = habit.sway[1] * (0.7 + 0.6 * any(3));
        let sway = habit.sway[0] * self.sway * unit * swing(often).sin() as f32;

        let mut opacity = between(habit.opacity, near);
        let mut grown = size;
        let middle = if from {
            let life = f64::from(between(habit.life, any(4)));
            let lived = seconds / life + phase;
            let turn = lived.floor() as i64;
            let part = lived.fract() as f32;
            opacity *= (part / 0.15).min(1.0) * ((1.0 - part) / 0.6).min(1.0);
            grown *= 1.0 + habit.grows * part;
            let age = part * life as f32;
            [0, 1].map(|axis| {
                let start = chance(self.seed, one, 5 + axis as u64, turn) * space.size[axis];
                let start = start + if space.whole { space.moved[axis] } else { 0.0 };
                let start = match space.whole {
                    true => start.rem_euclid(space.size[axis]),
                    false => start,
                };
                start + fast[axis] * age + if axis == 0 { sway } else { 0.0 }
            })
        } else {
            // Beyond the edge of the picture there is room for all of it.
            let edge = if space.whole {
                (size + habit.sway[0] * self.sway * unit).abs() / 2.0 + 1.0
            } else {
                0.0
            };
            let round = [0, 1].map(|axis| f64::from(space.size[axis] + 2.0 * edge));
            let went = |axis: usize| {
                f64::from(any(5 + axis as u64)) * round[axis]
                    + f64::from(fast[axis]) * seconds
                    + f64::from(space.moved[axis])
            };
            // Each time it comes back it does so somewhere else.
            let main = usize::from(fast[1].abs() >= fast[0].abs());
            let turn = (went(main) / round[main]).floor() as i64;
            let mut at = [went(0), went(1)];
            at[1 - main] += f64::from(chance(self.seed, one, 7, turn)) * round[1 - main];
            [0, 1].map(|axis| {
                let at = at[axis].rem_euclid(round[axis]) as f32 - edge;
                at + if axis == 0 && space.whole { sway } else { 0.0 }
            })
        };
        let middle = match from || space.whole {
            true => middle,
            false => {
                let at = [middle[0] + sway, middle[1]];
                let near = [0, 1].map(|axis| at[axis].min(space.size[axis] - at[axis]));
                let most = space.size[0].min(space.size[1]) / 4.0;
                let soft = (size / 2.0).min(most).max(0.01);
                opacity *= (near[0].min(near[1]) / soft).clamp(0.0, 1.0);
                at
            }
        };
        if habit.twinkle > 0.0 {
            let often = habit.twinkle * (0.6 + 0.8 * any(8));
            opacity *= 0.55 + 0.45 * swing(often).sin() as f32;
        }
        let turned = if habit.shape == Shape::Drop {
            // Along its way.
            -fast[0].atan2(fast[1]).to_degrees()
        } else if habit.spin * self.spin != 0.0 || habit.tumbles {
            let spin = habit.spin * self.spin * (any(9) * 2.0 - 1.0);
            let turned = f64::from(any(10)) * 360.0 + f64::from(spin) * seconds;
            turned.rem_euclid(360.0) as f32
        } else {
            0.0
        };
        let width = match habit.tumbles {
            true => 0.3 + 0.7 * swing(0.35 * self.spin.abs()).cos().abs() as f32,
            false => 1.0,
        };
        // The nearer the tint is to white, the more is seen of their own colours.
        let white = tint[0].min(tint[1]).min(tint[2]).clamp(0.0, 1.0);
        let shade = any(11);
        let own = |at: usize| between([habit.colors[0][at], habit.colors[1][at]], shade);
        let color = |at: usize| tint[at] * between([1.0, own(at)], white);
        let color = [color(0), color(1), color(2), tint[3] * opacity];
        (color[3] > 0.002 && grown > 0.0).then_some(Speck {
            middle,
            size: grown,
            width,
            rotation: turned,
            color,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [&str; 11] = [
        "rain", "snow", "dust", "leaves", "petals", "sparks", "smoke", "fog", "bubbles", "stars",
        "own",
    ];
    const PICTURE: Space = Space {
        size: [1920.0, 1080.0],
        whole: true,
        moved: [0.0; 2],
        picture: [1920.0, 1080.0],
    };

    fn of(kind: &str) -> Particles {
        Particles {
            kind: Kind::read(kind).expect("a kind"),
            ..Particles::default()
        }
    }

    #[test]
    fn a_moment_always_looks_the_same() {
        for kind in KINDS {
            let one = of(kind);
            let seen = one.at(12.5, &PICTURE, [1.0; 4]);
            assert!(!seen.is_empty(), "{kind}");
            assert_eq!(seen, one.at(12.5, &PICTURE, [1.0; 4]), "{kind}");
            assert_ne!(seen, one.at(12.6, &PICTURE, [1.0; 4]), "{kind}");
            let other = Particles { seed: 1, ..one };
            assert_ne!(seen, other.at(12.5, &PICTURE, [1.0; 4]), "{kind}");
        }
    }

    #[test]
    fn nothing_appears_in_the_middle_of_the_picture() {
        // From one picture to the next each is where it goes, or it was out of sight.
        for kind in KINDS {
            let one = Particles {
                wind: [40.0, 0.0],
                ..of(kind)
            };
            let mut habit = one.kind.habit();
            habit.leaves = false;
            let count = 40;
            for step in 0..2000 {
                let time = f64::from(step) * 0.01;
                for at in 0..count {
                    let look =
                        |time| one.speck(&habit, at, count, time, &PICTURE, 1.0, false, [1.0; 4]);
                    let (Some(was), Some(is)) = (look(time), look(time + 0.01)) else {
                        continue;
                    };
                    let far = (was.middle[0] - is.middle[0]).hypot(was.middle[1] - is.middle[1]);
                    let half = was.size / 2.0;
                    let hidden = |speck: &Speck| {
                        [0, 1].into_iter().any(|axis| {
                            let (at, side) = (speck.middle[axis], PICTURE.size[axis]);
                            at + half < 30.0 || at - half > side - 30.0
                        })
                    };
                    assert!(
                        far < 30.0 || hidden(&was) && hidden(&is),
                        "{kind} {was:?} {is:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn those_in_a_box_stay_there() {
        let window = Space {
            size: [300.0, 200.0],
            whole: false,
            ..PICTURE
        };
        for kind in KINDS {
            let one = Particles {
                reach: Reach::Within,
                amount: 5.0,
                ..of(kind)
            };
            for speck in one.at(33.3, &window, [1.0; 4]) {
                let [x, y] = speck.middle;
                assert!(
                    (0.0..=300.0).contains(&x) && (0.0..=200.0).contains(&y),
                    "{kind}"
                );
            }
        }
        let fire = of("sparks").at(33.3, &window, [1.0; 4]);
        assert!(fire.iter().any(|speck| speck.middle[1] < 0.0));
    }

    #[test]
    fn the_author_decides_how_many_how_large_and_where_to() {
        let seen = |one: Particles, time| one.at(time, &PICTURE, [1.0; 4]);
        let one = of("own");
        assert_eq!(seen(one, 1.0).len(), 60);
        assert_eq!(seen(Particles { amount: 2.0, ..one }, 1.0).len(), 120);
        assert!(seen(Particles { amount: 0.0, ..one }, 1.0).is_empty());
        assert_eq!(
            seen(Particles { amount: 1e9, ..one }, 1.0).len(),
            MOST as usize
        );
        assert_eq!(seen(Particles { size: 2.0, ..one }, 1.0)[0].size, 48.0);
        // Without a speed of their own they go where the wind goes.
        let blown = Particles {
            speed: 0.0,
            wind: [100.0, 0.0],
            ..one
        };
        let (was, is) = (seen(blown, 1.0), seen(blown, 1.1));
        let right = was
            .iter()
            .zip(&is)
            .filter(|(was, is)| is.middle[1] == was.middle[1] && is.middle[0] > was.middle[0]);
        assert!(right.count() > 55);
    }

    #[test]
    fn a_tint_takes_the_place_of_their_colours() {
        let seen = |tint| of("leaves").at(1.0, &PICTURE, tint)[0].color;
        assert!(seen([1.0; 4])[2] < 0.3);
        assert_eq!(seen([0.0, 0.0, 1.0, 0.5]), [0.0, 0.0, 1.0, 0.5]);
        assert!(
            of("leaves")
                .at(1.0, &PICTURE, [1.0, 1.0, 1.0, 0.0])
                .is_empty()
        );
    }

    #[test]
    fn strange_numbers_do_no_harm() {
        for number in [f32::MAX, -1e6, 0.0, 1e-20] {
            let one = Particles {
                amount: 0.1,
                speed: number,
                size: number,
                sway: number,
                spin: number,
                wind: [number; 2],
                ..of("leaves")
            };
            one.at(1e6, &PICTURE, [1.0; 4]);
        }
        let none = Space {
            size: [0.0, -5.0],
            ..PICTURE
        };
        assert!(of("rain").at(1.0, &none, [1.0; 4]).is_empty());
    }
}
