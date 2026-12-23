use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use parley::FontData;
use rowl_frame::{ImagePart, Quad, Rect, TextureId};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, Diagonal2};
use vello_cpu::{Glyph, Pixmap, RenderContext, Resources};

use crate::layout::{Ink, Letter, TextBlock, Typesetter};

/// Width and height of one texture full of letters.
const PAGE: u32 = 1024;
/// With more pages than this all letters are drawn anew, unless one picture needs them: 16 MB.
const MAX_PAGES: usize = 4;
/// Larger letters are drawn in this size and scaled up, in pixels.
const LARGEST: f32 = 256.0;
/// Side of the picture in which a letter is drawn first, at most. With an empty edge it still fits
/// into a page.
const LARGEST_SIDE: f32 = PAGE as f32 - 64.0;
/// Smaller letters cannot be seen, in pixels.
const SMALLEST: f32 = 0.25;
/// Places between two pixels that a letter can have.
const STEPS: f32 = 4.0;
/// Jumps of a shaking letter in a second.
const JUMPS: f32 = 20.0;

/// A font with the settings of its axes.
#[derive(Clone, PartialEq)]
pub(crate) struct Face {
    pub data: FontData,
    pub coords: Vec<i16>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    face: usize,
    glyph: u32,
    /// The bits of the size in pixels.
    size: u32,
    /// The bits of the slant.
    skew: u32,
    bold: bool,
    step: u8,
    /// The color of the text, for letters whose own colors it is one of.
    ink: Option<[u8; 3]>,
}

/// What is known about a letter.
#[derive(Clone, Copy)]
enum Known {
    /// Nothing can be seen, as with spaces.
    Empty,
    /// It is in a page.
    There(Stamp),
    /// It looks different with every color of the text.
    Inked,
}

/// Whether letters of a font can have their own colors.
fn has_colors(font: &FontData) -> bool {
    let data = font.data.as_ref();
    let number = |at: usize| {
        let bytes = data.get(at..)?.first_chunk()?;
        Some(u32::from_be_bytes(*bytes) as usize)
    };
    // A file may hold several fonts.
    let start = match data.get(..4) {
        Some(b"ttcf") => number(12 + 4 * font.index as usize).unwrap_or(0),
        _ => 0,
    };
    let tables = data.get(start..).unwrap_or_default();
    let count = tables.get(4..6).map_or(0, |count| {
        usize::from(u16::from_be_bytes([count[0], count[1]]))
    });
    let tables = tables.get(12..).unwrap_or_default().as_chunks::<16>().0;
    let mut names = tables.iter().take(count).map(|table| &table[..4]);
    names.any(|name| [b"COLR", b"CBDT", b"sbix"].contains(&name.as_array().unwrap_or(b"none")))
}

/// What there is to see in a picture: its left, top, right and bottom pixel.
fn bounds(pixels: &[[u8; 4]], side: usize) -> Option<[usize; 4]> {
    let mut found: Option<[usize; 4]> = None;
    for (y, row) in pixels.chunks(side).enumerate() {
        let first = row.iter().position(|pixel| pixel[3] != 0);
        let last = row.iter().rposition(|pixel| pixel[3] != 0);
        if let (Some(first), Some(last)) = (first, last) {
            let [left, top, right, _] = found.unwrap_or([first, y, last, y]);
            found = Some([left.min(first), top, right.max(last), y]);
        }
    }
    found
}

/// A letter in a page.
#[derive(Clone, Copy)]
struct Stamp {
    page: usize,
    at: [u32; 2],
    size: [u32; 2],
    /// From its place on the base line to its left upper corner, in pixels.
    offset: [f32; 2],
    /// It has its own colors, as emoji do.
    colored: bool,
}

/// Pages are filled in rows, each as high as its first letter.
struct Page {
    row: u32,
    height: u32,
    x: u32,
}

