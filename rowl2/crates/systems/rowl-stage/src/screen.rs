//! A screen of the player, such as the title, as the author made it.

use std::collections::BTreeSet;
use std::fmt;
use std::time::Duration;

use rowl_frame::{Color, ImagePart, Quad, Rect, TextureId, color};
use rowl_render::{Fit, fit};
use rowl_schema::{Screen, ScreenNode, Value};
use rowl_text::{Align, Look, Markup, Show, TextBlock, Typesetter};
use rowl_ui::{Action, Complaint, Data, Key, Kind, Page, Piece, Sheet, Way};

use crate::fonts::Fonts;
use crate::panel::{Read, fields};
use crate::play::words;

/// After the images of the scenes and the letters of what is said.
const LETTERS: u64 = 2 << 32;
/// How solid something is that cannot be used, when its author says nothing about it.
const DISABLED: f32 = 0.5;
/// What is laid over the chosen button when its author says nothing about it.
const CHOSEN: Color = [1.0, 1.0, 1.0, 0.18];
/// Rounding must not break a line that fits.
const SLACK: f32 = 0.01;
/// Wider than any text.
const ENDLESS: f32 = 1e5;

/// The size of a whole picture, and of each image in it that is there.
type Sizes = ([f32; 2], Vec<Option<[u32; 2]>>);

/// What the parts in a part take over from it.
#[derive(Clone, Debug, PartialEq)]
struct Letters {
    look: Look,
    /// Everything in a part fades with it.
    opacity: f32,
    /// It is, or is in, the chosen button.
    chosen: bool,
}

/// What stands in the look of a part. In `hover` and `disabled` there is what changes then.
const NAMES: [&str; 20] = [
    "background",
    "border",
    "border_width",
    "radius",
    "color",
    "font",
    "size",
    "line_height",
    "align",
    "vertical",
    "image",
    "fit",
    "tint",
    "opacity",
    "track",
    "fill",
    "knob",
    "thickness",
    "hover",
    "disabled",
];
const COLORS: [&str; 7] = [
    "background",
    "border",
    "color",
    "tint",
    "track",
    "fill",
    "knob",
];
/// The colors of a slider or check whose author says nothing about them.
const TRACK: Color = [1.0, 1.0, 1.0, 0.2];
const FILL: Color = [0.22, 0.74, 0.97, 1.0];
const KNOB: Color = [1.0; 4];
/// How large they are then.
const SLIDER: [f32; 2] = [240.0, 28.0];
const CHECK: [f32; 2] = [56.0, 30.0];
/// Where the parts are must not change under the pointer.
const FIXED: [&str; 6] = ["font", "size", "line_height", "align", "vertical", "fit"];

/// Whether it is only a `{name}`.
fn stands_for(value: &Value) -> bool {
    let Value::Text(text) = value else {
        return false;
    };
    let name = text.strip_prefix('{').and_then(|it| it.strip_suffix('}'));
    name.is_some_and(|name| !name.is_empty() && !name.contains(['{', '}']))
}

/// What of a look makes no sense.
fn check(look: &Data, state: Option<&str>, complain: &mut dyn FnMut(String)) {
    for (name, value) in look {
        let full = state.map_or_else(|| name.clone(), |state| format!("{state}.{name}"));
        let number = match value {
            Value::Int(_) => true,
            Value::Float(number) => number.is_finite(),
            _ => false,
        };
        let word = |words: &[&str]| matches!(value, Value::Text(text) if words.contains(&&**text));
        let sense = match name.as_str() {
            unknown if !NAMES.contains(&unknown) => {
                complain(format!("there is no look `{full}`"));
                continue;
            }
            "hover" | "disabled" if state.is_none() => {
                if let Value::Map(inner) = value {
                    check(inner, Some(name), complain);
                    continue;
                }
                false
            }
            "hover" | "disabled" => false,
            fixed if state.is_some() && FIXED.contains(&fixed) => {
                complain(format!("the look `{full}` cannot change"));
                continue;
            }
            // It stands for a value that is not known yet.
            _ if stands_for(value) => true,
            name if COLORS.contains(&name) => {
                matches!(value, Value::Text(text) if color(text).is_some())
            }
            "font" | "image" => matches!(value, Value::Text(_)),
            "align" => word(&["start", "left", "center", "right", "justify"]),
            "vertical" => word(&["start", "center", "end"]),
            "fit" => word(&["cover", "contain", "stretch"]),
            _ => number,
        };
        if !sense {
            complain(format!("the look `{full}` has a value that makes no sense"));
        }
    }
}

