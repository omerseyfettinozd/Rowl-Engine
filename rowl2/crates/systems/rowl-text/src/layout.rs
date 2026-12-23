use std::ops::Range;
use std::sync::Arc;

use parley::fontique::{
    Blob, Collection, CollectionOptions, FallbackKey, FamilyId, GenericFamily, Script, SourceCache,
};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontFamilyName, FontStyle, FontWeight,
    Layout, LayoutContext, LineHeight, OverflowWrap, StyleProperty, TextWrapMode,
};
use rowl_frame::Color;

use crate::atlas::{Atlas, Face};
use crate::markup::{Markup, Ruby, Style};

/// Fonts that come with the engine: Latin, Greek, Cyrillic, Hebrew and Arabic letters.
const BUILT_IN: [&[u8]; 5] = [
    include_bytes!("../fonts/LiberationSans-Regular.ttf"),
    include_bytes!("../fonts/LiberationSans-Bold.ttf"),
    // For what the first one lacks, such as the sign of the Turkish lira.
    include_bytes!("../fonts/NotoSans-Regular.ttf"),
    include_bytes!("../fonts/NotoSansArabic-Regular.ttf"),
    include_bytes!("../fonts/NotoSansArabic-Bold.ttf"),
];
/// The font of a text that names none.
pub const DEFAULT_FONT: &str = "Liberation Sans";

/// A font that has one of these letters is asked for the whole script when another font lacks it.
const SCRIPTS: [(&[u8; 4], char); 27] = [
    (b"Latn", 'a'),
    (b"Grek", 'α'),
    (b"Cyrl", 'я'),
    (b"Armn", 'ա'),
    (b"Geor", 'ა'),
    (b"Hebr", 'א'),
    (b"Arab", 'ب'),
    (b"Syrc", 'ܐ'),
    (b"Thaa", 'ހ'),
    (b"Ethi", 'አ'),
    (b"Deva", 'अ'),
    (b"Beng", 'অ'),
    (b"Guru", 'ਅ'),
    (b"Gujr", 'અ'),
    (b"Orya", 'ଅ'),
    (b"Taml", 'அ'),
    (b"Telu", 'అ'),
    (b"Knda", 'ಅ'),
    (b"Mlym", 'അ'),
    (b"Sinh", 'අ'),
    (b"Thai", 'ก'),
    (b"Laoo", 'ກ'),
    (b"Khmr", 'ក'),
    (b"Mymr", 'က'),
    (b"Hira", 'あ'),
    (b"Kana", 'ア'),
    (b"Hang", '한'),
];
const HAN: (&[u8; 4], char) = (b"Hani", '一');
const EMOJI: char = '😀';

/// Letters of a reading are this much smaller than those below.
const RUBY_SIZE: f32 = 0.5;
/// How much higher a line is with readings above it, in letter sizes.
const RUBY_SPACE: f32 = 0.55;

/// Where the lines of a text begin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Where reading begins: on the left, or on the right in Arabic and Hebrew.
    #[default]
    Start,
    /// On the left.
    Left,
    /// In the middle.
    Center,
    /// They end on the right.
    Right,
    /// They fill the width.
    Justify,
}

/// How a text looks where its tags say nothing else.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The family name of its font.
    pub font: String,
    /// The size of its letters.
    pub size: f32,
    /// The color of its letters.
    pub color: Color,
    /// From line to line, in letter sizes.
    pub line_height: f32,
    /// Where its lines begin.
    pub align: Align,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            font: DEFAULT_FONT.to_owned(),
            size: 32.0,
            color: [1.0; 4],
            line_height: 1.35,
            align: Align::Start,
        }
    }
}

/// One drawn letter, or a part of one.
#[derive(Clone, Debug)]
pub(crate) struct Letter {
    pub face: usize,
    pub glyph: u32,
    pub size: f32,
    /// Where its base line begins.
    pub at: [f32; 2],
    pub advance: f32,
    /// Slanted because the font has no italic letters, in degrees.
    pub skew: f32,
    /// Made thicker because the font has no bold letters.
    pub bold: bool,
    pub unit: usize,
    pub style: usize,
}

/// A line under a letter.
#[derive(Clone, Debug)]
pub(crate) struct Bar {
    pub x: Range<f32>,
    pub y: f32,
    pub height: f32,
    pub unit: usize,
    pub style: usize,
}

/// What of a style is needed for drawing.
#[derive(Clone, Debug)]
pub(crate) struct Ink {
    pub color: Color,
    pub shake: f32,
    pub wave: [f32; 2],
}

