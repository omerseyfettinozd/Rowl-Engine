//! What is said and asked, over the picture: in the screen `talk` of the author, or else in boxes
//! that follow the styles of the project.

use std::collections::BTreeSet;
use std::time::Duration;

use rowl_frame::{Color, ImagePart, Quad, Rect, TextureId, Transform};
use rowl_platform::reader::PartKind;
use rowl_schema::{ProjectFile, ProjectSet, Screen, Value};
use rowl_story::{Line, Shown, Story, StoryScene};
use rowl_text::{Align, Look, Markup, Show, TextBlock, Typesetter};
use rowl_ui::{Action, Data};
use rowl_util::Id;

use crate::aloud::{self, Goal, Heard, number};
use crate::fonts::Fonts;
use crate::menus::{always, find};
use crate::motion::{Found, Motion, Placed};
use crate::panel::{Fields, Panel, Read, align, fields, image, teller};
use crate::play::{Blip, Play};
use crate::rich::rich;
use crate::screen::ScreenView;
use crate::settings::Settings;
use crate::spots::{Eye, Place, around, places};
use crate::{bag, chat};

/// The renderer numbers the images of the scenes from 0 on.
const LETTERS: u64 = 1 << 32;
/// How large the longer side of an item in the hand is.
const HAND: f32 = 110.0;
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
    /// Places in the scene that can be chosen as well.
    spots: Vec<Place>,
    /// The color of the bar that shows how much time is left.
    hurry: Color,
    /// The question stands where the last line was.
    prompt: bool,
    /// It is a message on the phone of the story.
    chats: bool,
}

impl Content {
    /// Whether the player is asked something.
    fn asks(&self) -> bool {
        !self.buttons.is_empty() || !self.spots.is_empty()
    }

    /// How many options can be chosen.
    fn open(&self) -> usize {
        let buttons = self.buttons.iter().filter(|own| own.open.is_some());
        let spots = self.spots.iter().filter(|own| own.open.is_some());
        buttons.count() + spots.count()
    }
}

