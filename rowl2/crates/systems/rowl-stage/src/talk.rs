//! What is said and asked, in boxes over the picture. It is simple on purpose: `rowl-ui` will
//! bring the real thing.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use rowl_frame::{Color, ImagePart, Quad, Rect, TextureId, color};
use rowl_schema::{ProjectFile, ProjectSet, Value};
use rowl_story::{Shown, Story, StoryScene};
use rowl_text::{Align, Look, Markup, Show, TextBlock, Typesetter};
use rowl_util::Id;

use crate::play::{Blip, Play};
use crate::settings::Settings;

/// The renderer numbers the images of the scenes from 0 on.
const LETTERS: u64 = 1 << 32;
/// How long a line stays while the player skips.
const SKIP: Duration = Duration::from_millis(50);
/// Seconds that a line stays by itself, however short it is.
const READING: f32 = 1.5;
/// Seconds more for each letter.
const LETTER: f32 = 0.04;
/// And never longer than this.
const LONGEST: f32 = 30.0;
/// How long a line stays after it was spoken.
const ECHO: Duration = Duration::from_millis(500);
/// Time between two pictures of letters that move.
const FRAME: Duration = Duration::from_millis(16);
/// The picture that all sizes without a style are made for.
const HEIGHT: f32 = 1080.0;
/// How far letters shrink so that a long text stays in its box.
const SHRINK: [f32; 6] = [1.0, 0.9, 0.8, 0.7, 0.6, 0.5];

type Fields = BTreeMap<String, Value>;

/// Values as they stand in the files, with something to fall back on.
struct Read<'a>(Option<&'a Fields>);

impl<'a> Read<'a> {
    fn get(&self, name: &str) -> Option<&'a Value> {
        self.0?.get(name)
    }

    fn number(&self, name: &str, default: f32) -> f32 {
        let number = match self.get(name) {
            Some(Value::Int(number)) => *number as f32,
            Some(Value::Float(number)) => *number as f32,
            _ => default,
        };
        if number.is_finite() { number } else { default }
    }

    fn text(&self, name: &str) -> &'a str {
        match self.get(name) {
            Some(Value::Text(text)) => text,
            _ => "",
        }
    }

    fn yes(&self, name: &str, default: bool) -> bool {
        match self.get(name) {
            Some(Value::Bool(yes)) => *yes,
            _ => default,
        }
    }

    fn color(&self, name: &str, default: &str) -> Color {
        let read = color(self.text(name)).or_else(|| color(default));
        read.unwrap_or([1.0; 4])
    }

    fn id(&self, name: &str) -> Option<Id> {
        self.text(name).parse().ok()
    }

    fn pair(&self, name: &str) -> [f32; 2] {
        let Some(Value::List(pair)) = self.get(name) else {
            return [0.0; 2];
        };
        [0, 1].map(|at| match pair.get(at) {
            Some(Value::Int(number)) => *number as f32,
            Some(Value::Float(number)) => *number as f32,
            _ => 0.0,
        })
    }

    fn list(&self, name: &str) -> &'a [Value] {
        match self.get(name) {
            Some(Value::List(list)) => list,
            _ => &[],
        }
    }
}

fn fields(value: Option<&Value>) -> Read<'_> {
    match value {
        Some(Value::Map(map)) => Read(Some(map)),
        _ => Read(None),
    }
}

