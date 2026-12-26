//! A screen of the player, such as the title, as the author made it.

use std::collections::BTreeSet;
use std::fmt;
use std::time::Duration;

use rowl_frame::{Color, ImagePart, Quad, Rect, TextureId, color};
use rowl_render::{Fit, fit};
use rowl_schema::{Screen, ScreenNode, Value};
use rowl_text::{Align, Look, Markup, Show, TextBlock, Typesetter};
use rowl_ui::{Action, Complaint, Data, Key, Kind, Page, Piece, Sheet, Way};
use rowl_util::Id;

use crate::fonts::Fonts;
use crate::panel::{self, BLACK, Read, WHITE, fields, uncolored};
use crate::rich::markup;
use crate::settings::Settings;

/// After the images of the scenes and the letters of what is said.
const LETTERS: u64 = 2 << 32;
/// How solid something is that cannot be used, when its author says nothing about it.
const DISABLED: f32 = 0.5;
/// What is laid over the chosen button when its author says nothing about it.
const CHOSEN: Color = [1.0, 1.0, 1.0, 0.18];
/// Rounding must not break a line that fits.
const SLACK: f32 = 0.01;
/// How thick the bar of something that scrolls is, and its color.
const SCROLL_BAR: f32 = 6.0;
const SCROLL_KNOB: Color = [1.0, 1.0, 1.0, 0.35];
/// So near to the bar the pointer takes it.
const NEAR_BAR: f32 = 20.0;
/// A key and a line of the wheel go so far, in parts of what is seen.
const KEY: f32 = 0.2;
const WHEEL: f32 = 0.14;
/// How quickly what still has to be scrolled gets less, for each second.
const QUICK: f32 = 18.0;
const SLOW: f32 = 4.0;
/// Wider than any text.
const ENDLESS: f32 = 1e5;

/// The size of a whole picture, and of each image in it that is there.
type Sizes = ([f32; 2], Vec<Option<[u32; 2]>>);

/// A text that has its place.
#[derive(Clone, Debug)]
struct Words {
    color: Color,
    size: f32,
    block: TextBlock,
}

/// Sizes and colors within a text follow the player as well.
fn grown(text: &mut Markup, scale: f32, clear: bool) {
    for (_, style) in &mut text.styles {
        style.size = style.size.map(|size| size * scale);
    }
    if clear {
        uncolored(text);
    }
}

/// What the parts in a part take over from it.
#[derive(Clone, Debug, PartialEq)]
struct Letters {
    look: Look,
    /// Everything in a part fades with it.
    opacity: f32,
    /// It is, or is in, the chosen button.
    chosen: bool,
    /// Letters need something behind them to be read.
    on_picture: bool,
    /// With high contrast: what is behind the part, and its own full color.
    ground: [Color; 2],
}

/// Something in a screen, for a player who cannot see it.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenPart {
    /// Which one it is.
    pub key: Key,
    /// What it is.
    pub kind: Kind,
    /// What it says, or what it is called.
    pub name: String,
    /// Where a slider is, from 0 to 1, or whether something is on.
    pub value: Option<Value>,
    /// Whether it can be used.
    pub enabled: bool,
    /// Whether it is the one that the keys are at.
    pub chosen: bool,
    /// Where it is on the picture.
    pub area: Rect,
}

/// Where a part of a screen is, for its author.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// The part.
    pub part: Id,
    /// The entry of each list it is in, the outermost first.
    pub rows: Vec<usize>,
    /// Left, top, width and height on the picture.
    pub area: [f32; 4],
    /// The same without what is scrolled out of sight.
    pub seen: [f32; 4],
}

/// What is seen of a color that lies on another one.
fn over(color: Color, behind: Color) -> Color {
    let part = color[3].clamp(0.0, 1.0);
    let mut seen = BLACK;
    for at in 0..3 {
        seen[at] = color[at] * part + behind[at] * (1.0 - part);
    }
    seen
}

