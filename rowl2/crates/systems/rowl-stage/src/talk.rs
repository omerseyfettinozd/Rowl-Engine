//! What is said and asked, over the picture: in the screen `talk` of the author, or else in boxes
//! that follow the styles of the project.

use std::collections::BTreeSet;
use std::time::Duration;

use rowl_frame::{Color, ImagePart, Quad, Rect, TextureId, Transform};
use rowl_schema::{ProjectFile, ProjectSet, Screen, Value};
use rowl_story::{Line, Shown, Story, StoryScene};
use rowl_text::{Align, Look, Show, TextBlock, Typesetter};
use rowl_ui::{Action, Data};
use rowl_util::Id;

use crate::fonts::Fonts;
use crate::menus::{always, find};
use crate::motion::Placed;
use crate::panel::{Fields, Panel, Read, align, fields, image, teller};
use crate::play::{Blip, Play};
use crate::rich::rich;
use crate::screen::ScreenView;
use crate::settings::Settings;

/// The renderer numbers the images of the scenes from 0 on.
const LETTERS: u64 = 1 << 32;
/// Those of the author's own screen. The menus over it have others.
const SCREEN_LETTERS: u64 = 3 << 32;
/// The screen that shows what is said, if the author made one.
const SCREEN: &str = "talk";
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
/// Time between two pictures of time that runs out.
const TICK: Duration = Duration::from_millis(100);
/// The picture that all sizes without a style are made for.
const HEIGHT: f32 = 1080.0;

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
    /// The color of the bar that shows how much time is left.
    hurry: Color,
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
    /// Whether lines rush by.
    pub fn skips(self) -> bool {
        matches!(self, Self::Skip | Self::SkipAll)
    }
}

/// Shows what the story says, letter by letter, and the options to choose from.
pub struct Talk {
    setter: Typesetter,
    /// The fonts that it has.
    fonts: Fonts,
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
    /// Which question it is, and when it was asked.
    asked: Option<(u64, Duration)>,
    /// How long it waits, if not forever.
    limit: Option<Duration>,
    /// It was already told that time is over.
    late: bool,
    /// Until when time was counted, and whether the player saw the question then.
    counted: (Duration, bool),
    /// The author's own screen, and what it was made from.
    screen: Option<(Screen, ScreenView)>,
    /// What it shows.
    data: Data,
}

/// What there is at a place of the picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Spot {
    /// An option, counted among those that can be chosen.
    Open(usize),
    /// An option or button that cannot be chosen.
    Locked,
    /// Another button of the author's screen, for [`crate::Menus::act`].
    Does(Action),
    /// Nothing.
    Empty,
}

impl Default for Talk {
    fn default() -> Self {
        Self {
            setter: Typesetter::new(LETTERS),
            fonts: Fonts::default(),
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
            asked: None,
            limit: None,
            late: false,
            counted: (Duration::ZERO, false),
            screen: None,
            data: Data::new(),
        }
    }
}

fn style(project: &ProjectSet, id: Option<Id>) -> Option<&Fields> {
    match project.file(project.path_of(id?)?)? {
        ProjectFile::Style(style) => Some(&style.extra),
        _ => None,
    }
}

/// Who says a line of a component.
pub(crate) fn speaker(play: &Play, data: &Read<'_>, line: &Line) -> String {
    let translated = play.catalog().speaker(line.id, &|name| play.variable(name));
    if let Some(translated) = translated {
        return translated.into_owned();
    }
    let project = play.project();
    let data = teller(data, line.index);
    let own = data.text("speaker");
    let known = data.id("speaker_character");
    let path = known.and_then(|id| project.path_of(id));
    match path.and_then(|path| project.file(path)) {
        Some(ProjectFile::Character(known)) if own.is_empty() => {
            play.told(Some(known.id), &known.name)
        }
        // The name of a character is translated once, not for every line.
        _ => {
            let id = project.files().find_map(|(_, file)| match file {
                ProjectFile::Character(known) if known.name == own => Some(known.id),
                _ => None,
            });
            play.told(id, own)
        }
    }
}