pub(crate) struct Atlas {
    first: u64,
    /// With whether their letters can have their own colors.
    faces: Vec<(Face, bool)>,
    stamps: BTreeMap<Key, Known>,
    pages: Vec<Page>,
    /// With more pages than this all letters are drawn anew.
    limit: usize,
    /// The pages hold only what one picture needs.
    fresh: bool,
    parts: Vec<ImagePart>,
    pen: Option<(u16, RenderContext, Pixmap)>,
    resources: Resources,
}

impl Atlas {
    pub fn new(first: u64) -> Self {
        Self {
            first,
            faces: Vec::new(),
            stamps: BTreeMap::new(),
            pages: Vec::new(),
            limit: MAX_PAGES,
            fresh: true,
            parts: Vec::new(),
            pen: None,
            resources: Resources::new(),
        }
    }

    pub fn face(&mut self, face: Face) -> usize {
        let known = self.faces.iter().position(|(known, _)| *known == face);
        known.unwrap_or_else(|| {
            let colors = has_colors(&face.data);
            self.faces.push((face, colors));
            self.faces.len() - 1
        })
    }

    /// Finds room in a page.
    fn room(&mut self, [width, height]: [u32; 2]) -> (usize, [u32; 2]) {
        for (index, page) in self.pages.iter_mut().enumerate() {
            if page.x + width > PAGE || height > page.height {
                let below = page.row + page.height;
                if below + height > PAGE {
                    continue;
                }
                *page = Page {
                    row: below,
                    height,
                    x: 0,
                };
            }
            let at = [page.x, page.row];
            page.x += width;
            return (index, at);
        }
        self.pages.push(Page {
            row: 0,
            height,
            x: width,
        });
        (self.pages.len() - 1, [0, 0])
    }

    fn stamp(&mut self, key: Key, letter: &Letter, size: f32, color: [f32; 4]) -> Option<Stamp> {
        let known = self.stamps.get(&key).copied().unwrap_or_else(|| {
            let known = self.draw(key, letter, size);
            self.stamps.insert(key, known);
            known
        });
        match known {
            Known::There(stamp) => Some(stamp),
            Known::Inked if key.ink.is_none() => {
                let [r, g, b, _] = color.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
                let ink = Some([r, g, b]);
                self.stamp(Key { ink, ..key }, letter, size, color)
            }
            Known::Empty | Known::Inked => None,
        }
    }

    /// Draws a letter into the middle of an empty picture; tells its width.
    fn paint(
        &mut self,
        letter: &Letter,
        size: f32,
        [left, base]: [f32; 2],
        [r, g, b]: [u8; 3],
    ) -> Option<usize> {
        let advance = letter.advance.abs() * size / letter.size.max(f32::MIN_POSITIVE);
        let side = (advance + 2.0 * size)
            .max(3.0 * size)
            .clamp(1.0, LARGEST_SIDE);
        let side = (side as u16).next_multiple_of(64);
        if self.pen.as_ref().is_none_or(|(known, ..)| *known != side) {
            self.pen = Some((
                side,
                RenderContext::new(side, side),
                Pixmap::new(side, side),
            ));
        }
        let (_, pen, picture) = self.pen.as_mut()?;
        pen.reset();
        pen.set_paint(AlphaColor::<Srgb>::from_rgba8(r, g, b, 255));
        pen.set_transform(Affine::translate((f64::from(left), f64::from(base))));
        let (face, _) = &self.faces[letter.face];
        let mut run = pen
            .glyph_run(&mut self.resources, &face.data)
            .font_size(size)
            .normalized_coords(&face.coords)
            // The letters of a line would stand at different heights.
            .hint(false);
        if letter.skew != 0.0 {
            let slant = f64::from(letter.skew).to_radians().tan();
            run = run.glyph_transform(Affine::skew(-slant, 0.0));
        }
        if letter.bold {
            let amount = f64::from(size) / 48.0;
            run = run.font_embolden(glifo::FontEmbolden::new(Diagonal2::new(amount, amount)));
        }
        let glyph = Glyph {
            id: letter.glyph,
            x: 0.0,
            y: 0.0,
        };
        // A letter that cannot be drawn leaves the picture empty.
        let _ = run.fill_glyphs([glyph].into_iter());
        pen.flush();
        pen.render(picture, &mut self.resources);
        Some(usize::from(side))
    }

