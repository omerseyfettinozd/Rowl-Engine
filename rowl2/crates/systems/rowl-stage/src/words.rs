//! The words in the engine's own screens. A project changes them, and brings other languages, with
//! the `words` in its `locales/<language>.json`.

use std::collections::BTreeMap;

use rowl_l10n::{Catalog, Languages, parts};
use rowl_schema::{Document, Locale, ProjectSet, Screen, Value};
use rowl_ui::Data;

use crate::play::Play;

const OWN: [&str; 2] = [
    include_str!("../words/en.json"),
    include_str!("../words/tr.json"),
];

/// The words that the engine has for its screens in a language, as far as it knows it.
pub fn own_words(language: &str) -> BTreeMap<String, String> {
    let own = OWN.iter();
    let own = own.filter_map(|own| Locale::from_json(own.as_bytes()).ok());
    let mut own = own.filter(|own| parts(language).any(|part| part == own.locale));
    own.next().map(|own| own.words).unwrap_or_default()
}

/// The languages of a project.
pub fn languages(project: &ProjectSet) -> Languages {
    let own = OWN
        .iter()
        .filter_map(|own| Locale::from_json(own.as_bytes()).ok());
    Languages::new(project, &own.collect::<Vec<_>>())
}

/// What screens know of the language: every word as `word_<name>`, and those to choose from.
pub(crate) fn values(play: &Play) -> impl Iterator<Item = (String, Value)> {
    let text = |text: &str| Value::Text(text.to_owned());
    let catalog = play.catalog();
    let words = catalog.words().into_iter();
    let words = words.map(move |(name, word)| (format!("word_{name}"), text(word)));
    let all = play.languages().all().map(|(tag, name)| {
        Value::Map(Data::from([
            ("tag".to_owned(), text(tag)),
            ("name".to_owned(), text(name)),
            ("chosen".to_owned(), Value::Bool(tag == catalog.language())),
        ]))
    });
    let all: Vec<Value> = all.collect();
    let mut names = play.languages().all();
    let name = names.find(|(tag, _)| *tag == catalog.language());
    let known = [
        ("language", text(catalog.language())),
        ("language_name", text(name.map_or("", |(_, name)| name))),
        ("has_languages", Value::Bool(all.len() > 1)),
        ("languages", Value::List(all)),
    ];
    words.chain(known.map(|(name, value)| (name.to_owned(), value)))
}

/// Puts the texts of a screen that are translated in their place.
pub(crate) fn translate(screen: &mut Screen, catalog: &Catalog) {
    let mut open: Vec<_> = screen.root.iter_mut().collect();
    while let Some(node) = open.pop() {
        let known = catalog.known(node.id);
        let (language, text) = known.unwrap_or((catalog.first(), &node.text));
        let (language, text) = (language.to_owned(), text.to_owned());
        // Words that depend on a number do so by the rules of their own language.
        if text.contains('$') && !language.is_empty() {
            node.look
                .insert("language".to_owned(), Value::Text(language));
        }
        node.text = text;
        if let Some(label) = catalog.alt_text(Some(node.id), &|_| None) {
            node.label = label.into_owned();
        }
        open.extend(&mut node.children);
    }
}