/// A box and what is in it.
#[derive(Clone, Debug, PartialEq)]
struct Panel {
    area: Rect,
    fill: Color,
    /// Its color while the pointer is over it.
    hover: Color,
    edge: Color,
    ring: f32,
    radius: f32,
    image: Option<String>,
    text: String,
    look: Look,
    /// From the edge to the text, sideways and from above.
    space: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
struct Speech {
    panel: Panel,
    /// Who speaks, on a badge.
    speaker: Option<Panel>,
    /// Letters in a second; 0 shows all at once.
    speed: f32,
    /// Seconds from the last letter until the story goes on by itself.
    auto: Option<f32>,
    blips: Option<Blips>,
}

/// How letters sound.
#[derive(Clone, Debug, PartialEq)]
struct Blips {
    blip: Blip,
    /// How far the pitch goes up and down from letter to letter.
    variance: f32,
    /// Every how many letters.
    every: usize,
    /// Not with spaces, points and the like.
    skip: bool,
}

/// Always the same for the same letter at the same place, from -1 to 1.
fn chance(at: usize, sign: char) -> f32 {
    let mixed = (at as u32).wrapping_mul(2_654_435_761) ^ (sign as u32).wrapping_mul(2_246_822_519);
    (mixed % 1000) as f32 / 500.0 - 1.0
}

fn blips(data: &Read<'_>) -> Option<Blips> {
    let own = fields(data.get("voice_blip"));
    let asset = [data.text("typewriter_sound"), own.text("sound")];
    let asset = asset.into_iter().find(|asset| !asset.is_empty())?;
    Some(Blips {
        blip: Blip {
            asset: asset.to_owned(),
            gain: own.number("gain", 0.85),
            pitch: own.number("pitch", 1.0),
        },
        variance: own.number("variance", 0.08).clamp(0.0, 1.0),
        every: own.number("cadence", 1.0).max(1.0) as usize,
        skip: own.yes("skip_punctuation", true),
    })
}

#[derive(Clone, Debug, PartialEq)]
struct Button {
    panel: Panel,
    /// Its place among the options that can be chosen.
    open: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Content {
    speech: Option<Speech>,
    buttons: Vec<Button>,
}

/// How the player wants to go through the story.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    /// A line stays until the player goes on.
    #[default]
    Own,
    /// A line goes on by itself when there was time to read it. Menus wait.
    Auto,
    /// Lines rush by until a menu, the end or a line that the player has not read.
    Skip,
    /// The same, but unread lines rush by too.
    SkipAll,
}

impl Pace {
    fn skips(self) -> bool {
        matches!(self, Self::Skip | Self::SkipAll)
    }
}

/// Shows what the story says, letter by letter, and the options to choose from.
pub struct Talk {
    setter: Typesetter,
    content: Content,
    speech: Option<TextBlock>,
    speaker: Option<TextBlock>,
    buttons: Vec<TextBlock>,
    /// Lines that were shown so far, to tell a line from the same one again.
    lines: u64,
    began: Duration,
    /// The player did not want to wait for the letters.
    whole: bool,
    selected: Option<usize>,
    /// The story was already told to go on after this line.
    gone_on: bool,
    /// Letters that were heard, or skipped.
    heard: usize,
    pace: Pace,
    settings: Settings,
    /// How fast the letters of this line come. Not the setting, so that none of them jumps.
    haste: f32,
    /// When the voice of this line was heard the last time.
    heard_voice: Option<Duration>,
    /// The player had read this line before.
    known: bool,
}

/// What there is at a place of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// An option, counted among those that can be chosen.
    Open(usize),
    /// An option that cannot be chosen.
    Locked,
    /// No option.
    Empty,
}

impl Default for Talk {
    fn default() -> Self {
        Self {
            setter: Typesetter::new(LETTERS),
            content: Content::default(),
            speech: None,
            speaker: None,
            buttons: Vec::new(),
            lines: 0,
            began: Duration::ZERO,
            whole: false,
            selected: None,
            gone_on: false,
            heard: 0,
            pace: Pace::Own,
            settings: Settings::default(),
            haste: 1.0,
            heard_voice: None,
            known: false,
        }
    }
}

fn style(project: &ProjectSet, id: Option<Id>) -> Option<&Fields> {
    match project.file(project.path_of(id?)?)? {
        ProjectFile::Style(style) => Some(&style.extra),
        _ => None,
    }
}

fn align(name: &str, default: Align) -> Align {
    match name.to_ascii_lowercase().as_str() {
        // Arabic begins on the right even where the author thought of the left.
        "left" | "start" => Align::Start,
        "center" => Align::Center,
        "right" => Align::Right,
        "justify" => Align::Justify,
        _ => default,
    }
}

/// The data of a component, and the box of its object.
fn component(scene: &StoryScene, id: Id) -> Option<(&Fields, Rect)> {
    let object = |object: &&rowl_schema::Object| object.components.iter().any(|part| part.id == id);
    let object = scene.doc().objects.iter().find(object)?;
    let part = object.components.iter().find(|part| part.id == id)?;
    let mut parts = object.components.iter();
    let place = parts.find(|part| part.type_name.as_str() == "rowl.transform");
    let place = Read(place.map(|place| &place.data));
    let ([x, y], [w, h]) = (place.pair("position"), place.pair("size"));
    let scale = place.number("scale", 1.0);
    // Like images it is scaled around its middle.
    let (wide, high) = (w * scale, h * scale);
    let area = Rect::new(x + (w - wide) / 2.0, y + (h - high) / 2.0, wide, high);
    Some((&part.data, area))
}

