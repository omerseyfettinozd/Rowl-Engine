//! Where something is written or used in a project.
use rowl_game::MANIFEST;
use rowl_schema::ProjectFile;
use rowl_util::Id;
use serde_json::{Value as Json, json};

use crate::assets::{fonts_in, name_of_font};
use crate::error::EditError;
use crate::json_edit::Step;
use crate::model::{Model, ids, key};
use crate::variables::{IN_SCREENS, is_code};

/// Scripts as long as this are read by nobody.
const LONGEST_LINE: usize = 200;

/// Where the scenes are on the canvas, with its frames, notes and templates.
pub(crate) const LAYOUT: &str = ".rowl-editor/layout.json";

/// A place in a project as an author can be brought to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Spot {
    pub file: String,
    /// The innermost thing with an id there, or `file:` and the path of the file.
    pub about: String,
    /// The path from there, such as `/data/lines/0/text`.
    pub at: String,
    /// The scene it is in.
    pub scene: Option<Id>,
    /// In a script, counted from one.
    pub line: Option<usize>,
}

impl Spot {
    pub(crate) fn json(&self) -> Json {
        json!({"file": self.file, "about": self.about, "at": self.at,
            "scene": self.scene.map(|id| id.to_string()), "line": self.line})
    }
}

/// The path of a way (RFC 6901).
pub(crate) fn pointer(way: &[Step]) -> String {
    let steps = way.iter().map(|step| match step {
        Step::Key(name) => format!("/{}", name.replace('~', "~0").replace('/', "~1")),
        Step::Item(at) => format!("/{at}"),
    });
    steps.collect()
}

/// Letters as they are compared: large and small ones are the same, and so is every kind of i,
/// because a Turkish `I` is another letter than an English one.
fn folded(text: &str) -> String {
    let letters = text.chars().map(|letter| match letter {
        'I' | 'İ' | 'ı' => 'i',
        letter if letter.is_ascii() => letter.to_ascii_lowercase(),
        letter => letter.to_lowercase().next().unwrap_or(letter),
    });
    letters.collect()
}

/// Whether a name stands in a script or a condition on its own.
fn mentions(code: &str, name: &str) -> bool {
    let part = |letter: Option<char>| letter.is_some_and(|c| c.is_alphanumeric() || c == '_');
    code.match_indices(name).any(|(at, _)| {
        let (before, after) = (&code[..at], &code[at + name.len()..]);
        !part(before.chars().next_back()) && !part(after.chars().next())
    })
}

/// Whether a line shows the value of a variable, as in `You have {coin}.`.
fn shows(text: &str, name: &str) -> bool {
    let mut pieces = text.split('{').skip(1);
    pieces.any(|piece| {
        let inside = piece.split_once('}').map(|(inside, _)| inside.trim());
        inside == Some(name)
    })
}

/// Every text in there with the way to it.
pub(crate) fn each_text(value: &Json, way: &mut Vec<Step>, visit: &mut impl FnMut(&[Step], &str)) {
    match value {
        Json::String(text) => visit(way, text),
        Json::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                way.push(Step::Item(at));
                each_text(item, way, visit);
                way.pop();
            }
        }
        Json::Object(map) => {
            for (name, value) in map {
                way.push(key(name));
                each_text(value, way, visit);
                way.pop();
            }
        }
        _ => {}
    }
}

pub(crate) fn name_of(way: &[Step]) -> &str {
    match way.last() {
        Some(Step::Key(name)) => name,
        _ => "",
    }
}

/// What a translation was made of is there a second time.
fn is_old_text(file: &str, way: &[Step]) -> bool {
    file.starts_with("locales/") && name_of(way) == "source"
}

/// Scenes that are kept to begin others with are in the file of the canvas, and not in the story.
pub(crate) fn is_template(file: &str, way: &[Step]) -> bool {
    file == LAYOUT && way.first() == Some(&key("templates"))
}