fn check_all(root: &ScreenNode, complaints: &mut Vec<Complaint>) {
    let mut open = vec![root];
    while let Some(node) = open.pop() {
        let mut complain = |what| {
            complaints.push(Complaint {
                part: node.id,
                what,
            });
        };
        check(&node.look, None, &mut complain);
        open.extend(node.children.iter().rev());
    }
}

fn faded(mut color: Color, opacity: f32) -> Color {
    color[3] *= opacity;
    color
}

fn image<'a>(look: &Read<'a>) -> Option<&'a str> {
    Some(look.text("image")).filter(|name| !name.is_empty())
}

/// Whether the author said how it looks then.
fn has(look: &Data, state: &str) -> bool {
    matches!(look.get(state), Some(Value::Map(_)))
}

/// The look of a part that is chosen or cannot be used.
fn changed(look: &Data, state: &str) -> Option<Data> {
    let Some(Value::Map(changes)) = look.get(state) else {
        return None;
    };
    let mut look = look.clone();
    let changes = changes.iter();
    // A value that is not there changes nothing.
    let changes =
        changes.filter(|(name, value)| !FIXED.contains(&name.as_str()) && **value != Value::Null);
    look.extend(changes.map(|(name, value)| (name.clone(), value.clone())));
    Some(look)
}

/// A screen that is shown.
pub struct ScreenView {
    sheet: Sheet,
    /// The height that it was made for.
    height: Option<f32>,
    /// How large its own units are in the picture.
    unit: f32,
    data: Data,
    page: Page,
    setter: Typesetter,
    /// The text of each piece, and the color it has.
    blocks: Vec<Option<(Color, TextBlock)>>,
    chosen: Option<usize>,
    /// The sizes of the picture and of its images for which everything has its place.
    laid_out: Option<Sizes>,
}

impl fmt::Debug for ScreenView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScreenView")
            .field("page", &self.page)
            .field("chosen", &self.chosen)
            .finish_non_exhaustive()
    }
}

impl ScreenView {
    /// Reads a screen. What cannot work is told, and the rest is shown.
    pub fn new(screen: &Screen, fonts: &Fonts) -> (Self, Vec<Complaint>) {
        let (sheet, mut complaints) = Sheet::new(screen);
        if let Some(root) = &screen.root {
            check_all(root, &mut complaints);
        }
        let new = Self {
            height: screen.height.filter(|it| *it > 0).map(|it| it as f32),
            unit: 1.0,
            page: sheet.page(Data::new()),
            sheet,
            data: Data::new(),
            setter: fonts.setter(LETTERS),
            blocks: Vec::new(),
            chosen: None,
            laid_out: None,
        };
        (new, complaints)
    }

    /// Fills it with values. The chosen button stays chosen while it is there.
    pub fn fill(&mut self, data: Data) {
        if data == self.data {
            return;
        }
        let key: Option<Key> = self.chosen.map(|at| self.page.pieces[at].key.clone());
        self.page = self.sheet.page(data.clone());
        self.data = data;
        self.blocks.clear();
        self.laid_out = None;
        self.chosen = key
            .and_then(|key| self.page.find(&key))
            .filter(|at| self.page.pieces[*at].open());
    }