    /// The picture of a letter, and its width. Fonts come from anywhere, and a broken one must
    /// not end the game.
    fn picture(
        &mut self,
        letter: &Letter,
        size: f32,
        at: [f32; 2],
        color: [u8; 3],
    ) -> Option<(&[[u8; 4]], usize)> {
        let paint = AssertUnwindSafe(|| self.paint(letter, size, at, color));
        let Ok(side) = catch_unwind(paint) else {
            tracing::warn!(
                "a font is broken: its glyph {} cannot be drawn",
                letter.glyph
            );
            self.pen = None;
            self.resources = Resources::new();
            return None;
        };
        let (_, _, picture) = self.pen.as_ref()?;
        Some((picture.data_as_u8_slice().as_chunks().0, side?))
    }

    /// Draws a letter and cuts out what there is.
    fn draw(&mut self, key: Key, letter: &Letter, size: f32) -> Known {
        let (left, base) = (size.ceil(), (size * 1.8).ceil());
        let at = [left + f32::from(key.step) / STEPS, base];
        let mut colored = key.ink.is_some();
        if !colored && self.faces[key.face].1 {
            // In black only the letter's own colors are left.
            let Some((black, _)) = self.picture(letter, size, at, [0; 3]) else {
                return Known::Empty;
            };
            colored = black.iter().any(|[r, g, b, _]| [r, g, b] != [&0; 3]);
            let black = black.to_vec();
            let Some((white, _)) = self.picture(letter, size, at, [255; 3]) else {
                return Known::Empty;
            };
            let plain = white.iter().all(|[r, g, b, a]| [r, g, b] == [a; 3]);
            if white == black {
                colored = true;
            } else if colored || !plain {
                return Known::Inked;
            }
        }
        let ink = key.ink.unwrap_or([255; 3]);
        let Some((pixels, side)) = self.picture(letter, size, at, ink) else {
            return Known::Empty;
        };
        let Some([x0, y0, x1, y1]) = bounds(pixels, side) else {
            return Known::Empty;
        };
        // An empty pixel around it, so that neighbours never shine through.
        let (width, height) = (x1 - x0 + 3, y1 - y0 + 3);
        let mut rgba = vec![0; width * height * 4];
        for y in y0..=y1 {
            let row = &pixels[y * side + x0..=y * side + x1];
            let at = ((y - y0 + 1) * width + 1) * 4;
            rgba[at..at + row.len() * 4].copy_from_slice(row.as_flattened());
        }
        let size = [width as u32, height as u32];
        let (page, at) = self.room(size);
        self.parts.push(ImagePart {
            image: TextureId(self.first + page as u64),
            image_size: [PAGE; 2],
            at,
            size,
            rgba,
        });
        Known::There(Stamp {
            page,
            at,
            size,
            offset: [x0 as f32 - 1.0 - left, y0 as f32 - 1.0 - base],
            colored,
        })
    }
}

/// How a text is drawn now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Show {
    /// Its left upper corner.
    pub at: [f32; 2],
    /// Pixels of the screen for one unit of length. Letters are drawn in the size they have on
    /// the screen.
    pub scale: f32,
    /// How many letters are there; see [`TextBlock::shown_after`].
    pub letters: usize,
    /// Seconds, for letters that move.
    pub time: f32,
    /// 0 is invisible, 1 is all there.
    pub opacity: f32,
}

