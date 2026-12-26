//! Scripts as they are written: their words and texts, and what is not right with them before they
//! run.
use std::collections::BTreeSet;

use rowl_schema::ProjectFile;
use rowl_script::{Mistake, check, check_condition};
use rowl_story::{Condition, INSTALLED_MODS};
use rowl_util::{Id, Severity};
use serde_json::{Value as Json, json};

use crate::assets::kind_of_name;
use crate::check::{problem, severity};
use crate::error::EditError;
use crate::find::{Spot, name_of};
use crate::json_edit::Step;
use crate::model::Model;
use crate::translate;

/// What a `}` closes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Brace {
    Table,
    /// A place in a text between backticks.
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Comment,
    /// Between quotation marks, with them.
    Text,
    /// `is_own` if it is neither a field, as in `cat.name`, nor a key, as in `{name = 1}`.
    Word {
        is_own: bool,
    },
    /// Signs, spaces, and texts that are written in another way.
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece<'a> {
    pub kind: Kind,
    pub text: &'a str,
    /// For what is in brackets: the word before them. For a field: what it belongs to. Empty for
    /// what belongs to anything else than `rowl`.
    pub of: &'a str,
}

impl<'a> Piece<'a> {
    /// The variable that is meant in `rowl.var_get("name")`.
    pub(crate) fn asks_variable(&self) -> Option<&'a str> {
        let mark = self.text.chars().next()?;
        let asks =
            self.kind == Kind::Text && matches!(self.of, "var_get" | "var_set" | "var_change");
        self.text[1..].strip_suffix(mark).filter(|_| asks)
    }
}

/// How long the long text or comment is that begins here, such as `[[..]]` and `[=[..]=]`.
pub(crate) fn long(code: &str) -> Option<usize> {
    let inside = code.strip_prefix('[')?;
    let level = inside.len() - inside.trim_start_matches('=').len();
    inside[level..].strip_prefix('[')?;
    let end = format!("]{}]", "=".repeat(level));
    Some(code.find(&end).map_or(code.len(), |at| at + end.len()))
}

/// How long the text is that begins with a quotation mark here.
pub(crate) fn quoted(code: &str, mark: char) -> usize {
    let mut escaped = false;
    for (at, letter) in code.char_indices().skip(1) {
        match letter {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\n' => return at,
            letter if letter == mark => return at + 1,
            _ => {}
        }
    }
    code.len()
}

/// How far a text between backticks goes from here: behind its end, or behind the brace of the
/// next place in it.
pub(crate) fn interpolated(code: &str) -> (usize, bool) {
    let mut escaped = false;
    for (at, letter) in code.char_indices() {
        match letter {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '`' => return (at + 1, false),
            '{' => return (at + 1, true),
            _ => {}
        }
    }
    (code.len(), false)
}

/// Goes through all of a script; the pieces together are the script again.
pub(crate) fn each_piece<'a>(code: &'a str, mut visit: impl FnMut(Piece<'a>)) {
    let mut braces = Vec::new();
    // What stands before the place where this is, without spaces.
    let (mut last, mut word, mut is_ours) = (' ', "", false);
    let mut at = 0;
    while let Some(letter) = code[at..].chars().next() {
        let rest = &code[at..];
        let mut length = letter.len_utf8();
        let (mut kind, mut of) = (Kind::Other, "");
        if let Some(comment) = rest.strip_prefix("--") {
            let line = || rest.find('\n').unwrap_or(rest.len());
            length = long(comment).map_or_else(line, |length| length + 2);
            let text = &rest[..length];
            kind = Kind::Comment;
            visit(Piece { kind, text, of });
            at += length;
            continue;
        }
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        if letter == '"' || letter == '\'' {
            length = quoted(rest, letter);
            kind = Kind::Text;
            of = if last == '(' && is_ours { word } else { "" };
        } else if letter == '`' || (letter == '}' && braces.last() == Some(&Brace::Text)) {
            if letter == '}' {
                braces.pop();
            }
            let (more, opens) = interpolated(&rest[1..]);
            length = more + 1;
            if opens {
                braces.push(Brace::Text);
            }
        } else if let Some(text) = long(rest) {
            length = text;
        } else if is_word(letter) {
            length = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
            let after = rest[length..].trim_start();
            let in_table = braces.last() == Some(&Brace::Table);
            let is_key = in_table
                && matches!(last, '{' | ',' | ';')
                && after.starts_with('=')
                && !after.starts_with("==");
            let is_field = matches!(last, ':' | '.');
            kind = Kind::Word {
                is_own: !is_key && !is_field,
            };
            of = if is_field && is_ours { word } else { "" };
            // A name may stand alone, but what belongs to something else than `rowl` is not ours.
            is_ours = !is_field || (is_ours && word == "rowl");
            word = &rest[..length];
        } else if rest.starts_with("..") {
            // This puts two texts together.
            length = 2;
        } else if letter == '{' {
            braces.push(Brace::Table);
        } else if letter == '}' {
            braces.pop();
        }
        if !letter.is_whitespace() {
            last = match rest.starts_with("..") {
                true => ' ',
                false => rest[..length].chars().next_back().unwrap_or(' '),
            };
            // Only what is asked for in its own brackets belongs to a name.
            if !is_word(letter) && !matches!(letter, '(' | '.' | ':') {
                word = "";
            }
        }
        let text = &rest[..length];
        visit(Piece { kind, text, of });
        at += length;
    }
}

