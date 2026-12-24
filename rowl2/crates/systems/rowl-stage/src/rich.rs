//! Texts of the story with their tags, as a value for a screen.

use std::cell::RefCell;

use rowl_l10n::say;
use rowl_schema::Value;
use rowl_text::Markup;
use rowl_ui::{Data, Page, Piece};

use crate::play::{Play, words};

/// The text and the variables in it as they are now. A screen shows it with all its tags where a
/// part has only `{name}` as its text, and else without them.
pub(crate) fn rich(text: &str, play: &Play) -> Value {
    let used = RefCell::new(Data::new());
    let _ = Markup::with_variables(text, |name| {
        let value = play.variable(name)?;
        used.borrow_mut()
            .insert(name.to_owned(), Value::Text(value.clone()));
        Some(value)
    });
    Value::Map(Data::from([
        ("markup".to_owned(), Value::Text(text.to_owned())),
        ("values".to_owned(), Value::Map(used.into_inner())),
    ]))
}

fn read(value: &Value) -> Option<Markup> {
    let Value::Map(rich) = value else {
        return None;
    };
    let (Some(Value::Text(text)), Some(Value::Map(values))) =
        (rich.get("markup"), rich.get("values"))
    else {
        return None;
    };
    Some(Markup::with_variables(text, |name| {
        words(values.get(name)?)
    }))
}

/// 0.5 as `50%`.
fn percent(value: &Value) -> Option<String> {
    let number = match value {
        Value::Int(number) => *number as f64,
        Value::UInt(number) => *number as f64,
        Value::Float(number) => *number,
        _ => return None,
    };
    Some(format!("{:.0}%", number * 100.0))
}

/// The text of a part of a screen.
pub(crate) fn markup(page: &Page, piece: &Piece) -> Markup {
    let name = piece.text.trim().strip_prefix('{');
    let name = name.and_then(|name| name.strip_suffix('}'));
    let alone = name.and_then(|name| page.value(piece, name.trim()));
    if let Some(markup) = alone.and_then(read) {
        return markup;
    }
    let known = |name: &str| words(page.value(piece, name)?);
    let language = piece.look.get("language").and_then(words);
    // That format does not know of `{volume%}`.
    let text = piece.text.replace("%}", "--percent}");
    let text = say(&language.unwrap_or_default(), &text, &known);
    Markup::with_variables(&text.replace("--percent}", "%}"), |name| {
        if let Some(name) = name.strip_suffix('%') {
            return percent(page.value(piece, name)?);
        }
        let value = page.value(piece, name)?;
        read(value).map(|rich| rich.text).or_else(|| words(value))
    })
}