/// What the player took out of the bag to use it.
struct Hand {
    item: String,
    /// What it is called, for one whose picture is not there.
    name: String,
    icon: Option<String>,
    label: Option<TextBlock>,
    /// Where the pointer is.
    at: Option<[f32; 2]>,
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

/// Tells one question from another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Question {
    scenes: [u64; 2],
    menus: u64,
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
    /// The names of the places, and where they are now.
    names: Vec<TextBlock>,
    places: Vec<Placed>,
    /// The place that is pointed at, also one that cannot be chosen, and whether with a key.
    pointed: Option<usize>,
    by_key: bool,
    hand: Option<Hand>,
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
    asked: Option<(Question, Duration)>,
    /// How long it waits, if not forever.
    limit: Option<Duration>,
    /// It was already told that time is over.
    late: bool,
    /// Until when time was counted, and whether the player saw the question then.
    counted: (Duration, bool),
    /// The author's own screen, and what it was made from.
    screen: Option<(Screen, ScreenView)>,
    /// What the phone shows while somebody writes, and then.
    chat: Option<[Data; 2]>,
    /// Which of the two it shows.
    writes: bool,
    /// What it shows.
    data: Data,
    /// How wide the picture is, and how much one of the measures for all sizes is on it.
    wide: f32,
    unit: f32,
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
            names: Vec::new(),
            places: Vec::new(),
            pointed: None,
            by_key: false,
            hand: None,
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
            chat: None,
            writes: false,
            data: Data::new(),
            wide: 0.0,
            unit: 1.0,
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

/// The badge with the name of who speaks. `own` is the color of the character, for a style that has
/// none.
fn badge(style: &Read<'_>, below: &Panel, name: &str, own: Option<&str>, unit: f32) -> Panel {
    let size = style.number("speaker_font_size", 20.0 * unit).max(1.0);
    let high = size * 1.4 + 12.0 * unit;
    let fill = style.color("speaker_color", own.unwrap_or("#38BDF8"));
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

/// The box with the name of a place in the scene.
fn name_panel(name: &str, open: bool, size: [f32; 2]) -> Panel {
    let unit = size[1] / HEIGHT;
    Panel {
        area: Rect::default(),
        fill: [0.06, 0.06, 0.1, 0.92],
        hover: [0.06, 0.06, 0.1, 0.92],
        edge: [1.0, 1.0, 1.0, 0.2],
        ring: unit,
        radius: 8.0 * unit,
        image: None,
        text: name.to_owned(),
        look: Look {
            size: (22.0 * unit).max(1.0),
            color: [1.0, 1.0, 1.0, if open { 1.0 } else { 0.7 }],
            align: Align::Left,
            ..Look::default()
        },
        space: [14.0 * unit, 8.0 * unit],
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

/// Puts the box of what is said at the upper edge. Buttons that would be under it go down as far as
/// needed; where they have no room, everything stays as the author made it.
fn put_on_top(content: &mut Content, high: f32) {
    let Some(speech) = &mut content.speech else {
        return;
    };
    let top = speech
        .speaker
        .as_ref()
        .map_or(speech.panel.area.y, |badge| {
            badge.area.y.min(speech.panel.area.y)
        });
    let up = top - high * 0.03;
    if up <= 0.0 {
        return;
    }
    let area = speech.panel.area;
    let end = area.y + area.h - up;
    let badge = speech.speaker.as_ref().map_or(area, |badge| badge.area);
    let right = (area.x + area.w).max(badge.x + badge.w);
    let left = area.x.min(badge.x);
    let areas = || content.buttons.iter().map(|button| button.panel.area);
    let covered = areas().filter(|own| {
        own.y < end && own.y + own.h > top - up && own.x < right && own.x + own.w > left
    });
    let first = covered.map(|own| own.y).fold(f32::INFINITY, f32::min);
    let last = areas().map(|own| own.y + own.h).fold(0.0, f32::max);
    // All of them, so that they stay as far from each other as they are.
    let down = (end + high * 0.02 - first).max(0.0);
    if down > 0.0 && last + down > high {
        return;
    }
    for button in &mut content.buttons {
        button.panel.area.y += down;
    }
    speech.panel.area.y -= up;
    if let Some(badge) = &mut speech.speaker {
        badge.area.y -= up;
    }
}

fn content(play: &Play, hand: Option<&str>) -> Content {
    let mut content = said_now(play, hand);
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
    if settings.text_on_top {
        put_on_top(&mut content, high);
    }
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

fn said_now(play: &Play, hand: Option<&str>) -> Content {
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
        let who = teller(&data, line.index).id("speaker_character");
        let own = chat::color(play, who);
        let speaker = (!speaker.trim().is_empty())
            .then(|| badge(&look, &panel, &speaker, own.as_deref(), unit));
        let mut speed = match data.yes("typewriter_enabled", true) {
            true => data.number("text_speed", 30.0),
            false => 0.0,
        };
        // Who does not want a phone has the messages where all else is said.
        let chat = chat::current(play).filter(|_| find(play, chat::SCREEN).is_some());
        if let Some(chat) = chat {
            content.chats = true;
            speed = match chat::from(play, chat, &data, line) {
                // Somebody writes for so long, and then all of it is there.
                chat::From::Other if speed > 0.0 => {
                    speed.max(panel.text.chars().count() as f32 / chat::LONGEST)
                }
                _ => 0.0,
            };
        }
        let auto = data.yes("auto_advance", false);
        let auto = auto.then(|| data.number("auto_advance_delay", 2.0).clamp(0.0, 60.0));
        // Whoever is heard needs no sound for their letters.
        let voice = fields(data.list("lines").get(line.index)).text("voice");
        Some(Speech {
            panel,
            speaker,
            speed,
            auto,
            blips: blips(&data).filter(|_| voice.is_empty()),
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
        content.prompt = true;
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
    for (at, (option, shown)) in options.enumerate() {
        if option.is_spot {
            continue;
        }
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
    content.spots = places(play, open, hand);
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
            ("has_prompt", Value::Bool(content.prompt)),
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
pub(crate) fn now(play: &Play, own: &Data) -> Data {
    let mut data = said(play, &content(play, None));
    let chat = chat::current(play);
    data.extend(
        chat.map(|chat| chat::values(play, chat, own, false))
            .unwrap_or_default(),
    );
    data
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
        // It may be used up, or the story went on to where nothing can be done with it.
        let holds = |item: &str| {
            bag::can_use(play) && play.story().is_some_and(|story| story.carries(item))
        };
        self.hand = self.hand.take().filter(|hand| holds(&hand.item));
        let content = content(play, self.held());
        // Another game, or the author changed them.
        if self.fonts != *play.fonts() {
            self.fonts = play.fonts().clone();
            self.setter = self.fonts.setter(LETTERS);
            self.screen = None;
        }
        self.settings = play.settings();
        let [wide, high] = play.size().map(|side| side as f32);
        (self.wide, self.unit) = (wide, high / HEIGHT);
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
        let question = Question {
            scenes: play.scenes(),
            menus: play.menus(),
        };
        // Who picks something up is asked again, and does not win time by that.
        let late = self.late;
        let other = |asked: Question| {
            asked.scenes != question.scenes || late && asked.menus != question.menus
        };
        if !content.asks() {
            self.asked = None;
        } else if !same || self.asked.is_none_or(|(asked, _)| other(asked)) {
            (self.asked, self.late) = (Some((question, now)), false);
        }
        if content.buttons != self.content.buttons || content.spots != self.content.spots {
            (self.selected, self.pointed, self.by_key) = (None, None, false);
            self.places.clear();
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
        let size = play.size().map(|side| side as f32);
        let names = self.content.spots.iter().map(|spot| {
            let panel = name_panel(&spot.name, !spot.shut, size);
            panel.lay_out(setter, play, [size[0] * 0.5, size[1]])
        });
        self.names = names.collect();
        if let Some(hand) = &mut self.hand {
            let panel = name_panel(&hand.name, true, size);
            hand.label = Some(panel.lay_out(setter, play, [size[0] * 0.5, size[1]]));
        }
        let over = play.story().is_none_or(Story::is_over);
        if over || !self.may(self.pace) {
            self.pace = Pace::Own;
        }
        self.refresh_screen(play, now);
        self.tick(now);
    }

    /// Nothing is said any more, until the next [`Talk::refresh`].
    pub(crate) fn hush(&mut self) {
        self.content = Content::default();
        (self.speech, self.speaker, self.screen) = (None, None, None);
        self.asked = None;
        self.hand = None;
        self.buttons.clear();
        self.names.clear();
    }

    fn refresh_screen(&mut self, play: &Play, now: Duration) {
        let chat = chat::current(play).filter(|_| self.content.chats);
        let before = self.chat.take();
        let name = if chat.is_some() { chat::SCREEN } else { SCREEN };
        // Before the story has begun there is nothing to talk about.
        let wanted = play.playing().then(|| find(play, name)).flatten();
        let Some(wanted) = wanted else {
            self.screen = None;
            return;
        };
        let same = |(screen, _): &(Screen, ScreenView)| *screen == wanted;
        if !self.screen.as_ref().is_some_and(same) {
            let (view, complaints) = ScreenView::with_letters(&wanted, &self.fonts, SCREEN_LETTERS);
            for complaint in complaints {
                tracing::warn!("screen {name}: {complaint}");
            }
            self.screen = Some((wanted, view));
        }
        let mut data = always(play);
        if let Some((screen, _)) = &self.screen {
            data.extend(screen.values.clone());
        }
        data.extend(bag::values(play));
        data.extend(said(play, &self.content));
        if let Some(chat) = chat {
            let both = [true, false].map(|types| chat::values(play, chat, &data, types));
            self.writes = self.typing(now);
            data.extend(both[usize::from(!self.writes)].clone());
            self.chat = Some(both);
        }
        self.data = data;
        self.fill_screen();
        if self.chat != before {
            self.show_newest();
        }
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

    /// Lets the author's own screen see how much time is left, and whether somebody still writes.
    /// Tells whether a message has come.
    pub fn tick(&mut self, now: Duration) -> bool {
        let writes = self.typing(now);
        let mut came = false;
        if let Some(both) = self.chat.as_ref().filter(|_| writes != self.writes) {
            self.data.extend(both[usize::from(!writes)].clone());
            (self.writes, came) = (writes, true);
            self.fill_screen();
            self.show_newest();
        }
        self.count_down(now);
        came
    }

    fn count_down(&mut self, now: Duration) {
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

    /// Whoever looked at older messages sees that there is a new one.
    fn show_newest(&mut self) {
        if let Some((_, view)) = &mut self.screen {
            view.show_ends();
        }
    }

    fn fill_screen(&mut self) {
        // Who finds a hidden one with the pointer is not told.
        let spot = self.pointed.and_then(|at| {
            let spot = self.content.spots.get(at)?;
            let eye = self.eye(at);
            spot.is_seen(eye).then_some(spot)
        });
        let name = spot.map_or("", |spot| spot.name.trim()).to_owned();
        let Some((_, view)) = &mut self.screen else {
            return;
        };
        let pace = [
            ("auto", self.pace == Pace::Auto),
            ("skipping", self.pace.skips()),
        ];
        let pace = pace.map(|(name, on)| (name.to_owned(), Value::Bool(on)));
        self.data.extend(pace);
        let has = ("has_spot".to_owned(), Value::Bool(!name.is_empty()));
        self.data
            .extend([has, ("spot".to_owned(), Value::Text(name))]);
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

    /// The wheel was turned there. Tells whether something there scrolls, also when it is at its
    /// end: who reads up to the first message does not want to go back in the story.
    pub fn wheel(&mut self, place: [f32; 2], lines: f32) -> bool {
        let Some((_, view)) = &mut self.screen else {
            return false;
        };
        let scrolls = view.grab(place);
        if scrolls {
            view.drop(0.0);
            view.wheel(place, lines);
        }
        scrolls
    }

    /// A pointer begins to drag there. Tells whether something there scrolls.
    pub fn grab(&mut self, place: [f32; 2]) -> bool {
        let view = self.screen.as_mut();
        view.is_some_and(|(_, view)| view.grab(place))
    }

    /// It drags to a place.
    pub fn drag(&mut self, place: [f32; 2]) {
        if let Some((_, view)) = &mut self.screen {
            view.drag(place);
        }
    }

    /// It lets go while it moves so quickly, for each second.
    pub fn drop(&mut self, speed: f32) {
        if let Some((_, view)) = &mut self.screen {
            view.drop(speed);
        }
    }

    /// Whether this line can be gone through like this.
    fn may(&self, pace: Pace) -> bool {
        let line = self.content.speech.is_some() && !self.content.asks();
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
        // Nobody hears somebody write a message.
        if self.speed() <= 0.0 || self.content.chats {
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
        let blocks = self.speech.iter().chain(&self.speaker);
        let blocks = blocks.chain(&self.buttons).chain(&self.names);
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
        if self.gone_on || self.content.asks() {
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
        let blocks = self.speech.iter().chain(&self.speaker);
        let blocks = blocks.chain(&self.buttons).chain(&self.names);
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
                None => self.place_at(at),
            };
        }
        let mut buttons = self.content.buttons.iter().rev();
        match buttons.find(|button| button.panel.area.contains(at)) {
            Some(Button {
                open: Some(option), ..
            }) => Spot::Open(*option),
            Some(_) => Spot::Locked,
            None => self.place_at(at),
        }
    }

    /// The number of the place in the scene that is seen there.
    fn over(&self, at: [f32; 2]) -> Option<usize> {
        let there = |placed: &Placed| {
            let at = placed.shown.back(at);
            at.is_some_and(|at| placed.area.contains(at))
        };
        let places = self.content.spots.iter().zip(&self.places).enumerate();
        let found = places.filter(|(_, (_, placed))| there(placed));
        // The last one of those that are in front.
        found
            .max_by_key(|(at, (spot, _))| (spot.sprite.layer, *at))
            .map(|(at, _)| at)
    }

    fn place_at(&self, at: [f32; 2]) -> Spot {
        match self.over(at).map(|at| &self.content.spots[at]) {
            Some(spot) => match spot.open.filter(|_| spot.can_be_chosen()) {
                Some(open) => Spot::Open(open),
                None => Spot::Locked,
            },
            None => Spot::Empty,
        }
    }

    /// What is said and asked, for a player who hears it. A line is there as a whole at once.
    /// Everything has to be laid out before.
    pub(crate) fn aloud(&self, play: &Play) -> Vec<Heard> {
        let plain = |text: &str| {
            let text = Markup::with_variables(text, |name| play.variable(name)).text;
            text.trim().to_owned()
        };
        let whole = Rect::new(0.0, 0.0, self.wide, self.unit * HEIGHT);
        let screen = self.screen.as_ref().map(|(_, view)| view);
        let speech = self.content.speech.as_ref();
        let line = speech.map_or(String::new(), |speech| plain(&speech.panel.text));
        let speaker = speech.and_then(|speech| speech.speaker.as_ref());
        let speaker = speaker.map_or(String::new(), |badge| plain(&badge.text));
        let mut heard = Vec::new();
        let asks = self.content.asks();
        // What is new at the same time is read in any order, so a question comes with its options.
        let prompt = asks && self.content.prompt;
        if !prompt && (!line.is_empty() || !asks) {
            let area = speech.filter(|_| screen.is_none());
            let name = match (speaker.as_str(), line.as_str()) {
                // Something has to be there to go on with.
                (_, "") => play.title().to_owned(),
                ("", line) => line.to_owned(),
                (speaker, line) => format!("{speaker}: {line}"),
            };
            heard.push(Heard {
                kind: if asks { PartKind::Text } else { PartKind::Page },
                live: !line.is_empty(),
                goal: if asks { Goal::Nothing } else { Goal::Next },
                ..Heard::text(
                    number("line"),
                    name,
                    area.map_or(whole, |speech| speech.panel.area),
                )
            });
        }
        let locked = play.catalog().words().get("locked").copied();
        let locked = locked.unwrap_or_default().to_owned();
        // Digits choose as well, so who hears the options hears the numbers of them.
        let mut options: Vec<String> = Vec::new();
        if prompt {
            options.push(line.clone());
        }
        let mut tell = |open: Option<usize>, name: &str| {
            options.push(match open {
                Some(at) => format!("{}. {name}", at + 1),
                None => format!("{name}, {locked}"),
            });
        };
        let buttons = self.content.buttons.iter().map(|button| {
            let name = plain(&button.panel.text);
            tell(button.open, &name);
            (button, name)
        });
        let buttons: Vec<_> = buttons.collect();
        let spots = self.content.spots.iter().enumerate().map(|(at, spot)| {
            let name = plain(&spot.said);
            tell(spot.open.filter(|_| spot.can_be_chosen()), &name);
            let area = self.places.get(at);
            let area = area.map_or(whole, |placed| around(placed.area, placed.shown));
            (spot, name, area)
        });
        let spots: Vec<_> = spots.collect();
        if let Some(limit) = self.limit.filter(|_| asks) {
            options.push(format!("{} s", limit.as_secs_f32().ceil()));
        }
        if asks {
            heard.push(Heard {
                live: true,
                ..Heard::text(number("options"), options.join("\n"), whole)
            });
        }
        let question = self.asked.map(|(question, _)| question.menus);
        let option = |at: usize, open: Option<usize>, name: String, area: Rect| Heard {
            kind: PartKind::Button,
            about: match open {
                Some(_) => String::new(),
                None => locked.clone(),
            },
            enabled: open.is_some(),
            chosen: open.is_some() && self.selected == open,
            goal: open.map_or(Goal::Nothing, Goal::Option),
            ..Heard::text(number(("option", question, at)), name, area)
        };
        match screen {
            Some(view) => heard.extend(view.parts().into_iter().filter_map(|own| {
                let press = view.press_part(&own.key);
                let goal = match press {
                    Some(action) => option_of(&action).map_or(Goal::Does(action), Goal::Option),
                    None => Goal::Nothing,
                };
                // Those of the line are read with it.
                let twice =
                    !own.kind.takes() && !line.is_empty() && [&line, &speaker].contains(&&own.name);
                let mut own = aloud::part("talk", own, goal);
                if !own.enabled {
                    own.about.clone_from(&locked);
                }
                (!twice).then_some(own)
            })),
            None => {
                let buttons = buttons.into_iter().enumerate();
                heard.extend(
                    buttons.map(|(at, (button, name))| {
                        option(at, button.open, name, button.panel.area)
                    }),
                );
            }
        }
        let first = self.content.buttons.len();
        heard.extend(spots.into_iter().enumerate().map(|(at, spot)| {
            let (spot, name, area) = spot;
            let open = spot.open.filter(|_| spot.can_be_chosen());
            option(first + at, open, name, area)
        }));
        if let Some(hand) = &self.hand {
            heard.push(Heard {
                live: true,
                ..Heard::text(number("hand"), hand.name.clone(), whole)
            });
        }
        heard
    }

    /// Whether an option, counted among those that can be chosen, still needs something that the
    /// player does not hold.
    pub(crate) fn waits(&self, option: usize) -> bool {
        let mut spots = self.content.spots.iter();
        spots.any(|spot| spot.open == Some(option) && spot.waits)
    }

    /// Whether an option is the place where the item in the hand belongs.
    pub(crate) fn takes(&self, option: usize) -> bool {
        let mut spots = self.content.spots.iter();
        self.hand.is_some() && spots.any(|spot| spot.open == Some(option) && !spot.waits)
    }

    /// The item that the player holds.
    pub fn held(&self) -> Option<&str> {
        self.hand.as_ref().map(|hand| hand.item.as_str())
    }

    /// Takes an item out of the bag, or puts it back.
    pub fn hold(&mut self, play: &Play, now: Duration, item: Option<&str>) {
        self.hand = item.map(|item| {
            let (name, icon) = bag::look(play, item);
            Hand {
                item: item.to_owned(),
                name,
                icon,
                label: None,
                at: None,
            }
        });
        (self.selected, self.pointed, self.by_key) = (None, None, false);
        self.refresh(play, now);
    }

    /// Moves what the player holds.
    pub fn carry(&mut self, at: Option<[f32; 2]>) {
        if let Some(hand) = &mut self.hand {
            hand.at = at;
        }
    }

    /// Finds out where the places in the scene are now.
    pub fn find_places(&mut self, motion: &Motion, image: impl Fn(&str) -> Found) {
        if self.content.spots.is_empty() {
            return;
        }
        let seen = motion.placed(image);
        let places = self.content.spots.iter().map(|spot| {
            let own = |placed: &&Placed| placed.object == spot.object;
            let placed = seen.iter().find(own).copied();
            placed.unwrap_or_else(|| motion.place(&spot.sprite, spot.object))
        });
        self.places = places.collect();
    }

    /// Marks an option.
    pub fn select(&mut self, option: Option<usize>) {
        self.selected = option;
        let mut spots = self.content.spots.iter();
        self.point(
            spots.position(|spot| option.is_some() && spot.open == option),
            false,
        );
        self.mark();
    }

    /// Points at a place of the scene, or at none.
    fn point(&mut self, spot: Option<usize>, by_key: bool) {
        let now = (spot, by_key && spot.is_some());
        let before = (self.pointed, self.by_key);
        (self.pointed, self.by_key) = now;
        if before != now {
            self.fill_screen();
        }
    }

    /// The pointer is at a place of the picture, or nowhere.
    pub fn hover(&mut self, at: Option<[f32; 2]>) {
        let found = at.map(|at| self.spot(at));
        self.selected = match found {
            Some(Spot::Open(option)) => Some(option),
            _ => None,
        };
        let button = match (at, &self.screen) {
            (Some(at), Some((_, view))) => view.button_at(at).map(|(button, _, _)| button),
            _ => None,
        };
        let covers = |at: [f32; 2]| {
            let mut buttons = self.content.buttons.iter();
            button.is_some()
                || self.screen.is_none() && buttons.any(|own| own.panel.area.contains(at))
        };
        // One that cannot be chosen is pointed at too, and tells why.
        let place = at.filter(|at| !covers(*at));
        let place = place.and_then(|at| self.over(at));
        let place = place.filter(|_| matches!(found, Some(Spot::Open(_) | Spot::Locked)));
        self.point(place, false);
        self.mark();
        if let (None, Some((_, view))) = (self.selected, &mut self.screen) {
            view.mark(button);
        }
    }

    /// Marks the next option, or the one before; tells whether there are any.
    pub fn select_next(&mut self, back: bool) -> bool {
        let open = self.content.open();
        if open == 0 {
            return false;
        }
        self.selected = Some(match (self.selected, back) {
            (None, false) => 0,
            (None, true) => open - 1,
            (Some(at), false) => (at + 1) % open,
            (Some(at), true) => (at + open - 1) % open,
        });
        let mut spots = self.content.spots.iter();
        self.point(spots.position(|spot| spot.open == self.selected), true);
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
        let hand = self.hand.iter().filter_map(|hand| hand.icon.as_deref());
        let speech = self.content.speech.iter().map(|speech| &speech.panel);
        let buttons = self.content.buttons.iter().map(|button| &button.panel);
        let panels = speech.chain(buttons);
        let own = panels.filter_map(|panel| panel.image.as_deref());
        let view = self.screen.iter().flat_map(|(_, view)| view.images());
        own.chain(view).chain(hand)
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
        self.setter.begin();
        self.draw_spots(quads);
        if let Some((_, view)) = &mut self.screen {
            view.type_letters(typing.then_some(letters));
            return view.draw(now, scale, picture, quads);
        }
        let picture = |name: &str| picture(name).map(|(texture, _)| texture);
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
        self.draw_names(show, quads);
    }

    /// What the player holds, where they point. It is over everything of the story, so whoever
    /// draws does this after [`Talk::draw`] and what else is there.
    pub(crate) fn draw_hand(
        &mut self,
        now: Duration,
        scale: f32,
        picture: impl Fn(&str) -> Option<(TextureId, [u32; 2])>,
        quads: &mut Vec<Quad>,
    ) {
        let Some(hand) = &self.hand else {
            return;
        };
        let high = self.unit * HEIGHT;
        let key = self.pointed.filter(|_| self.by_key);
        let place = key.and_then(|at| self.places.get(at)).map(|placed| {
            let Rect { x, y, w, h } = around(placed.area, placed.shown);
            [x + w / 2.0, y + h / 2.0]
        });
        // With keys or a finger nothing points anywhere at first.
        let [x, y] = place.or(hand.at).unwrap_or([self.wide / 2.0, high * 0.12]);
        let found = hand.icon.as_deref().and_then(picture);
        if let Some((texture, [wide, tall])) = found {
            let part = HAND * self.unit / wide.max(tall).max(1) as f32;
            let [w, h] = [wide, tall].map(|side| side as f32 * part);
            let area = Rect::new(x - w / 2.0, y - h / 2.0, w, h);
            quads.push(Quad::image(area, texture));
        } else if let Some(block) = &hand.label {
            let mut panel = name_panel(&hand.name, true, [self.wide, high]);
            let [w, h] = [0, 1].map(|axis| block.size[axis] + 2.0 * panel.space[axis]);
            panel.area = Rect::new(x - w / 2.0, y - h / 2.0, w, h);
            panel.draw(false, &|_| None, quads);
            let show = Show {
                at: [panel.area.x + panel.space[0], panel.area.y + panel.space[1]],
                scale,
                letters: usize::MAX,
                time: now.as_secs_f32(),
                opacity: 1.0,
            };
            self.setter.draw(block, show, quads);
        }
    }

    fn eye(&self, at: usize) -> Eye {
        Eye {
            pointed: self.pointed == Some(at),
            by_key: self.by_key && self.pointed == Some(at),
            all: self.settings.show_spots,
            high_contrast: self.settings.high_contrast,
        }
    }

    /// The edges of the places in the scene that are to be seen.
    fn draw_spots(&self, quads: &mut Vec<Quad>) {
        for (at, (spot, placed)) in self.content.spots.iter().zip(&self.places).enumerate() {
            let eye = self.eye(at);
            if spot.is_seen(eye) {
                spot.draw(placed, eye, self.unit, quads);
            }
        }
    }

    /// What they are called, next to them.
    fn draw_names(&mut self, mut show: Show, quads: &mut Vec<Quad>) {
        let eyes: Vec<_> = (0..self.names.len()).map(|at| self.eye(at)).collect();
        let all = self.content.spots.iter().zip(&self.places);
        for (((spot, placed), block), eye) in all.zip(&self.names).zip(eyes) {
            let is_told = eye.pointed || eye.all;
            if !is_told || !spot.is_seen(eye) || spot.name.trim().is_empty() {
                continue;
            }
            let high = self.unit * HEIGHT;
            let around = around(placed.area, placed.shown);
            let [right, end] = [around.x + around.w, around.y + around.h];
            if right <= 0.0 || end <= 0.0 || around.x >= self.wide || around.y >= high {
                continue;
            }
            let mut panel = name_panel(&spot.name, !spot.shut, [self.wide, high]);
            let [w, h] = [0, 1].map(|axis| block.size[axis] + 2.0 * panel.space[axis]);
            let gap = 10.0 * self.unit;
            let above = around.y - h - gap;
            let y = if above >= gap {
                above
            } else {
                around.y + around.h + gap
            };
            let x = around.x + (around.w - w) / 2.0;
            // It never leaves the picture, wherever the camera looks.
            panel.area = Rect::new(
                x.clamp(gap, (self.wide - w - gap).max(gap)),
                y.clamp(gap, (high - h - gap).max(gap)),
                w,
                h,
            );
            if eye.high_contrast {
                panel.clear();
            }
            panel.draw(false, &|_| None, quads);
            show.at = [panel.area.x + panel.space[0], panel.area.y + panel.space[1]];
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