/// When a letter appears.
#[derive(Clone, Copy, Debug, Default)]
struct Moment {
    /// Seconds of all pauses up to it.
    pause: f32,
    /// Letters before it; one that appears twice as fast is half a letter.
    letters: f32,
}

/// A text that is laid out: every letter has its place.
#[derive(Clone, Debug)]
pub struct TextBlock {
    /// How much room it takes.
    pub size: [f32; 2],
    /// Letters no font has. The project needs one more font for them.
    pub missing: Vec<char>,
    pub(crate) letters: Vec<Letter>,
    pub(crate) bars: Vec<Bar>,
    pub(crate) inks: Vec<Ink>,
    moments: Vec<Moment>,
    signs: Vec<char>,
    end: Moment,
    links: Vec<(Arc<str>, [Range<f32>; 2])>,
}

impl Moment {
    fn seconds(self, per_second: f32) -> f32 {
        self.pause + self.letters / per_second
    }
}

impl TextBlock {
    /// The number of letters as readers count them.
    pub fn count(&self) -> usize {
        self.moments.len()
    }

    /// The first sign of a letter as readers count them.
    pub fn sign(&self, letter: usize) -> Option<char> {
        self.signs.get(letter).copied()
    }

    /// How many letters are there after some seconds, when so many appear in one. With 0 or less
    /// all are there at once.
    pub fn shown_after(&self, seconds: f32, per_second: f32) -> usize {
        if per_second <= 0.0 {
            return self.count();
        }
        let there = |moment: &Moment| moment.seconds(per_second) <= seconds;
        self.moments.partition_point(there)
    }

    /// Seconds from the beginning until one more letter than `shown` is there.
    pub fn next_after(&self, shown: usize, per_second: f32) -> Option<f32> {
        Some(self.moments.get(shown)?.seconds(per_second))
    }

    /// Seconds until the last letter is there and the pause after it is over.
    pub fn seconds(&self, per_second: f32) -> f32 {
        if per_second <= 0.0 {
            return 0.0;
        }
        self.end.seconds(per_second)
    }

    /// Whether letters move all the time.
    pub fn moves(&self) -> bool {
        let moves = |ink: &Ink| ink.shake > 0.0 || ink.wave[1] > 0.0;
        self.letters
            .iter()
            .any(|letter| moves(&self.inks[letter.style]))
    }

    /// The link at a place, counted from the left upper corner of the text.
    pub fn link_at(&self, [x, y]: [f32; 2]) -> Option<&str> {
        let hit = |(_, [xs, ys]): &&(_, [Range<f32>; 2])| xs.contains(&x) && ys.contains(&y);
        self.links.iter().find(hit).map(|(link, _)| &**link)
    }
}

/// A font file that cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadFont;

impl std::fmt::Display for BadFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("this is not a font file")
    }
}

impl std::error::Error for BadFont {}

/// Lays out texts and draws their letters. It keeps the fonts and the pictures of the letters.
pub struct Typesetter {
    fonts: FontContext,
    /// Fonts by the name that the project gave them.
    names: Vec<(String, String)>,
    context: LayoutContext<usize>,
    pub(crate) atlas: Atlas,
}

/// One cluster of letters that belong together, on its place.
struct Placed {
    text: Range<usize>,
    x: Range<f32>,
    baseline: f32,
    size: f32,
    line: usize,
}

impl Typesetter {
    /// With the fonts of the engine. The pictures of letters get texture numbers from
    /// `first_texture` on.
    pub fn new(first_texture: u64) -> Self {
        // What a game looks like must not depend on the fonts of the computer.
        let collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        let mut new = Self {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            names: Vec::new(),
            context: LayoutContext::new(),
            atlas: Atlas::new(first_texture),
        };
        for font in BUILT_IN {
            // They are part of the program; a test makes sure that they can be read.
            let _ = new.register(Blob::new(Arc::new(font)));
        }
        new
    }

    /// Adds a font file; it also helps out where other fonts lack letters, after those that were
    /// added before. Tells the names of its families.
    pub fn add_font(
        &mut self,
        file: impl AsRef<[u8]> + Send + Sync + 'static,
    ) -> Result<Vec<String>, BadFont> {
        self.register(Blob::new(Arc::new(file)))
    }

    /// Lets `<font=name>` mean a family.
    pub fn name_font(&mut self, name: impl Into<String>, family: impl Into<String>) {
        self.names.insert(0, (name.into(), family.into()));
    }