fn image(style: &Read<'_>, names: &[&str]) -> Option<String> {
    let mut names = names.iter().map(|name| style.text(name));
    names.find(|name| !name.is_empty()).map(str::to_owned)
}

/// The box that holds what is said, still without text.
fn speech_panel(style: &Read<'_>, area: Rect, size: [f32; 2]) -> Panel {
    let unit = size[1] / HEIGHT;
    let area = if area.w > 0.0 && area.h > 0.0 {
        area
    } else {
        let high = 200.0 * unit;
        Rect::new(size[0] * 0.05, size[1] * 0.95 - high, size[0] * 0.9, high)
    };
    let mut fill = style.color("box_color", "#0F0F1A");
    fill[3] *= style.number("box_opacity", 0.88).clamp(0.0, 1.0);
    Panel {
        area,
        fill,
        hover: fill,
        edge: style.color("border_color", "#00F0FF"),
        ring: style.number("border_thickness", 2.0).max(0.0),
        radius: style.number("corner_radius", 8.0),
        image: image(style, &["custom_box_texture"]),
        text: String::new(),
        look: Look {
            size: style.number("font_size", 24.0 * unit).max(1.0),
            color: style.color("text_color", "#F1F5F9"),
            align: align(style.text("text_alignment"), Align::Start),
            ..Look::default()
        },
        space: [24.0 * unit, 28.0 * unit],
    }
}

fn badge(style: &Read<'_>, below: &Panel, name: &str, unit: f32) -> Panel {
    let size = style.number("speaker_font_size", 20.0 * unit).max(1.0);
    let high = size * 1.4 + 12.0 * unit;
    let fill = style.color("speaker_color", "#38BDF8");
    // Dark letters on a light badge and light ones on a dark one.
    let light = fill[0] * 0.299 + fill[1] * 0.587 + fill[2] * 0.114;
    let letters = if light > 0.6 { 0.08 } else { 1.0 };
    Panel {
        // Its width follows from the name.
        area: Rect::new(
            below.area.x + 20.0 * unit,
            below.area.y - high * 0.6,
            below.area.w * 0.8,
            high,
        ),
        fill,
        hover: fill,
        edge: [1.0, 1.0, 1.0, 0.0],
        ring: 0.0,
        radius: below.radius.min(high / 2.0),
        image: None,
        text: name.to_owned(),
        look: Look {
            size,
            color: [letters, letters, letters, 1.0],
            // The badge is made as wide as the name.
            align: Align::Left,
            ..Look::default()
        },
        space: [16.0 * unit, 0.0],
    }
}

fn button(style: &Read<'_>, row: usize, open: bool, text: &str, size: [f32; 2]) -> Panel {
    let unit = size[1] / HEIGHT;
    let wide = style.number("width", 560.0 * unit);
    let area = Rect::new(
        style.number("x", (size[0] - wide) / 2.0),
        style.number("y", (520.0 + row as f32 * 80.0) * unit),
        wide,
        style.number("height", 64.0 * unit),
    );
    let opacity = style.number("opacity", 1.0).clamp(0.0, 1.0);
    let faded = |mut color: Color| {
        color[3] *= opacity;
        color
    };
    let fill = faded(style.color("background_color", "#1E293B"));
    let mut letters = style.color("text_color", "#FFFFFF");
    let mut edge = faded(style.color("border_color", "#38BDF8"));
    let (fill, hover) = if open {
        (fill, faded(style.color("hover_color", "#0EA5E9")))
    } else {
        letters[3] *= 0.5;
        edge[3] *= 0.4;
        let fill = faded(style.color("disabled_color", "#1E293B"));
        (fill, fill)
    };
    let font = match style.text("font_family") {
        "" | "Default" => Look::default().font,
        name => name.to_owned(),
    };
    Panel {
        area,
        fill,
        hover,
        edge,
        ring: style.number("border_thickness", 2.0).max(0.0),
        radius: style.number("corner_radius", 8.0),
        image: image(style, &["normal_image", "background_image"]),
        text: text.to_owned(),
        look: Look {
            font,
            size: style.number("font_size", 22.0 * unit).max(1.0),
            color: letters,
            align: align(style.text("text_alignment"), Align::Center),
            ..Look::default()
        },
        space: [12.0 * unit, 0.0],
    }
}

