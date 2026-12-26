//! The languages of a game: everything that a player reads, and what it is in each of them.

use std::collections::{BTreeMap, BTreeSet};

use rowl_l10n::{Catalog, check, known_languages, tag};
use rowl_schema::{
    Achievement, FieldSchema, FieldType, Item, Locale, LocaleEntry, ProjectFile, ProjectSet, Scene,
    ScreenNode, Value, kind_of_path,
};
use rowl_util::Id;
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

use crate::ask::in_story;
use crate::error::EditError;
use crate::json_edit::Step;
use crate::model::{Model, Place, key};
use crate::work::{Target, Work};

const PROJECT: &str = "project.rowl.json";
/// What a word of the screens is called here begins with this; everything else has an id.
const WORD: &str = "word:";

/// What somebody says in another language. What is not given stays as it is, and what is empty
/// goes away.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    /// The id of a text, or `word:` and the name of a word in the screens.
    pub id: String,
    pub text: Option<String>,
    /// Who says a line, if that is another name than elsewhere.
    pub speaker: Option<String>,
    pub alt_text: Option<String>,
    /// What this was made of. Without it, what the author has written now.
    pub source: Option<String>,
}

/// Something that a player reads.
#[derive(Clone, Debug, Default)]
struct Told<'a> {
    id: Option<Id>,
    kind: &'static str,
    file: &'a str,
    way: Vec<Step>,
    /// Where its id belongs if it has none.
    id_way: Vec<Step>,
    text: &'a str,
    alt_text: &'a str,
    speaker: &'a str,
    /// The speaker is a character, whose name is translated once.
    is_known: bool,
    scene: Option<Id>,
    /// The title of the scene or the name of the screen.
    place: &'a str,
}

type Fields = BTreeMap<String, Value>;

pub(crate) fn text<'a>(map: &'a Fields, name: &str) -> &'a str {
    match map.get(name) {
        Some(Value::Text(text)) => text,
        _ => "",
    }
}

/// The names of the variables that a text shows: `{coin}`, and `{ $coin -> … }` too.
fn names(text: &str) -> BTreeSet<&str> {
    let pieces = text.split('{').skip(1);
    let names = pieces.filter_map(|piece| {
        let inside = piece.trim_start();
        match inside.strip_prefix('$') {
            Some(rest) => {
                let word = |letter: char| letter.is_alphanumeric() || letter == '_';
                rest.split(|letter| !word(letter)).next()
            }
            None => Some(inside.split_once('}')?.0.trim()),
        }
    });
    names
        .filter(|name| rowl_schema::valid_variable_name(name))
        .collect()
}

/// Whether there is anything to translate: `{word_start}` and `100%` read the same everywhere.
fn has_words(text: &str) -> bool {
    if text.contains("->") {
        // Which of its texts is seen depends on a value.
        return true;
    }
    let mut depth = 0_usize;
    text.chars().any(|letter| {
        match letter {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && letter.is_alphabetic()
    })
}

/// Who speaks: at the line itself, or else for all lines of the component.
fn speaker<'a>(line: &'a Fields, all: &'a Fields) -> (&'a str, &'a str) {
    let own = (text(line, "speaker_character"), text(line, "speaker"));
    match own {
        ("", "") => (text(all, "speaker_character"), text(all, "speaker")),
        own => own,
    }
}

/// The name of the field that has the id of a text.
fn id_field(fields: &[FieldSchema], name: &str) -> Option<String> {
    let own = format!("{name}_content_id");
    let usual = "content_id".to_owned();
    let there = |id: &String| {
        let mut fields = fields.iter();
        fields.any(|field| field.name == *id && field.type_name == FieldType::Id)
    };
    Some(own)
        .filter(there)
        .or_else(|| Some(usual).filter(|id| name == "text" && there(id)))
}

fn kind_of(component: &str, name: &str) -> &'static str {
    match (component, name) {
        ("rowl.dialogue", _) => "line",
        ("rowl.choice", "prompt") => "prompt",
        ("rowl.choice" | "rowl.hotspot", "locked_hint") => "hint",
        ("rowl.choice" | "rowl.hotspot", _) => "option",
        _ => "text",
    }
}

