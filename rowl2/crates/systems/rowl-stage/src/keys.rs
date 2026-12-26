//! What the keys and the buttons of a controller do while the story goes on. The author can say so
//! in the settings of the project, and every player for themselves: `key_<name>` and `pad_<name>`
//! hold the names of the keys as in the web standard, with spaces between them.
//!
//! In the screens the keys are always the same, so that nobody locks themselves out. For the same
//! reason Escape and Start always open the pause.

use std::collections::BTreeMap;

use rowl_schema::Value;
use rowl_ui::Data;

use crate::play::Play;

/// What a key does in the story.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Does {
    /// The line goes on, or the chosen option is taken.
    Advance,
    /// To the line before.
    Back,
    /// Lines that were read are skipped as long as it is held.
    SkipHeld,
    Skip,
    Auto,
    History,
    Bag,
    Pause,
    QuickSave,
    QuickLoad,
    Fullscreen,
}

struct Own {
    does: Does,
    name: &'static str,
    /// The usual keys, and the usual buttons.
    usual: [&'static str; 2],
}

const fn own(does: Does, name: &'static str, key: &'static str, pad: &'static str) -> Own {
    let usual = [key, pad];
    Own { does, name, usual }
}

/// In the order in which a player sees them.
const ALL: [Own; 11] = [
    own(
        Does::Advance,
        "advance",
        "Enter Space NumpadEnter",
        "GamepadSouth",
    ),
    own(
        Does::Back,
        "back",
        "Backspace PageUp",
        "GamepadLeftShoulder GamepadLeftTrigger",
    ),
    own(
        Does::SkipHeld,
        "skip_held",
        "ControlLeft ControlRight",
        "GamepadRightShoulder GamepadRightTrigger",
    ),
    own(Does::Skip, "skip", "Tab", "GamepadNorth"),
    own(Does::Auto, "auto", "KeyA", "GamepadWest"),
    own(Does::History, "history", "KeyH", "GamepadSelect"),
    own(Does::Bag, "bag", "KeyI", "GamepadLeftTrigger"),
    own(Does::Pause, "pause", "KeyP", "GamepadEast"),
    own(Does::QuickSave, "quick_save", "F5", ""),
    own(Does::QuickLoad, "quick_load", "F9", ""),
    own(Does::Fullscreen, "fullscreen", "F11", ""),
];

/// Keys that always do the same.
const FIXED: [&str; 9] = [
    "Escape",
    "BrowserBack",
    "GamepadStart",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "MetaLeft",
    "MetaRight",
];

/// The key that the player is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    pub name: String,
    pub pad: bool,
}

/// What came of the key that was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Given {
    /// Another one is wanted.
    Not,
    Done,
    Cancelled,
}

fn setting(name: &str, pad: bool) -> String {
    format!("{}_{name}", if pad { "pad" } else { "key" })
}

/// The names of the keys, each perhaps with what it writes for this player: `KeyQ:a`.
fn listed(play: &Play, own: &Own, pad: bool) -> String {
    match play.setting(&setting(own.name, pad)) {
        Some(Value::Text(keys)) => keys.clone(),
        // No key is a choice, too: that is an empty text.
        _ => own.usual[usize::from(pad)].to_owned(),
    }
}

fn split(key: &str) -> (&str, Option<&str>) {
    match key.split_once(':') {
        Some((code, writes)) => (code, Some(writes)),
        None => (key, None),
    }
}

/// Everything that a key does, the first that is possible now counts.
pub(crate) fn does(play: &Play, code: &str) -> impl Iterator<Item = Does> + use<> {
    let pad = code.starts_with("Gamepad");
    let fixed = matches!(code, "Escape" | "BrowserBack" | "GamepadStart").then_some(Does::Pause);
    // What needs something else to be there comes first.
    let bag = ALL.iter().filter(|own| own.does == Does::Bag);
    let rest = ALL.iter().filter(|own| own.does != Does::Bag);
    let mut all: Vec<Does> = bag
        .chain(rest)
        .filter(|own| {
            let keys = listed(play, own, pad);
            keys.split_whitespace().any(|key| split(key).0 == code)
        })
        .map(|own| own.does)
        .collect();
    if FIXED.contains(&code) {
        all.clear();
    }
    fixed.into_iter().chain(all)
}

/// Whether there is something of this name whose key can be chosen.
pub(crate) fn is_known(name: &str) -> bool {
    ALL.iter().any(|own| own.name == name)
}

/// The names of all settings about keys.
pub(crate) fn settings() -> impl Iterator<Item = String> {
    let names = ALL.iter().map(|own| own.name);
    names.flat_map(|name| [false, true].map(|pad| setting(name, pad)))
}

/// The player pressed a key after they were asked for one. It is taken from what it did before.
pub(crate) fn give(play: &mut Play, asked: &Asked, code: &str, writes: Option<&str>) -> Given {
    if matches!(code, "Escape" | "BrowserBack" | "GamepadStart") {
        return Given::Cancelled;
    }
    if FIXED.contains(&code) || code.starts_with("Gamepad") != asked.pad {
        return Given::Not;
    }
    for own in ALL.iter().filter(|own| own.name != asked.name) {
        let keys = listed(play, own, asked.pad);
        let left: Vec<&str> = keys
            .split_whitespace()
            .filter(|key| split(key).0 != code)
            .collect();
        if left.len() < keys.split_whitespace().count() {
            let left = Value::Text(left.join(" "));
            play.set(&setting(own.name, asked.pad), Some(left));
        }
    }
    let mut letters = writes.into_iter().flat_map(str::chars);
    let key = match (letters.next(), letters.next()) {
        (Some(letter), None) if !letter.is_whitespace() && !letter.is_control() => {
            format!("{code}:{letter}")
        }
        _ => code.to_owned(),
    };
    play.set(&setting(&asked.name, asked.pad), Some(Value::Text(key)));
    Given::Done
}

