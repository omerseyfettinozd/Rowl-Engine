//! Characters as their authors made them: any number of layers, and expressions that change some
//! of them. All names are up to the author.

use rowl_anim::{Blink, Flipbook, Repeat, Role};
use rowl_frame::Color;
use rowl_schema::{ProjectFile, ProjectSet, Value};
use rowl_story::StoryScene;
use rowl_util::Id;

use crate::panel::{Read, fields, teller};
use crate::play::Play;
use crate::talk::component;

/// Pictures of a sequence that are made ready before they are seen.
pub(crate) const AHEAD: u32 = 8;

/// What a layer shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub image: String,
    pub opacity: f32,
    pub shift: [f32; 2],
    pub book: Option<Flipbook>,
    /// Shown in turn while the character speaks.
    pub talk: Vec<String>,
    pub talk_fps: f32,
    /// Shown in turn now and then.
    pub blinks: Vec<String>,
    pub blink: Blink,
}

/// How a character looks because of who speaks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Manner {
    pub color: Color,
    pub scale: f32,
    pub shift: [f32; 2],
    /// It goes up and down by so many pixels, so often in a second, while it speaks.
    pub bob: [f32; 2],
}

/// A character in a scene.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cast {
    pub definition: Id,
    /// From the back to the front.
    pub layers: Vec<(String, Look)>,
    pub speaking: Manner,
    pub quiet: Manner,
    /// Seconds from one manner to the other.
    pub turn: f32,
    /// Seconds from one expression to the next.
    pub blend: f32,
}

/// Who speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Voice {
    /// Nobody; it is only told.
    #[default]
    Nobody,
    /// Somebody without a character.
    Somebody,
    /// This character.
    Of(Id),
}

fn images(value: &[Value]) -> Vec<String> {
    let texts = value.iter().filter_map(|value| match value {
        Value::Text(text) if !text.is_empty() => Some(text.clone()),
        _ => None,
    });
    texts.collect()
}

/// A picture, or everything about what a layer shows. Nothing is a layer that is not there.
fn look(value: Option<&Value>, calm: bool) -> Option<Look> {
    let (image, more) = match value? {
        Value::Text(image) => (image.as_str(), Read(None)),
        Value::Map(_) => {
            let more = fields(value);
            (more.text("image"), more)
        }
        _ => return None,
    };
    if image.is_empty() {
        return None;
    }
    let blinks = images(more.list("blink"));
    Some(Look {
        image: image.to_owned(),
        opacity: more.number("opacity", 1.0).clamp(0.0, 1.0),
        shift: more.pair("shift"),
        book: more
            .get("flipbook")
            .and_then(Flipbook::read)
            .map(|book| if calm { held(book) } else { book }),
        talk: images(more.list("talk")),
        talk_fps: more.number("talk_fps", 10.0).clamp(0.1, 60.0),
        blink: Blink {
            count: blinks.len() as u32,
            fps: more.number("blink_fps", 15.0).clamp(0.1, 60.0),
            every: more.number("blink_every", 4.0),
        },
        blinks,
    })
}

/// A sequence that shows only the picture it rests on.
pub(crate) fn held(book: Flipbook) -> Flipbook {
    Flipbook {
        start: book.rest(),
        fps: 0.0,
        repeat: Repeat::Again,
        ..book
    }
}

impl Default for Manner {
    fn default() -> Self {
        Self {
            color: [1.0; 4],
            scale: 1.0,
            shift: [0.0; 2],
            bob: [0.0, 1.0],
        }
    }
}

impl Manner {
    fn read(value: &Read<'_>, calm: bool) -> Self {
        let mut color = value.color("tint", "#ffffff");
        color[3] *= value.number("opacity", 1.0).clamp(0.0, 1.0);
        let bob = if calm { 0.0 } else { value.number("bob", 0.0) };
        Self {
            color,
            scale: value.number("scale", 1.0).max(0.0),
            shift: value.pair("shift"),
            bob: [bob, value.number("bob_speed", 4.0).clamp(0.0, 60.0)],
        }
    }

    /// Between this and another one, `part` of the way.
    pub fn toward(&self, other: &Self, part: f32) -> Self {
        if part >= 1.0 {
            return *other;
        }
        let mix = |from: f32, to: f32| from + (to - from) * part;
        let two = |from: [f32; 2], to: [f32; 2]| [mix(from[0], to[0]), mix(from[1], to[1])];
        Self {
            color: std::array::from_fn(|at| mix(self.color[at], other.color[at])),
            scale: mix(self.scale, other.scale),
            shift: two(self.shift, other.shift),
            bob: [mix(self.bob[0], other.bob[0]), other.bob[1]],
        }
    }
}

impl Cast {
    /// A character with its expressions, and with one that a line asks for over them.
    pub fn new(project: &ProjectSet, role: &Role, line: &str, calm: bool) -> Option<Self> {
        let definition = role.definition?;
        let ProjectFile::Character(known) = project.file(project.path_of(definition)?)? else {
            return None;
        };
        let known = Read(Some(&known.extra));
        let layers = known.list("layers").iter().map(|layer| fields(Some(layer)));
        let mut layers: Vec<_> = layers
            .map(|layer| {
                let image = layer.get("image").and(layer.0);
                let value = image.map(|all| Value::Map(all.clone()));
                (layer.text("name").to_owned(), look(value.as_ref(), calm))
            })
            .collect();
        let expressions = fields(known.get("expressions"));
        for name in role.expression.split(',').chain(line.split(',')) {
            for (layer, shown) in &mut layers {
                let expression = fields(expressions.get(name.trim()));
                if let Some(value) = expression.get(layer) {
                    *shown = look(Some(value), calm);
                }
            }
        }
        let shown = layers.into_iter();
        let manner = |name| Manner::read(&fields(known.get(name)), calm);
        Some(Self {
            definition,
            layers: shown
                .filter_map(|(name, look)| Some((name, look?)))
                .collect(),
            speaking: manner("speaking"),
            quiet: manner("quiet"),
            turn: known.number("turn", 0.2).clamp(0.0, 60.0),
            blend: known.number("blend", 0.15).clamp(0.0, 60.0),
        })
    }