fn content(play: &Play) -> Content {
    let mut content = Content::default();
    let Some((story, scene)) = play.story().and_then(|story| Some((story, story.scene()?))) else {
        return content;
    };
    let project = play.project();
    let size = play.size().map(|side| side as f32);
    let unit = size[1] / HEIGHT;
    let said = story.line().and_then(|line| {
        let (data, area) = component(scene, line.component)?;
        let data = Read(Some(data));
        let look = Read(style(project, data.id("box_style")));
        let mut panel = speech_panel(&look, area, size);
        panel.text = fields(data.list("lines").get(line.index))
            .text("text")
            .to_owned();
        let mut speaker = data.text("speaker");
        if let Some(path) = data
            .id("speaker_character")
            .and_then(|id| project.path_of(id))
            && let (true, Some(ProjectFile::Character(known))) =
                (speaker.is_empty(), project.file(path))
        {
            speaker = &known.name;
        }
        let speaker = (!speaker.trim().is_empty()).then(|| badge(&look, &panel, speaker, unit));
        let speed = match data.yes("typewriter_enabled", true) {
            true => data.number("text_speed", 30.0),
            false => 0.0,
        };
        let auto = data.yes("auto_advance", false);
        let auto = auto.then(|| data.number("auto_advance_delay", 2.0).clamp(0.0, 60.0));
        Some(Speech {
            panel,
            speaker,
            speed,
            auto,
            blips: blips(&data),
        })
    });
    content.speech = said;
    let menu = story.menu().zip(scene.choice.as_ref());
    let Some((options, choice)) = menu else {
        return content;
    };
    let Some((data, _)) = component(scene, choice.component) else {
        return content;
    };
    let data = Read(Some(data));
    let look = Read(style(project, data.id("box_style")));
    // A question of its own takes the place of the last line.
    if !data.text("prompt").trim().is_empty() {
        let panel = content.speech.take().map(|speech| speech.panel);
        let mut panel = panel.unwrap_or_else(|| speech_panel(&Read(None), Rect::default(), size));
        data.text("prompt").clone_into(&mut panel.text);
        content.speech = Some(Speech {
            panel,
            speaker: None,
            speed: 0.0,
            auto: None,
            blips: None,
        });
    }
    let (mut row, mut open) = (0, 0);
    for (at, (_, shown)) in options.enumerate() {
        if shown == Shown::Hidden {
            continue;
        }
        let option = fields(data.list("options").get(at));
        let own = fields(look.list("buttons").get(at));
        let is_open = shown == Shown::Open;
        let mut text = option.text("text").to_owned();
        let hint = option.text("locked_hint");
        if !is_open && !hint.trim().is_empty() {
            text = format!("{text} ({hint})");
        }
        content.buttons.push(Button {
            panel: button(&own, row, is_open, &text, size),
            open: is_open.then_some(open),
        });
        row += 1;
        open += usize::from(is_open);
    }
    content
}

impl Panel {
    /// The box itself; `picture` finds the texture of its image.
    fn draw(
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

    /// The text, in letters that are small enough for the box.
    fn lay_out(&self, setter: &mut Typesetter, play: &Play, room: [f32; 2]) -> TextBlock {
        let text = Markup::with_variables(&self.text, |name| play.variable(name));
        let mut fitting = |size| {
            let look = Look {
                size: self.look.size * size,
                ..self.look.clone()
            };
            setter.lay_out(&text, &look, room[0])
        };
        let mut block = fitting(SHRINK[0]);
        for size in &SHRINK[1..] {
            if block.size[1] <= room[1] {
                break;
            }
            block = fitting(*size);
        }
        block
    }
}

impl Talk {
    /// Takes in what the story says now.
    pub fn refresh(&mut self, play: &Play, now: Duration) {
        let content = content(play);
        self.settings = play.settings();
        if self.lines != play.lines() {
            self.lines = play.lines();
            self.began = now;
            self.whole = false;
            self.gone_on = false;
            self.heard = 0;
            self.known = play.known();
            self.heard_voice = None;
            self.haste = if self.settings.text_at_once {
                0.0
            } else {
                self.settings.text_speed
            };
        }
        if content.buttons != self.content.buttons {
            self.selected = None;
        }
        // A variable in a text may have changed, so everything is laid out again.
        self.content = content;
        let setter = &mut self.setter;
        self.speech = self.content.speech.as_ref().map(|speech| {
            let ([left, top], area) = (speech.panel.space, speech.panel.area);
            let room = [area.w - 2.0 * left, area.h - top - left / 2.0];
            speech.panel.lay_out(setter, play, room)
        });
        let speech = self.content.speech.as_mut();
        self.speaker = speech.and_then(|speech| {
            let badge = speech.speaker.as_mut()?;
            let room = [badge.area.w - 2.0 * badge.space[0], badge.area.h];
            let block = badge.lay_out(setter, play, room);
            badge.area.w = block.size[0].min(room[0]) + 2.0 * badge.space[0];
            Some(block)
        });
        let buttons = self.content.buttons.iter().map(|Button { panel, .. }| {
            let room = [panel.area.w - 2.0 * panel.space[0], panel.area.h];
            panel.lay_out(setter, play, room)
        });
        self.buttons = buttons.collect();
        let over = play.story().is_none_or(Story::is_over);
        if over || !self.may(self.pace) {
            self.pace = Pace::Own;
        }
    }