impl Model {
    /// Everything that a player reads, in the order of the story.
    fn told(&self) -> Vec<Told<'_>> {
        let mut told = Vec::new();
        let (mut scenes, mut screens, mut start) = (Vec::new(), Vec::new(), None);
        let mut cast: BTreeMap<String, &str> = BTreeMap::new();
        for (file, read) in &self.read {
            let mut whole = |kind, id, name: &'static str, text| {
                told.push(Told {
                    id: Some(id),
                    kind,
                    file,
                    way: vec![key(name)],
                    text,
                    ..Told::default()
                });
            };
            match read {
                ProjectFile::Project(info) => {
                    start = info.start_scene;
                    whole("game", info.id, "name", &info.name);
                }
                ProjectFile::Character(known) => {
                    cast.insert(known.id.to_string(), &known.name);
                    whole("name", known.id, "name", &known.name);
                }
                ProjectFile::Scene(scene) => scenes.push((file, scene)),
                ProjectFile::Screen(screen) => screens.push((file, screen)),
                _ => {}
            }
        }
        let names: BTreeSet<&str> = cast.values().copied().collect();
        // The game comes before those who are in it.
        told.sort_by_key(|own| own.kind != "game");
        for (file, scene) in in_story(start, &scenes) {
            self.told_in_scene(file, scene, (&cast, &names), &mut told);
        }
        for (file, read) in &self.read {
            match read {
                ProjectFile::Achievements(all) => {
                    for (at, own) in all.achievements.iter().enumerate() {
                        told_of_achievement(file, own, at, &mut told);
                    }
                }
                ProjectFile::Items(all) => {
                    for (at, own) in all.items.iter().enumerate() {
                        told_of_item(file, own, at, &mut told);
                    }
                }
                ProjectFile::Gallery(all) => {
                    for (at, own) in all.pictures.iter().enumerate() {
                        let texts = [
                            ("name", "id", Some(own.id), &own.name),
                            ("text", "text_content_id", own.text_id, &own.text),
                            ("hint", "hint_content_id", own.hint_id, &own.hint),
                        ];
                        let way = [key("pictures"), Step::Item(at)];
                        told_of_entry("picture", file, &own.name, &way, texts, &mut told);
                    }
                }
                ProjectFile::MusicRoom(all) => {
                    for (at, own) in all.tracks.iter().enumerate() {
                        let texts = [
                            ("name", "id", Some(own.id), &own.name),
                            ("text", "text_content_id", own.text_id, &own.text),
                            ("hint", "hint_content_id", own.hint_id, &own.hint),
                        ];
                        let way = [key("tracks"), Step::Item(at)];
                        told_of_entry("track", file, &own.name, &way, texts, &mut told);
                    }
                }
                // The title of another one is only for the author.
                ProjectFile::Chapter(own) if own.selectable => {
                    let texts = [
                        ("title", "id", Some(own.id), &own.title),
                        ("text", "text_content_id", own.text_id, &own.text),
                        ("hint", "hint_content_id", own.hint_id, &own.hint),
                    ];
                    told_of_entry("chapter", file, &own.title, &[], texts, &mut told);
                }
                ProjectFile::Endings(all) => {
                    for (at, own) in all.endings.iter().enumerate() {
                        let texts = [
                            ("name", "id", Some(own.id), &own.name),
                            ("text", "text_content_id", own.text_id, &own.text),
                            ("hint", "hint_content_id", own.hint_id, &own.hint),
                        ];
                        let way = [key("endings"), Step::Item(at)];
                        told_of_entry("ending", file, &own.name, &way, texts, &mut told);
                    }
                }
                ProjectFile::Chats(all) => {
                    for (at, own) in all.chats.iter().enumerate() {
                        let name = [("name", "id", Some(own.id), &own.name)];
                        let way = [key("chats"), Step::Item(at)];
                        told_of_entry("chat", file, &own.name, &way, name, &mut told);
                    }
                }
                _ => {}
            }
        }
        for (file, screen) in screens {
            if let Some(root) = &screen.root {
                told_in_screen(file, &screen.name, root, vec![key("root")], &mut told);
            }
        }
        told.retain(|own| !own.text.trim().is_empty() || !own.alt_text.trim().is_empty());
        told
    }

    fn told_in_scene<'a>(
        &'a self,
        file: &'a str,
        scene: &'a Scene,
        (cast, names): (&BTreeMap<String, &'a str>, &BTreeSet<&'a str>),
        told: &mut Vec<Told<'a>>,
    ) {
        told.push(Told {
            id: Some(scene.id),
            kind: "title",
            file,
            way: vec![key("title")],
            text: &scene.title,
            scene: Some(scene.id),
            place: &scene.title,
            ..Told::default()
        });
        for (at, object) in scene.objects.iter().enumerate() {
            for (part, own) in object.components.iter().enumerate() {
                let Some(schema) = self.schema(own.type_name.as_str()) else {
                    continue;
                };
                let way = [
                    key("objects"),
                    Step::Item(at),
                    key("components"),
                    Step::Item(part),
                    key("data"),
                ];
                walk(
                    &schema.fields,
                    &own.data,
                    &way,
                    &mut |name, id, map, way| {
                        let (known, named) = speaker(map, &own.data);
                        let (named, is_known) = match cast.get(known) {
                            Some(name) if named.is_empty() => (*name, true),
                            _ => (named, names.contains(named)),
                        };
                        let id_way = way.iter().cloned().chain([key(id)]).collect();
                        let way = way.iter().cloned().chain([key(name)]).collect();
                        let kind = kind_of(own.type_name.as_str(), name);
                        told.push(Told {
                            id: text(map, id).parse().ok(),
                            kind,
                            file,
                            way,
                            id_way,
                            text: text(map, name),
                            speaker: if kind == "line" { named } else { "" },
                            is_known,
                            scene: Some(scene.id),
                            place: &scene.title,
                            ..Told::default()
                        });
                    },
                );
            }
        }
    }

    /// The file of a language, and what it is called there.
    pub(crate) fn locale(&self, language: &str) -> Option<(&str, &Locale)> {
        self.read.iter().find_map(|(file, read)| match read {
            ProjectFile::Locale(own) if tag(&own.locale).as_deref() == Some(language) => {
                Some((file.as_str(), own))
            }
            _ => None,
        })
    }

    /// The languages that players can choose, as the project names them.
    fn listed(&self) -> &[String] {
        let project = self.read.values().find_map(|file| match file {
            ProjectFile::Project(info) => Some(&info.languages[..]),
            _ => None,
        });
        project.unwrap_or_default()
    }

    /// The language that the author writes in; empty while nobody has said it.
    fn first_language(&self) -> String {
        let first = self.listed().first().and_then(|first| tag(first));
        first.unwrap_or_default()
    }

    /// All words of the screens as the author has them.
    fn screen_words(&self) -> BTreeMap<String, String> {
        let files = self.texts.iter();
        let files = files.map(|(path, bytes)| (path.as_str(), bytes.as_slice()));
        let needed = |path: &str| {
            use rowl_schema::Kind::{Locale, Project};
            matches!(kind_of_path(path), Some(Locale | Project))
        };
        let set = ProjectSet::load(files.filter(|(path, _)| needed(path)));
        let first = self.first_language();
        let all = |catalog: &Catalog| {
            let words = catalog.words().into_iter();
            let words = words.map(|(name, word)| (name.to_owned(), word.to_owned()));
            words.collect::<BTreeMap<_, _>>()
        };
        let mut own = all(&rowl_stage::languages(&set).catalog(&first));
        for read in self.read.values() {
            if let ProjectFile::Locale(locale) = read {
                for (name, word) in &locale.words {
                    own.entry(name.clone()).or_insert_with(|| word.clone());
                }
            }
        }
        own
    }

    pub(crate) fn variables(&self) -> BTreeSet<&str> {
        let files = self.read.values().filter_map(|file| match file {
            ProjectFile::Variables(all) => Some(&all.variables),
            _ => None,
        });
        files.flatten().map(|own| own.name.as_str()).collect()
    }

    /// What is not right with a translation: a mistake in how it is written, a value that it does
    /// not show, or one that is not there.
    fn wrong(own: &str, text: &str, variables: &BTreeSet<&str>) -> Json {
        if text.trim().is_empty() {
            return Json::Null;
        }
        if let Some(what) = check(text) {
            return json!({"why": "format", "what": what});
        }
        let (wanted, there) = (names(own), names(text));
        if let Some(name) = wanted.difference(&there).next() {
            return json!({"why": "missing", "what": format!("{{{name}}}")});
        }
        let mut new = there.difference(&wanted);
        match new.find(|name| !variables.contains(**name)) {
            Some(name) => json!({"why": "unknown", "what": format!("{{{name}}}")}),
            None => Json::Null,
        }
    }

    /// Everything that can be translated with what it is in a language. In the language of the
    /// author these are only the words of the screens.
    pub(crate) fn translations(&self, language: &str) -> Result<Vec<Json>, EditError> {
        let language = tag(language).ok_or_else(|| no_language(language))?;
        let file = self.locale(&language).map(|(_, file)| file);
        let mut rows = Vec::new();
        let is_first = language == self.first_language();
        let variables = self.variables();
        let told = if is_first { Vec::new() } else { self.told() };
        for own in told {
            let entry = own.id.and_then(|id| file?.entries.get(&id));
            let now = entry.map_or("", |entry| entry.text.as_str());
            let alt = entry.and_then(|entry| entry.alt_text.as_deref());
            let alt = alt.unwrap_or_default();
            let source = entry.and_then(|entry| entry.source.as_deref());
            let spot = self.spot(own.file, &own.way);
            rows.push(json!({
                "id": own.id.map(|id| id.to_string()), "kind": own.kind, "about": spot.about,
                "at": spot.at, "scene": own.scene.map(|id| id.to_string()), "place": own.place,
                "own": own.text, "own_speaker": own.speaker, "own_alt": own.alt_text,
                "is_known": own.is_known, "text": now, "alt_text": alt,
                "speaker": entry.and_then(|entry| entry.speaker.as_deref()).unwrap_or_default(),
                "source": source, "state": own.state(entry),
                "wrong": Self::wrong(own.text, now, &variables),
            }));
        }
        let ready = rowl_stage::own_words(&language);
        let mut all = self.screen_words();
        if is_first {
            // Of what is their own there is nothing else to see.
            all.extend(rowl_stage::own_words("en"));
        }
        for (name, own) in all {
            let now = file.and_then(|file| file.words.get(&name));
            let now = now.map_or("", String::as_str);
            let usual = ready.get(&name).map_or("", String::as_str);
            let state = state_of_word(now, usual);
            rows.push(json!({
                "id": format!("{WORD}{name}"), "kind": "word", "about": "", "at": "",
                "scene": null, "place": name, "own": own, "own_speaker": "", "own_alt": "",
                "is_known": false, "text": now, "alt_text": "", "speaker": "", "source": null,
                "usual": usual, "state": state, "wrong": Self::wrong(&own, now, &variables),
            }));
        }
        Ok(rows)
    }

    /// All languages of the project, that of the author first, and how far each of them is.
    pub(crate) fn languages(&self) -> Result<Json, EditError> {
        let first = self.first_language();
        let listed: Vec<String> = self.listed().iter().filter_map(|name| tag(name)).collect();
        let files = self.read.values().filter_map(|file| match file {
            ProjectFile::Locale(own) => tag(&own.locale),
            _ => None,
        });
        let mut all: Vec<String> = Vec::new();
        for tag in listed.iter().cloned().chain(files) {
            if !all.contains(&tag) {
                all.push(tag);
            }
        }
        let mut languages = Vec::new();
        let (told, words) = (self.told(), self.screen_words());
        for tag in all {
            let file = self.locale(&tag).map(|(_, file)| file);
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            for own in told.iter().filter(|_| tag != first) {
                let entry = own.id.and_then(|id| file?.entries.get(&id));
                *counts.entry(own.state(entry)).or_default() += 1;
            }
            let ready = rowl_stage::own_words(&tag);
            for name in words.keys() {
                let now = file.and_then(|file| file.words.get(name));
                let usual = ready.get(name).map_or("", String::as_str);
                let state = state_of_word(now.map_or("", String::as_str), usual);
                *counts.entry(state).or_default() += 1;
            }
            let count = |state: &str| counts.get(state).copied().unwrap_or_default();
            let own = file.map_or("", |file| file.name.as_str());
            let named = known_languages().find(|(known, _)| *known == tag);
            let named = named.map_or(tag.as_str(), |(_, name)| name);
            languages.push(json!({
                "language": tag, "name": if own.is_empty() { named } else { own },
                "is_first": tag == first, "is_shown": listed.is_empty() || listed.contains(&tag),
                "done": count("done"), "old": count("old"), "missing": count("missing"),
            }));
        }
        let known = known_languages().map(|(tag, name)| json!({"language": tag, "name": name}));
        Ok(json!({"languages": languages, "known": known.collect::<Vec<_>>()}))
    }
}