/// The data of a component, and the box of its object.
pub(crate) fn component(scene: &StoryScene, id: Id) -> Option<(&Fields, Rect)> {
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
            font: font(style, "font_family"),
            size: style.number("font_size", 24.0 * unit).max(1.0),
            color: style.color("text_color", "#F1F5F9"),
            align: align(style.text("text_alignment"), Align::Start),
            ..Look::default()
        },
        space: [24.0 * unit, 28.0 * unit],
    }
}

fn font(style: &Read<'_>, name: &str) -> String {
    match style.text(name) {
        "" | "Default" => Look::default().font,
        name => name.to_owned(),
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
            font: match style.text("speaker_font_family") {
                "" => below.look.font.clone(),
                _ => font(style, "speaker_font_family"),
            },
            // The badge is made as wide as the name.
            align: Align::Left,
            ..Look::default()
        },
        space: [16.0 * unit, 0.0],
    }
}

/// The look of an option: that of all of them, and what one has for itself.
fn look_of_option(all: &Fields, own: Option<&Fields>, row: usize, size: [f32; 2]) -> Fields {
    let unit = size[1] / HEIGHT;
    let mut look = all.clone();
    let all = Read(Some(all));
    let step = all.number("height", 64.0 * unit) + all.number("gap", 16.0 * unit);
    let y = all.number("y", 520.0 * unit) + row as f32 * step;
    look.insert("y".to_owned(), Value::Float(y.into()));
    look.extend(
        own.into_iter()
            .flatten()
            .map(|(name, value)| (name.clone(), value.clone())),
    );
    look
}

fn button(style: &Read<'_>, open: bool, text: &str, size: [f32; 2]) -> Panel {
    let unit = size[1] / HEIGHT;
    let wide = style.number("width", 560.0 * unit);
    let area = Rect::new(
        style.number("x", (size[0] - wide) / 2.0),
        style.number("y", 520.0 * unit),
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
            font: font(style, "font_family"),
            size: style.number("font_size", 22.0 * unit).max(1.0),
            color: letters,
            align: align(style.text("text_alignment"), Align::Center),
            ..Look::default()
        },
        space: [12.0 * unit, 0.0],
    }
}

/// Larger letters get higher buttons, which are easier to hit with a finger as well. They grow from
/// their middle as far as there is room, and stay where the author has put them in all else.
fn make_room(content: &mut Content, scale: f32, high: f32) {
    let areas = || content.buttons.iter().map(|button| button.panel.area);
    let top = areas().map(|area| area.y).fold(f32::INFINITY, f32::min);
    let end = areas().map(|area| area.y + area.h).fold(0.0, f32::max);
    // A picture would look stretched.
    let drawn = content.buttons.iter().any(|one| one.panel.image.is_some());
    if scale <= 1.0 || end <= top || drawn {
        return;
    }
    let edge = high * 0.04;
    let speech = content.speech.as_ref().map(|speech| {
        let badge = speech.speaker.as_ref();
        badge.map_or(speech.panel.area.y, |badge| badge.area.y)
    });
    // What is said stays free, if it was.
    let floor = speech.filter(|speech| end <= *speech).unwrap_or(high);
    let (least, most) = (edge.min(top), (floor - edge / 2.0).max(end));
    let grown = scale.min((most - least) / (end - top));
    let tall = (end - top) * grown;
    let from = ((top + end - tall) / 2.0).clamp(least, (most - tall).max(least));
    for button in &mut content.buttons {
        let area = &mut button.panel.area;
        area.y = from + (area.y - top) * grown;
        area.h *= grown;
    }
}

