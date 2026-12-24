//! The languages of a game and their texts.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_schema::{Locale, ProjectFile, ProjectSet};
use rowl_util::Id;
use unic_langid::LanguageIdentifier;

use crate::message::{check, say};

/// What languages call themselves, for files that do not tell.
const NAMES: [(&str, &str); 40] = [
    ("ar", "العربية"),
    ("az", "Azərbaycanca"),
    ("bg", "Български"),
    ("bn", "বাংলা"),
    ("ca", "Català"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("en", "English"),
    ("es", "Español"),
    ("et", "Eesti"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fr", "Français"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("hr", "Hrvatski"),
    ("hu", "Magyar"),
    ("id", "Bahasa Indonesia"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("kk", "Қазақ тілі"),
    ("ko", "한국어"),
    ("lt", "Lietuvių"),
    ("nl", "Nederlands"),
    ("no", "Norsk"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("pt-BR", "Português (Brasil)"),
    ("ro", "Română"),
    ("ru", "Русский"),
    ("sv", "Svenska"),
    ("th", "ไทย"),
    ("tr", "Türkçe"),
    ("uk", "Українська"),
    ("vi", "Tiếng Việt"),
    ("zh", "中文"),
    ("zh-Hans", "简体中文"),
    ("zh-Hant", "繁體中文"),
];

/// Languages that many people read, each with what it calls itself.
pub fn known_languages() -> impl Iterator<Item = (&'static str, &'static str)> {
    NAMES.into_iter()
}

/// The usual way to write a language: `pt-BR` for `pt_br.UTF-8`.
pub fn tag(language: &str) -> Option<String> {
    let end = language.find(['.', '@']).unwrap_or(language.len());
    let tag: LanguageIdentifier = language[..end].trim().parse().ok()?;
    // `POSIX` and the like are none.
    (2..=3)
        .contains(&tag.language.as_str().len())
        .then(|| tag.to_string())
        .filter(|tag| tag != "und")
}

/// The language, and what it is without its last parts: `zh-Hant-TW`, `zh-Hant`, `zh`.
pub fn parts(tag: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(tag), |tag| tag.rsplit_once('-').map(|(less, _)| less))
}

type Files = BTreeMap<String, Arc<Locale>>;

fn files<'a>(locales: impl IntoIterator<Item = &'a Locale>) -> Files {
    let named = locales.into_iter().filter_map(|locale| {
        let name = tag(&locale.locale);
        if name.is_none() {
            tracing::warn!("{} is no language", locale.locale);
        }
        Some((name?, Arc::new(locale.clone())))
    });
    named.collect()
}

/// The languages that a player can choose from.
#[derive(Clone, Debug, Default)]
pub struct Languages {
    /// The one the author writes in comes first.
    tags: Vec<String>,
    files: Files,
    /// Words that a program brings along.
    own: Files,
}

impl Languages {
    /// The languages of a project. `own` are the words that the program has for its screens.
    pub fn new<'a>(project: &ProjectSet, own: impl IntoIterator<Item = &'a Locale>) -> Self {
        let files = files(project.files().filter_map(|(_, file)| match file {
            ProjectFile::Locale(locale) => Some(locale),
            _ => None,
        }));
        for (name, file) in &files {
            for (id, entry) in &file.entries {
                if let Some(wrong) = check(&entry.text) {
                    tracing::warn!("{name}, {id}: {wrong}");
                }
            }
        }
        let named = project.project().map_or(&[][..], |info| &info.languages);
        let mut tags: Vec<String> = Vec::new();
        for (at, name) in named.iter().enumerate() {
            let Some(tag) = tag(name) else {
                tracing::warn!("{name} is no language");
                continue;
            };
            // Nobody should choose one and then read another.
            let there = at == 0 || parts(&tag).any(|part| files.contains_key(part));
            if there && !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        // An author who lists none means all of them.
        if named.is_empty() {
            tags.extend(files.keys().cloned());
        }
        Self {
            tags,
            files,
            own: self::files(own),
        }
    }

    /// All of them with what they call themselves, the author's own first.
    pub fn all(&self) -> impl Iterator<Item = (&str, &str)> {
        self.tags.iter().map(|tag| {
            let own = self.files.get(tag).map_or("", |file| file.name.as_str());
            let known = |tag: &str| NAMES.iter().find(|(known, _)| *known == tag);
            let name = match known(tag) {
                _ if !own.is_empty() => own,
                Some((_, name)) => name,
                None => match known(parts(tag).last().unwrap_or(tag)) {
                    // Two of the same language must not look the same.
                    Some((_, name)) if !self.has_sibling(tag) => name,
                    _ => tag.as_str(),
                },
            };
            (tag.as_str(), name)
        })
    }

    fn has_sibling(&self, tag: &str) -> bool {
        let same = |other: &&String| parts(other).last() == parts(tag).last();
        self.tags.iter().filter(same).count() > 1
    }

    /// The language for somebody who would like these, the best first.
    pub fn best<'a>(&self, wanted: impl IntoIterator<Item = &'a str>) -> &str {
        let found = wanted.into_iter().find_map(|wanted| {
            let wanted = tag(wanted)?;
            let near = parts(&wanted).find_map(|part| self.tags.iter().find(|tag| *tag == part));
            // Who reads one kind of a language mostly reads the other.
            near.or_else(|| {
                let same = |tag: &&String| parts(tag).last() == parts(&wanted).last();
                self.tags.iter().find(same)
            })
        });
        found.or(self.tags.first()).map_or("", String::as_str)
    }

    /// The texts for a language, and where they are missing those of the author's own.
    pub fn catalog(&self, language: &str) -> Catalog {
        let first = self.tags.first().map_or("", String::as_str);
        let mut chain: Vec<(String, Arc<Locale>)> = Vec::new();
        for language in [language, first] {
            for files in [&self.files, &self.own] {
                let found = parts(language).filter_map(|part| files.get_key_value(part));
                let found = found.map(|(tag, file)| (tag.clone(), Arc::clone(file)));
                chain.extend(found);
            }
        }
        chain.extend(
            self.own
                .get_key_value("en")
                .map(|(tag, file)| (tag.clone(), Arc::clone(file))),
        );
        Catalog {
            language: language.to_owned(),
            first: first.to_owned(),
            chain,
        }
    }
}

/// What gives the value of a variable as text.
pub type Values<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Every text in one language.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    language: String,
    first: String,
    /// The first that has a text counts.
    chain: Vec<(String, Arc<Locale>)>,
}

