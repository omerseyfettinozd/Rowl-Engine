//! Parts that hold a value: a slider, a check and a meter, which only shows it.
//!
//! What they do gets the new value as `value`. The value they show is the `value` that stands
//! there for it, most often `"{name}"`.

use rowl_frame::Rect;
use rowl_schema::Value;

use crate::page::{Action, Piece};
use crate::sheet::Kind;

/// So many steps a slider has whose author says nothing about it.
const STEPS: f64 = 20.0;

fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int(number) => Some(*number as f64),
        Value::UInt(number) => Some(*number as f64),
        Value::Float(number) if number.is_finite() => Some(*number),
        _ => None,
    }
}

/// `from`, `to` and `step` of a slider.
fn range(action: &Action) -> [f64; 3] {
    let get = |name: &str| number(action.with.get(name));
    let from = get("from").unwrap_or(0.0);
    let to = get("to").unwrap_or(from + 1.0);
    let sense = to > from && (to - from).is_finite();
    let [from, to] = if sense { [from, to] } else { [0.0, 1.0] };
    let step = get("step").filter(|step| *step > 0.0 && *step <= to - from);
    [from, to, step.unwrap_or((to - from) / STEPS)]
}

fn with(action: &Action, value: Value) -> Action {
    let mut action = action.clone();
    action.with.insert("value".to_owned(), value);
    action
}

impl Piece {
    /// The value of a slider, no matter whether it is one that it can have.
    fn number(&self, [from, to, _]: [f64; 3]) -> f64 {
        let action = self.action.as_ref();
        let value = action.and_then(|action| number(action.with.get("value")));
        value.unwrap_or(from).clamp(from, to)
    }

    /// How far a slider or a meter is, from 0 to 1.
    pub fn part(&self) -> f32 {
        let Some(action) = &self.action else {
            return 0.0;
        };
        let range @ [from, to, _] = range(action);
        ((self.number(range) - from) / (to - from)) as f32
    }

    /// Whether a check is on.
    pub fn is_on(&self) -> bool {
        let action = self.action.as_ref();
        action.and_then(|action| action.with.get("value")) == Some(&Value::Bool(true))
    }

    /// Where the middle of the knob of a slider can be, from left to right.
    pub fn track(&self) -> Rect {
        let Rect { x, y, w, h } = self.inner;
        let edge = h.min(w) / 2.0;
        Rect::new(x + edge, y, w - 2.0 * edge, h)
    }

    /// A step of a slider, the last one of which may be shorter.
    pub(crate) fn step(&self, forward: bool) -> Option<Action> {
        let action = self.action.as_ref()?;
        let range @ [_, _, step] = range(action);
        let by = if forward { step } else { -step };
        Some(self.set(self.number(range) + by, range, action))
    }

    /// A slider with the knob at a place.
    pub(crate) fn slide_to(&self, x: f32) -> Option<Action> {
        let action = self.action.as_ref()?;
        let range @ [from, to, _] = range(action);
        let track = self.track();
        if track.w <= 0.0 {
            // Without a place there is no telling what is meant.
            return None;
        }
        let part = f64::from((x - track.x) / track.w);
        let part = if part.is_finite() {
            part.clamp(0.0, 1.0)
        } else {
            return None;
        };
        Some(self.set(from + part * (to - from), range, action))
    }

    /// A slider that is so far, from 0 to 1.
    pub fn put(&self, part: f32) -> Option<Action> {
        let action = self.action.as_ref().filter(|_| part.is_finite())?;
        let range @ [from, to, _] = range(action);
        let part = f64::from(part.clamp(0.0, 1.0));
        Some(self.set(from + part * (to - from), range, action))
    }

    /// The nearest value that the slider can have.
    fn set(&self, value: f64, [from, to, step]: [f64; 3], action: &Action) -> Action {
        let steps = ((value.clamp(from, to) - from) / step).round();
        let value = if value >= to { to } else { from + steps * step };
        // 0.1 + 0.2 would be written with 17 digits.
        let short = (value * 1e6).round() / 1e6;
        let same = (short - value).abs() < step * 1e-3;
        let value = if same { short } else { value }.min(to);
        with(action, Value::Float(value))
    }

    /// What it does when it is chosen.
    pub fn press(&self) -> Option<Action> {
        let action = self.action.as_ref()?;
        Some(match self.kind {
            Kind::Check => with(action, Value::Bool(!self.is_on())),
            _ => action.clone(),
        })
    }
}