    /// Whether this line can be gone through like this.
    fn may(&self, pace: Pace) -> bool {
        let line = self.content.speech.is_some() && self.content.buttons.is_empty();
        !pace.skips() || line && (self.known || pace == Pace::SkipAll)
    }

    /// How the story is gone through. Skipping ends by itself, see [`Pace`].
    pub fn pace(&self) -> Pace {
        self.pace
    }

    /// How the player skips.
    pub fn skipping(&self) -> Pace {
        if self.settings.skip_unread {
            Pace::SkipAll
        } else {
            Pace::Skip
        }
    }

    /// Goes through the story like this from now on.
    pub fn set_pace(&mut self, pace: Pace, now: Duration) {
        if pace == self.pace || !self.may(pace) {
            return;
        }
        if self.pace.skips() || pace.skips() || !self.typing(now) {
            // A line that is all there gets its whole time, counted from now.
            self.finish(now);
        }
        self.pace = pace;
    }

    /// The line begins now.
    pub fn begin(&mut self, now: Duration) {
        self.began = now;
    }

    /// The sound of the letters that are new since the last call; one for all of them. Letters that
    /// are there at once make none.
    pub fn blip(&mut self, now: Duration) -> Option<Blip> {
        let there = self.letters(now);
        let new = std::mem::replace(&mut self.heard, there)..there;
        if self.speed() <= 0.0 {
            return None;
        }
        let (speech, how) = (self.speech.as_ref()?, self.content.speech.as_ref()?);
        let how = how.blips.as_ref()?;
        let (at, sign) = new
            .filter(|at| at % how.every == 0)
            .filter_map(|at| Some((at, speech.sign(at)?)))
            .find(|(_, sign)| !how.skip || sign.is_alphanumeric())?;
        let mut blip = how.blip.clone();
        blip.pitch = (blip.pitch + chance(at, sign) * how.variance).clamp(0.25, 4.0);
        Some(blip)
    }

    /// Letters that no font has.
    pub fn missing(&self) -> BTreeSet<char> {
        let blocks = self.speech.iter().chain(&self.speaker).chain(&self.buttons);
        blocks.flat_map(|block| &block.missing).copied().collect()
    }

    fn speed(&self) -> f32 {
        match &self.content.speech {
            Some(speech) if !self.whole && !self.pace.skips() => speech.speed * self.haste,
            _ => 0.0,
        }
    }

    fn letters(&self, now: Duration) -> usize {
        let passed = now.saturating_sub(self.began).as_secs_f32();
        let speech = self.speech.as_ref();
        speech.map_or(0, |speech| speech.shown_after(passed, self.speed()))
    }

    /// Whether letters are still to come.
    pub fn typing(&self, now: Duration) -> bool {
        let speech = self.speech.as_ref();
        speech.is_some_and(|speech| self.letters(now) < speech.count())
    }

    /// Shows all letters at once.
    pub fn finish(&mut self, now: Duration) {
        self.whole = true;
        // The time until the story goes on by itself begins now.
        self.began = now;
    }

    /// When the story goes on by itself.
    fn auto(&self) -> Option<Duration> {
        let of_author = self.content.speech.as_ref()?.auto;
        if self.gone_on || !self.content.buttons.is_empty() {
            return None;
        }
        if self.pace.skips() {
            return Some(self.began + SKIP);
        }
        let speech = self.speech.as_ref()?;
        let wait = of_author.or_else(|| {
            let read = READING + speech.count() as f32 * LETTER;
            let read = read.min(LONGEST) * self.settings.auto_wait;
            (self.pace == Pace::Auto).then_some(read)
        })?;
        let typed = speech.seconds(self.speed());
        let read = self.began + Duration::try_from_secs_f32(typed + wait).ok()?;
        // Nobody is cut off. While somebody speaks this is always a little ahead.
        let spoken = self.heard_voice.map(|heard| heard + ECHO);
        Some(spoken.map_or(read, |spoken| spoken.max(read)))
    }

