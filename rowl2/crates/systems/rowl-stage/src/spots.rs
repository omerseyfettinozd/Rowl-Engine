//! Places in the scene that the player can choose: `rowl.hotspot`.

use rowl_frame::{Color, Quad, Rect, Transform};
use rowl_render::Sprite;
use rowl_schema::Object;
use rowl_story::{Shown, StoryScene};
use rowl_util::Id;

use crate::motion::Placed;
use crate::panel::Read;
use crate::play::Play;

const HOTSPOT: &str = "rowl.hotspot";

/// When a place can be seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Show {
    /// While somebody points at it.
    Pointed,
    Always,
    /// Players have to find it. Who uses keys still sees where they are.
    Never,
}

/// A place that can be chosen now, or one that the player sees but cannot choose.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    pub object: Id,
    /// Where that is without an image.
    pub sprite: Sprite,
    /// Its place among the options that can be chosen.
    pub open: Option<usize>,
    /// Nothing happens there yet: the player has to use an item, or holds one for another place.
    pub waits: bool,
    /// It looks as if it cannot be chosen.
    pub shut: bool,
    /// What it is called.
    pub name: String,
    /// The same for who only hears it, also when the author gave it no name.
    pub said: String,
    show: Show,
    color: Color,
    radius: f32,
}

/// How the player looks at the places.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Eye {
    /// They point at it, or are there with a key.
    pub pointed: bool,
    pub by_key: bool,
    /// They want to see all of them.
    pub all: bool,
    pub high_contrast: bool,
}

/// An object without an image, as if it had one.
fn sprite(object: &Object) -> Sprite {
    let mut parts = object.components.iter();
    let place = parts.find(|part| part.type_name.as_str() == "rowl.transform");
    let place = Read(place.map(|place| &place.data));
    Sprite {
        object: Some(object.id),
        layer: place.number("layer", 0.0) as i64,
        image: String::new(),
        position: place.pair("position"),
        size: place.pair("size"),
        scale: place.number("scale", 1.0),
        rotation: place.number("rotation", 0.0),
        fit: rowl_render::Fit::Cover,
        color: [1.0; 4],
        parallax: [1.0; 2],
    }
}

/// All objects of a scene that are such places, whether they can be chosen now or not.
pub(crate) fn sprites(scene: &StoryScene) -> impl Iterator<Item = (Id, Sprite)> {
    let options = scene.choice.iter().flat_map(|choice| &choice.options);
    let spots = options.filter(|option| option.is_spot);
    spots.filter_map(|spot| {
        let (object, _) = find(scene, spot.id)?;
        Some((object.id, sprite(object)))
    })
}

fn find(scene: &StoryScene, id: Id) -> Option<(&Object, Read<'_>)> {
    let objects = scene.doc().objects.iter();
    objects.into_iter().find_map(|object| {
        let mut parts = object.components.iter();
        let part = parts.find(|part| part.id == id && part.type_name.as_str() == HOTSPOT)?;
        Some((object, Read(Some(&part.data))))
    })
}

/// The places that are there now. `open` counts the options before them that can be chosen, and
/// `hand` is the item that the player holds.
pub(crate) fn places(play: &Play, mut open: usize, hand: Option<&str>) -> Vec<Place> {
    let mut places = Vec::new();
    let story = play.story();
    let Some((scene, options)) = story.and_then(|story| Some((story.scene()?, story.menu()?)))
    else {
        return places;
    };
    for (option, shown) in options.filter(|(option, _)| option.is_spot) {
        let is_open = play.is_open(shown);
        if !is_open && shown != Shown::Locked {
            continue;
        }
        let number = is_open.then_some(open);
        open += usize::from(is_open);
        let Some((object, data)) = find(scene, option.id) else {
            continue;
        };
        let mut name = play.told(data.id("content_id"), data.text("text"));
        let hint = data.text("locked_hint");
        let by_itself = data.yes("by_itself", false);
        // One that opened because nothing else did needs nothing.
        let need = option.needs.as_deref();
        let need = need.filter(|item| story.is_some_and(|story| story.carries(item)));
        let missing = need.is_some() && !by_itself;
        let waits = is_open
            && match hand {
                Some(_) => hand != need,
                None => missing,
            };
        // Who holds something is not told where it belongs.
        let shut = !is_open || missing && hand.is_none();
        if (shut || waits && missing) && !hint.trim().is_empty() {
            name = play.told(data.id("locked_hint_content_id"), hint);
        }
        places.push(Place {
            object: object.id,
            sprite: sprite(object),
            open: number,
            waits,
            shut,
            said: match name.trim() {
                "" => object.name.clone(),
                name => name.to_owned(),
            },
            name,
            show: match data.text("show") {
                "always" => Show::Always,
                "never" => Show::Never,
                _ => Show::Pointed,
            },
            color: data.color("color", "#38BDF8"),
            radius: data.number("radius", 12.0).max(0.0),
        });
    }
    places
}

impl Place {
    /// Whether something happens there now.
    pub fn can_be_chosen(&self) -> bool {
        self.open.is_some() && !self.waits
    }

    /// Whether it is to be seen.
    pub fn is_seen(&self, eye: Eye) -> bool {
        eye.all
            || eye.by_key
            || match self.show {
                Show::Pointed => eye.pointed,
                Show::Always => true,
                Show::Never => false,
            }
    }

    /// Its edge, and its ground while somebody points at it.
    pub fn draw(&self, placed: &Placed, eye: Eye, unit: f32, quads: &mut Vec<Quad>) {
        let mut edge = self.color;
        if eye.high_contrast {
            edge = [1.0; 4];
        }
        if self.shut {
            edge[3] *= 0.4;
        }
        let mut ground = edge;
        ground[3] *= 0.18;
        let shape = Quad {
            transform: placed.shown,
            radius: self.radius.min(placed.area.w.min(placed.area.h) / 2.0),
            ..Quad::plain(placed.area, ground)
        };
        if eye.pointed {
            quads.push(shape.clone());
        }
        // As wide on the picture however much the place itself is scaled.
        let [a, b, ..] = placed.shown.0;
        let scale = a.hypot(b).max(0.01);
        let wide = if eye.pointed { 4.0 } else { 2.5 };
        // Something dark inside of it, so that it is seen on every image.
        quads.push(Quad {
            color: [0.0, 0.0, 0.0, 0.5 * edge[3]],
            ring: 2.0 * wide * unit / scale,
            ..shape.clone()
        });
        quads.push(Quad {
            color: edge,
            ring: wide * unit / scale,
            ..shape
        });
    }
}

/// The smallest upright box around something that may be turned.
pub(crate) fn around(area: Rect, shown: Transform) -> Rect {
    let Rect { x, y, w, h } = area;
    let corners = [[x, y], [x + w, y], [x, y + h], [x + w, y + h]].map(|at| shown.apply(at));
    let side = |axis: usize| {
        let least = corners
            .iter()
            .map(|at| at[axis])
            .fold(f32::INFINITY, f32::min);
        let most = corners
            .iter()
            .map(|at| at[axis])
            .fold(f32::NEG_INFINITY, f32::max);
        (least, most)
    };
    let ((left, right), (top, end)) = (side(0), side(1));
    Rect::new(left, top, right - left, end - top)
}
