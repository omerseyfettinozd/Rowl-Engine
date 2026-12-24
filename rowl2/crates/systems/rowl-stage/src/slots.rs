//! The slots of the saves as a screen sees them.

use std::collections::BTreeMap;

use rowl_platform::local_time;
use rowl_save::{SaveError, Slot};
use rowl_schema::Value;
use rowl_ui::Data;
use rowl_util::Coded;

use crate::mods;
use crate::play::{AUTO, PICTURE, Play, QUICK};

/// More than anybody can see at once.
const MOST: i64 = 100;
const MOST_PAGES: i64 = 1000;

fn text(text: impl Into<String>) -> Value {
    Value::Text(text.into())
}

/// Hours and minutes.
fn played(seconds: f64) -> String {
    let minutes = (seconds.max(0.0) / 60.0) as u64;
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

fn entry(play: &Play, slot: &str, content: Option<&Slot>, word: impl Fn(&str) -> Value) -> Data {
    let mut entry = Data::new();
    let mut put = |name: &str, value| entry.insert(name.to_owned(), value);
    let content = content.map(|slot| &slot.content);
    // Whoever looks at a file that went away in this moment sees an empty slot.
    let content = content.filter(|content| !matches!(content, Err(SaveError::Empty)));
    put("slot", text(slot));
    put("empty", Value::Bool(content.is_none()));
    put("bad", Value::Bool(matches!(content, Some(Err(_)))));
    put("gone_mods", text(""));
    match content {
        None => {}
        Some(Ok(save)) => {
            put("chapter", text(&*save.label.chapter));
            put("scene", text(&*save.label.scene));
            put("line", text(&*save.label.line));
            let time = local_time(&save.saved_at);
            put("time", text(time.unwrap_or(save.saved_at.clone())));
            put("played", text(played(save.playtime_s)));
            put("gone_mods", text(mods::gone(play, &save.mods)));
            if save.picture {
                put("picture", text(format!("{PICTURE}{}", save.save_id)));
            }
        }
        Some(Err(error)) => {
            tracing::warn!("{slot}: {error}");
            let why = error.code().to_string().replace("save.", "bad_");
            put("problem", word(&why));
        }
    }
    entry
}

fn number(values: &Data, name: &str, usual: i64, most: i64) -> i64 {
    match values.get(name) {
        Some(Value::Int(number)) => (*number).clamp(1, most),
        _ => usual,
    }
}

/// The page that a screen shows, and how many it has.
pub(crate) fn page_of(values: &Data) -> [i64; 2] {
    let pages = number(values, "pages", 1, MOST_PAGES);
    [number(values, "page", 1, pages), pages]
}

/// `slots` are those of the page; `kept` those that the game writes by itself, if they are there.
pub(crate) fn values(
    play: &Play,
    all: &[Slot],
    values: &Data,
    word: impl Fn(&str) -> Value,
) -> Data {
    let known: BTreeMap<_, _> = all.iter().map(|slot| (&*slot.name, slot)).collect();
    let [page, pages] = page_of(values);
    let each = number(values, "per_page", 6, MOST);
    let slots = (1..=each).map(|at| {
        let number = (page - 1) * each + at;
        let slot = number.to_string();
        let mut entry = entry(play, &slot, known.get(&*slot).copied(), &word);
        entry.insert("number".to_owned(), Value::Int(number));
        Value::Map(entry)
    });
    let kept = [AUTO, QUICK].into_iter().filter_map(|slot| {
        let mut entry = entry(play, slot, Some(known.get(slot)?), &word);
        entry.insert("name".to_owned(), word(slot));
        Some(Value::Map(entry))
    });
    let all = [
        ("page", Value::Int(page)),
        ("pages", Value::Int(pages)),
        ("slots", Value::List(slots.collect())),
        ("kept", Value::List(kept.collect())),
    ];
    all.map(|(name, value)| (name.to_owned(), value)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_played_is_in_hours_and_minutes() {
        let all = [
            (0.0, "0:00"),
            (59.9, "0:00"),
            (3_660.0, "1:01"),
            (360_000.0, "100:00"),
        ];
        for (seconds, text) in all {
            assert_eq!(played(seconds), text);
        }
        assert_eq!(played(-5.0), "0:00");
    }

    #[test]
    fn there_is_always_a_page() {
        let page = |page, pages| {
            let values = [("page", page), ("pages", pages)];
            page_of(
                &values
                    .map(|(name, it)| (name.to_owned(), Value::Int(it)))
                    .into(),
            )
        };
        assert_eq!(page(3, 5), [3, 5]);
        assert_eq!(page(9, 5), [5, 5]);
        assert_eq!(page(-1, 0), [1, 1]);
        assert_eq!(page_of(&Data::new()), [1, 1]);
    }
}