    /// The pictures it needs.
    pub fn images(&self) -> BTreeSet<&str> {
        let mut images = BTreeSet::new();
        for piece in &self.page.pieces {
            images.extend(image(&Read(Some(&piece.look))));
            for state in ["hover", "disabled"] {
                images.extend(image(&fields(piece.look.get(state))));
            }
        }
        images
    }

    /// What each piece has from those it is in. They come before it.
    fn letters(&self, chosen: Option<usize>) -> Vec<Letters> {
        let mut all: Vec<Letters> = Vec::with_capacity(self.page.pieces.len());
        for (at, piece) in self.page.pieces.iter().enumerate() {
            let mut letters = piece.parent.map_or_else(
                || Letters {
                    look: Look::default(),
                    opacity: 1.0,
                    chosen: false,
                },
                |parent| all[parent].clone(),
            );
            letters.chosen |= chosen == Some(at);
            let state = self.state(piece, letters.chosen);
            let own = Read(Some(state.as_ref().unwrap_or(&piece.look)));
            let look = &mut letters.look;
            if let Some(color) = color(own.text("color")) {
                look.color = color;
            }
            if !own.text("font").is_empty() {
                own.text("font").clone_into(&mut look.font);
            }
            look.size = own.number("size", look.size).clamp(1.0, 1000.0);
            look.line_height = own.number("line_height", look.line_height).clamp(0.1, 10.0);
            let align = if piece.kind == Kind::Button {
                Align::Center
            } else {
                look.align
            };
            look.align = crate::panel::align(own.text("align"), align);
            letters.opacity *= own.number("opacity", 1.0).clamp(0.0, 1.0);
            // Only the outermost one fades, not everything in it once more.
            let around = piece
                .parent
                .is_none_or(|parent| self.page.pieces[parent].enabled);
            if !piece.enabled && around && !has(&piece.look, "disabled") {
                letters.opacity *= DISABLED;
            }
            all.push(letters);
        }
        all
    }

    fn state(&self, piece: &Piece, chosen: bool) -> Option<Data> {
        if !piece.enabled {
            changed(&piece.look, "disabled")
        } else if chosen {
            changed(&piece.look, "hover")
        } else {
            None
        }
    }

    /// Finds out where everything is on a picture of this size. `picture` tells how large a
    /// picture is.
    pub fn lay_out(&mut self, size: [f32; 2], picture: impl Fn(&str) -> Option<[u32; 2]>) {
        let sizes = self.images().into_iter().map(&picture).collect();
        let wanted = Some((size, sizes));
        if self.laid_out == wanted {
            return;
        }
        self.laid_out = wanted;
        self.unit = self.height.map_or(1.0, |height| size[1].max(1.0) / height);
        let size = size.map(|side| side / self.unit);
        let letters = self.letters(None);
        let (page, setter) = (&mut self.page, &mut self.setter);
        page.lay_out(size, |page, at, room| {
            let piece = &page.pieces[at];
            if !piece.text.is_empty() {
                let look = Look {
                    align: Align::Left,
                    ..letters[at].look.clone()
                };
                let text = markup(page, piece);
                let block = setter.lay_out(&text, &look, room.unwrap_or(ENDLESS));
                // Rounded up, so that rounding elsewhere never breaks a line.
                return block.size.map(f32::ceil);
            }
            match piece.kind {
                Kind::Image => {}
                Kind::Slider => return SLIDER,
                Kind::Check => return CHECK,
                Kind::Panel | Kind::Text | Kind::Button => return [0.0; 2],
            }
            let size = image(&Read(Some(&piece.look))).and_then(&picture);
            let [wide, high] = size.map_or([0.0; 2], |size| size.map(|side| side as f32));
            match room {
                Some(room) if room < wide => [room, high * room / wide],
                _ => [wide, high],
            }
        });
        let pieces = self.page.pieces.iter().zip(&letters);
        self.blocks = pieces
            .map(|(piece, letters)| {
                if piece.text.is_empty() {
                    return None;
                }
                let text = markup(&self.page, piece);
                let block = setter.lay_out(&text, &letters.look, piece.inner.w + SLACK);
                Some((letters.look.color, block))
            })
            .collect();
    }