impl Catalog {
    /// The language it is for.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// The text there is for this other than what the author wrote, as it is in the file, after
    /// its language.
    pub fn known(&self, id: Id) -> Option<(&str, &str)> {
        self.entry(Some(id), |entry| Some(&entry.text))
    }

    /// The language that the author writes in.
    pub fn first(&self) -> &str {
        &self.first
    }

    fn entry(
        &self,
        id: Option<Id>,
        part: impl Fn(&rowl_schema::LocaleEntry) -> Option<&String>,
    ) -> Option<(&str, &str)> {
        let id = id?;
        self.chain.iter().find_map(|(tag, file)| {
            // What is empty is not translated yet.
            let text = part(file.entries.get(&id)?).filter(|text| !text.trim().is_empty())?;
            Some((tag.as_str(), text.as_str()))
        })
    }

    fn say<'a>(
        &'a self,
        found: Option<(&'a str, &'a str)>,
        own: &'a str,
        values: Values<'_>,
    ) -> Cow<'a, str> {
        let (language, text) = found.unwrap_or((&self.first, own));
        say(language, text, values)
    }

    /// The text of something, or else what the author wrote.
    pub fn text<'a>(&'a self, id: Option<Id>, own: &'a str, values: Values<'_>) -> Cow<'a, str> {
        self.say(self.entry(id, |entry| Some(&entry.text)), own, values)
    }

    /// Who says a line, if the translation of that line tells.
    pub fn speaker(&self, id: Option<Id>, values: Values<'_>) -> Option<Cow<'_, str>> {
        let found = self.entry(id, |entry| entry.speaker.as_ref())?;
        Some(self.say(Some(found), "", values))
    }

    /// What a screen reader says for something.
    pub fn alt_text(&self, id: Option<Id>, values: Values<'_>) -> Option<Cow<'_, str>> {
        let found = self.entry(id, |entry| entry.alt_text.as_ref())?;
        Some(self.say(Some(found), "", values))
    }

    /// Every word of the screens by name.
    pub fn words(&self) -> BTreeMap<&str, &str> {
        let mut words = BTreeMap::new();
        for (_, file) in self.chain.iter().rev() {
            let filled = file
                .words
                .iter()
                .filter(|(_, word)| !word.trim().is_empty());
            words.extend(filled.map(|(name, word)| (name.as_str(), word.as_str())));
        }
        words
    }
}
