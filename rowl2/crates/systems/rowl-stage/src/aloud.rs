//! What a player hears who does not see the picture: the same game as a list of texts and buttons,
//! for the program of the system that reads the screen aloud or writes it in Braille.

use std::hash::{DefaultHasher, Hash, Hasher};

use rowl_frame::Rect;
use rowl_platform::reader::PartKind;
use rowl_schema::Value;
use rowl_ui::{Action, Key, Kind};

use crate::panel::Read;
use crate::play::Play;
use crate::screen::{ScreenPart, ScreenView};
use crate::talk::component;

/// With more texts than this outside of its buttons a screen is not read by itself; only its first
/// one is, which tells where the player is.
const FEW: usize = 4;

/// What pressing something does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Goal {
    Nothing,
    /// The story goes on.
    Next,
    /// An option, counted among those that can be chosen.
    Option(usize),
    /// A button over the story.
    Does(Action),
    /// A part of the screen that is open.
    Part(Key),
}

/// Something that is read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Heard {
    pub id: u64,
    pub kind: PartKind,
    pub name: String,
    pub about: String,
    /// Where it is on the picture.
    pub area: Rect,
    pub enabled: bool,
    /// It is read by itself when it comes or changes.
    pub live: bool,
    /// The keys are at it.
    pub chosen: bool,
    pub goal: Goal,
}

/// The same number for the same thing as long as it is there. 0 is the window.
pub(crate) fn number(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish().max(1)
}

impl Heard {
    pub(crate) fn text(id: u64, name: String, area: Rect) -> Self {
        Self {
            id,
            kind: PartKind::Text,
            name,
            about: String::new(),
            area,
            enabled: true,
            live: false,
            chosen: false,
            goal: Goal::Nothing,
        }
    }
}

/// A part of a screen. `layer` tells the screens from each other.
pub(crate) fn part(layer: &str, own: ScreenPart, goal: Goal) -> Heard {
    let at = match own.value {
        Some(Value::Float(at)) => at as f32,
        _ => 0.0,
    };
    let kind = match own.kind {
        Kind::Panel | Kind::Text => PartKind::Text,
        Kind::Image => PartKind::Image,
        Kind::Button => PartKind::Button,
        Kind::Check => PartKind::Check(own.value == Some(Value::Bool(true))),
        Kind::Slider => PartKind::Slider(at),
        Kind::Meter => PartKind::Meter(at),
    };
    Heard {
        kind,
        enabled: own.enabled || !own.kind.takes(),
        chosen: own.chosen,
        goal,
        ..Heard::text(
            number((layer, own.key.part, &own.key.rows)),
            own.name,
            own.area,
        )
    }
}

/// A screen that is open over everything else.
pub(crate) fn menu(name: &str, view: &ScreenView) -> Vec<Heard> {
    let parts = view.parts().into_iter().map(|own| {
        let goal = match own.kind.takes() {
            true => Goal::Part(own.key.clone()),
            false => Goal::Nothing,
        };
        part(name, own, goal)
    });
    let mut parts: Vec<Heard> = parts.collect();
    let texts = parts.iter().filter(|own| own.kind == PartKind::Text);
    let most = if texts.count() <= FEW { FEW } else { 1 };
    let texts = parts.iter_mut().filter(|own| own.kind == PartKind::Text);
    texts.take(most).for_each(|own| own.live = true);
    parts
}

/// What the author says about the pictures of the scene.
pub(crate) fn pictures(play: &Play) -> Vec<Heard> {
    let story = play.story();
    let Some((scene, view)) = story.and_then(|story| Some((story.scene()?, play.view()?))) else {
        return Vec::new();
    };
    let seen = view.sprites.iter().filter(|own| own.color[3] > 0.0);
    let heard = seen.filter_map(|sprite| {
        let id = sprite.object?;
        let object = scene.doc().objects.iter().find(|own| own.id == id)?;
        let mut parts = object.components.iter();
        let part = parts.find(|own| own.type_name.as_str() == "rowl.sprite")?;
        let (data, area) = component(scene, part.id)?;
        let data = Read(Some(data));
        let about = play.told(data.id("about_content_id"), data.text("about"));
        let about = about.trim();
        (!about.is_empty()).then(|| Heard {
            kind: PartKind::Image,
            live: true,
            ..Heard::text(number(("picture", id)), about.to_owned(), area)
        })
    });
    heard.collect()
}
