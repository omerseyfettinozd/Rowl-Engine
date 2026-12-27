//! The achievements as a screen sees them.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use rowl_frame::DrawList;
use rowl_platform::local_time;
use rowl_schema::{Achievement, Value};
use rowl_ui::Data;
use rowl_util::Id;

use crate::films::Pictures;
use crate::menus::{always, find};
use crate::play::Play;
use crate::screen::ScreenView;
use crate::shot::overlay;

/// The screen that tells of a new achievement for a while.
const CARD: &str = "unlocked";
/// Its pictures of letters; the boxes, the menus and the author's own screen have others, and so
/// has what moves in the scene.
const CARD_LETTERS: u64 = 5 << 32;
/// Seconds that it stays if it does not say itself.
const STAYS: f64 = 5.0;
/// Seconds of its coming, and of its going.
const FADE: f32 = 0.25;
/// Time between two pictures meanwhile.
const FRAME: Duration = Duration::from_millis(16);

fn text(text: impl Into<String>) -> Value {
    Value::Text(text.into())
}

/// `3`, and not `3.0`.
fn number(number: f64) -> Value {
    match number.fract() == 0.0 && number.abs() < 1e15 {
        true => Value::Int(number as i64),
        false => Value::Float(number),
    }
}

/// `counted` is how far the player is, if there is something to count.
fn entry(play: &Play, own: &Achievement, time: Option<&String>, counted: Option<f64>) -> Data {
    let done = time.is_some();
    let secret = own.secret && !done;
    let word = |name: &str| text(play.catalog().words().remove(name).unwrap_or_default());
    let before = play.told(own.text_id, &own.text);
    let after = play.told(own.done_text_id, &own.done_text);
    let mut entry = Data::new();
    let mut put = |name: &str, value| entry.insert(name.to_owned(), value);
    put("done", Value::Bool(done));
    put("secret", Value::Bool(secret));
    if secret {
        put("name", word("secret"));
        put("text", word("secret_text"));
    } else {
        put("name", text(play.told(Some(own.id), &own.name)));
        let after = Some(after).filter(|after| done && !after.trim().is_empty());
        put("text", text(after.unwrap_or(before)));
    }
    let icon = own.icon.clone().filter(|_| !secret);
    put("has_icon", Value::Bool(icon.is_some()));
    put("icon", icon.map_or(Value::Null, text));
    let time = time.map(|time| local_time(time).unwrap_or(time.clone()));
    put("time", text(time.unwrap_or_default()));
    // What there is to count may tell the secret.
    let counted = counted.filter(|_| !done && !secret);
    put("counts", Value::Bool(counted.is_some()));
    put("count", number(counted.unwrap_or_default()));
    put("target", number(if secret { 0.0 } else { own.target }));
    entry
}

/// The list `achievements` for every screen that is open.
pub(crate) fn values(play: &Play) -> Data {
    let goals = play.goals();
    let counted: BTreeMap<Id, f64> = match play.story().filter(|story| story.scene().is_some()) {
        Some(story) => goals.progress(story).collect(),
        None => BTreeMap::new(),
    };
    let unlocked = play.unlocked();
    let entries = goals.all().map(|own| {
        let counted = counted.get(&own.id).copied();
        Value::Map(entry(play, own, unlocked.get(&own.id), counted))
    });
    let entries: Vec<Value> = entries.collect();
    let done = goals.all().filter(|own| unlocked.contains_key(&own.id));
    Data::from([
        (
            "achievements_done".to_owned(),
            Value::Int(done.count() as i64),
        ),
        (
            "achievements_all".to_owned(),
            Value::Int(entries.len() as i64),
        ),
        ("achievements".to_owned(), Value::List(entries)),
    ])
}

/// Tells the player of new achievements, one after the other, over everything else.
#[derive(Default)]
pub(crate) struct Card {
    waiting: VecDeque<Id>,
    shown: Option<Shown>,
}

struct Shown {
    view: ScreenView,
    since: Duration,
    stays: Duration,
    fades: bool,
}

impl Card {
    /// Takes in what is new. Tells whether another card is there now, whose pictures are to be
    /// loaded.
    pub(crate) fn refresh(&mut self, play: &mut Play, now: Duration) -> bool {
        self.waiting.extend(play.take_unlocked());
        if let Some(shown) = &self.shown {
            if now.saturating_sub(shown.since) < shown.stays {
                return false;
            }
            self.shown = None;
        }
        while let Some(id) = self.waiting.pop_front() {
            self.shown = Shown::new(play, id, now);
            if self.shown.is_some() {
                return true;
            }
        }
        false
    }

    /// The screen, while there is one.
    pub(crate) fn view(&mut self) -> Option<&mut ScreenView> {
        self.shown.as_mut().map(|shown| &mut shown.view)
    }

    /// When it has to be drawn again.
    pub(crate) fn wait(&self, now: Duration) -> Option<Duration> {
        let shown = self.shown.as_ref()?;
        let left = shown.stays.saturating_sub(now.saturating_sub(shown.since));
        let fade = Duration::from_secs_f32(FADE);
        let still = left.saturating_sub(fade);
        let coming = now.saturating_sub(shown.since) < fade;
        Some(
            match shown.fades && (coming || still.is_zero()) || shown.view.moves() {
                true => FRAME.min(left),
                false if shown.fades => still,
                false => left,
            },
        )
    }

    /// Puts it over a picture for a window of this size.
    pub(crate) fn draw(
        &mut self,
        list: &mut DrawList,
        now: Duration,
        size: [u32; 2],
        images: &Pictures,
    ) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        let first = list.quads.len();
        overlay(list, &mut shown.view, now, size, images);
        if shown.fades {
            let there = now.saturating_sub(shown.since);
            let left = shown.stays.saturating_sub(there);
            let part = (there.min(left).as_secs_f32() / FADE).min(1.0);
            for quad in &mut list.quads[first..] {
                quad.color[3] *= part;
            }
        }
    }
}

impl Shown {
    fn new(play: &mut Play, id: Id, now: Duration) -> Option<Self> {
        let screen = find(play, CARD)?;
        let own = play.goals().all().find(|own| own.id == id)?;
        let entry = entry(play, own, play.unlocked().get(&id), None);
        let (mut view, complaints) = ScreenView::with_letters(&screen, play.fonts(), CARD_LETTERS);
        for complaint in complaints {
            tracing::warn!("screen {CARD}: {complaint}");
        }
        let seconds = match screen.values.get("seconds") {
            Some(Value::Int(seconds)) => *seconds as f64,
            Some(Value::Float(seconds)) => *seconds,
            _ => STAYS,
        };
        let sound = match screen.values.get("sound") {
            Some(Value::Text(sound)) if !sound.is_empty() => Some(sound.clone()),
            _ => None,
        };
        let mut data = always(play);
        data.extend(screen.values);
        data.extend(entry);
        view.fill(data);
        if let Some(sound) = sound {
            play.sound(sound);
        }
        Some(Self {
            view,
            since: now,
            stays: Duration::from_secs_f64(seconds.clamp(0.5, 60.0)),
            fades: !play.settings().reduced_motion,
        })
    }
}