/// Where a moving letter is, away from its place.
fn motion(ink: &Ink, unit: usize, time: f32) -> [f32; 2] {
    let [mut x, mut y] = [0.0; 2];
    if ink.shake > 0.0 {
        let mut random = ((time * JUMPS) as u64) << 32 ^ unit as u64 ^ 0x9e37_79b9_7f4a_7c15;
        random = (random ^ random >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        random = (random ^ random >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        random ^= random >> 31;
        let part = |bits: u64| (bits as u32 as f32 / u32::MAX as f32) * 2.0 - 1.0;
        x += part(random) * ink.shake;
        y += part(random >> 32) * ink.shake;
    }
    let [speed, height] = ink.wave;
    y += height * (std::f32::consts::TAU * time * speed + unit as f32 * 0.5).sin();
    [x, y]
}

impl Typesetter {
    /// To be called once before the texts of a new picture are drawn. When there are too many
    /// letters by now, all are forgotten and drawn anew.
    pub fn begin(&mut self) {
        let count = self.atlas.pages.len();
        if std::mem::take(&mut self.atlas.fresh) {
            // A picture that alone needs more must not be drawn anew every time.
            self.atlas.limit = MAX_PAGES.max(count * 2);
        }
        if count > self.atlas.limit {
            self.forget();
        }
    }

    /// Draws every letter anew, as after the graphics card was lost.
    pub fn forget(&mut self) {
        self.atlas.stamps.clear();
        self.atlas.pages.clear();
        self.atlas.parts.clear();
        self.atlas.fresh = true;
    }

    /// Adds a text to what is drawn.
    pub fn draw(&mut self, block: &TextBlock, show: Show, quads: &mut Vec<Quad>) {
        let Show {
            at,
            scale,
            letters,
            time,
            opacity,
        } = show;
        if scale <= 0.0 || !scale.is_finite() || opacity <= 0.0 {
            return;
        }
        let faded = |color: [f32; 4]| [color[0], color[1], color[2], color[3] * opacity];
        for bar in block.bars.iter().filter(|bar| bar.unit < letters) {
            let ink = &block.inks[bar.style];
            let [_, y] = motion(ink, bar.unit, time);
            // Whole pixels, so that the pieces of one line meet.
            let edge = |value: f32| (value * scale).round() / scale;
            let (left, right) = (edge(at[0] + bar.x.start), edge(at[0] + bar.x.end));
            let height = (bar.height * scale).round().max(1.0) / scale;
            let rect = Rect::new(left, edge(at[1] + bar.y + y), right - left, height);
            quads.push(Quad::plain(rect, faded(ink.color)));
        }
        for letter in block.letters.iter().filter(|letter| letter.unit < letters) {
            let Some(ink) = block.inks.get(letter.style) else {
                continue;
            };
            let wanted = letter.size * scale;
            if wanted < SMALLEST {
                continue;
            }
            let size = wanted.min(LARGEST);
            // Screen pixels for one pixel of its picture.
            let zoom = wanted / size;
            let moved = motion(ink, letter.unit, time);
            let place = [0, 1].map(|axis| (at[axis] + letter.at[axis] + moved[axis]) * scale);
            let x = (place[0] * STEPS).round() / STEPS;
            let key = Key {
                face: letter.face,
                glyph: letter.glyph,
                size: size.to_bits(),
                skew: letter.skew.to_bits(),
                bold: letter.bold,
                step: (x.rem_euclid(1.0) * STEPS) as u8,
                ink: None,
            };
            let Some(stamp) = self.atlas.stamp(key, letter, size, ink.color) else {
                continue;
            };
            let left = (x.floor() + stamp.offset[0] * zoom) / scale;
            let top = (place[1].round() + stamp.offset[1] * zoom) / scale;
            let [width, height] = stamp.size.map(|side| side as f32);
            let rect = Rect::new(left, top, width * zoom / scale, height * zoom / scale);
            let page = PAGE as f32;
            let [u, v] = stamp.at.map(|at| at as f32 / page);
            let color = if stamp.colored {
                [1.0, 1.0, 1.0, ink.color[3]]
            } else {
                ink.color
            };
            quads.push(Quad {
                uv: Rect::new(u, v, width / page, height / page),
                color: faded(color),
                ..Quad::image(rect, TextureId(self.atlas.first + stamp.page as u64))
            });
        }
    }

    /// The pictures of letters that are new since the last call. They have to be on the graphics
    /// card before what [`draw`](Self::draw) gave is drawn.
    pub fn new_parts(&mut self) -> Vec<ImagePart> {
        std::mem::take(&mut self.atlas.parts)
    }
}
