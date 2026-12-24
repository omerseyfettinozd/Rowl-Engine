//! Boxes with a text in them, as styles and screens describe them.

use std::collections::BTreeMap;

use rowl_frame::{Color, Quad, Rect, TextureId, color};
use rowl_schema::Value;
use rowl_text::{Align, Look, Markup, TextBlock, Typesetter};
use rowl_util::Id;

use crate::play::Play;
use crate::settings::Settings;

/// How far letters shrink so that a long text stays in its box.
const SHRINK: [f32; 6] = [1.0, 0.9, 0.8, 0.7, 0.6, 0.5];

pub(crate) type Fields = BTreeMap<String, Value>;

/// Values as they stand in the files, with something to fall back on.
pub(crate) struct Read<'a>(pub Option<&'a Fields>);

impl<'a> Read<'a> {
    pub fn get(&self, name: &str) -> Option<&'a Value> {
        self.0?.get(name)
    }

    pub fn number(&self, name: &str, default: f32) -> f32 {
        let number = match self.get(name) {
            Some(Value::Int(number)) => *number as f32,
            Some(Value::Float(number)) => *number as f32,
            _ => default,
        };
        if number.is_finite() { number } else { default }
    }

    pub fn text(&self, name: &str) -> &'a str {
        match self.get(name) {
            Some(Value::Text(text)) => text,
            _ => "",
        }
    }

    pub fn yes(&self, name: &str, default: bool) -> bool {
        match self.get(name) {
            Some(Value::Bool(yes)) => *yes,
            _ => default,
        }
    }

    pub fn color(&self, name: &str, default: &str) -> Color {
        let read = color(self.text(name)).or_else(|| color(default));
        read.unwrap_or([1.0; 4])
    }

    pub fn id(&self, name: &str) -> Option<Id> {
        self.text(name).parse().ok()
    }

    pub fn pair(&self, name: &str) -> [f32; 2] {
        let Some(Value::List(pair)) = self.get(name) else {
            return [0.0; 2];
        };
        [0, 1].map(|at| match pair.get(at) {
            Some(Value::Int(number)) => *number as f32,
            Some(Value::Float(number)) => *number as f32,
            _ => 0.0,
        })
    }

    pub fn list(&self, name: &str) -> &'a [Value] {
        match self.get(name) {
            Some(Value::List(list)) => list,
            _ => &[],
        }
    }
}

/// Where it says who speaks: at the line itself, or for all lines at their box.
pub(crate) fn teller<'a>(data: &Read<'a>, line: usize) -> Read<'a> {
    let own = fields(data.list("lines").get(line));
    let named = own.id("speaker_character").is_some() || !own.text("speaker").is_empty();
    if named { own } else { Read(data.0) }
}

pub(crate) fn fields(value: Option<&Value>) -> Read<'_> {
    match value {
        Some(Value::Map(map)) => Read(Some(map)),
        _ => Read(None),
    }
}

pub(crate) const BLACK: Color = [0.0, 0.0, 0.0, 1.0];
pub(crate) const WHITE: Color = [1.0; 4];
/// White letters can be read on it as well as on black.
pub(crate) const CHOSEN_CLEAR: Color = [0.0, 0.25, 0.6, 1.0];

/// How large letters are tried, the wanted size first.
pub(crate) fn sizes(wanted: f32) -> impl Iterator<Item = f32> {
    let larger = (0..10).map(move |step| wanted - step as f32 * 0.1);
    let larger = larger.take_while(|size| *size > 1.0);
    // Who wants small letters does not get them smaller than needed.
    let usual = SHRINK.into_iter().map(move |size| size * wanted.min(1.0));
    larger.chain(usual)
}

/// Colors that the author chose for some words may be hard to read.
pub(crate) fn uncolored(text: &mut Markup) {
    for (_, style) in &mut text.styles {
        style.color = None;
    }
}

/// A box and what is in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Panel {
    pub area: Rect,
    pub fill: Color,
    /// Its color while the pointer is over it.
    pub hover: Color,
    pub edge: Color,
    pub ring: f32,
    pub radius: f32,
    pub image: Option<String>,
    pub text: String,
    pub look: Look,
    /// From the edge to the text, sideways and from above.
    pub space: [f32; 2],
}

pub(crate) fn align(name: &str, default: Align) -> Align {
    match name.to_ascii_lowercase().as_str() {
        // Arabic begins on the right even where the author thought of the left.
        "left" | "start" => Align::Start,
        "center" => Align::Center,
        "right" => Align::Right,
        "justify" => Align::Justify,
        _ => default,
    }
}

pub(crate) fn image(style: &Read<'_>, names: &[&str]) -> Option<String> {
    let mut names = names.iter().map(|name| style.text(name));
    names.find(|name| !name.is_empty()).map(str::to_owned)
}

impl Panel {
    /// The box itself; `picture` finds the texture of its image.
    pub fn draw(
        &self,
        hovered: bool,
        picture: &impl Fn(&str) -> Option<TextureId>,
        quads: &mut Vec<Quad>,
    ) {
        let shape = Quad {
            radius: self.radius,
            ..Quad::plain(self.area, if hovered { self.hover } else { self.fill })
        };
        if let Some(texture) = self.image.as_deref().and_then(picture) {
            let opacity = [1.0, 1.0, 1.0, self.fill[3]];
            quads.push(Quad {
                texture: Some(texture),
                color: opacity,
                ..shape
            });
        } else {
            quads.push(shape.clone());
            if self.ring > 0.0 && self.edge[3] > 0.0 {
                quads.push(Quad {
                    color: self.edge,
                    ring: self.ring,
                    ..shape
                });
            }
        }
    }

    /// Black and white, and nothing shines through.
    pub fn clear(&mut self) {
        self.fill = BLACK;
        self.hover = CHOSEN_CLEAR;
        self.edge = WHITE;
        self.ring = self.ring.max(3.0);
        self.image = None;
        self.look.color = WHITE;
    }

    /// The text, in letters that are small enough for the box.
    pub fn lay_out(&self, setter: &mut Typesetter, play: &Play, room: [f32; 2]) -> TextBlock {
        let mut text = Markup::with_variables(&self.text, |name| play.variable(name));
        let Settings {
            text_scale,
            high_contrast,
            ..
        } = play.settings();
        if high_contrast {
            uncolored(&mut text);
        }
        let mut fitting = |size| {
            let look = Look {
                size: self.look.size * size,
                ..self.look.clone()
            };
            if text_scale == 1.0 {
                return setter.lay_out(&text, &look, room[0]);
            }
            // What the author made larger or smaller stays so.
            let mut text = text.clone();
            for (_, style) in &mut text.styles {
                style.size = style.size.map(|own| own * size);
            }
            setter.lay_out(&text, &look, room[0])
        };
        let mut sizes = sizes(text_scale);
        let mut block = fitting(sizes.next().unwrap_or(1.0));
        for size in sizes {
            if block.size[1] <= room[1] {
                break;
            }
            block = fitting(size);
        }
        block
    }
}