    /// Letters that no font has.
    pub fn missing(&self) -> BTreeSet<char> {
        let blocks = self.blocks.iter().flatten();
        blocks
            .flat_map(|(_, block)| &block.missing)
            .copied()
            .collect()
    }

    /// The pointer is at a place of the picture. Tells whether a button that can be used is there.
    pub fn point(&mut self, place: [f32; 2]) -> bool {
        let at = self.page.at(place.map(|part| part / self.unit));
        let at = at.filter(|at| self.page.pieces[*at].open());
        // Keys go on from where the pointer was.
        self.chosen = at.or(self.chosen);
        at.is_some()
    }

    /// Goes on to another button.
    pub fn go(&mut self, way: Way) {
        self.chosen = self.page.go(self.chosen, way);
    }

    /// What the chosen button does.
    pub fn choose(&self) -> Option<Action> {
        self.page.pieces[self.chosen?].press()
    }

    /// Whether the chosen part is a slider. It does nothing when it is only pressed.
    pub fn slides(&self) -> bool {
        let chosen = self.chosen.map(|at| self.page.pieces[at].kind);
        chosen == Some(Kind::Slider)
    }

    /// What the chosen slider does when a key moves it; `None` when it is no slider, or another
    /// key.
    pub fn slide(&self, way: Way) -> Option<Action> {
        self.page.slide(self.chosen, way)
    }

    /// What the chosen slider does when its knob is put at a place.
    pub fn slide_to(&self, place: [f32; 2]) -> Option<Action> {
        self.page.slide_to(self.chosen, place[0] / self.unit)
    }

    /// Whether letters move all the time.
    pub fn moves(&self) -> bool {
        self.blocks.iter().flatten().any(|(_, block)| block.moves())
    }