fn content(play: &Play) -> Content {
    let mut content = said_now(play);
    let settings = play.settings();
    let speaker = content.speech.as_mut();
    if let Some(badge) = speaker.and_then(|speech| speech.speaker.as_mut()) {
        // The badge has room for every size, there is only more of it above.
        let more = badge.area.h * (settings.text_scale.max(1.0) - 1.0);
        badge.area.y -= more;
        badge.area.h += more;
    }
    let high = play.size()[1] as f32;
    make_room(&mut content, settings.text_scale, high);
    if settings.high_contrast {
        if let Some(speech) = &mut content.speech {
            speech.panel.clear();
            if let Some(badge) = &mut speech.speaker {
                badge.clear();
            }
        }
        for button in &mut content.buttons {
            button.panel.clear();
        }
        content.hurry = [1.0; 4];
    }
    content
}

fn said_now(play: &Play) -> Content {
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
        let text = fields(data.list("lines").get(line.index)).text("text");
        panel.text = play.told(line.id, text);
        let speaker = speaker(play, &data, line);
        let speaker = (!speaker.trim().is_empty()).then(|| badge(&look, &panel, &speaker, unit));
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
        panel.text = play.told(data.id("prompt_content_id"), data.text("prompt"));
        content.speech = Some(Speech {
            panel,
            speaker: None,
            speed: 0.0,
            auto: None,
            blips: None,
        });
    }
    let every = match look.0.and_then(|look| look.get("option")) {
        Some(Value::Map(every)) => every.clone(),
        _ => Fields::new(),
    };
    content.hurry = Read(Some(&every)).color("timer_color", "#38BDF8");
    let (mut row, mut open) = (0, 0);
    for (at, (_, shown)) in options.enumerate() {
        let is_open = play.is_open(shown);
        if !is_open && shown != Shown::Locked {
            continue;
        }
        let option = fields(data.list("options").get(at));
        let own = fields(look.list("buttons").get(at)).0;
        let own = look_of_option(&every, own, row, size);
        let mut text = play.told(option.id("content_id"), option.text("text"));
        let hint = option.text("locked_hint");
        if !is_open && !hint.trim().is_empty() {
            text = format!(
                "{text} ({})",
                play.told(option.id("locked_hint_content_id"), hint)
            );
        }
        content.buttons.push(Button {
            panel: button(&Read(Some(&own)), is_open, &text, size),
            open: is_open.then_some(open),
        });
        row += 1;
        open += usize::from(is_open);
    }
    content
}

/// The option that a button is for.
fn option_of(action: &Action) -> Option<usize> {
    match action.with.get("option") {
        Some(Value::Int(option)) if action.name == "choose" => usize::try_from(*option).ok(),
        _ => None,
    }
}

/// What a screen can show of the line and of the options.
fn said(play: &Play, content: &Content) -> Data {
    let speech = content.speech.as_ref();
    let speaker = speech.and_then(|speech| speech.speaker.as_ref());
    let options = content.buttons.iter().map(|button| {
        let mut option = Data::from([
            ("text".to_owned(), rich(&button.panel.text, play)),
            ("open".to_owned(), Value::Bool(button.open.is_some())),
        ]);
        if let Some(open) = button.open {
            option.insert("option".to_owned(), Value::Int(open as i64));
        }
        Value::Map(option)
    });
    let time = play.seconds();
    let text = |panel: Option<&Panel>| rich(panel.map_or("", |panel| &panel.text), play);
    let mut data = Data::new();
    // What the author wrote into the style of this line, for a screen that wants to follow it.
    if let Some(style) = line_style(play) {
        let style = style.iter();
        data.extend(style.map(|(name, value)| (format!("style_{name}"), value.clone())));
    }
    data.extend(
        [
            ("has_line", Value::Bool(speech.is_some())),
            ("text", text(speech.map(|speech| &speech.panel))),
            ("has_speaker", Value::Bool(speaker.is_some())),
            ("speaker", text(speaker)),
            ("has_options", Value::Bool(!content.buttons.is_empty())),
            ("options", Value::List(options.collect())),
            ("has_time", Value::Bool(time.is_some())),
            ("time_left", Value::Float(1.0)),
            (
                "seconds_left",
                Value::Int(time.unwrap_or(0.0).ceil() as i64),
            ),
        ]
        .map(|(name, value)| (name.to_owned(), value)),
    );
    data
}