fn is_light([r, g, b]: [f32; 3]) -> bool {
    // Where black and white letters are equally easy to read.
    0.2126 * r.powf(2.2) + 0.7152 * g.powf(2.2) + 0.0722 * b.powf(2.2) > 0.179
}

/// What stands in the look of a part. In `hover` and `disabled` there is what changes then.
const NAMES: [&str; 22] = [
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
    "typed",
    "waits",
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
const METER: [f32; 2] = [240.0, 12.0];
const CHECK: [f32; 2] = [56.0, 30.0];
/// Where the parts are must not change under the pointer.
const FIXED: [&str; 8] = [
    "font",
    "size",
    "line_height",
    "align",
    "vertical",
    "fit",
    "typed",
    "waits",
];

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
            "typed" | "waits" => matches!(value, Value::Bool(_)),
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

/// Content that goes on moving by itself.
#[derive(Clone, Copy, Debug)]
struct Glide {
    piece: usize,
    left: f32,
    /// [`QUICK`] or [`SLOW`].
    slows: f32,
    since: Option<Duration>,
}

/// What two of them have in common.
fn cut(area: Rect, by: Rect) -> Rect {
    let (left, top) = (area.x.max(by.x), area.y.max(by.y));
    let right = (area.x + area.w).min(by.x + by.w);
    let bottom = (area.y + area.h).min(by.y + by.h);
    Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
}

/// What the pointer drags.
#[derive(Clone, Copy, Debug)]
struct Drag {
    piece: usize,
    /// How thick the bar is when it is dragged, not the content.
    bar: Option<f32>,
    /// Where the pointer was.
    y: f32,
}

fn thickness(look: &Read<'_>) -> f32 {
    look.number("thickness", SCROLL_BAR).clamp(0.0, NEAR_BAR)
}

/// Where the bar of something that scrolls can be, and where it is now.
fn scroll_bar(piece: &Piece, thick: f32) -> Option<[Rect; 2]> {
    let scroll = piece.scroll.filter(|scroll| scroll.most > 0.0)?;
    let Rect { x, y, w, h } = piece.area;
    let track = Rect::new(x + w - thick, y, thick, h);
    let long = (h * h / (h + scroll.most)).clamp((3.0 * thick).min(h), h);
    let top = y + (h - long) * scroll.at / scroll.most;
    Some([track, Rect::new(track.x, top, thick, long)])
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
    fonts: Fonts,
    /// The number of its first picture of letters.
    letters: u64,
    /// The text of each piece, and the color it has.
    blocks: Vec<Option<Words>>,
    chosen: Option<usize>,
    glide: Option<Glide>,
    drag: Option<Drag>,
    /// So many letters of what is said are there. `None` when all of them are.
    typed: Option<usize>,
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
        Self::with_letters(screen, fonts, LETTERS)
    }

    /// The same for one that is shown together with another one. Their letters need other
    /// numbers.
    pub(crate) fn with_letters(
        screen: &Screen,
        fonts: &Fonts,
        letters: u64,
    ) -> (Self, Vec<Complaint>) {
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
            setter: fonts.setter(letters),
            fonts: fonts.clone(),
            letters,
            blocks: Vec::new(),
            chosen: None,
            glide: None,
            drag: None,
            typed: None,
            laid_out: None,
        };
        (new, complaints)
    }

    /// Fills it with values. The chosen button stays chosen while it is there.
    pub fn fill(&mut self, data: Data) {
        if data != self.data {
            self.refill(data);
        }
    }

    /// Takes the screen as it is now, with the values that it has.
    pub(crate) fn change(&mut self, screen: &Screen, fonts: &Fonts) {
        if self.fonts != *fonts {
            self.fonts = fonts.clone();
            self.setter = fonts.setter(self.letters);
        }
        self.sheet = Sheet::new(screen).0;
        self.refill(self.data.clone());
    }

    fn refill(&mut self, data: Data) {
        let key: Option<Key> = self.chosen.map(|at| self.page.pieces[at].key.clone());
        let held = [
            self.glide.map(|glide| glide.piece),
            self.drag.map(|drag| drag.piece),
        ];
        let held = held.map(|at| at.map(|at| self.page.pieces[at].key.clone()));
        let page = self.sheet.page(data.clone());
        let before = std::mem::replace(&mut self.page, page);
        self.page.keep_scrolled(&before);
        let [glide, drag] = held.map(|key| self.page.find(&key?));
        self.glide = self
            .glide
            .zip(glide)
            .map(|(old, piece)| Glide { piece, ..old });
        self.drag = self
            .drag
            .zip(drag)
            .map(|(old, piece)| Drag { piece, ..old });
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
                    on_picture: false,
                    ground: [BLACK; 2],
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
            if self.typed.is_some() && own.yes("waits", false) {
                letters.opacity = 0.0;
            }
            // Only the outermost one fades, not everything in it once more.
            let around = piece
                .parent
                .is_none_or(|parent| self.page.pieces[parent].enabled);
            if !piece.enabled && around && !has(&piece.look, "disabled") {
                letters.opacity *= DISABLED;
            }
            all.push(letters);
        }
        let scale = self.setting().text_scale;
        for letters in &mut all {
            letters.look.size *= scale;
        }
        if self.setting().high_contrast {
            self.clear(&mut all);
        }
        all
    }

    fn setting(&self) -> Settings {
        Settings::of(&self.data)
    }

    /// Makes letters black or white, whatever can be read on what is behind them.
    fn clear(&self, all: &mut [Letters]) {
        let mut grounds: Vec<Option<Color>> = Vec::with_capacity(all.len());
        for (piece, letters) in self.page.pieces.iter().zip(all) {
            let state = self.state(piece, letters.chosen);
            let look = Read(Some(state.as_ref().unwrap_or(&piece.look)));
            let around = piece.parent.and_then(|parent| grounds[parent]);
            // A picture can have any color.
            let picture = image(&look).is_some();
            let own = color(look.text("background")).filter(|color| color[3] > 0.0);
            let behind = around.unwrap_or(BLACK);
            let own = own.map(|own| over(own, behind));
            letters.ground = [behind, own.unwrap_or(behind)];
            let ground = if picture { None } else { own.or(around) };
            letters.look.color = match ground {
                Some([r, g, b, _]) if is_light([r, g, b]) => BLACK,
                _ => WHITE,
            };
            letters.on_picture = ground.is_none();
            if letters.opacity > 0.0 {
                letters.opacity = 1.0;
            }
            grounds.push(ground);
        }
    }

    /// Everything a player can use or read, for one who cannot see it.
    pub fn parts(&self) -> Vec<ScreenPart> {
        let told = |piece: &Piece, text: &str| {
            let mut piece = piece.clone();
            text.clone_into(&mut piece.text);
            markup(&self.page, &piece).text.trim().to_owned()
        };
        let own = |piece: &Piece| {
            let label = told(piece, &piece.label);
            match label.is_empty() {
                true => told(piece, &piece.text),
                false => label,
            }
        };
        // What is in a button is a part of it.
        let mut in_button: Vec<bool> = Vec::with_capacity(self.page.pieces.len());
        for piece in &self.page.pieces {
            let parent = piece.parent;
            in_button
                .push(parent.is_some_and(|at| in_button[at] || self.page.pieces[at].kind.takes()));
        }
        let pieces = self.page.pieces.iter().enumerate();
        let parts = pieces.filter_map(|(at, piece)| {
            if in_button[at] && !piece.kind.takes() {
                return None;
            }
            let mut name = own(piece);
            if name.is_empty() && piece.kind.takes() {
                let inside = &self.page.pieces[at + 1..self.page.end_of(at)];
                let inside = inside.iter().filter(|piece| !piece.kind.takes());
                let names = inside.map(own).filter(|name| !name.is_empty());
                name = names.collect::<Vec<_>>().join(", ");
            }
            // What only holds others, or is there for the eyes, says nothing.
            if name.is_empty() && !piece.kind.takes() {
                return None;
            }
            let value = match piece.kind {
                Kind::Slider | Kind::Meter => Some(Value::Float(piece.part().into())),
                Kind::Check => Some(Value::Bool(piece.is_on())),
                _ => None,
            };
            Some(ScreenPart {
                key: piece.key.clone(),
                kind: piece.kind,
                name,
                value,
                enabled: piece.enabled,
                chosen: self.chosen == Some(at),
                area: sized(piece.area, self.unit),
            })
        });
        parts.collect()
    }

    /// Where everything is on the picture, also what only holds others, in the order in which it is
    /// drawn. It has to be laid out before.
    pub fn areas(&self) -> Vec<Area> {
        let sides = |area| {
            let Rect { x, y, w, h } = sized(area, self.unit);
            [x, y, w, h]
        };
        let pieces = self.page.pieces.iter();
        let areas = pieces.map(|piece| Area {
            part: piece.key.part,
            rows: piece.key.rows.clone(),
            area: sides(piece.area),
            seen: sides(piece.clip.map_or(piece.area, |clip| cut(piece.area, clip))),
        });
        areas.collect()
    }

    /// Chooses a part, if it is there and can be used.
    pub fn choose_part(&mut self, part: Id, rows: Vec<usize>) {
        let at = self.page.find(&Key { part, rows });
        self.chosen = at.filter(|at| self.page.pieces[*at].open());
    }

    /// Scrolls until a part is seen.
    pub(crate) fn show_part(&mut self, key: &Key) {
        if let Some(at) = self.page.find(key) {
            self.glide = None;
            self.page.reveal(at);
        }
    }

    /// What a part does when it is pressed, if it can be used.
    pub(crate) fn press_part(&self, key: &Key) -> Option<Action> {
        let piece = &self.page.pieces[self.page.find(key)?];
        piece.press().filter(|_| piece.open())
    }

    /// What the chosen slider does when it is to be so far, from 0 to 1.
    pub(crate) fn put(&self, part: f32) -> Option<Action> {
        let piece = &self.page.pieces[self.chosen?];
        piece.put(part).filter(|_| piece.kind == Kind::Slider)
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
        let Settings {
            text_scale,
            high_contrast,
            ..
        } = self.setting();
        let markup = |page: &Page, piece: &Piece, scale: f32| {
            let mut text = markup(page, piece);
            grown(&mut text, scale, high_contrast);
            text
        };
        let (page, setter) = (&mut self.page, &mut self.setter);
        // Finding a place for a text takes several tries, most of them the same.
        let mut tried: Vec<Vec<(f32, TextBlock)>> = Vec::new();
        tried.resize_with(page.pieces.len(), Vec::new);
        page.lay_out(size, |page, at, room| {
            let piece = &page.pieces[at];
            if !piece.text.is_empty() {
                let look = Look {
                    align: Align::Left,
                    ..letters[at].look.clone()
                };
                let room = room.unwrap_or(ENDLESS);
                let size = |block: &TextBlock| block.size.map(f32::ceil);
                if let Some((_, block)) = tried[at].iter().find(|tried| fits(tried, room)) {
                    return size(block);
                }
                let block = setter.lay_out(&markup(page, piece, text_scale), &look, room);
                // Rounded up, so that rounding elsewhere never breaks a line.
                let size = size(&block);
                tried[at].push((room, block));
                return size;
            }
            match piece.kind {
                Kind::Image => {}
                Kind::Slider => return SLIDER,
                Kind::Check => return CHECK,
                Kind::Meter => return METER,
                Kind::Panel | Kind::Text | Kind::Button => return [0.0; 2],
            }
            let size = image(&Read(Some(&piece.look))).and_then(&picture);
            let [wide, high] = size.map_or([0.0; 2], |size| size.map(|side| side as f32));
            match room {
                Some(room) if room < wide => [room, high * room / wide],
                _ => [wide, high],
            }
        });
        let pieces = self.page.pieces.iter().zip(&letters).zip(tried);
        self.blocks = pieces
            .map(|((piece, letters), tried)| {
                if piece.text.is_empty() {
                    return None;
                }
                let room = piece.inner.w + SLACK;
                let mut tried = tried.into_iter();
                let same = tried.find(|it| letters.look.align == Align::Left && fits(it, room));
                let block = same.map_or_else(
                    || setter.lay_out(&markup(&self.page, piece, text_scale), &letters.look, room),
                    |(_, block)| block,
                );
                // Letters that a player wants larger may have no room in a box of a fixed size.
                let mut words = Words {
                    color: letters.look.color,
                    size: letters.look.size,
                    block,
                };
                for size in panel::sizes(text_scale).skip(1) {
                    if text_scale <= 1.0 || size < 1.0 || words.block.size[1] <= piece.inner.h + 1.0
                    {
                        break;
                    }
                    words.size = letters.look.size * size / text_scale;
                    let look = Look {
                        size: words.size,
                        ..letters.look.clone()
                    };
                    words.block = setter.lay_out(&markup(&self.page, piece, size), &look, room);
                }
                Some(words)
            })
            .collect();
    }

    /// What stands in it, from the first part to the last.
    pub fn texts(&self) -> Vec<String> {
        let pieces = self.page.pieces.iter();
        let pieces = pieces.filter(|piece| !piece.text.is_empty());
        pieces.map(|piece| markup(&self.page, piece).text).collect()
    }

    /// How far the first part that scrolls is scrolled, in its own units.
    pub fn scrolled(&self) -> Option<f32> {
        let scrolls = self.page.pieces.iter().filter_map(|piece| piece.scroll);
        scrolls.map(|scroll| scroll.at).next()
    }

    /// Texts that have no room where they are, for the author. It has to be laid out before.
    pub fn crowded(&self) -> Vec<String> {
        let size = self.laid_out.as_ref().map_or([0.0; 2], |(size, _)| *size);
        let size = size.map(|side| side / self.unit);
        let pieces = self.page.pieces.iter().zip(&self.blocks);
        let crowded = pieces.filter_map(|(piece, words)| {
            let ([wide, high], room) = (words.as_ref()?.block.size, piece.inner);
            let inside = wide <= room.w + 1.0 && high <= room.h + 1.0;
            // What scrolls can be brought to where it is seen.
            let area = piece.area;
            let seen = area.x >= -1.0 && area.x + area.w <= size[0] + 1.0;
            let seen = seen && area.y >= -1.0 && area.y + area.h <= size[1] + 1.0;
            let seen = seen || piece.clip.is_some();
            (!inside || !seen).then(|| markup(&self.page, piece).text)
        });
        crowded.collect()
    }

    /// Letters that no font has.
    pub fn missing(&self) -> BTreeSet<char> {
        let blocks = self.blocks.iter().flatten();
        blocks
            .flat_map(|words| &words.block.missing)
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
        // Text without buttons can only be read by scrolling.
        let by = match way {
            Way::Up => -KEY,
            Way::Down => KEY,
            Way::Left | Way::Right | Way::Next | Way::Back => 0.0,
        };
        if by != 0.0
            && let Some(at) = self.page.scrolls_for(self.chosen)
            && !self.page.holds_buttons(at)
            && self.can_scroll(at, by)
        {
            return self.scroll_on(at, by);
        }
        self.chosen = self.page.go(self.chosen, way);
        if let Some(chosen) = self.chosen {
            self.glide = None;
            self.page.reveal(chosen);
        }
    }

    /// Whether there is more that way, also after what is still being scrolled.
    fn can_scroll(&self, at: usize, by: f32) -> bool {
        let Some(scroll) = self.page.pieces[at].scroll else {
            return false;
        };
        let glide = self.glide.filter(|glide| glide.piece == at);
        let to = scroll.at + glide.map_or(0.0, |glide| glide.left);
        if by < 0.0 {
            to > 0.5
        } else {
            to < scroll.most - 0.5
        }
    }

    /// Scrolls by parts of what is seen, not at once.
    fn scroll_on(&mut self, at: usize, by: f32) {
        let by = by * self.page.pieces[at].area.h;
        if !by.is_finite() {
            return;
        }
        let before = self.glide.filter(|glide| glide.piece == at);
        // Another way ends what was still to come.
        let before = before.filter(|glide| glide.left * by > 0.0 && glide.slows == QUICK);
        let Some(scroll) = self.page.pieces[at].scroll else {
            return;
        };
        let left = before.map_or(0.0, |glide| glide.left) + by;
        self.glide = Some(Glide {
            piece: at,
            left: left.clamp(-scroll.at, scroll.most - scroll.at),
            slows: QUICK,
            since: before.and_then(|glide| glide.since),
        });
    }

    /// Scrolls by so many of the heights that are seen; to an end when it is infinite.
    pub fn leap(&mut self, by: f32) {
        if let Some(at) = self.page.scrolls_for(self.chosen) {
            self.glide = None;
            let high = self.page.pieces[at].area.h;
            self.page
                .scroll(at, if by.is_finite() { by * high } else { by });
        }
    }

    /// Something new is at the end of what begins there.
    pub(crate) fn show_ends(&mut self) {
        self.glide = None;
        self.page.show_ends();
        self.laid_out = None;
    }

    /// The wheel was turned over a place, by so many lines; up is more than zero.
    pub fn wheel(&mut self, place: [f32; 2], lines: f32) {
        let by = -lines * WHEEL;
        if by != 0.0
            && let Some(at) = self.page.scrolls_at(place.map(|part| part / self.unit), by)
        {
            self.scroll_on(at, by);
        }
    }

    /// The pointer begins to drag. Tells whether something there scrolls.
    pub fn grab(&mut self, place: [f32; 2]) -> bool {
        let [x, y] = place.map(|part| part / self.unit);
        let page = &self.page;
        let at = page.scrolls_at([x, y], 1.0);
        self.drag = at.max(page.scrolls_at([x, y], -1.0)).map(|piece| {
            let found = &page.pieces[piece];
            let thick = thickness(&Read(Some(&found.look)));
            let near = x > found.area.x + found.area.w - NEAR_BAR;
            Drag {
                piece,
                bar: (near && thick > 0.0).then_some(thick),
                y,
            }
        });
        if self.drag.is_some() {
            self.glide = None;
        }
        self.drag.is_some()
    }

    /// The pointer drags to a place.
    pub fn drag(&mut self, place: [f32; 2]) {
        let y = place[1] / self.unit;
        let Some(drag) = &mut self.drag else {
            return;
        };
        let by = y - std::mem::replace(&mut drag.y, y);
        let Drag { piece, bar, .. } = *drag;
        let found = &self.page.pieces[piece];
        let by = match (bar.and_then(|thick| scroll_bar(found, thick)), found.scroll) {
            (Some([track, knob]), Some(scroll)) => by * scroll.most / (track.h - knob.h).max(1.0),
            _ => -by,
        };
        self.page.scroll(piece, by);
    }

    /// The pointer lets go while it moves so quickly, for each second.
    pub fn drop(&mut self, speed: f32) {
        if let Some(Drag { piece, bar, .. }) = self.drag.take()
            && bar.is_none()
        {
            let left = -speed / self.unit / SLOW;
            self.glide = left.is_finite().then_some(Glide {
                piece,
                left,
                slows: SLOW,
                since: None,
            });
        }
    }

    fn glide(&mut self, now: Duration) {
        let Some(glide) = &mut self.glide else {
            return;
        };
        let since = glide.since.replace(now).unwrap_or(now);
        let time = now.saturating_sub(since).as_secs_f32();
        let by = if glide.left.abs() < 0.5 {
            glide.left
        } else {
            glide.left * (1.0 - (-time * glide.slows).exp())
        };
        glide.left -= by;
        let Glide { piece, left, .. } = *glide;
        let went = self.page.scroll(piece, by);
        if left == 0.0 || (went - by).abs() > 0.01 {
            self.glide = None;
        }
    }

    /// What the chosen button does.
    pub fn choose(&self) -> Option<Action> {
        self.page.pieces[self.chosen?].press()
    }

    /// How many letters of the parts that are `typed` can be seen; all of them with `None`, and
    /// then also what `waits` for them.
    pub(crate) fn type_letters(&mut self, letters: Option<usize>) {
        self.typed = letters;
    }

    /// The button at a place, what it does and whether it can be used.
    pub(crate) fn button_at(&self, place: [f32; 2]) -> Option<(usize, bool, Action)> {
        let at = self.page.at(place.map(|part| part / self.unit))?;
        let piece = &self.page.pieces[at];
        Some((at, piece.open(), piece.press()?))
    }

    /// The first button that can be used and does this.
    pub(crate) fn button_for(&self, does: impl Fn(&Action) -> bool) -> Option<usize> {
        let does = |piece: &Piece| piece.open() && piece.action.as_ref().is_some_and(&does);
        self.page.pieces.iter().position(does)
    }

    /// Marks a button, or none.
    pub(crate) fn mark(&mut self, button: Option<usize>) {
        self.chosen = button.filter(|at| self.page.pieces.get(*at).is_some_and(Piece::open));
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

    /// Whether something moves now.
    pub fn moves(&self) -> bool {
        self.glide.is_some()
            || self
                .blocks
                .iter()
                .flatten()
                .any(|words| words.block.moves())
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
        self.glide(now);
        let letters = self.letters(self.chosen);
        let setting = self.setting();
        self.setter.begin();
        let first = quads.len();
        let scale = scale * self.unit;
        // Each is drawn over what it scrolls, but below what comes after that.
        let mut bars: Vec<(usize, Quad)> = Vec::new();
        for (at, piece) in self.page.pieces.iter().enumerate() {
            while let Some((_, bar)) = bars.pop_if(|(end, _)| *end <= at) {
                quads.push(bar);
            }
            // What is scrolled away need not be drawn; a thousand lines would take their time.
            if piece.clip.is_some() && piece.seen().is_none() {
                continue;
            }
            let start = quads.len();
            let Letters {
                look: text,
                opacity,
                chosen,
                ..
            } = &letters[at];
            let solid = match setting.high_contrast && *opacity > 0.0 {
                true => 1.0,
                false => *opacity,
            };
            let state = self.state(piece, *chosen);
            let look = Read(Some(state.as_ref().unwrap_or(&piece.look)));
            let shape = |color: Color| Quad {
                radius: look.number("radius", 0.0).max(0.0),
                ..Quad::plain(piece.area, faded(color, solid))
            };
            let mut fill = |quad: Quad| {
                if quad.color[3] > 0.0 && quad.rect.w > 0.0 && quad.rect.h > 0.0 {
                    quads.push(quad);
                }
            };
            if let Some(mut color) = color(look.text("background")) {
                if setting.high_contrast && color[3] > 0.0 {
                    color = letters[at].ground[1];
                }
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
            let mut border = color(look.text("border"));
            let mut ring = look.number("border_width", 2.0);
            if setting.high_contrast && !piece.enabled {
                // What has no edge cannot be used.
                border = None;
            } else if setting.high_contrast && piece.kind.takes() {
                // The edge tells which one is chosen, whatever its color.
                let [[r, g, b, _], _] = letters[at].ground;
                border = Some(if is_light([r, g, b]) { BLACK } else { WHITE });
                ring = if self.chosen == Some(at) { 6.0 } else { 2.0 };
            }
            if let Some(color) = border.filter(|_| ring > 0.0) {
                fill(Quad {
                    ring,
                    ..shape(color)
                });
            }
            let own = |name: &str, usual: Color| color(look.text(name)).unwrap_or(usual);
            let mut bar = |area: Rect, color: Color| {
                fill(Quad {
                    radius: area.h.min(area.w) / 2.0,
                    ..Quad::plain(area, faded(color, solid))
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
            if piece.kind == Kind::Meter {
                let Rect { x, y, w, h } = piece.inner;
                let thick = look.number("thickness", h).clamp(0.0, h);
                let y = y + (h - thick) / 2.0;
                bar(Rect::new(x, y, w, thick), own("track", TRACK));
                bar(Rect::new(x, y, w * piece.part(), thick), own("fill", FILL));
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
            let thick = thickness(&look);
            if let Some([track, knob]) = scroll_bar(piece, thick) {
                let colors = [("track", [0.0; 4]), ("knob", SCROLL_KNOB)];
                let end = self.page.end_of(at);
                // The last one is taken first.
                for (area, (name, usual)) in [track, knob].into_iter().zip(colors).rev() {
                    let color = faded(color(look.text(name)).unwrap_or(usual), solid);
                    if color[3] > 0.0 && area.w > 0.0 {
                        let bar = Quad {
                            radius: thick / 2.0,
                            clip: piece.clip,
                            ..Quad::plain(area, color)
                        };
                        bars.push((end, bar));
                    }
                }
            }
            for quad in &mut quads[start..] {
                quad.clip = piece.clip;
            }
            let Some(Some(Words { color, size, block })) = self.blocks.get_mut(at) else {
                continue;
            };
            if *color != text.color {
                let mut words = markup(&self.page, piece);
                let scale = setting.text_scale * *size / text.size;
                grown(&mut words, scale, setting.high_contrast);
                let text = Look {
                    size: *size,
                    ..text.clone()
                };
                *block = self.setter.lay_out(&words, &text, piece.inner.w + SLACK);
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
                letters: self
                    .typed
                    .filter(|_| look.yes("typed", false))
                    .unwrap_or(usize::MAX),
                time: now.as_secs_f32(),
                opacity: *opacity,
            };
            let start = quads.len();
            if letters[at].on_picture && show.letters > 0 && *opacity > 0.0 {
                let Rect { x, y: _, w, .. } = piece.inner;
                let (y, h) = (show.at[1], block.size[1]);
                let behind = Rect::new(x - 8.0, y - 4.0, w + 16.0, h + 8.0);
                quads.push(Quad {
                    radius: 6.0,
                    ..Quad::plain(behind, BLACK)
                });
            }
            self.setter.draw(block, show, quads);
            for quad in &mut quads[start..] {
                quad.clip = piece.clip;
            }
        }
        quads.extend(bars.into_iter().rev().map(|(_, bar)| bar));
        if self.unit != 1.0 {
            for quad in &mut quads[first..] {
                quad.rect = sized(quad.rect, self.unit);
                quad.clip = quad.clip.map(|clip| sized(clip, self.unit));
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

/// Whether a text that was laid out for one width has the same lines in another one.
fn fits((width, block): &(f32, TextBlock), room: f32) -> bool {
    *width == room || (block.size[0] <= room && room <= *width)
}

fn sized(area: Rect, unit: f32) -> Rect {
    let Rect { x, y, w, h } = area;
    Rect::new(x * unit, y * unit, w * unit, h * unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_two_areas_share() {
        let own = Rect::new(10.0, 20.0, 100.0, 50.0);
        let by = Rect::new(40.0, 5.0, 30.0, 40.0);
        assert_eq!(cut(own, by), Rect::new(40.0, 20.0, 30.0, 25.0));
        assert_eq!(cut(by, own), Rect::new(40.0, 20.0, 30.0, 25.0));
        let away = cut(own, Rect::new(200.0, 300.0, 5.0, 5.0));
        assert_eq!((away.w, away.h), (0.0, 0.0));
    }
}