    fn register(&mut self, file: Blob<u8>) -> Result<Vec<String>, BadFont> {
        let collection = &mut self.fonts.collection;
        let found = collection.register_fonts(file.clone(), None);
        let mut families: Vec<(FamilyId, String)> = Vec::new();
        for (family, fonts) in &found {
            let name = collection.family_name(*family).unwrap_or_default();
            families.push((*family, name.to_owned()));
            let Some(font) = fonts.first() else { continue };
            let index = font.charmap_index();
            let Some(letters) = index.charmap(file.as_ref()) else {
                continue;
            };
            let has = |letter: char| letters.map(letter).is_some_and(|glyph| glyph != 0);
            for (script, letter) in SCRIPTS.into_iter().chain([HAN]) {
                let key = FallbackKey::from(Script::from_bytes(*script));
                let known = collection.fallback_families(key).any(|id| id == *family);
                if has(letter) && !known {
                    collection.append_fallbacks(key, [*family].into_iter());
                }
            }
            let known = |id| id == *family;
            if has(EMOJI) && !collection.generic_families(GenericFamily::Emoji).any(known) {
                let family = [*family].into_iter();
                collection.append_generic_families(GenericFamily::Emoji, family);
            }
        }
        // The fonts of one file come in no fixed order.
        families.sort_by(|a, b| a.1.cmp(&b.1));
        families.dedup();
        match families.is_empty() {
            true => Err(BadFont),
            false => Ok(families.into_iter().map(|(_, name)| name).collect()),
        }
    }

    fn family<'a>(&'a self, name: &'a str) -> &'a str {
        let named = self.names.iter().find(|(own, _)| own == name);
        named.map_or(name, |(_, family)| family)
    }

    /// Shapes a text; `spread` is the room added between the letters of some parts of it, which
    /// stay in one line.
    fn shape(
        &mut self,
        markup: &Markup,
        look: &Look,
        line_height: f32,
        spread: &[(Range<usize>, f32)],
    ) -> Layout<usize> {
        let family = |this: &Self, name: &str| {
            let own = FontFamilyName::Named(this.family(name).to_owned().into());
            let default = FontFamilyName::Named(DEFAULT_FONT.into());
            FontFamily::List(vec![own, default].into())
        };
        let base = family(self, &look.font);
        let mut fonts = Vec::new();
        for (_, style) in &markup.styles {
            fonts.push(style.font.as_ref().map(|name| family(self, name)));
        }
        let mut builder = self
            .context
            .ranged_builder(&mut self.fonts, &markup.text, 1.0, false);
        builder.push_default(base);
        builder.push_default(StyleProperty::FontSize(look.size));
        builder.push_default(LineHeight::FontSizeRelative(line_height));
        // A word longer than the line is broken rather than cut off.
        builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        let mut from = 0;
        for (index, ((end, style), font)) in markup.styles.iter().zip(fonts).enumerate() {
            let range = from..*end;
            from = *end;
            builder.push(StyleProperty::Brush(index), range.clone());
            if style.bold {
                let bold = StyleProperty::FontWeight(FontWeight::BOLD);
                builder.push(bold, range.clone());
            }
            if style.italic {
                let italic = StyleProperty::FontStyle(FontStyle::Italic);
                builder.push(italic, range.clone());
            }
            if let Some(size) = style.size {
                builder.push(StyleProperty::FontSize(size), range.clone());
            }
            if let Some(font) = font {
                builder.push(font, range);
            }
        }
        for (range, room) in spread {
            let whole = StyleProperty::TextWrapMode(TextWrapMode::NoWrap);
            builder.push(whole, range.clone());
            builder.push(StyleProperty::LetterSpacing(*room), range.clone());
        }
        builder.build(&markup.text)
    }