impl Model {
    pub(crate) fn spot(&self, file: &str, way: &[Step]) -> Spot {
        let read = self.read.get(file);
        let own = read.map(ids).unwrap_or_default();
        let around = own.iter().filter(|(_, own)| way.starts_with(own));
        let inner = around.max_by_key(|(_, own)| own.len());
        let (about, inside) = match inner {
            Some((id, own)) => (id.to_string(), own.len()),
            None => (format!("file:{file}"), 0),
        };
        Spot {
            file: file.to_owned(),
            about,
            at: pointer(&way[inside..]),
            scene: match read {
                Some(ProjectFile::Scene(scene)) => Some(scene.id),
                _ => None,
            },
            line: None,
        }
    }

    /// The lines of all scripts of their own.
    fn script_lines(&self) -> impl Iterator<Item = (Spot, &str)> {
        let scripts = self.texts.iter();
        let is_script = |file: &str| file != MANIFEST && rowl_schema::kind_of_path(file).is_none();
        let scripts = scripts.filter(move |(file, _)| is_script(file));
        let scripts = scripts.filter_map(|(file, bytes)| {
            let text = std::str::from_utf8(bytes).ok()?;
            Some((file, text))
        });
        scripts.flat_map(|(file, text)| {
            text.lines().enumerate().map(move |(at, line)| {
                let mut spot = Spot {
                    file: file.clone(),
                    about: format!("file:{file}"),
                    at: String::new(),
                    scene: None,
                    line: None,
                };
                spot.line = Some(at + 1);
                (spot, line)
            })
        })
    }

    /// Everything that has this text in it, titles and names before others. With `field` only
    /// what is written under this name counts, such as `speaker`.
    pub(crate) fn search(&self, text: &str, field: Option<&str>, count: usize) -> Json {
        let wanted = folded(text.trim());
        if wanted.is_empty() {
            return json!({"total": 0, "found": []});
        }
        let mut found: Vec<(bool, &str, Vec<Step>, String)> = Vec::new();
        for file in self.read.keys() {
            let Some(bytes) = self.texts.get(file) else {
                continue;
            };
            // Most files need no closer look. An escaped letter could be anything.
            let whole = String::from_utf8_lossy(bytes);
            if !whole.contains('\\') && !folded(&whole).contains(&wanted) {
                continue;
            }
            let Ok(json) = serde_json::from_slice::<Json>(bytes) else {
                continue;
            };
            each_text(&json, &mut Vec::new(), &mut |way, text| {
                let name = name_of(way);
                let named = field.is_none_or(|field| field == name);
                let old = is_old_text(file, way) || is_template(file, way);
                if matches!(name, "id" | "format") || old || !named {
                    return;
                }
                if !folded(text).contains(&wanted) {
                    return;
                }
                if text.parse::<Id>().is_err() {
                    let title = matches!(name, "title" | "name");
                    found.push((!title, file, way.to_vec(), text.to_owned()));
                }
            });
        }
        found.sort_by_key(|(plain, ..)| *plain);
        let scripts = self.script_lines();
        let scripts = scripts.filter(|(_, line)| field.is_none() && folded(line).contains(&wanted));
        let scripts: Vec<(Spot, &str)> = scripts.collect();
        let total = found.len() + scripts.len();
        let found = found.into_iter().map(|(_, file, way, text)| {
            let mut spot = self.spot(file, &way).json();
            spot["text"] = text.into();
            spot
        });
        let scripts = scripts.into_iter().map(|(spot, line)| {
            let mut spot = spot.json();
            let line: String = line.trim().chars().take(LONGEST_LINE).collect();
            spot["text"] = line.into();
            spot
        });
        let found: Vec<Json> = found.chain(scripts).take(count).collect();
        json!({"total": total, "found": found})
    }

