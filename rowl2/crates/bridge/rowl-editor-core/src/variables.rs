//! The variables of a story. Conditions, scripts and texts know them only by their names, so a name
//! changes everywhere at once.

use rowl_schema::{ProjectFile, VarType, Variable, valid_variable_name};
use rowl_util::Id;
use serde_json::{Value as Json, json};

use crate::error::EditError;
use crate::json_edit::Step;
use crate::model::{Place, key};
use crate::work::{Target, Work};

pub(crate) const FILE: &str = "variables.json";
/// What screens call a variable begins with this.
pub(crate) const IN_SCREENS: &str = "var_";

/// Whether a text under this name is a condition or a script.
pub(crate) fn is_code(name: &str) -> bool {
    matches!(name, "when" | "code" | "enabled" | "each")
}

/// What a variable of this type begins with if nobody says something else.
fn nothing(kind: &VarType) -> Json {
    match kind {
        VarType::Bool => json!(false),
        VarType::Int | VarType::Float => json!(0),
        VarType::Text => json!(""),
        VarType::List(_) => json!([]),
        VarType::Map(_) => json!({}),
    }
}

/// `{name}` in a text with the new name; `None` if it is not in there.
fn in_text(text: &str, from: &str, to: &str) -> Option<String> {
    let mut pieces = text.split('{');
    let mut new = pieces.next()?.to_owned();
    let mut found = false;
    for piece in pieces {
        new.push('{');
        match piece.split_once('}') {
            Some((inside, rest)) if inside.trim() == from => {
                found = true;
                new.extend([&inside.replace(from, to), "}", rest]);
            }
            _ => new.push_str(piece),
        }
    }
    found.then_some(new)
}

/// What a `}` closes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Brace {
    Table,
    /// A place in a text between backticks.
    Text,
}

/// How long the long text or comment is that begins here, such as `[[..]]` and `[=[..]=]`.
fn long(code: &str) -> Option<usize> {
    let inside = code.strip_prefix('[')?;
    let level = inside.len() - inside.trim_start_matches('=').len();
    inside[level..].strip_prefix('[')?;
    let end = format!("]{}]", "=".repeat(level));
    Some(code.find(&end).map_or(code.len(), |at| at + end.len()))
}