    /// Lays out a text in lines of up to `width`.
    pub fn lay_out(&mut self, markup: &Markup, look: &Look, width: f32) -> TextBlock {
        // Readings first: a base that is narrower than its reading is spread out below it.
        let small = Look {
            size: look.size * RUBY_SIZE,
            align: Align::Left,
            ..look.clone()
        };
        let mut readings = Vec::new();
        for ruby in &markup.ruby {
            let style = markup.style_at(ruby.base.start);
            let mut reading = Markup::default();
            reading.text.clone_from(&ruby.reading);
            let size = style.size.map(|size| size * RUBY_SIZE);
            let style = Style {
                size,
                ..style.clone()
            };
            reading.styles.push((reading.text.len(), style));
            let mut layout = self.shape(&reading, &small, 1.0, &[]);
            layout.break_all_lines(None);
            readings.push(layout);
        }
        let line_height = look.line_height + if readings.is_empty() { 0.0 } else { RUBY_SPACE };
        let mut layout = self.shape(markup, look, line_height, &[]);
        layout.break_all_lines(None);
        let mut spread = Vec::new();
        if !readings.is_empty() {
            let placed = place(&layout);
            for (ruby, reading) in markup.ruby.iter().zip(&readings) {
                let base = placed.iter().filter(|part| inside(part, &ruby.base));
                let (count, wide) = base.fold((0, 0.0), |(count, wide), part| {
                    (count + 1, wide + part.x.end - part.x.start)
                });
                // A base that does not fit into a line is broken like any other text.
                if count > 0 && wide.max(reading.width()) <= width {
                    let room = (reading.width() - wide).max(0.0) / count as f32;
                    spread.push((ruby.base.clone(), room));
                }
            }
        }
        if !spread.is_empty() {
            layout = self.shape(markup, look, line_height, &spread);
        }
        let align = match look.align {
            Align::Start => Alignment::Start,
            Align::Left => Alignment::Left,
            Align::Center => Alignment::Center,
            Align::Right => Alignment::Right,
            Align::Justify => Alignment::Justify,
        };
        layout.set_alignment(align, AlignmentOptions::default());
        layout.break_all_lines(Some(width.max(1.0)));

        let placed = place(&layout);
        let mut starts: Vec<usize> = placed.iter().map(|part| part.text.start).collect();
        starts.sort_unstable();
        starts.dedup();
        let mut block = TextBlock {
            size: [layout.width(), layout.height()],
            missing: Vec::new(),
            letters: Vec::new(),
            bars: Vec::new(),
            inks: Vec::new(),
            moments: Vec::new(),
            signs: Vec::new(),
            end: Moment::default(),
            links: Vec::new(),
        };
        block
            .inks
            .extend(markup.styles.iter().map(|(_, style)| Ink {
                color: style.color.unwrap_or(look.color),
                shake: style.shake.unwrap_or(0.0),
                wave: style.wave.unwrap_or_default(),
            }));
        block.time(markup, &starts);
        // The room for readings is above each line, not half of it below.
        let down = if readings.is_empty() {
            0.0
        } else {
            RUBY_SPACE * look.size / 2.0
        };
        let spread_at = |at: usize| {
            let part = spread.iter().find(|(range, _)| range.contains(&at));
            part.map_or(0.0, |(_, room)| room / 2.0)
        };
        self.collect(&mut block, &layout, markup, &starts, [0.0, down], spread_at);
        for (ruby, reading) in markup.ruby.iter().zip(&readings) {
            self.set_reading(&mut block, ruby, reading, &placed, &starts, down);
        }
        block
    }

    /// Puts all letters of a layout into a block.
    fn collect(
        &mut self,
        block: &mut TextBlock,
        layout: &Layout<usize>,
        markup: &Markup,
        starts: &[usize],
        [right, down]: [f32; 2],
        shift: impl Fn(usize) -> f32,
    ) {
        for line in layout.lines() {
            let metrics = line.metrics();
            let y = metrics.baseline + down;
            let mut x = metrics.offset + right;
            for run in line.runs() {
                let face = self.atlas.face(Face {
                    data: run.font().clone(),
                    coords: run
                        .normalized_coords()
                        .iter()
                        .map(|at| at.to_bits())
                        .collect(),
                });
                let synthesis = run.synthesis();
                for cluster in run.visual_clusters() {
                    let text = cluster.text_range();
                    let unit = starts.partition_point(|start| *start <= text.start).max(1) - 1;
                    let style = cluster.style().brush;
                    let end = x + cluster.advance();
                    let mut pen = x + shift(text.start);
                    for glyph in cluster.glyphs() {
                        if glyph.id == 0 {
                            let lost = markup.text[text.clone()].chars();
                            let lost = lost.filter(|c| !c.is_control() && !c.is_whitespace());
                            block.missing.extend(lost);
                        }
                        block.letters.push(Letter {
                            face,
                            glyph: glyph.id,
                            size: run.font_size(),
                            at: [pen + glyph.x, y + glyph.y],
                            advance: glyph.advance,
                            skew: synthesis.skew().unwrap_or(0.0),
                            bold: synthesis.embolden(),
                            unit,
                            style,
                        });
                        pen += glyph.advance;
                    }
                    let own = markup.style_at(text.start);
                    if own.underline {
                        let metrics = run.font_metrics();
                        block.bars.push(Bar {
                            x: x..end,
                            y: y - metrics.underline_offset,
                            height: metrics.underline_size,
                            unit,
                            style,
                        });
                    }
                    if let Some(link) = &own.link {
                        let (top, end_y) = (metrics.block_min_coord, metrics.block_max_coord);
                        let area = [x..end, top + down..end_y + down];
                        block.links.push((Arc::clone(link), area));
                    }
                    x = end;
                }
            }
        }
        block.missing.sort_unstable();
        block.missing.dedup();
    }

