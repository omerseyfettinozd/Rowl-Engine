//! The mods of the player as a screen sees them.

use rowl_game::{Shelf, ShelfMod};
use rowl_mods::{Change, Manifest, Permission, Why, changes};
use rowl_schema::{SavedMod, Value};
use rowl_ui::Data;

use crate::play::Play;

fn text(text: impl Into<String>) -> Value {
    Value::Text(text.into())
}

/// Why a mod is off, in the words of the player. What is meant comes after a colon, so that it is
/// right in every language.
fn told(why: &Why, word: &impl Fn(&str) -> String, name: impl Fn(&str) -> String) -> String {
    let (key, what) = match why {
        // Neither can be for one that is there and that is wanted once.
        Why::Gone | Why::Twice => ("why_twice", String::new()),
        Why::OtherGame => ("mod_other_game", String::new()),
        Why::Api { .. } => ("why_api", String::new()),
        Why::Needs { id, wants } => ("why_needs", format!("{} {wants}", name(id))),
        Why::Version { id, wants, .. } => ("why_version", format!("{} {wants}", name(id))),
        Why::Off { id } => ("why_off", name(id)),
        Why::Conflict { id } => ("why_conflict", name(id)),
        Why::Circle { ids } => {
            let names: Vec<_> = ids.iter().map(|id| name(id)).collect();
            ("why_circle", names.join(", "))
        }
    };
    let colon = if what.is_empty() { "" } else { ": " };
    format!("{}{colon}{what}", word(key))
}

fn title<'a>(manifest: &'a Manifest, languages: &[String]) -> &'a str {
    manifest.title(languages)
}

/// `mods` are all of them, in the order in which they are loaded. `mod` in the values of a screen
/// is one of them; the screen then has what that one has.
pub(crate) fn values(play: &Play, values: &Data) -> Data {
    let mut data = Data::new();
    let Some(shelf) = play.shelf() else {
        data.insert("has_mods".to_owned(), Value::Bool(false));
        return data;
    };
    let words = play.catalog().words();
    let word = |name: &str| (*words.get(name).unwrap_or(&"")).to_owned();
    let mut languages = vec![play.catalog().language().to_owned()];
    languages.extend(play.languages_wanted().iter().cloned());
    let all = shelf.list();
    let name = |id: &str| {
        let one = all.iter().find(|one| one.manifest.id == id);
        one.map_or(id, |one| title(&one.manifest, &languages))
            .to_owned()
    };
    let entry = |(at, one): (usize, &ShelfMod)| {
        let manifest = &one.manifest;
        let mut problems: Vec<String> = Vec::new();
        if one.code {
            problems.push(word("mod_code"));
        }
        problems.extend(one.why.iter().map(|why| told(why, &word, name)));
        let from = match (one.own, one.by_author) {
            (true, _) => word("mod_own"),
            (false, true) => word("mod_by_author"),
            (false, false) => manifest.author.clone(),
        };
        let lasting = manifest.permissions.contains(&Permission::PersistentVars);
        let known = [
            ("mod", text(&*manifest.id)),
            ("name", text(title(manifest, &languages))),
            ("about", text(manifest.text(&languages))),
            ("version", text(manifest.version.to_string())),
            ("from", text(from)),
            ("on", Value::Bool(one.on)),
            // Of what is wanted, what is there.
            ("works", Value::Bool(one.on && problems.is_empty())),
            ("own", Value::Bool(one.own)),
            ("stranger", Value::Bool(one.stranger)),
            ("lasting", Value::Bool(lasting)),
            ("key", text(&*one.key)),
            ("first", Value::Bool(at == 0)),
            ("last", Value::Bool(at + 1 == all.len())),
            ("mod_problem", text(problems.join("\n"))),
        ];
        known.map(|(name, value)| (name.to_owned(), value)).into()
    };
    let entries: Vec<Data> = all.iter().enumerate().map(entry).collect();
    let meant = values.get("mod");
    let meant = meant.and_then(|id| entries.iter().find(|entry| entry.get("mod") == Some(id)));
    data.extend(meant.cloned().unwrap_or_default());
    data.insert("has_mods".to_owned(), Value::Bool(!entries.is_empty()));
    // How the player can add one, if that is possible at all.
    let how = match std::env::consts::OS {
        "windows" | "linux" | "macos" => "mods_add",
        "android" => "mods_open",
        _ => "",
    };
    data.insert("mods_how".to_owned(), text(word(how)));
    data.insert("fell".to_owned(), Value::Bool(shelf.fell()));
    data.insert(
        "mods".to_owned(),
        Value::List(entries.into_iter().map(Value::Map).collect()),
    );
    data
}

/// The mods of a save that are not there now, for the player.
pub(crate) fn gone(play: &Play, saved: &[SavedMod]) -> String {
    let now = play.files().mods().saved();
    let gone = changes(saved, &now)
        .into_iter()
        .filter_map(|one| match one {
            Change::Gone(one) => Some(one.id),
            _ => None,
        });
    gone.collect::<Vec<_>>().join(", ")
}

/// What the player is told when a mod is not installed.
pub(crate) fn problem(code: &str) -> &'static str {
    match code {
        "mod.other_game" => "mod_other_game",
        "mod.other_author" => "mod_other_author",
        "mod.own" => "mod_own_there",
        "mod.not_allowed" => "mod_not_allowed",
        "mod.code" => "mod_code",
        "mod.unwritten" => "mod_unwritten",
        _ => "mod_broken",
    }
}

/// Whether a mod may go on without a question.
pub(crate) fn is_stranger(shelf: &Shelf, id: &str) -> bool {
    let all = shelf.list();
    all.iter().any(|one| one.manifest.id == id && one.stranger)
}