/// How long the text is that begins with a quotation mark here.
fn quoted(code: &str, mark: char) -> usize {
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
fn interpolated(code: &str) -> (usize, bool) {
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

/// A script with another name for a variable; `None` if it does not use it. Texts, comments,
/// fields such as `cat.name` and keys such as `{name = 1}` are something else, except for
/// `rowl.var_get("name")` and `rowl.var_set("name", ..)`.
fn in_code(code: &str, from: &str, to: &str) -> Option<String> {
    let (mut new, mut found) = (String::with_capacity(code.len()), false);
    let mut braces = Vec::new();
    // What stands before the place where this is, without spaces.
    let (mut last, mut word) = (' ', "");
    let mut at = 0;
    while let Some(letter) = code[at..].chars().next() {
        let rest = &code[at..];
        let mut length = letter.len_utf8();
        let mut own = None;
        if let Some(comment) = rest.strip_prefix("--") {
            let line = || rest.find('\n').unwrap_or(rest.len());
            length = long(comment).map_or_else(line, |length| length + 2);
            new.push_str(&rest[..length]);
            at += length;
            continue;
        }
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        if letter == '"' || letter == '\'' {
            length = quoted(rest, letter);
            let inside = rest[1..length].strip_suffix(letter);
            let asks = last == '(' && matches!(word, "var_get" | "var_set");
            if asks && inside == Some(from) {
                own = Some(format!("{letter}{to}{letter}"));
            }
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
            if &rest[..length] == from && !is_key && !is_field {
                own = Some(to.to_owned());
            }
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
            if !is_word(letter) && letter != '(' {
                word = "";
            }
        }
        found |= own.is_some();
        new.push_str(own.as_deref().unwrap_or(&rest[..length]));
        at += length;
    }
    found.then_some(new)
}

impl Work<'_> {
    fn variable(&self, id: Id) -> Result<(Place, Variable), EditError> {
        let missing = || EditError::NotFound(format!("the variable {id}"));
        let place = self.model.place(id)?.clone();
        let Some(ProjectFile::Variables(all)) = self.model.read.get(&place.file) else {
            return Err(missing());
        };
        let own = all.variables.iter().find(|own| own.id == id);
        Ok((place, own.cloned().ok_or_else(missing)?))
    }

    /// Whether a variable can have this name.
    fn free_for(&self, name: &str, own: Option<Id>) -> Result<(), EditError> {
        if !valid_variable_name(name) {
            return Err(EditError::Invalid(format!(
                "a variable cannot be called {name:?}: only a to z, digits and _ are possible"
            )));
        }
        let taken = self.model.read.values().any(|file| match file {
            ProjectFile::Variables(all) => {
                let mut others = all.variables.iter().filter(|other| Some(other.id) != own);
                others.any(|other| other.name == name)
            }
            _ => false,
        });
        match taken {
            true => Err(EditError::Invalid(format!(
                "there is a variable {name:?} already"
            ))),
            false => Ok(()),
        }
    }

    pub(crate) fn add_variable(
        &mut self,
        id: Id,
        name: &str,
        kind: &str,
        default: Option<Json>,
    ) -> Result<(), EditError> {
        self.free_for(name, None)?;
        let kind: VarType = kind
            .parse()
            .map_err(|error| EditError::Invalid(format!("{kind:?}: {error}")))?;
        let default = default.unwrap_or_else(|| nothing(&kind));
        let mut place = self.find(&Target::File(FILE.to_owned()))?;
        place.way.push(key("variables"));
        let count = match self.json(&place)? {
            Some(Json::Array(all)) => all.len(),
            _ => 0,
        };
        let new = json!({"id": id.to_string(), "name": name, "type": kind.to_string(),
            "default": default});
        self.insert(&place, count, &new)
    }

    /// After a variable got another type: it begins with the same value if that is possible.
    pub(crate) fn fit_default(&mut self, at: &Place) -> Result<(), EditError> {
        let [_, Step::Item(number), Step::Key(name)] = at.way.as_slice() else {
            return Ok(());
        };
        let own = match self.model.read.get(&at.file) {
            Some(ProjectFile::Variables(all)) if name == "type" => all.variables.get(*number),
            _ => None,
        };
        let Some(own) = own.filter(|own| !own.type_name.accepts(&own.default)) else {
            return Ok(());
        };
        let value = match own.type_name.convert(&own.default) {
            Some(value) => serde_json::to_value(value)
                .map_err(|error| EditError::Invalid(error.to_string()))?,
            None => nothing(&own.type_name),
        };
        let mut place = at.clone();
        place.way.pop();
        place.way.push(key("default"));
        self.set(&place, &value)
    }

    /// Gives a variable another name, wherever it is used.
    pub(crate) fn rename_variable(&mut self, id: Id, to: &str) -> Result<(), EditError> {
        let to = to.trim();
        let (mut place, own) = self.variable(id)?;
        self.free_for(to, Some(id))?;
        let from = own.name;
        if from == to {
            return Ok(());
        }
        place.way.push(key("name"));
        self.set(&place, &to.into())?;
        if from.is_empty() {
            return Ok(());
        }
        let mut changes = Vec::new();
        for (file, read) in &self.model.read {
            if matches!(read, ProjectFile::EditorLayout(_)) {
                continue;
            }
            let (from, to) = match read {
                ProjectFile::Screen(_) => {
                    (format!("{IN_SCREENS}{from}"), format!("{IN_SCREENS}{to}"))
                }
                _ => (from.clone(), to.to_owned()),
            };
            self.model.texts_in(file, |way, text| {
                let code = matches!(way.last(), Some(Step::Key(name)) if is_code(name));
                let new = match code {
                    true => in_code(text, &from, &to),
                    false => in_text(text, &from, &to),
                };
                if let Some(new) = new {
                    let (file, way) = (file.clone(), way.to_vec());
                    changes.push((Place { file, way }, new));
                }
            });
        }
        for (place, new) in changes {
            self.set(&place, &new.into())?;
        }
        self.change_scripts(|code| in_code(code, &from, to).unwrap_or_else(|| code.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_changes_where_it_means_the_variable() {
        let new = |code| in_code(code, "gold", "coins");
        for (code, expected) in [
            ("gold >= 2 and goldfish", "coins >= 2 and goldfish"),
            ("gold = gold + 1", "coins = coins + 1"),
            (
                "a = {gold = gold, x = gold}",
                "a = {gold = coins, x = coins}",
            ),
            ("a = {gold == 1}", "a = {coins == 1}"),
            ("say(\"gold\"..gold)", "say(\"gold\"..coins)"),
            ("gold -- all gold\ngold", "coins -- all gold\ncoins"),
            ("--[[ gold\n]] gold", "--[[ gold\n]] coins"),
            ("--[=[ ]] gold ]=] gold", "--[=[ ]] gold ]=] coins"),
            ("[[gold]] .. gold", "[[gold]] .. coins"),
            ("f('it\\'s gold', gold)", "f('it\\'s gold', coins)"),
            (
                "`gold {gold} {f({gold = 1})}` gold",
                "`gold {coins} {f({gold = 1})}` coins",
            ),
            ("rowl.var_get(\"gold\")", "rowl.var_get(\"coins\")"),
            (
                "rowl.var_set('gold', 'gold')",
                "rowl.var_set('coins', 'gold')",
            ),
            (
                "rowl.var_get('x') == ('gold') and gold",
                "rowl.var_get('x') == ('gold') and coins",
            ),
            ("'x' .. -- not\ngold", "'x' .. -- not\ncoins"),
            ("all[gold]", "all[coins]"),
            ("[=[gold ]] ]=] .. gold", "[=[gold ]] ]=] .. coins"),
            ("x = 'a\ngold = 1", "x = 'a\ncoins = 1"),
            ("`\\`gold` .. gold", "`\\`gold` .. coins"),
            ("`\\{gold}` .. gold", "`\\{gold}` .. coins"),
            ("{`{gold}`, gold = 1}", "{`{coins}`, gold = 1}"),
            ("{gold} gold", "{coins} coins"),
            ("ışık(gold)", "ışık(coins)"),
        ] {
            assert_eq!(new(code).as_deref(), Some(expected), "{code}");
        }
        for code in [
            "cat.gold",
            "cat:gold()",
            "cat . gold",
            "'gold'",
            "goldfish",
            "2gold",
            "-- gold",
            "",
            "'gold",
            "`gold",
            "[[gold",
            "--[[gold",
            "{gold = 1}",
            "{1, gold = 2}",
        ] {
            assert_eq!(new(code), None, "{code}");
        }
    }

    #[test]
    fn a_text_shows_the_same_value() {
        let new = |text| in_text(text, "gold", "coins");
        assert_eq!(new("{gold} {{ gold }").unwrap(), "{coins} {{ coins }");
        for text in ["gold", "{goldfish}", "{gold", "", "{a}gold}"] {
            assert_eq!(new(text), None, "{text}");
        }
    }
}