    /// Every place that uses something: `what` is an id, or `asset:` and a path.
    pub(crate) fn uses(&self, what: &str) -> Result<Vec<Spot>, EditError> {
        if let Some(asset) = what.strip_prefix("asset:") {
            return Ok(self.uses_of_asset(asset));
        }
        let missing = || EditError::NotFound(format!("{what:?}"));
        let id: Id = what.parse().map_err(|_| missing())?;
        let place = self.place(id)?;
        let variable = match self.read.get(&place.file) {
            Some(ProjectFile::Variables(variables)) => {
                let mut all = variables.variables.iter();
                all.find(|variable| variable.id == id)
            }
            _ => None,
        };
        let mut spots = Vec::new();
        for (file, read) in &self.read {
            // The words and the canvas of something belong to it.
            if matches!(read, ProjectFile::Locale(_) | ProjectFile::EditorLayout(_)) {
                continue;
            }
            let links = self.links(read).into_iter().filter(|link| link.to == id);
            spots.extend(links.map(|link| self.spot(file, &link.way)));
        }
        if let Some(variable) = variable.filter(|variable| !variable.name.is_empty()) {
            let name = variable.name.as_str();
            let in_screens = format!("{IN_SCREENS}{name}");
            self.texts_with(name, |file, way, text| {
                let name = match self.read.get(file) {
                    // What nobody calls this there is something of the screen.
                    Some(ProjectFile::Screen(_)) => in_screens.as_str(),
                    _ => name,
                };
                let used = match is_code(name_of(way)) {
                    true => mentions(text, name),
                    false => shows(text, name),
                };
                if used && !is_old_text(file, way) {
                    spots.push(self.spot(file, way));
                }
            });
            let lines = self.script_lines();
            spots.extend(
                lines
                    .filter(|(_, line)| mentions(line, name))
                    .map(|(spot, _)| spot),
            );
        }
        Ok(spots)
    }

    pub(crate) fn uses_of_asset(&self, asset: &str) -> Vec<Spot> {
        let mut spots = self.texts_where(asset, |way, text| match name_of(way) {
            "code" => text.contains(asset),
            _ => text.strip_prefix("asset:") == Some(asset),
        });
        if let Some(font) = name_of_font(asset) {
            self.texts_with("font", |file, way, text| {
                if fonts_in(way, text).contains(&font) {
                    spots.push(self.spot(file, way));
                }
            });
        }
        let lines = self.script_lines();
        spots.extend(
            lines
                .filter(|(_, line)| line.contains(asset))
                .map(|(spot, _)| spot),
        );
        spots
    }

    /// The places of texts for which `fits` holds; all of them have `part` in them.
    fn texts_where(&self, part: &str, fits: impl Fn(&[Step], &str) -> bool) -> Vec<Spot> {
        let mut spots = Vec::new();
        self.texts_with(part, |file, way, text| {
            if fits(way, text) {
                spots.push(self.spot(file, way));
            }
        });
        spots
    }

    /// Goes through the texts of all files that have `part` in them.
    pub(crate) fn texts_with(&self, part: &str, mut visit: impl FnMut(&str, &[Step], &str)) {
        for file in self.read.keys() {
            let Some(bytes) = self.texts.get(file) else {
                continue;
            };
            let whole = String::from_utf8_lossy(bytes);
            if !whole.contains('\\') && !whole.contains(part) {
                continue;
            }
            self.texts_in(file, |way, text| visit(file, way, text));
        }
    }

    /// Goes through the texts of a file that is JSON.
    pub(crate) fn texts_in(&self, file: &str, mut visit: impl FnMut(&[Step], &str)) {
        let json = self.read.get(file).and(self.texts.get(file));
        if let Some(Ok(json)) = json.map(|bytes| serde_json::from_slice::<Json>(bytes)) {
            each_text(&json, &mut Vec::new(), &mut visit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_compared_as_an_author_reads_them() {
        for (text, wanted) in [
            ("IŞIK", "ışık"),
            ("İstanbul", "istanbul"),
            ("ÇÖP", "çöp"),
            ("Title", "TITLE"),
        ] {
            assert_eq!(folded(text), folded(wanted));
        }
        assert_ne!(folded("çöp"), folded("cop"));
    }

    #[test]
    fn a_name_counts_only_when_it_stands_alone() {
        assert!(mentions("coin > 3", "coin"));
        assert!(mentions("coins + (coin)", "coin"));
        assert!(!mentions("coins > 3 and my_coin", "coin"));
        assert!(!mentions("çcoin", "coin"));
        assert!(shows("You have { coin }!", "coin"));
        assert!(!shows("coin} {coins} {coin", "coin"));
    }

    #[test]
    fn a_way_becomes_a_path() {
        let way = [key("a/b"), Step::Item(2), key("c~d")];
        assert_eq!(pointer(&way), "/a~1b/2/c~0d");
        assert_eq!(crate::model::steps(&pointer(&way)).unwrap(), way);
    }
}