/// What a screen can show now, for its author.
pub(crate) fn now(play: &Play) -> Data {
    said(play, &content(play))
}

/// The style of the component that speaks or asks now.
fn line_style(play: &Play) -> Option<&Fields> {
    let story = play.story()?;
    let scene = story.scene()?;
    let part = match story.line() {
        Some(line) => line.component,
        None => scene.choice.as_ref()?.component,
    };
    let (data, _) = component(scene, part)?;
    style(play.project(), Read(Some(data)).id("box_style"))
}

impl Talk {
    /// The time from `since` to `now` does not count for the line.
    pub fn resume(&mut self, since: Duration, now: Duration) {
        let time = now.saturating_sub(since);
        self.began += time;
        // A voice may have gone on meanwhile, but not after now.
        self.heard_voice = self.heard_voice.map(|heard| (heard + time).min(now));
    }

    /// Takes in what the story says now.
    pub fn refresh(&mut self, play: &Play, now: Duration) {
        let content = content(play);
        // Another game, or the author changed them.
        if self.fonts != *play.fonts() {
            self.fonts = play.fonts().clone();
            self.setter = self.fonts.setter(LETTERS);
            self.screen = None;
        }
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
        let limit = play.seconds();
        let limit = limit.and_then(|limit| Duration::try_from_secs_f32(limit).ok());
        // Who changes how long it is did not lose the time before that.
        let same = std::mem::replace(&mut self.limit, limit) == limit;
        let question = play.menus();
        if content.buttons.is_empty() {
            self.asked = None;
        } else if !same || self.asked.is_none_or(|(asked, _)| asked != question) {
            (self.asked, self.late) = (Some((question, now)), false);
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
        self.refresh_screen(play);
        self.tick(now);
    }

    /// Nothing is said any more, until the next [`Talk::refresh`].
    pub(crate) fn hush(&mut self) {
        self.content = Content::default();
        (self.speech, self.speaker, self.screen) = (None, None, None);
        self.asked = None;
        self.buttons.clear();
    }

    fn refresh_screen(&mut self, play: &Play) {
        // Before the story has begun there is nothing to talk about.
        let wanted = play.playing().then(|| find(play, SCREEN)).flatten();
        let Some(wanted) = wanted else {
            self.screen = None;
            return;
        };
        let same = |(screen, _): &(Screen, ScreenView)| *screen == wanted;
        if !self.screen.as_ref().is_some_and(same) {
            let (view, complaints) = ScreenView::with_letters(&wanted, &self.fonts, SCREEN_LETTERS);
            for complaint in complaints {
                tracing::warn!("screen {SCREEN}: {complaint}");
            }
            self.screen = Some((wanted, view));
        }
        let mut data = always(play);
        if let Some((screen, _)) = &self.screen {
            data.extend(screen.values.clone());
        }
        data.extend(said(play, &self.content));
        self.data = data;
        self.fill_screen();
    }

    /// When time is over for the question.
    fn end(&self) -> Option<Duration> {
        Some(self.asked?.1 + self.limit?)
    }

    /// Time goes on for the question, but only while the player can see it.
    pub fn count(&mut self, seen: bool, now: Duration) {
        let (until, was_seen) = std::mem::replace(&mut self.counted, (now, seen));
        if let Some((_, asked)) = self.asked.as_mut().filter(|_| !seen || !was_seen) {
            // It may have been asked since then.
            *asked += now.saturating_sub(until.max(*asked));
        }
    }

    /// How much of the time is left, from 1 to 0; `None` when nobody is in a hurry.
    pub fn time_left(&self, now: Duration) -> Option<f32> {
        let (end, limit) = (self.end()?, self.limit?);
        Some((end.saturating_sub(now).as_secs_f32() / limit.as_secs_f32()).min(1.0))
    }

    /// Whether the player was too slow; true only once for a question.
    pub fn is_late(&mut self, now: Duration) -> bool {
        let late = !self.late && self.end().is_some_and(|end| end <= now);
        self.late |= late;
        late
    }

    /// Lets the author's own screen see how much time is left.
    pub fn tick(&mut self, now: Duration) {
        let left = self.time_left(now);
        let (Some(part), Some(limit), true) = (left, self.limit, self.screen.is_some()) else {
            return;
        };
        let seconds = (part * limit.as_secs_f32()).ceil() as i64;
        let time = [
            ("time_left", Value::Float(part.into())),
            ("seconds_left", Value::Int(seconds)),
        ];
        self.data
            .extend(time.map(|(name, value)| (name.to_owned(), value)));
        self.fill_screen();
    }

    fn fill_screen(&mut self) {
        let Some((_, view)) = &mut self.screen else {
            return;
        };
        let pace = [
            ("auto", self.pace == Pace::Auto),
            ("skipping", self.pace.skips()),
        ];
        let pace = pace.map(|(name, on)| (name.to_owned(), Value::Bool(on)));
        self.data.extend(pace);
        view.fill(self.data.clone());
        self.mark();
    }

    /// Marks the button of the option that is selected.
    fn mark(&mut self) {
        let Some((_, view)) = &mut self.screen else {
            return;
        };
        match self.selected {
            Some(option) => {
                let button = view.button_for(|action| option_of(action) == Some(option));
                view.mark(button);
            }
            // One that does something else may stay.
            None if view
                .choose()
                .is_some_and(|action| option_of(&action).is_some()) =>
            {
                view.mark(None);
            }
            None => {}
        }
    }

    /// Finds out where everything is on a picture of this size. `picture` tells how large a
    /// picture is.
    pub fn lay_out(&mut self, size: [f32; 2], picture: impl Fn(&str) -> Option<[u32; 2]>) {
        if let Some((_, view)) = &mut self.screen {
            view.lay_out(size, picture);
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
        self.fill_screen();
    }

    /// The line begins now.
    pub fn begin(&mut self, now: Duration) {
        self.began = now;
        if let Some((_, asked)) = &mut self.asked {
            (*asked, self.late) = (now, false);
        }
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
        if let Some((_, view)) = &self.screen {
            return view.missing();
        }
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
        let moves = match &self.screen {
            Some((_, view)) => view.moves(),
            None => blocks.into_iter().any(TextBlock::moves),
        };
        let moving = moves.then_some(FRAME);
        let speech = self.speech.as_ref();
        let letter = speech.and_then(|speech| speech.next_after(self.letters(now), self.speed()));
        let letter = letter.and_then(|letter| Duration::try_from_secs_f32(letter).ok());
        let end = self.end().filter(|_| !self.late);
        let ticks = end.map(|end| {
            end.saturating_sub(now)
                .clamp(Duration::from_millis(1), TICK)
        });
        let events = [letter.map(|letter| self.began + letter), self.auto()];
        let events = events.into_iter().flatten();
        // A little later, so that it has surely come by then.
        let until = |at: Duration| at.saturating_sub(now) + Duration::from_millis(1);
        events.map(until).chain(moving).chain(ticks).min()
    }

    /// What there is at a place of the picture.
    pub fn spot(&self, at: [f32; 2]) -> Spot {
        if let Some((_, view)) = &self.screen {
            return match view.button_at(at) {
                Some((_, false, _)) => Spot::Locked,
                Some((_, true, action)) => match option_of(&action) {
                    Some(option) => Spot::Open(option),
                    None => Spot::Does(action),
                },
                None => Spot::Empty,
            };
        }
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
        self.mark();
    }

    /// The pointer is at a place of the picture, or nowhere.
    pub fn hover(&mut self, at: Option<[f32; 2]>) {
        self.select(match at.map(|at| self.spot(at)) {
            Some(Spot::Open(option)) => Some(option),
            _ => None,
        });
        if let (None, Some((_, view))) = (self.selected, &mut self.screen) {
            let button = at.and_then(|at| view.button_at(at));
            view.mark(button.map(|(button, _, _)| button));
        }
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
        self.mark();
        true
    }

    /// The marked option.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// The box of what is said, if an object of the scene says where it is.
    pub(crate) fn placed(&self, play: &Play) -> Option<Placed> {
        let speech = self.content.speech.as_ref()?;
        if self.screen.is_some() {
            return None;
        }
        let story = play.story()?;
        let (scene, line) = (story.scene()?, story.line()?);
        let (_, area) = component(scene, line.component)?;
        let holds = |object: &&rowl_schema::Object| {
            object
                .components
                .iter()
                .any(|part| part.id == line.component)
        };
        let object = scene.doc().objects.iter().find(holds)?;
        let sized = area.w > 0.0 && area.h > 0.0;
        let mut parts = object.components.iter();
        let place = parts.find(|part| part.type_name.as_str() == "rowl.transform");
        let place = Read(place.map(|place| &place.data));
        let ([x, y], [w, h]) = (place.pair("position"), place.pair("size"));
        let own = Rect::new(x, y, w, h);
        let (from, to) = (
            if sized { own } else { speech.panel.area },
            speech.panel.area,
        );
        // A box without any size cannot be made larger.
        let part = |to: f32, from: f32| if from > 0.0 { to / from } else { 1.0 };
        let shown = Transform::translate(-from.x, -from.y)
            .then(Transform::scale(part(to.w, from.w), part(to.h, from.h)))
            .then(Transform::translate(to.x, to.y));
        Some(Placed {
            object: object.id,
            area: from,
            shown,
            camera: Transform::IDENTITY,
            visible: true,
            sized,
        })
    }

    /// The images of the boxes.
    pub fn images(&self) -> impl Iterator<Item = &str> {
        let speech = self.content.speech.iter().map(|speech| &speech.panel);
        let buttons = self.content.buttons.iter().map(|button| &button.panel);
        let panels = speech.chain(buttons);
        let own = panels.filter_map(|panel| panel.image.as_deref());
        let view = self.screen.iter().flat_map(|(_, view)| view.images());
        own.chain(view)
    }

    /// Adds the boxes and texts to a picture; `scale` is the number of pixels of the window for
    /// one of the picture. An own screen has to be laid out before.
    pub fn draw(
        &mut self,
        now: Duration,
        scale: f32,
        picture: impl Fn(&str) -> Option<(TextureId, [u32; 2])>,
        quads: &mut Vec<Quad>,
    ) {
        let letters = self.letters(now);
        let typing = self.typing(now);
        if let Some((_, view)) = &mut self.screen {
            view.type_letters(typing.then_some(letters));
            return view.draw(now, scale, picture, quads);
        }
        let picture = |name: &str| picture(name).map(|(texture, _)| texture);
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
        if let (Some(left), Some(first)) = (self.time_left(now), self.content.buttons.first()) {
            let Rect { x, y, w, h } = first.panel.area;
            let (thick, color) = ((h * 0.1).max(3.0), self.content.hurry);
            let mut faint = color;
            faint[3] *= 0.25;
            for (wide, color) in [(w, faint), (w * left, color)] {
                quads.push(Quad {
                    radius: thick / 2.0,
                    ..Quad::plain(Rect::new(x, y - 2.5 * thick, wide, thick), color)
                });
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
        let mut parts = self.setter.new_parts();
        if let Some((_, view)) = &mut self.screen {
            parts.extend(view.new_parts());
        }
        parts
    }

    /// The graphics card lost all pictures.
    pub fn forget(&mut self) {
        self.setter.forget();
        if let Some((_, view)) = &mut self.screen {
            view.forget();
        }
    }
}