    /// Puts a reading above its base; over a base in several lines it is shared out.
    fn set_reading(
        &mut self,
        block: &mut TextBlock,
        ruby: &Ruby,
        reading: &Layout<usize>,
        placed: &[Placed],
        starts: &[usize],
        down: f32,
    ) {
        // The parts of the base, one for each line.
        let mut parts: Vec<(usize, Range<f32>, f32, f32)> = Vec::new();
        for part in placed.iter().filter(|part| inside(part, &ruby.base)) {
            match parts.last_mut() {
                Some((line, x, _, size)) if *line == part.line => {
                    *x = x.start.min(part.x.start)..x.end.max(part.x.end);
                    *size = size.max(part.size);
                }
                _ => parts.push((part.line, part.x.clone(), part.baseline, part.size)),
            }
        }
        let all: f32 = parts.iter().map(|(_, x, ..)| x.end - x.start).sum();
        let unit = starts
            .partition_point(|start| *start <= ruby.base.start)
            .max(1)
            - 1;
        let style = block.letters.iter().find(|letter| letter.unit == unit);
        let style = style.map_or(0, |letter| letter.style);
        let mut small = TextBlock {
            letters: Vec::new(),
            bars: Vec::new(),
            inks: Vec::new(),
            moments: Vec::new(),
            signs: Vec::new(),
            links: Vec::new(),
            missing: std::mem::take(&mut block.missing),
            ..*block
        };
        let mut plain = Markup::default();
        plain.text.clone_from(&ruby.reading);
        self.collect(&mut small, reading, &plain, &[0], [0.0; 2], |_| 0.0);
        block.missing = small.missing;
        let line = reading.lines().next();
        let own_line = line.map_or(0.0, |line| line.metrics().baseline);
        let mut done = 0.0;
        let last = parts.len().max(1) - 1;
        for (index, (_, x, baseline, size)) in parts.into_iter().enumerate() {
            let share = (x.end - x.start) / all.max(f32::MIN_POSITIVE);
            let own = done * reading.width()..(done + share) * reading.width();
            done += share;
            let left = (x.start + x.end - own.start - own.end) / 2.0;
            let y = baseline + down - size * (0.88 + RUBY_SIZE * 0.15);
            for letter in &small.letters {
                let middle = letter.at[0] + letter.advance / 2.0;
                // Marks may stand right at the ends, or a bit beyond them.
                let after = index == 0 || middle >= own.start;
                if after && (index == last || middle < own.end) {
                    let at = [letter.at[0] + left, y + letter.at[1] - own_line];
                    block.letters.push(Letter {
                        at,
                        unit,
                        style,
                        ..letter.clone()
                    });
                }
            }
        }
    }
}

impl TextBlock {
    fn time(&mut self, markup: &Markup, starts: &[usize]) {
        let mut pauses = markup.pauses.iter().peekable();
        let mut now = Moment::default();
        for (index, start) in starts.iter().enumerate() {
            let next = starts.get(index + 1).copied().unwrap_or(markup.text.len());
            while let Some((_, pause)) = pauses.next_if(|(at, _)| *at < next) {
                now.pause += pause;
            }
            self.moments.push(now);
            self.signs.extend(markup.text[*start..].chars().next());
            now.letters += 1.0 / markup.style_at(*start).speed;
        }
        now.pause += pauses.map(|(_, pause)| pause).sum::<f32>();
        self.end = now;
    }
}

fn inside(part: &Placed, range: &Range<usize>) -> bool {
    range.contains(&part.text.start)
}

fn place(layout: &Layout<usize>) -> Vec<Placed> {
    let mut placed = Vec::new();
    for (number, line) in layout.lines().enumerate() {
        let mut x = line.metrics().offset;
        for run in line.runs() {
            for cluster in run.visual_clusters() {
                let end = x + cluster.advance();
                placed.push(Placed {
                    text: cluster.text_range(),
                    x: x..end,
                    baseline: line.metrics().baseline,
                    size: run.font_size(),
                    line: number,
                });
                x = end;
            }
        }
    }
    placed
}
