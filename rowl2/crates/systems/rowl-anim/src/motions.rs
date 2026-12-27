use std::collections::BTreeMap;

use rowl_frame::{Color, Filter};
use rowl_util::Id;

use crate::curve::Curve;
use crate::flipbook::Flipbook;
use crate::particles::Particles;
use crate::shake::Shake;
use crate::track::Animation;

/// What a script can change little by little.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs, reason = "the fields of the components have these names")]
pub enum Part {
    Position,
    Scale,
    Rotation,
    Opacity,
    /// The colour, but not how solid it is.
    Tint,
    CameraPosition,
    CameraZoom,
    CameraRotation,
}

impl Part {
    /// The part that a field stands for, as `rowl.transform.position`.
    pub fn read(field: &str) -> Option<Self> {
        Some(match field {
            "rowl.transform.position" => Part::Position,
            "rowl.transform.scale" => Part::Scale,
            "rowl.transform.rotation" => Part::Rotation,
            "rowl.sprite.opacity" => Part::Opacity,
            "rowl.sprite.tint" => Part::Tint,
            "rowl.camera.position" => Part::CameraPosition,
            "rowl.camera.zoom" => Part::CameraZoom,
            "rowl.camera.rotation" => Part::CameraRotation,
            _ => return None,
        })
    }
}

/// A change that takes its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    /// Grows with every change.
    pub number: u64,
    /// The value before; what the part does not need is 0.
    pub from: [f32; 3],
    /// 0 is at once.
    pub seconds: f32,
    /// How it moves.
    pub curve: Curve,
}

/// How a scene takes the place of another, or how an object comes and goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Through a colour. An object becomes solid.
    Fade,
    /// The old picture becomes clear.
    Dissolve,
    /// An edge moves across.
    Wipe,
    /// A round hole grows.
    Iris,
    /// The new picture comes in over the old one.
    Slide,
    /// The new picture pushes the old one out.
    Push,
    /// The old picture goes out and uncovers the new one.
    Uncover,
    /// The old picture falls apart into blocks.
    Blocks,
    /// The old picture shrinks into the middle.
    Shrink,
    /// A flash of light hides the change.
    Flash,
}

impl Effect {
    /// Reads the name of an effect, as `fade`.
    pub fn read(text: &str) -> Option<Self> {
        Some(match text {
            "fade" => Effect::Fade,
            "dissolve" => Effect::Dissolve,
            "wipe" => Effect::Wipe,
            "iris" => Effect::Iris,
            "slide" => Effect::Slide,
            "push" => Effect::Push,
            "uncover" => Effect::Uncover,
            "blocks" => Effect::Blocks,
            "shrink" => Effect::Shrink,
            "flash" => Effect::Flash,
            _ => return None,
        })
    }
}

/// Where something moves to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    /// To the left.
    #[default]
    Left,
    /// To the right.
    Right,
    /// Up.
    Up,
    /// Down.
    Down,
}

impl Direction {
    /// Reads `left`, `right`, `up` or `down`; anything else is left.
    pub fn read(text: &str) -> Self {
        match text {
            "right" => Direction::Right,
            "up" => Direction::Up,
            "down" => Direction::Down,
            _ => Direction::Left,
        }
    }

    /// One step that way, on a picture whose origin is at the top left.
    pub fn step(self) -> [f32; 2] {
        match self {
            Direction::Left => [-1.0, 0.0],
            Direction::Right => [1.0, 0.0],
            Direction::Up => [0.0, -1.0],
            Direction::Down => [0.0, 1.0],
        }
    }
}

/// An effect and how it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    /// What is seen.
    pub effect: Effect,
    /// In seconds, more than 0.
    pub duration: f32,
    /// Where it moves to.
    pub direction: Direction,
    /// How fast it is when.
    pub curve: Curve,
    /// The colour it goes through.
    pub color: Color,
}

impl Change {
    /// How far it is after so many seconds, from 0 to 1.
    pub fn at(&self, time: f32) -> f32 {
        self.curve.at(time / self.duration).clamp(0.0, 1.0)
    }
}

/// How the camera gets to its new place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraMove {
    /// Seconds until it looks at the new place, and until it is turned.
    pub pan: f32,
    /// Seconds until it is as near as it should be.
    pub zoom: f32,
    /// How fast it is when.
    pub curve: Curve,
    /// It shakes when the scene begins.
    pub shake: Option<Shake>,
}

/// Light that fades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash {
    /// Its colour.
    pub color: Color,
    /// In seconds.
    pub duration: f32,
    /// From 0 to 1.
    pub intensity: f32,
}

impl Flash {
    /// How solid it is after so many seconds.
    pub fn at(&self, time: f32) -> f32 {
        if time >= 0.0 && time < self.duration {
            let left = 1.0 - time / self.duration;
            left * left * self.intensity
        } else {
            0.0
        }
    }
}

/// A colour over the whole scene. How solid it is stands in the colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint(pub Color);

/// The edges of the picture are darker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vignette {
    /// How solid it is at the corners stands in the colour.
    pub color: Color,
    /// How far from the middle it begins, as a part of the way to the edge.
    pub radius: f32,
}

/// Who an object is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Role {
    /// The document of the character.
    pub definition: Option<Id>,
    /// Its expressions, the later ones over the earlier ones, with commas in between.
    pub expression: String,
}

/// How the video of an object is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Video {
    /// It begins again at its end.
    pub looped: bool,
    /// How loud its sound is, from 0 to 1.
    pub gain: f32,
    /// The story goes on when it is over.
    pub goes_on: bool,
    /// The player may go on before.
    pub skip: bool,
}

impl Default for Video {
    /// As a picture that moves: without a word of its author, it is a part of the scene.
    fn default() -> Self {
        Self {
            looped: true,
            gain: 0.0,
            goes_on: false,
            skip: true,
        }
    }
}

/// What moves in the scene that is shown. A resource that [`AnimModule`](crate::AnimModule)
/// keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Motions {
    /// How this scene took the place of the one before.
    pub transition: Option<Change>,
    /// A flash as the scene begins.
    pub flash: Option<Flash>,
    /// A colour over everything.
    pub tint: Option<Tint>,
    /// Darker edges.
    pub vignette: Option<Vignette>,
    /// The whole scene is seen through this.
    pub filter: Filter,
    /// How the camera moves.
    pub camera: CameraMove,
    /// How objects come.
    pub enter: BTreeMap<Id, Change>,
    /// How objects go.
    pub exit: BTreeMap<Id, Change>,
    /// How objects move while they are there.
    pub animations: BTreeMap<Id, Animation>,
    /// Objects whose image is one of several.
    pub flipbooks: BTreeMap<Id, Flipbook>,
    /// Objects with a video that is not just a picture that moves.
    pub videos: BTreeMap<Id, Video>,
    /// Objects that are many small things.
    pub particles: BTreeMap<Id, Particles>,
    /// Objects that are characters.
    pub characters: BTreeMap<Id, Role>,
    /// What scripts changed in this scene and since the last frames. Only a new one, by its
    /// number, begins to move.
    pub glides: BTreeMap<(Part, Id), Glide>,
    /// How often scripts asked for a shake, and for a flash, in this scene.
    pub bursts: [u64; 2],
}