/// What is not right with a script, and in which line.
struct Wrong {
    line: usize,
    code: &'static str,
    message: String,
    /// The name that is meant, if there is one.
    what: String,
    severity: Severity,
}

/// What can be said about a script without running it.
fn wrong_in(code: &str, variables: &BTreeSet<&str>) -> Vec<Wrong> {
    let mut wrong = Vec::new();
    if let Some(Mistake { line, what }) = check(code) {
        wrong.push(Wrong {
            line,
            code: "editor.script_syntax",
            message: what.clone(),
            what,
            severity: Severity::Recoverable,
        });
    }
    let mut line = 1;
    each_piece(code, |piece| {
        let mut tell = |code, message, what: &str| {
            wrong.push(Wrong {
                line,
                code,
                message,
                what: what.to_owned(),
                severity: Severity::Recoverable,
            });
        };
        let variable = piece.asks_variable();
        // Nobody can write this one.
        let given = |name: &str| name == INSTALLED_MODS && piece.of == "var_get";
        if let Some(name) = variable.filter(|name| !variables.contains(name) && !given(name)) {
            let message = format!("no variable is named {name}");
            tell("editor.unknown_variable", message, name);
        }
        if piece.of == "rowl" && matches!(piece.kind, Kind::Word { .. }) {
            let name = piece.text;
            if !rowl_script::ROWL.iter().any(|(own, _)| *own == name) {
                let message = format!("there is no rowl.{name}");
                tell("editor.unknown_function", message, &format!("rowl.{name}"));
            }
        }
        line += piece.text.matches('\n').count();
    });
    wrong
}

/// What only the script engine understands of a condition.
fn wrong_condition(source: &str) -> Option<Mistake> {
    let kind = Condition::parse(source).err()?.kind;
    let ours = kind == rowl_story::ConditionErrorKind::Unsupported;
    ours.then(|| check_condition(source)).flatten()
}

impl Model {
    /// The scripts of their own with their paths below `assets/`.
    fn script_files(&self) -> impl Iterator<Item = (&str, &str)> {
        self.texts.iter().filter_map(|(file, bytes)| {
            let path = file.strip_prefix("assets/")?;
            let text = std::str::from_utf8(bytes).ok()?;
            (kind_of_name(path) == "script").then_some((path, text))
        })
    }

    /// Everything that a mistake of a script can be told of before it runs.
    pub(crate) fn wrong_scripts(&self, problems: &mut Vec<Json>) {
        let variables = self.variables();
        let mut tell = |spot: &Spot, wrong: Wrong| {
            let mut spot = spot.clone();
            spot.line = Some(wrong.line);
            let what = Some(wrong.what.as_str());
            problems.push(problem(
                &spot,
                wrong.code,
                what,
                &wrong.message,
                wrong.severity,
            ));
        };
        for (path, text) in self.script_files() {
            let spot = self.spot(&format!("assets/{path}"), &[]);
            wrong_in(text, &variables)
                .into_iter()
                .for_each(|wrong| tell(&spot, wrong));
        }
        for (file, read) in &self.read {
            if !matches!(read, ProjectFile::Scene(_)) {
                continue;
            }
            self.texts_in(file, |way, text| match name_of(way) {
                "code" => {
                    let spot = self.spot(file, way);
                    wrong_in(text, &variables)
                        .into_iter()
                        .for_each(|wrong| tell(&spot, wrong));
                }
                "when" => {
                    if let Some(Mistake { line, what }) = wrong_condition(text) {
                        let (code, severity) = ("editor.condition_syntax", Severity::Recoverable);
                        let message = what.clone();
                        let wrong = Wrong {
                            line,
                            code,
                            message,
                            what,
                            severity,
                        };
                        tell(&self.spot(file, way), wrong);
                    }
                }
                _ => {}
            });
        }
    }

    /// What is not right with a script that somebody is still writing.
    pub(crate) fn check_script(&self, text: &str) -> Json {
        let wrong = wrong_in(text, &self.variables()).into_iter().map(|wrong| {
            json!({"line": wrong.line, "code": wrong.code, "message": wrong.message,
                "what": wrong.what, "severity": severity(wrong.severity)})
        });
        Json::Array(wrong.collect())
    }