    /// Adds it to a picture. `scale` is how many pixels of the window one of the picture has;
    /// `picture` finds a texture and its size.
    pub fn draw(
        &mut self,
        now: Duration,
        scale: f32,
        picture: impl Fn(&str) -> Option<(TextureId, [u32; 2])>,
        quads: &mut Vec<Quad>,
    ) {
        let letters = self.letters(self.chosen);
        self.setter.begin();
        let first = quads.len();
        let scale = scale * self.unit;
        for (at, piece) in self.page.pieces.iter().enumerate() {
            let Letters {
                look: text,
                opacity,
                chosen,
            } = &letters[at];
            let state = self.state(piece, *chosen);
            let look = Read(Some(state.as_ref().unwrap_or(&piece.look)));
            let shape = |color: Color| Quad {
                radius: look.number("radius", 0.0).max(0.0),
                ..Quad::plain(piece.area, faded(color, *opacity))
            };
            let mut fill = |quad: Quad| {
                if quad.color[3] > 0.0 && quad.rect.w > 0.0 && quad.rect.h > 0.0 {
                    quads.push(quad);
                }
            };
            if let Some(color) = color(look.text("background")) {
                fill(shape(color));
            }
            if let Some((texture, size)) = image(&look).and_then(&picture) {
                let how = match look.text("fit") {
                    "contain" => Fit::Contain,
                    "stretch" => Fit::Stretch,
                    _ => Fit::Cover,
                };
                let (rect, uv) = fit(how, piece.area, size.map(|side| side as f32));
                fill(Quad {
                    rect,
                    uv,
                    texture: Some(texture),
                    ..shape(color(look.text("tint")).unwrap_or([1.0; 4]))
                });
            }
            if self.chosen == Some(at) && !has(&piece.look, "hover") {
                fill(shape(CHOSEN));
            }
            if let Some(color) = color(look.text("border")) {
                let ring = look.number("border_width", 2.0);
                if ring > 0.0 {
                    fill(Quad {
                        ring,
                        ..shape(color)
                    });
                }
            }
            let own = |name: &str, usual: Color| color(look.text(name)).unwrap_or(usual);
            let mut bar = |area: Rect, color: Color| {
                fill(Quad {
                    radius: area.h.min(area.w) / 2.0,
                    ..Quad::plain(area, faded(color, *opacity))
                });
            };
            if piece.kind == Kind::Slider {
                let track = piece.track();
                let thick = look.number("thickness", 8.0).clamp(0.0, piece.inner.h);
                let middle = track.y + track.h / 2.0;
                let (wide, top) = (track.w * piece.part(), middle - thick / 2.0);
                bar(Rect::new(track.x, top, track.w, thick), own("track", TRACK));
                bar(Rect::new(track.x, top, wide, thick), own("fill", FILL));
                let edge = track.x - piece.inner.x;
                let knob = Rect::new(track.x + wide - edge, middle - edge, 2.0 * edge, 2.0 * edge);
                bar(knob, own("knob", KNOB));
            }
            if piece.kind == Kind::Check {
                // At the right end, as far from it as its text is from the left one.
                let high = CHECK[1].min(piece.area.h);
                let wide = high * CHECK[0] / CHECK[1];
                let Rect { x, y, w, h } = piece.area;
                let x = x + w - wide - (piece.inner.x - x);
                let y = y + (h - high) / 2.0;
                let (color, at) = if piece.is_on() {
                    (own("fill", FILL), x + wide - high)
                } else {
                    (own("track", TRACK), x)
                };
                bar(Rect::new(x, y, wide, high), color);
                let gap = high * 0.12;
                let knob = Rect::new(at + gap, y + gap, high - 2.0 * gap, high - 2.0 * gap);
                bar(knob, own("knob", KNOB));
            }
            let Some(Some((color, block))) = self.blocks.get_mut(at) else {
                continue;
            };
            if *color != text.color {
                let words = markup(&self.page, piece);
                *block = self.setter.lay_out(&words, text, piece.inner.w + SLACK);
                *color = text.color;
            }
            let Rect { x, y, h, .. } = piece.inner;
            let free = h - block.size[1];
            let above = match (look.text("vertical"), piece.kind) {
                ("center", _) | ("", Kind::Button | Kind::Check) => free / 2.0,
                ("end", _) => free,
                _ => 0.0,
            };
            let show = Show {
                at: [x, y + above],
                scale,
                letters: usize::MAX,
                time: now.as_secs_f32(),
                opacity: *opacity,
            };
            self.setter.draw(block, show, quads);
        }
        if self.unit != 1.0 {
            for quad in &mut quads[first..] {
                let Rect { x, y, w, h } = quad.rect;
                let [x, y, w, h] = [x, y, w, h].map(|part| part * self.unit);
                quad.rect = Rect::new(x, y, w, h);
                quad.radius *= self.unit;
                quad.ring *= self.unit;
            }
        }
    }

    /// The pictures of letters that the graphics card does not have yet.
    pub fn new_parts(&mut self) -> Vec<ImagePart> {
        self.setter.new_parts()
    }

    /// The graphics card lost all pictures.
    pub fn forget(&mut self) {
        self.setter.forget();
    }
}

/// 0.5 as `50%`.
fn percent(value: &Value) -> Option<String> {
    let number = match value {
        Value::Int(number) => *number as f64,
        Value::UInt(number) => *number as f64,
        Value::Float(number) => *number,
        _ => return None,
    };
    Some(format!("{:.0}%", number * 100.0))
}

fn markup(page: &Page, piece: &Piece) -> Markup {
    Markup::with_variables(&piece.text, |name| match name.strip_suffix('%') {
        Some(name) => percent(page.value(piece, name)?),
        None => words(page.value(piece, name)?),
    })
}