impl Told<'_> {
    /// How its translation is: `done`, `old` or `missing`.
    fn state(&self, entry: Option<&LocaleEntry>) -> &'static str {
        let is_empty = |text: &str| text.trim().is_empty();
        let now = entry.map_or("", |entry| entry.text.as_str());
        let alt = entry.and_then(|entry| entry.alt_text.as_deref());
        let source = entry.and_then(|entry| entry.source.as_deref());
        if is_empty(now) && !is_empty(self.text)
            || is_empty(alt.unwrap_or_default()) && !is_empty(self.alt_text)
        {
            return "missing";
        }
        match source {
            Some(source) if source != self.text => "old",
            _ => "done",
        }
    }
}

fn state_of_word(now: &str, usual: &str) -> &'static str {
    match now.trim().is_empty() && usual.is_empty() {
        true => "missing",
        false => "done",
    }
}

/// Finds the texts in the data of a component that are translated.
fn walk<'a>(
    fields: &[FieldSchema],
    data: &'a Fields,
    way: &[Step],
    visit: &mut impl FnMut(&str, &str, &'a Fields, &[Step]),
) {
    fn inside<'a>(
        field: &FieldSchema,
        value: &'a Value,
        way: &[Step],
        visit: &mut impl FnMut(&str, &str, &'a Fields, &[Step]),
    ) {
        match value {
            Value::Map(map) => walk(&field.fields, map, way, visit),
            Value::List(items) => {
                for (at, item) in items.iter().enumerate() {
                    let way: Vec<_> = way.iter().cloned().chain([Step::Item(at)]).collect();
                    inside(field, item, &way, visit);
                }
            }
            _ => {}
        }
    }
    for field in fields {
        if field.type_name == FieldType::Translated {
            if let Some(id) = id_field(fields, &field.name) {
                visit(&field.name, &id, data, way);
            }
        } else if let Some(value) = data.get(&field.name) {
            let way: Vec<_> = way.iter().cloned().chain([key(&field.name)]).collect();
            inside(field, value, &way, visit);
        }
    }
}