/// What a player calls a key.
fn called(key: &str, words: &BTreeMap<&str, &str>, language: &str) -> String {
    let word = |name: &'static str| words.get(name).copied().unwrap_or(name);
    let (code, writes) = split(key);
    if let Some(letter) = writes.filter(|_| !code.starts_with("Numpad")) {
        let turkish = matches!(language.split('-').next(), Some("tr" | "az"));
        return match letter {
            "i" if turkish => "İ".to_owned(),
            letter => letter.to_uppercase(),
        };
    }
    let sided = |name: &str| {
        let (name, side) = match name.strip_suffix("Left") {
            Some(name) => (name, "key_left"),
            None => (name.strip_suffix("Right")?, "key_right"),
        };
        let name = match name {
            "Control" => "Ctrl",
            "Shift" | "Alt" => name,
            _ => return None,
        };
        Some(format!("{} {name}", word(side)))
    };
    match code {
        "Space" => word("key_space").to_owned(),
        "Backspace" => word("key_backspace").to_owned(),
        "PageUp" => "Page Up".to_owned(),
        "PageDown" => "Page Down".to_owned(),
        "NumpadEnter" => "Num Enter".to_owned(),
        "GamepadSouth" => word("pad_south").to_owned(),
        "GamepadEast" => word("pad_east").to_owned(),
        "GamepadWest" => word("pad_west").to_owned(),
        "GamepadNorth" => word("pad_north").to_owned(),
        "GamepadLeftShoulder" => "LB / L1".to_owned(),
        "GamepadRightShoulder" => "RB / R1".to_owned(),
        "GamepadLeftTrigger" => "LT / L2".to_owned(),
        "GamepadRightTrigger" => "RT / R2".to_owned(),
        "GamepadSelect" => "Select".to_owned(),
        code => sided(code).unwrap_or_else(|| {
            let short = ["Key", "Digit"].iter().find_map(|kind| {
                let rest = code.strip_prefix(kind)?;
                (rest.chars().count() == 1).then(|| rest.to_owned())
            });
            let number = || Some(format!("Num {}", code.strip_prefix("Numpad")?));
            short.or_else(number).unwrap_or_else(|| code.to_owned())
        }),
    }
}

/// The list `keys` for a screen: what can be done, and with which keys and buttons.
pub(crate) fn values(play: &Play, asked: Option<&Asked>) -> Data {
    let words = play.catalog().words();
    let language = play.catalog().language();
    let text = |text: String| Value::Text(text);
    let all = ALL.iter().map(|own| {
        let keys = |pad| {
            let keys = listed(play, own, pad);
            let keys = keys.split_whitespace();
            let keys: Vec<String> = keys.map(|key| called(key, &words, language)).collect();
            keys.join(", ")
        };
        let waits = |pad| asked.is_some_and(|it| it.pad == pad && it.name == own.name);
        let shown = |pad| match keys(pad) {
            _ if waits(pad) => words
                .get("press_key")
                .copied()
                .unwrap_or_default()
                .to_owned(),
            none if none.is_empty() => "—".to_owned(),
            keys => keys,
        };
        let name = words.get(format!("does_{}", own.name).as_str());
        let entry = [
            ("does", text(own.name.to_owned())),
            ("name", text(name.copied().unwrap_or(own.name).to_owned())),
            ("key", text(shown(false))),
            ("button", text(shown(true))),
            ("waits_key", Value::Bool(waits(false))),
            ("waits_button", Value::Bool(waits(true))),
        ];
        Value::Map(entry.map(|(name, value)| (name.to_owned(), value)).into())
    });
    Data::from([
        ("keys".to_owned(), Value::List(all.collect())),
        ("waits".to_owned(), Value::Bool(asked.is_some())),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_names_that_players_know() {
        let words = BTreeMap::from([("key_left", "Sol"), ("key_space", "Boşluk")]);
        for (key, name) in [
            ("KeyA", "A"),
            ("KeyQ:a", "A"),
            ("Quote:i", "İ"),
            ("KeyI:ı", "I"),
            ("Digit4", "4"),
            ("Numpad4:4", "Num 4"),
            ("Space", "Boşluk"),
            ("ControlLeft", "Sol Ctrl"),
            ("F5", "F5"),
            ("GamepadLeftTrigger", "LT / L2"),
            ("Keyboard", "Keyboard"),
        ] {
            assert_eq!(called(key, &words, "tr"), name);
        }
        assert_eq!(called("Quote:i", &words, "en"), "I");
    }

    #[test]
    fn no_usual_key_does_two_things_at_once() {
        for pad in 0..2 {
            let keys = ALL
                .iter()
                .flat_map(|own| own.usual[pad].split(' ').map(move |key| (key, own.does)));
            let mut seen = BTreeMap::new();
            for (key, does) in keys.filter(|(key, _)| !key.is_empty()) {
                assert!(!FIXED.contains(&key));
                // The bag comes first where there is something in it.
                if let Some(other) = seen.insert(key, does) {
                    assert_eq!(
                        (key, other, does),
                        ("GamepadLeftTrigger", Does::Back, Does::Bag)
                    );
                }
            }
        }
    }
}
