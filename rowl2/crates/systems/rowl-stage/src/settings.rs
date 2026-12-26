//! What the player has set, as the engine understands it. A game can keep settings of its own next
//! to these.

use std::collections::BTreeMap;

use rowl_audio::{Channel, Duck};
use rowl_schema::Value;

/// What one player prefers, in every save of a game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// `text_speed`: letters come so many times as fast as the author wants, from 0.25 to 8.
    pub text_speed: f32,
    /// `text_at_once`: a line is there with all its letters.
    pub text_at_once: bool,
    /// `auto_wait`: a line that goes on by itself stays so many times as long, from 0.25 to 4.
    pub auto_wait: f32,
    /// `choice_time`: a choice that has only some seconds waits so many times as long, from 1 to
    /// 10. `choice_forever`: it waits as long as the player wants.
    pub choice_time: Option<f32>,
    /// `show_spots`: all places in a scene that can be chosen are seen.
    pub show_spots: bool,
    /// `skip_unread`: skipping does not stop at lines that were never read.
    pub skip_unread: bool,
    /// `reduced_motion`: nothing shakes or flashes, and scenes only fade into each other.
    pub reduced_motion: bool,
    /// `text_scale`: letters are so many times as large as the author wants, from 0.75 to 2. Where
    /// they have no room they are as large as they can be.
    pub text_scale: f32,
    /// `high_contrast`: black and white letters on full colors, and nothing shines through.
    pub high_contrast: bool,
    /// `text_on_top`: the box of what is said is at the upper edge of the picture.
    pub text_on_top: bool,
    /// `duck`: how loud the music is while somebody speaks, from 0 to 1. `duck_down` and `duck_up`:
    /// the seconds until it is that quiet, and until it is as before.
    pub duck: Duck,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            text_speed: 1.0,
            text_at_once: false,
            auto_wait: 1.0,
            choice_time: Some(1.0),
            show_spots: false,
            skip_unread: false,
            reduced_motion: false,
            text_scale: 1.0,
            high_contrast: false,
            text_on_top: false,
            duck: Duck::default(),
        }
    }
}

fn number(value: Option<&Value>, usual: f32, [least, most]: [f64; 2]) -> f32 {
    let number = match value {
        Some(Value::Float(number)) if number.is_finite() => *number,
        Some(Value::Int(number)) => *number as f64,
        _ => usual.into(),
    };
    number.clamp(least, most) as f32
}

impl Settings {
    /// The settings by name. What is missing or makes no sense is as usual.
    pub fn of(values: &BTreeMap<String, Value>) -> Self {
        let usual = Duck::default();
        let time = |name: &str, usual| number(values.get(name), usual, [0.0, 10.0]);
        let duck = Duck {
            to: number(values.get("duck"), usual.to, [0.0, 1.0]),
            down: time("duck_down", usual.down),
            up: time("duck_up", usual.up),
        };
        let number = |name: &str, range| number(values.get(name), 1.0, range);
        let yes = |name: &str| values.get(name) == Some(&Value::Bool(true));
        Self {
            text_speed: number("text_speed", [0.25, 8.0]),
            text_at_once: yes("text_at_once"),
            auto_wait: number("auto_wait", [0.25, 4.0]),
            choice_time: (!yes("choice_forever")).then(|| number("choice_time", [1.0, 10.0])),
            show_spots: yes("show_spots"),
            skip_unread: yes("skip_unread"),
            reduced_motion: yes("reduced_motion"),
            text_scale: number("text_scale", [0.75, 2.0]),
            high_contrast: yes("high_contrast"),
            text_on_top: yes("text_on_top"),
            duck,
        }
    }
}

/// Every setting that the engine understands, with the value it has now.
pub(crate) fn known(values: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    let Settings {
        text_speed,
        text_at_once,
        auto_wait,
        choice_time,
        show_spots,
        skip_unread,
        reduced_motion,
        text_scale,
        high_contrast,
        text_on_top,
        duck: Duck { to, down, up },
    } = Settings::of(values);
    let mut known = BTreeMap::from([
        ("text_speed".to_owned(), Value::Float(text_speed.into())),
        ("text_at_once".to_owned(), Value::Bool(text_at_once)),
        ("auto_wait".to_owned(), Value::Float(auto_wait.into())),
        (
            "choice_forever".to_owned(),
            Value::Bool(choice_time.is_none()),
        ),
        ("show_spots".to_owned(), Value::Bool(show_spots)),
        ("skip_unread".to_owned(), Value::Bool(skip_unread)),
        ("reduced_motion".to_owned(), Value::Bool(reduced_motion)),
        ("text_scale".to_owned(), Value::Float(text_scale.into())),
        ("high_contrast".to_owned(), Value::Bool(high_contrast)),
        ("text_on_top".to_owned(), Value::Bool(text_on_top)),
        ("duck".to_owned(), Value::Float(to.into())),
        ("duck_down".to_owned(), Value::Float(down.into())),
        ("duck_up".to_owned(), Value::Float(up.into())),
    ]);
    // Also while it does not matter, so that it is still there afterwards.
    let time = number(values.get("choice_time"), 1.0, [1.0, 10.0]);
    known.insert("choice_time".to_owned(), Value::Float(time.into()));
    known.extend(volumes(values).map(|(channel, value)| {
        let end = if channel.is_empty() { "" } else { "_" };
        (format!("volume{end}{channel}"), Value::Float(value.into()))
    }));
    known
}

/// How loud something is, from 0 to 1: `volume` for everything, `volume_music` and so on for a
/// channel. With the name of the channel.
pub(crate) fn volumes(
    values: &BTreeMap<String, Value>,
) -> impl Iterator<Item = (&'static str, f32)> {
    let channels = Channel::ALL.into_iter().map(Channel::name);
    std::iter::once("").chain(channels).map(|channel| {
        let value = if channel.is_empty() {
            values.get("volume")
        } else {
            values.get(&format!("volume_{channel}"))
        };
        (channel, number(value, 1.0, [0.0, 1.0]))
    })
}