fn told_of_achievement<'a>(
    file: &'a str,
    own: &'a Achievement,
    at: usize,
    told: &mut Vec<Told<'a>>,
) {
    let texts = [
        ("name", "id", Some(own.id), &own.name),
        ("text", "text_content_id", own.text_id, &own.text),
        (
            "done_text",
            "done_text_content_id",
            own.done_text_id,
            &own.done_text,
        ),
    ];
    let way = [key("achievements"), Step::Item(at)];
    told_of_entry("achievement", file, &own.name, &way, texts, told);
}

fn told_of_item<'a>(file: &'a str, own: &'a Item, at: usize, told: &mut Vec<Told<'a>>) {
    let texts = [
        ("name", "id", Some(own.id), &own.name),
        ("text", "text_content_id", own.text_id, &own.text),
    ];
    let way = [key("items"), Step::Item(at)];
    told_of_entry("item", file, &own.name, &way, texts, told);
}

/// The texts of one entry of a list, each with its field and the field of its id.
fn told_of_entry<'a, const COUNT: usize>(
    kind: &'static str,
    file: &'a str,
    place: &'a str,
    at: &[Step],
    texts: [(&str, &str, Option<Id>, &'a String); COUNT],
    told: &mut Vec<Told<'a>>,
) {
    let way = |name: &str| at.iter().cloned().chain([key(name)]).collect();
    told.extend(texts.map(|(name, id_name, id, text)| Told {
        id,
        kind,
        file,
        way: way(name),
        id_way: way(id_name),
        text,
        place,
        ..Told::default()
    }));
}

fn told_in_screen<'a>(
    file: &'a str,
    name: &'a str,
    node: &'a ScreenNode,
    way: Vec<Step>,
    told: &mut Vec<Told<'a>>,
) {
    let own = |text: &'a str| if has_words(text) { text } else { "" };
    told.push(Told {
        id: Some(node.id),
        kind: "screen",
        file,
        way: way.iter().cloned().chain([key("text")]).collect(),
        text: own(&node.text),
        alt_text: own(&node.label),
        place: name,
        ..Told::default()
    });
    for (at, child) in node.children.iter().enumerate() {
        let way = way.iter().cloned();
        let way = way.chain([key("children"), Step::Item(at)]).collect();
        told_in_screen(file, name, child, way, told);
    }
}