    /// To be told whether the line is still being spoken before [`Self::is_due`] is asked.
    pub fn listen(&mut self, speaks: bool, now: Duration) {
        if speaks {
            self.heard_voice = Some(now);
        }
    }

    /// Whether it is time for the next line; true only once for a line.
    pub fn is_due(&mut self, now: Duration) -> bool {
        let due = self.auto().is_some_and(|auto| auto <= now);
        self.gone_on |= due;
        due
    }

    /// How long until something changes by itself.
    pub fn wait(&self, now: Duration) -> Option<Duration> {
        let blocks = self.speech.iter().chain(&self.speaker).chain(&self.buttons);
        let moving = blocks.into_iter().any(TextBlock::moves).then_some(FRAME);
        let speech = self.speech.as_ref();
        let letter = speech.and_then(|speech| speech.next_after(self.letters(now), self.speed()));
        let letter = letter.and_then(|letter| Duration::try_from_secs_f32(letter).ok());
        let events = [letter.map(|letter| self.began + letter), self.auto()];
        let events = events.into_iter().flatten();
        // A little later, so that it has surely come by then.
        let until = |at: Duration| at.saturating_sub(now) + Duration::from_millis(1);
        events.map(until).chain(moving).min()
    }

    /// What there is at a place of the picture.
    pub fn spot(&self, at: [f32; 2]) -> Spot {
        let mut buttons = self.content.buttons.iter().rev();
        match buttons.find(|button| button.panel.area.contains(at)) {
            Some(Button {
                open: Some(option), ..
            }) => Spot::Open(*option),
            Some(_) => Spot::Locked,
            None => Spot::Empty,
        }
    }

    /// Marks an option.
    pub fn select(&mut self, option: Option<usize>) {
        self.selected = option;
    }

    /// Marks the next option, or the one before; tells whether there are any.
    pub fn select_next(&mut self, back: bool) -> bool {
        let open = self.content.buttons.iter();
        let open = open.filter(|button| button.open.is_some()).count();
        if open == 0 {
            return false;
        }
        self.selected = Some(match (self.selected, back) {
            (None, false) => 0,
            (None, true) => open - 1,
            (Some(at), false) => (at + 1) % open,
            (Some(at), true) => (at + open - 1) % open,
        });
        true
    }

    /// The marked option.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// The images of the boxes.
    pub fn images(&self) -> impl Iterator<Item = &str> {
        let speech = self.content.speech.iter().map(|speech| &speech.panel);
        let buttons = self.content.buttons.iter().map(|button| &button.panel);
        let panels = speech.chain(buttons);
        panels.filter_map(|panel| panel.image.as_deref())
    }

    /// Adds the boxes and texts to a picture; `scale` is the number of pixels of the window for
    /// one of the picture.
    pub fn draw(
        &mut self,
        now: Duration,
        scale: f32,
        picture: impl Fn(&str) -> Option<TextureId>,
        quads: &mut Vec<Quad>,
    ) {
        let letters = self.letters(now);
        self.setter.begin();
        let mut show = Show {
            at: [0.0; 2],
            scale,
            letters: usize::MAX,
            time: now.as_secs_f32(),
            opacity: 1.0,
        };
        let middle = |area: &Rect, block: &TextBlock| area.y + (area.h - block.size[1]) / 2.0;
        if let (Some(speech), Some(block)) = (&self.content.speech, &self.speech) {
            let Panel { area, space, .. } = &speech.panel;
            speech.panel.draw(false, &picture, quads);
            show.letters = letters;
            show.at = [area.x + space[0], area.y + space[1]];
            self.setter.draw(block, show, quads);
            show.letters = usize::MAX;
            if let (Some(badge), Some(block)) = (&speech.speaker, &self.speaker) {
                badge.draw(false, &picture, quads);
                show.at = [badge.area.x + badge.space[0], middle(&badge.area, block)];
                self.setter.draw(block, show, quads);
            }
        }
        for (button, block) in self.content.buttons.iter().zip(&self.buttons) {
            let Panel { area, space, .. } = &button.panel;
            let hovered = button.open.is_some() && button.open == self.selected;
            button.panel.draw(hovered, &picture, quads);
            show.at = [area.x + space[0], middle(area, block)];
            self.setter.draw(block, show, quads);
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