    /// All scripts of the game: the files, then those that are written in a scene.
    pub(crate) fn scripts(&self) -> Json {
        let project = self.read.values().find_map(|file| match file {
            ProjectFile::Project(info) => info.script.as_deref(),
            _ => None,
        });
        let everywhere = project.map(|name| name.strip_prefix("asset:").unwrap_or(name));
        let files = self.script_files().map(|(path, _)| {
            let name = path.rsplit('/').next().unwrap_or(path);
            json!({"asset": format!("asset:{path}"), "id": null, "name": name,
                "scene": null, "place": "", "is_everywhere": everywhere == Some(path),
                "uses": self.uses_of_asset(path).len()})
        });
        let mut all: Vec<Json> = files.collect();
        for read in self.read.values() {
            let ProjectFile::Scene(scene) = read else {
                continue;
            };
            for object in &scene.objects {
                for part in &object.components {
                    let code = translate::text(&part.data, "code");
                    let is_script = part.type_name.as_str() == "rowl.script";
                    // One that is still empty is there to be written.
                    let has_file = !translate::text(&part.data, "file").is_empty();
                    if is_script && (!has_file || !code.trim().is_empty()) {
                        all.push(json!({"asset": null, "id": part.id.to_string(),
                            "name": object.name, "scene": scene.id.to_string(),
                            "place": scene.title, "is_everywhere": false, "uses": 1}));
                    }
                }
            }
        }
        Json::Array(all)
    }

    /// The text of a script: `asset:` and its path, or the id of the component that has it.
    pub(crate) fn script_text(&self, about: &str) -> Result<String, EditError> {
        let missing = || EditError::NotFound(format!("the script {about}"));
        if let Some(path) = about.strip_prefix("asset:") {
            let mut files = self.script_files();
            let found = files.find(|(own, _)| *own == path).ok_or_else(missing)?;
            return Ok(found.1.to_owned());
        }
        let id: Id = about.parse().map_err(|_| missing())?;
        let place = self.place(id)?;
        let mut text = None;
        self.texts_in(&place.file, |way, own| {
            let inside = way.strip_prefix(&place.way[..]);
            if inside.is_some_and(|inside| matches!(inside, [Step::Key(data), Step::Key(code)] if data == "data" && code == "code"))
            {
                text = Some(own.to_owned());
            }
        });
        Ok(text.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_the_same_as_its_pieces() {
        let code = "-- a\nlocal x = {y = `a {b.c} d`, [[z]]} .. rowl.play('é', 1) --[[ end";
        let mut again = String::new();
        let mut words = Vec::new();
        each_piece(code, |piece| {
            again += piece.text;
            if let Kind::Word { is_own } = piece.kind {
                words.push((piece.text, is_own, piece.of));
            }
        });
        assert_eq!(again, code);
        let expected = [
            ("local", true, ""),
            ("x", true, ""),
            ("y", false, ""),
            ("b", true, ""),
            ("c", false, "b"),
            ("rowl", true, ""),
            ("play", false, "rowl"),
            ("1", true, ""),
        ];
        assert_eq!(words, expected);
    }

    #[test]
    fn mistakes_are_told_with_their_lines() {
        let known = BTreeSet::from(["gold"]);
        let told = |code| -> Vec<(usize, &'static str, String)> {
            let wrong = wrong_in(code, &known).into_iter();
            wrong
                .map(|wrong| (wrong.line, wrong.code, wrong.what))
                .collect()
        };
        assert_eq!(told("rowl.var_set('gold', rowl.var_get(\"gold\") + 1)"), []);
        assert_eq!(told("-- rowl.var_get('x')\nlocal t = {rowl = {x = 1}}"), []);
        // The game writes this one.
        assert_eq!(told("rowl.var_get('installed_mods')"), []);
        assert_eq!(told("rowl.var_set('installed_mods', {})").len(), 1);
        assert_eq!(
            told("--[[\n]]\nrowl.var_get('gol')\nrowl.pley('a')"),
            [
                (3, "editor.unknown_variable", "gol".to_owned()),
                (4, "editor.unknown_function", "rowl.pley".to_owned())
            ]
        );
        // What belongs to somebody else has its own names.
        assert_eq!(
            told("local x\nx.rowl.foo()\nx.var_get('a')\nf(x).var_set('b')"),
            []
        );
        assert_eq!(
            told("var_get('a')").len(),
            1,
            "it may have been given a short name"
        );
        let syntax = told("\nlocal =");
        assert_eq!(
            (syntax.len(), syntax[0].0, syntax[0].1),
            (1, 2, "editor.script_syntax")
        );
        assert!(
            wrong_condition("gold >").is_none(),
            "the story tells this one"
        );
        assert!(wrong_condition("math.max(gold, 1) > 0").is_none());
        assert!(wrong_condition("math.max(gold, > 0").is_some());
    }
}
