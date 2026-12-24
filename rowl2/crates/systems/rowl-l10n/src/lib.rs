//! What the game says, in the language of the player.
//!
//! The author's own text stays where it is written, in the first language of the project. Other
//! languages are files next to it, `locales/<language>.json`, that go by the ids of the texts;
//! what they do not have is shown in the first language. Texts can use the message format of
//! Fluent where a word depends on a value: `{ $coins -> [one] a coin *[other] {$coins} coins }`.
#![deny(unsafe_code)]

mod catalog;
mod message;

pub use catalog::{Catalog, Languages, known_languages, parts, tag};
pub use message::{check, say};
use rowl_schema::{Document, Locale};

/// The words that the engine brings along, for its screens and for the installer of a game.
pub fn own() -> Vec<Locale> {
    let own = [
        include_str!("../words/en.json"),
        include_str!("../words/tr.json"),
    ];
    let own = own.iter();
    own.filter_map(|own| Locale::from_json(own.as_bytes()).ok())
        .collect()
}