fn no_language(text: &str) -> EditError {
    EditError::Invalid(format!("{text:?} is no language"))
}

/// The entry with what is new; `None` if nothing of it is left.
fn entry_with(old: Option<&Json>, new: &Translation, own: &str) -> Option<Json> {
    let mut entry = old.and_then(Json::as_object).cloned().unwrap_or_default();
    entry.entry("text").or_insert_with(|| "".into());
    if let Some(text) = &new.text {
        let text = if text.trim().is_empty() { "" } else { text };
        entry.insert("text".to_owned(), text.into());
        let source = new.source.as_deref().unwrap_or(own);
        match text.is_empty() {
            true => entry.remove("source"),
            false => entry.insert("source".to_owned(), source.into()),
        };
    }
    for (name, value) in [("speaker", &new.speaker), ("alt_text", &new.alt_text)] {
        match value.as_deref() {
            Some("") => entry.remove(name),
            Some(value) => entry.insert(name.to_owned(), value.into()),
            None => None,
        };
    }
    let is_empty = entry.values().all(|value| value == "");
    (!is_empty).then_some(Json::Object(entry))
}

impl Work<'_> {
    fn list_languages(&mut self, languages: &[String]) -> Result<(), EditError> {
        let place = self.find(&Target::File(PROJECT.to_owned()))?;
        let way = vec![key("languages")];
        self.set(&Place { way, ..place }, &json!(languages))
    }

    /// Adds a language. The first one is that of the author, and needs no file.
    pub(crate) fn add_language(
        &mut self,
        language: &str,
        name: Option<&str>,
    ) -> Result<String, EditError> {
        let language = tag(language).ok_or_else(|| no_language(language))?;
        let mut listed = self.model.listed().to_vec();
        if listed
            .iter()
            .any(|one| tag(one).as_ref() == Some(&language))
        {
            return Err(EditError::Invalid(format!("{language} is there already")));
        }
        let is_first = listed.is_empty();
        if is_first {
            // Players could choose all of them until now.
            let files = self.model.read.values().filter_map(|file| match file {
                ProjectFile::Locale(own) if tag(&own.locale)? != language => Some(&own.locale),
                _ => None,
            });
            listed.extend(files.cloned());
            listed.insert(0, language.clone());
        } else {
            listed.push(language.clone());
        }
        self.list_languages(&listed)?;
        let name = name.map(str::trim).filter(|name| !name.is_empty());
        if self.model.locale(&language).is_none() && (!is_first || name.is_some()) {
            self.find(&Target::File(format!("locales/{language}.json")))?;
        }
        if let Some(name) = name {
            let file = self.locale_file(&language)?;
            let way = vec![key("name")];
            self.set(&Place { file, way }, &name.into())?;
        }
        Ok(language)
    }

    fn locale_file(&mut self, language: &str) -> Result<String, EditError> {
        if let Some((file, _)) = self.model.locale(language) {
            return Ok(file.to_owned());
        }
        let file = format!("locales/{language}.json");
        Ok(self.find(&Target::File(file))?.file)
    }

    /// Takes away a language with everything that was translated.
    pub(crate) fn remove_language(&mut self, language: &str) -> Result<String, EditError> {
        let language = tag(language).ok_or_else(|| no_language(language))?;
        if language == self.model.first_language() {
            let why = format!("the story is written in {language}");
            return Err(EditError::Invalid(why));
        }
        let mut listed = self.model.listed().to_vec();
        let count = listed.len();
        listed.retain(|one| tag(one).as_ref() != Some(&language));
        let file = self
            .model
            .locale(&language)
            .map(|(file, _)| file.to_owned());
        if file.is_none() && listed.len() == count {
            return Err(EditError::NotFound(format!("the language {language}")));
        }
        if listed.len() < count {
            self.list_languages(&listed)?;
        }
        if let Some(file) = file {
            self.write(&file, None)?;
        }
        Ok(language)
    }

    /// Says in which language the author writes. What there is of it as a translation stays.
    pub(crate) fn write_in(&mut self, language: &str) -> Result<String, EditError> {
        let language = tag(language).ok_or_else(|| no_language(language))?;
        if self.model.listed().is_empty() {
            return self.add_language(&language, None);
        }
        let mut listed = self.model.listed().to_vec();
        // The one before was a mistake, unless something is written in it.
        let old = tag(&listed[0]).unwrap_or_default();
        if self.model.locale(&old).is_none() {
            listed.remove(0);
        }
        listed.retain(|one| tag(one).as_ref() != Some(&language));
        listed.insert(0, language.clone());
        self.list_languages(&listed)?;
        Ok(language)
    }

    /// Gives an id to every text that a player reads and that has none, because only then it can
    /// be translated.
    pub(crate) fn name_texts(&mut self) -> Result<(), EditError> {
        let mut places = Vec::new();
        for own in self.model.told() {
            if own.id.is_none() {
                let (file, way) = (own.file.to_owned(), own.id_way.clone());
                places.push(Place { file, way });
            }
        }
        for place in places {
            self.set(&place, &Id::new_v7().to_string().into())?;
        }
        Ok(())
    }

    /// Writes translations. The answer says where the text is that the first of them is for.
    pub(crate) fn translate(
        &mut self,
        language: &str,
        texts: &[Translation],
    ) -> Result<String, EditError> {
        let language = tag(language).ok_or_else(|| no_language(language))?;
        let is_there = self.model.locale(&language).is_some();
        let mut listed = self.model.listed().iter();
        if !is_there && !listed.any(|one| tag(one).as_ref() == Some(&language)) {
            return Err(EditError::NotFound(format!("the language {language}")));
        }
        let mut own: BTreeMap<Id, String> = BTreeMap::new();
        let mut about = String::new();
        let first = texts.first().and_then(|first| first.id.parse::<Id>().ok());
        for told in self.model.told() {
            let Some(id) = told.id else {
                continue;
            };
            if first == Some(id) {
                let spot = self.model.spot(told.file, &told.way);
                about = format!("{}{}", spot.about, spot.at);
            }
            own.insert(id, told.text.to_owned());
        }
        let file = self.locale_file(&language)?;
        if about.is_empty() || texts.len() > 1 {
            about = format!("file:{file}");
        }
        for (name, is_word) in [("words", true), ("entries", false)] {
            let of_kind = |text: &&Translation| text.id.starts_with(WORD) == is_word;
            let texts: Vec<_> = texts.iter().filter(of_kind).collect();
            if texts.is_empty() {
                continue;
            }
            let place = |more: Option<&str>| Place {
                file: file.clone(),
                way: [name].into_iter().chain(more).map(key).collect(),
            };
            let mut all = match self.json(&place(None))? {
                Some(Json::Object(all)) => all,
                _ => Map::new(),
            };
            let is_one = texts.len() == 1 && !all.is_empty();
            for text in texts {
                let (key, new) = match text.id.strip_prefix(WORD) {
                    Some(word) => {
                        let old = all.get(word).and_then(Json::as_str);
                        let new = text.text.as_deref().or(old).unwrap_or_default();
                        let new = (!new.trim().is_empty()).then(|| new.into());
                        (word.to_owned(), new)
                    }
                    None => {
                        let id = text.id.parse::<Id>().ok();
                        let own = id.and_then(|id| Some((id, own.get(&id)?)));
                        let (id, own) = own.ok_or_else(|| EditError::NotFound(text.id.clone()))?;
                        let id = id.to_string();
                        let new = entry_with(all.get(&id), text, own);
                        (id, new)
                    }
                };
                // Only what changes is written, unless it is much.
                match (&new, is_one) {
                    (Some(new), true) => self.set(&place(Some(&key)), new)?,
                    (None, true) if all.contains_key(&key) => self.unset(&place(Some(&key)))?,
                    _ => {}
                }
                match new {
                    Some(new) => drop(all.insert(key, new)),
                    None => drop(all.remove(&key)),
                }
            }
            if !is_one {
                self.set(&place(None), &Json::Object(all))?;
            }
        }
        Ok(about)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_in_a_text_are_found_by_their_names() {
        for (text, wanted) in [
            ("{coin} and { hope }", vec!["coin", "hope"]),
            ("{ $coin -> [one] a *[other] b }", vec!["coin"]),
            ("{\"a\"} {not closed", vec![]),
            ("nothing", vec![]),
        ] {
            assert_eq!(
                names(text).into_iter().collect::<Vec<_>>(),
                wanted,
                "{text}"
            );
        }
    }

    #[test]
    fn values_and_signs_are_no_words() {
        for (text, wanted) in [
            ("{word_start}", false),
            ("{saves.count} / 100%", false),
            ("Gün {day}", true),
            ("{day}. gün", true),
            ("", false),
            ("{ $n -> [one] kayıt *[other] kayıtlar }", true),
        ] {
            assert_eq!(has_words(text), wanted, "{text}");
        }
    }
}