    /// How it looks while somebody speaks.
    pub fn manner(&self, voice: Voice) -> Manner {
        match voice {
            Voice::Nobody => Manner::default(),
            Voice::Of(id) if id == self.definition => self.speaking,
            _ => self.quiet,
        }
    }
}

impl Look {
    /// Every picture that it may show soon.
    pub fn images(&self, time: f32, ahead: u32) -> impl Iterator<Item = String> + '_ {
        let all = self.talk.iter().chain(&self.blinks).cloned();
        files(&self.image, self.book.as_ref(), time, ahead).chain(all)
    }
}

/// The files with the pictures that come next.
pub(crate) fn files(
    image: &str,
    book: Option<&Flipbook>,
    time: f32,
    ahead: u32,
) -> impl Iterator<Item = String> + use<> {
    let image = image.to_owned();
    let book = book.filter(|book| !book.is_sheet()).copied();
    let count = match book {
        Some(book) if book.fps > 0.0 => ahead,
        _ => 0,
    };
    // Where it stays is seen at once by a player who skips or comes back.
    let end = book.filter(|book| book.repeat == Repeat::Once);
    let end = end.map(|book| book.file(&image, book.rest()));
    let soon = (0..=count).map(move |step| match book {
        Some(book) => {
            let later = if step == 0 {
                0.0
            } else {
                step as f32 / book.fps
            };
            book.file(&image, book.at(time + later))
        }
        None => image.clone(),
    });
    soon.chain(end)
}

/// Who says a line, among those with these documents.
fn voice(project: &ProjectSet, data: &Read<'_>, known: &[Id]) -> Voice {
    if let Some(id) = data.id("speaker_character") {
        return Voice::Of(id);
    }
    let name = data.text("speaker");
    if name.is_empty() {
        return Voice::Nobody;
    }
    let named = |id: &&Id| {
        let file = project.path_of(**id).and_then(|path| project.file(path));
        matches!(file, Some(ProjectFile::Character(known)) if known.name == name)
    };
    known
        .iter()
        .find(named)
        .map_or(Voice::Somebody, |id| Voice::Of(*id))
}

/// Who speaks now, and the expressions that the lines so far have asked for.
pub(crate) fn now(play: &Play, known: &[Id]) -> (Voice, Vec<(Id, String)>) {
    let story = play.story().filter(|_| play.playing());
    let Some((scene, now)) = story.and_then(|story| story.scene().zip(story.line())) else {
        return (Voice::Nobody, Vec::new());
    };
    let until = scene.lines.iter().position(|line| line == now);
    let mut last = Voice::Nobody;
    let mut asked: Vec<(Id, String)> = Vec::new();
    for (who, expression) in lines(play.project(), scene, known).take(until.map_or(0, |at| at + 1))
    {
        last = who;
        if let (Voice::Of(id), false) = (who, expression.is_empty()) {
            asked.retain(|(known, _)| *known != id);
            asked.push((id, expression.to_owned()));
        }
    }
    (last, asked)
}

fn lines<'a>(
    project: &'a ProjectSet,
    scene: &'a StoryScene,
    known: &'a [Id],
) -> impl Iterator<Item = (Voice, &'a str)> {
    scene.lines.iter().map(|line| {
        let Some((data, _)) = component(scene, line.component) else {
            return (Voice::Nobody, "");
        };
        let data = Read(Some(data));
        let own = fields(data.list("lines").get(line.index));
        let who = voice(project, &teller(&data, line.index), known);
        (who, own.text("expression"))
    })
}

/// Every image that a scene shows at first or because of its lines.
pub(crate) fn images_of(project: &ProjectSet, scene: &StoryScene) -> Vec<String> {
    let parts = || {
        let objects = scene.doc().objects.iter();
        let parts = objects.flat_map(|object| &object.components);
        parts.map(|part| (part.type_name.as_str(), Read(Some(&part.data))))
    };
    let of = |wanted| parts().filter(move |(name, _)| *name == wanted);
    let mut images = Vec::new();
    for (_, sprite) in of("rowl.sprite") {
        let book = sprite.get("flipbook").and_then(Flipbook::read);
        images.extend(files(sprite.text("image"), book.as_ref(), 0.0, AHEAD));
    }
    let roles = of("rowl.character").map(|(_, data)| Role {
        definition: data.id("definition"),
        expression: data.text("expression").to_owned(),
    });
    let roles: Vec<_> = roles.collect();
    let known: Vec<_> = roles.iter().filter_map(|role| role.definition).collect();
    for role in &roles {
        let asked = lines(project, scene, &known);
        let asked = asked.filter(|(who, _)| role.definition.map(Voice::Of) == Some(*who));
        for expression in std::iter::once("").chain(asked.map(|(_, expression)| expression)) {
            let cast = Cast::new(project, role, expression, false);
            let layers = cast.into_iter().flat_map(|cast| cast.layers);
            images.extend(layers.flat_map(|(_, look)| look.images(0.0, AHEAD).collect::<Vec<_>>()));
        }
    }
    images.retain(|image| !image.is_empty());
    images
}
