//! From the words of the author to those of taffy.

use rowl_schema::Value;
use taffy::prelude::{length, percent};
use taffy::style::{
    AlignItems, Dimension, FlexDirection, FlexWrap, JustifyContent, LengthPercentage,
    LengthPercentageAuto, Overflow, Position, Style,
};
use taffy::{Rect, Size};

use crate::Data;

/// Pixels, or a part of what is around it.
#[derive(Clone, Copy)]
enum Length {
    Pixels(f32),
    Part(f32),
}

fn number(value: &Value) -> Option<f32> {
    let number = match value {
        Value::Int(number) => *number as f64,
        Value::Float(number) => *number,
        _ => return None,
    };
    // Far more than any picture; larger numbers only lose their precision.
    number.is_finite().then(|| number.clamp(-1e5, 1e5) as f32)
}

fn size(value: &Value) -> Option<Length> {
    match value {
        Value::Text(text) => {
            let part: f32 = text.strip_suffix('%')?.trim().parse().ok()?;
            let part = part.is_finite().then(|| part.clamp(-1e3, 1e3))?;
            Some(Length::Part(part / 100.0))
        }
        value => number(value).map(Length::Pixels),
    }
}

impl Length {
    /// Nothing can be smaller than nothing.
    fn at_least_zero(self) -> Self {
        match self {
            Self::Pixels(pixels) => Self::Pixels(pixels.max(0.0)),
            Self::Part(part) => Self::Part(part.max(0.0)),
        }
    }

    fn dimension(self) -> Dimension {
        match self.at_least_zero() {
            Self::Pixels(pixels) => length(pixels),
            Self::Part(part) => percent(part),
        }
    }

    fn padding(self) -> LengthPercentage {
        match self.at_least_zero() {
            Self::Pixels(pixels) => length(pixels),
            Self::Part(part) => percent(part),
        }
    }

    fn limit(self) -> LengthPercentageAuto {
        self.at_least_zero().inset()
    }

    fn inset(self) -> LengthPercentageAuto {
        match self {
            Self::Pixels(pixels) => length(pixels),
            Self::Part(part) => percent(part),
        }
    }
}

/// One number for all sides, two for sideways and up and down, or left, top, right and bottom.
fn sides(value: &Value) -> Option<Rect<LengthPercentage>> {
    let list = match value {
        Value::List(list) => list.iter().map(size).collect::<Option<Vec<_>>>()?,
        value => vec![size(value)?],
    };
    let [left, top, right, bottom] = match list[..] {
        [all] => [all; 4],
        [x, y] => [x, y, x, y],
        [left, top, right, bottom] => [left, top, right, bottom],
        _ => return None,
    }
    .map(Length::padding);
    Some(Rect {
        left,
        right,
        top,
        bottom,
    })
}

fn align(value: &Value) -> Option<AlignItems> {
    let Value::Text(text) = value else {
        return None;
    };
    Some(match text.as_str() {
        "start" => AlignItems::FLEX_START,
        "center" => AlignItems::CENTER,
        "end" => AlignItems::FLEX_END,
        "stretch" => AlignItems::STRETCH,
        _ => return None,
    })
}

fn justify(value: &Value) -> Option<JustifyContent> {
    let Value::Text(text) = value else {
        return None;
    };
    Some(match text.as_str() {
        "start" => JustifyContent::FLEX_START,
        "center" => JustifyContent::CENTER,
        "end" => JustifyContent::FLEX_END,
        "between" => JustifyContent::SPACE_BETWEEN,
        "around" => JustifyContent::SPACE_AROUND,
        "evenly" => JustifyContent::SPACE_EVENLY,
        _ => return None,
    })
}

/// Sets what `name` is about. `None` when the value makes no sense, `Some(false)` when there is no
/// such name.
fn set(style: &mut Style, name: &str, value: &Value) -> Option<bool> {
    match name {
        "direction" => {
            style.flex_direction = match value {
                Value::Text(text) if text == "row" => FlexDirection::Row,
                Value::Text(text) if text == "column" => FlexDirection::Column,
                _ => return None,
            }
        }
        "wrap" => {
            style.flex_wrap = match value {
                Value::Bool(true) => FlexWrap::Wrap,
                Value::Bool(false) => FlexWrap::NoWrap,
                _ => return None,
            }
        }
        "gap" => {
            let gap = size(value)?.padding();
            style.gap = Size {
                width: gap,
                height: gap,
            };
        }
        "padding" => style.padding = sides(value)?,
        "scroll" => {
            style.overflow.y = match value {
                Value::Bool(false) => Overflow::Visible,
                Value::Bool(true) => Overflow::Scroll,
                Value::Text(text) if text == "start" || text == "end" => Overflow::Scroll,
                _ => return None,
            }
        }
        "align" => style.align_items = align(value)?,
        "align_self" => style.align_self = Some(align(value)?),
        "justify" => style.justify_content = justify(value)?,
        "grow" => style.flex_grow = number(value)?.max(0.0),
        "shrink" => style.flex_shrink = number(value)?.max(0.0),
        "width" => style.size.width = size(value)?.dimension(),
        "height" => style.size.height = size(value)?.dimension(),
        "min_width" => style.min_size.width = size(value)?.limit(),
        "min_height" => style.min_size.height = size(value)?.limit(),
        "max_width" => style.max_size.width = size(value)?.limit(),
        "max_height" => style.max_size.height = size(value)?.limit(),
        // It no longer takes part in the row or column.
        "left" | "top" | "right" | "bottom" => {
            let inset = size(value)?.inset();
            style.position = Position::Absolute;
            match name {
                "left" => style.inset.left = inset,
                "top" => style.inset.top = inset,
                "right" => style.inset.right = inset,
                _ => style.inset.bottom = inset,
            }
        }
        _ => return Some(false),
    }
    Some(true)
}

pub(crate) fn style(layout: &Data, complain: &mut dyn FnMut(String)) -> Style {
    let mut style = Style {
        flex_direction: FlexDirection::Column,
        // What has a `left` in it is moved in it, not in the whole screen.
        position: Position::Relative,
        ..Style::default()
    };
    for (name, value) in layout {
        match set(&mut style, name, value) {
            Some(true) => {}
            Some(false) => complain(format!("there is no layout `{name}`")),
            None => complain(format!(
                "the layout `{name}` has a value that makes no sense"
            )),
        }
    }
    style
}
