//! Scripts and conditions as blocks. The text is the only thing that is kept: blocks are read from
//! it and written back into it. What no block can say stays as it is, as a block of code.
use std::collections::BTreeMap;
use std::ops::Range;

use rowl_schema::{ProjectFile, Value, VarOp, VarType, Variable};
use rowl_script::{Mistake, check, check_condition, compiled};
use rowl_story::Condition;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::code::{interpolated, long, quoted};
use crate::error::EditError;
use crate::model::Model;

/// How deep the JSON of the blocks may get; what is deeper becomes code. C# reads up to 64.
const DEEPEST: usize = 52;

/// One step of a script.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Block {
    /// Whether an empty line comes before it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    gap: bool,
    #[serde(flatten)]
    act: Act,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Act {
    /// A function; the engine calls those that it knows by itself.
    On {
        name: String,
        #[serde(default)]
        params: Vec<String>,
        #[serde(rename = "do")]
        body: Vec<Block>,
    },
    /// The first case whose condition holds, or what comes `otherwise`.
    If {
        cases: Vec<Case>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        otherwise: Option<Vec<Block>>,
    },
    /// So many times; `name` is which time it is.
    Repeat {
        name: String,
        count: Expr,
        #[serde(rename = "do")]
        body: Vec<Block>,
    },
    /// For everything in a list or a map.
    Each {
        index: String,
        name: String,
        #[serde(rename = "in")]
        all: Expr,
        #[serde(rename = "do")]
        body: Vec<Block>,
    },
    /// A value with a name that only this part of the script knows.
    Local { name: String, value: Expr },
    /// Gives such a value another one.
    Set { name: String, value: Expr },
    /// `rowl.play("door.ogg")`
    Call { name: String, of: Vec<Expr> },
    /// Nothing more of this function.
    Leave,
    /// For whoever reads it.
    Note { text: String },
    /// Anything else, as it is written.
    Code { text: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Case {
    when: Expr,
    #[serde(rename = "do")]
    body: Vec<Block>,
}

/// A value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Expr {
    Nothing,
    Truth {
        value: bool,
    },
    /// As it is written, so that `1.50` stays that.
    Number {
        value: String,
    },
    Text {
        value: String,
    },
    /// A variable of the story.
    Variable {
        name: String,
    },
    /// A name in the script itself, such as `line`.
    Local {
        name: String,
    },
    All {
        of: Vec<Expr>,
    },
    Any {
        of: Vec<Expr>,
    },
    Not {
        of: Box<Expr>,
    },
    Negative {
        of: Box<Expr>,
    },
    Count {
        of: Box<Expr>,
    },
    /// Two values with a sign between them.
    Op {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `of.name`
    Field {
        name: String,
        of: Box<Expr>,
    },
    Call {
        name: String,
        of: Vec<Expr>,
    },
    List {
        of: Vec<Expr>,
    },
    Table {
        fields: Vec<Entry>,
    },
    Code {
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Entry {
    name: String,
    value: Expr,
}

/// How tightly signs bind on the left and on the right, as in Luau and in `rowl_story::Condition`.
const SIGNS: [(&str, u8, u8); 14] = [
    ("or", 1, 2),
    ("and", 3, 4),
    ("==", 5, 6),
    ("~=", 5, 6),
    ("<", 5, 6),
    ("<=", 5, 6),
    (">", 5, 6),
    (">=", 5, 6),
    ("..", 8, 7),
    ("+", 9, 10),
    ("-", 9, 10),
    ("*", 11, 12),
    ("/", 11, 12),
    ("%", 11, 12),
];
/// `not`, `-` and `#`.
const UNARY: u8 = 13;
/// What can stand before `.name` and `(..)`.
const WHOLE: u8 = 14;

const KEYWORDS: [&str; 21] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local",
    "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];
/// What ends the blocks inside another one.
const CLOSERS: [&str; 4] = ["end", "else", "elseif", "until"];

fn sign(text: &str) -> Option<(&'static str, u8, u8)> {
    SIGNS.into_iter().find(|(own, ..)| *own == text)
}

fn is_name(text: &str) -> bool {
    let letters = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let first = text.chars().next();
    first.is_some_and(|c| letters(c) && !c.is_ascii_digit())
        && text.chars().all(letters)
        && !KEYWORDS.contains(&text)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Names, keywords and signs.
    Word,
    Number,
    /// Between quotation marks.
    Text,
    /// Between `[[` and `]]` or backticks.
    Long,
    Comment,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    at: Range<usize>,
    /// How many lines end between the one before and this.
    lines: usize,
}

fn number_len(text: &str) -> usize {
    let mut len = 0;
    let bytes = text.as_bytes();
    while let Some(byte) = bytes.get(len) {
        let hex = text.starts_with("0x") || text.starts_with("0X");
        let after_e = len > 0 && !hex && bytes[len - 1].eq_ignore_ascii_case(&b'e');
        let own = byte.is_ascii_alphanumeric()
            || matches!(byte, b'.' | b'_')
            || (after_e && matches!(byte, b'+' | b'-'));
        if !own {
            break;
        }
        len += 1;
    }
    len
}

/// How long the comment is that begins here.
fn comment_len(code: &str) -> usize {
    let line = code.find('\n').unwrap_or(code.len());
    long(&code[2..]).map_or(line, |len| len + 2)
}

/// How long the text between backticks is that begins here, with whatever is in it.
fn backticks(code: &str) -> usize {
    let mut at = 1;
    loop {
        let (more, opens) = interpolated(&code[at..]);
        at += more;
        if !opens {
            return at;
        }
        let mut braces = 1;
        while braces > 0 {
            let rest = &code[at..];
            let Some(letter) = rest.chars().next() else {
                return at;
            };
            match letter {
                '{' => braces += 1,
                '}' => braces -= 1,
                _ => {}
            }
            at += match letter {
                '-' if rest.starts_with("--") => comment_len(rest),
                '"' | '\'' => quoted(rest, letter),
                '`' => backticks(rest),
                _ => long(rest).unwrap_or(letter.len_utf8()),
            };
        }
    }
}

fn tokens(code: &str) -> Vec<Token> {
    const LONGER: [&str; 17] = [
        "...", "..=", "//=", "..", "==", "~=", "<=", ">=", "//", "::", "->", "+=", "-=", "*=",
        "/=", "%=", "^=",
    ];
    let mut all = Vec::new();
    let (mut at, mut lines) = (0, 0);
    while let Some(letter) = code[at..].chars().next() {
        let rest = &code[at..];
        if letter.is_whitespace() {
            lines += usize::from(letter == '\n');
            at += letter.len_utf8();
            continue;
        }
        let next_is_digit = rest[letter.len_utf8()..].starts_with(|c: char| c.is_ascii_digit());
        let (kind, len) = if rest.starts_with("--") {
            (Kind::Comment, comment_len(rest))
        } else if letter == '"' || letter == '\'' {
            (Kind::Text, quoted(rest, letter))
        } else if letter == '`' {
            (Kind::Long, backticks(rest))
        } else if let Some(len) = long(rest) {
            (Kind::Long, len)
        } else if letter.is_ascii_digit() || (letter == '.' && next_is_digit) {
            (Kind::Number, number_len(rest))
        } else if letter.is_alphanumeric() || matches!(letter, '_' | '@') {
            // `@native` is one word.
            let after =
                rest[letter.len_utf8()..].find(|c: char| !(c.is_alphanumeric() || c == '_'));
            let len = after.map_or(rest.len(), |len| len + letter.len_utf8());
            (Kind::Word, len)
        } else {
            let known = LONGER.iter().find(|sign| rest.starts_with(**sign));
            (
                Kind::Word,
                known.map_or(letter.len_utf8(), |sign| sign.len()),
            )
        };
        let at_end = at + len;
        all.push(Token {
            kind,
            at: at..at_end,
            lines,
        });
        (at, lines) = (at_end, 0);
    }
    all
}

/// What a text between quotation marks says; `None` for what is written in a rare way.
fn unquote(text: &str) -> Option<String> {
    let mut inside = text.get(1..text.len() - 1)?.chars();
    let mut plain = String::new();
    while let Some(letter) = inside.next() {
        if letter != '\\' {
            plain.push(letter);
            continue;
        }
        plain.push(match inside.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            own @ ('\\' | '"' | '\'') => own,
            'u' => {
                let rest = inside.as_str().strip_prefix('{')?;
                let (code, rest) = rest.split_once('}')?;
                inside = rest.chars();
                char::from_u32(u32::from_str_radix(code, 16).ok()?)?
            }
            _ => return None,
        });
    }
    Some(plain)
}

fn quote(text: &str) -> String {
    // The story itself reads conditions only without `\`.
    let mark = match text.contains('"') && !text.contains('\'') {
        true => '\'',
        false => '"',
    };
    let mut own = String::from(mark);
    for letter in text.chars() {
        match letter {
            '\\' => own += "\\\\",
            '\n' => own += "\\n",
            '\r' => own += "\\r",
            '\t' => own += "\\t",
            letter if letter == mark => own.extend(['\\', mark]),
            letter if letter.is_control() => own += &format!("\\u{{{:x}}}", u32::from(letter)),
            letter => own.push(letter),
        }
    }
    own.push(mark);
    own
}

/// Whether two scripts do the same and have the same comments. `before` makes a script of a
/// condition.
fn is_same(one: &str, other: &str, before: &str) -> bool {
    // On a single line, so that it does not matter where lines end.
    let run = |code: &str| {
        let all = tokens(code).into_iter();
        let all = all.filter(|token| token.kind != Kind::Comment);
        let all: Vec<_> = all.map(|token| &code[token.at]).collect();
        compiled(&(before.to_owned() + &all.join(" ")))
    };
    essence(one) == essence(other) && run(one).is_some_and(|one| run(other) == Some(one))
}

/// All words of a text without how they look.
fn essence(code: &str) -> Vec<String> {
    let all = tokens(code).into_iter();
    let texts = all.filter_map(|token| {
        let text = &code[token.at];
        match token.kind {
            Kind::Word if matches!(text, "(" | ")" | "," | ";") => None,
            Kind::Text => Some(unquote(text).map_or_else(|| text.to_owned(), |text| quote(&text))),
            Kind::Comment => Some(match text.strip_prefix("--") {
                Some(note) if !note.starts_with('[') => format!("-- {}", note.trim()),
                _ => text.trim_end().to_owned(),
            }),
            _ => Some(text.to_owned()),
        }
    });
    texts.collect()
}

/// The lines of a text moved so that its first one is not indented.
fn dedent(code: &str, at: Range<usize>) -> String {
    let line = code[..at.start].rfind('\n').map_or(0, |at| at + 1);
    let before = &code[line..at.start];
    let indent = &before[..before.len() - before.trim_start().len()];
    let text = &code[at];
    // Moving the lines of a long text would change it.
    if is_stiff(text) || indent.is_empty() {
        return text.to_owned();
    }
    let lines = text.split('\n');
    let lines = lines.map(|line| {
        let same = line.bytes().zip(indent.bytes());
        &line[same.take_while(|(own, other)| own == other).count()..]
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Whether something in a text goes over more than one line.
fn is_stiff(text: &str) -> bool {
    tokens(text)
        .iter()
        .any(|token| text[token.at.clone()].contains('\n'))
}

/// What was written for what a condition of an `if` or another block would be written as.
type Was = BTreeMap<(bool, String), String>;

struct Reader<'a> {
    code: &'a str,
    tokens: Vec<Token>,
    next: usize,
    /// Conditions know variables by their bare names.
    is_condition: bool,
    was: Was,
    /// Where each block begins, and each further case of an `if`, in the order of the text.
    rows: Vec<usize>,
}

impl<'a> Reader<'a> {
    fn new(code: &'a str, is_condition: bool) -> Self {
        Self {
            code,
            tokens: tokens(code),
            next: 0,
            is_condition,
            was: BTreeMap::new(),
            rows: Vec::new(),
        }
    }

    fn text(&self, at: usize) -> &'a str {
        let token = self.tokens.get(at);
        token.map_or("", |token| &self.code[token.at.clone()])
    }

    fn kind(&self) -> Option<Kind> {
        self.tokens.get(self.next).map(|token| token.kind)
    }

    /// The name, keyword or sign that is next, or nothing.
    fn word(&self) -> &'a str {
        match self.kind() {
            Some(Kind::Word) => self.text(self.next),
            _ => "",
        }
    }

    fn take(&mut self, word: &str) -> Option<()> {
        (self.word() == word).then(|| self.next += 1)
    }

    fn name(&mut self) -> Option<String> {
        let name = Some(self.word()).filter(|word| is_name(word))?;
        self.next += 1;
        Some(name.to_owned())
    }

    /// From the first of these tokens to the end of the last.
    fn span(&self, from: usize, to: usize) -> Range<usize> {
        self.tokens[from].at.start..self.tokens[to - 1].at.end
    }

    /// Reads a value whose signs bind at least as tightly as `least`.
    fn value(&mut self, least: u8, depth: usize) -> Option<Expr> {
        if depth > DEEPEST {
            return None;
        }
        let unary = match self.word() {
            own @ ("not" | "-" | "#") => own,
            _ => "",
        };
        let mut left = if unary.is_empty() {
            self.operand(depth)?
        } else {
            self.next += 1;
            let of = self.value(UNARY, depth + 1)?;
            match (unary, of) {
                ("-", Expr::Number { value }) if !value.starts_with('-') => Expr::Number {
                    value: format!("-{value}"),
                },
                ("not", of) => Expr::Not { of: of.into() },
                ("-", of) => Expr::Negative { of: of.into() },
                (_, of) => Expr::Count { of: of.into() },
            }
        };
        // Every sign puts what was there one deeper.
        let mut inside = depth;
        while let Some((op, _, right)) = sign(self.word()).filter(|(_, left, _)| *left >= least) {
            self.next += 1;
            inside += 1;
            let right = self.value(right, inside + 1)?;
            left = match (op, left) {
                ("and", Expr::All { mut of }) => {
                    of.push(right);
                    Expr::All { of }
                }
                ("or", Expr::Any { mut of }) => {
                    of.push(right);
                    Expr::Any { of }
                }
                ("and", left) => Expr::All {
                    of: vec![left, right],
                },
                ("or", left) => Expr::Any {
                    of: vec![left, right],
                },
                (_, left) => Expr::Op {
                    op: op.to_owned(),
                    left: left.into(),
                    right: right.into(),
                },
            };
        }
        Some(left)
    }

    /// Values up to `end`, with commas between them.
    fn values(&mut self, end: &str, depth: usize) -> Option<Vec<Expr>> {
        let mut all = Vec::new();
        while self.take(end).is_none() {
            if !all.is_empty() {
                self.take(",")?;
            }
            all.push(self.value(0, depth + 2)?);
        }
        Some(all)
    }

    fn operand(&mut self, depth: usize) -> Option<Expr> {
        let text = self.text(self.next);
        let simple = match self.kind()? {
            Kind::Number => Some(Expr::Number {
                value: text.to_owned(),
            }),
            Kind::Text => Some(Expr::Text {
                value: unquote(text)?,
            }),
            Kind::Long | Kind::Comment => return None,
            Kind::Word => match text {
                "nil" => Some(Expr::Nothing),
                "true" | "false" => Some(Expr::Truth {
                    value: text == "true",
                }),
                _ => None,
            },
        };
        if let Some(simple) = simple {
            self.next += 1;
            return self.ends_operand().then_some(simple);
        }
        if self.take("{").is_some() {
            let table = self.table(depth)?;
            return self.ends_operand().then_some(table);
        }
        let mut operand = if self.take("(").is_some() {
            let inside = self.value(0, depth + 1)?;
            self.take(")")?;
            // The brackets leave only the first of its answers; `has` has only one.
            if matches!(&inside, Expr::Call { name, .. } if name != "has") {
                return None;
            }
            inside
        } else {
            let name = self.name()?;
            let mut path = name.clone();
            let from = self.next;
            while self.word() == "." {
                self.next += 1;
                path = path + "." + &self.name()?;
            }
            if self.take("(").is_some() {
                let mut of = self.values(")", depth)?;
                match of.as_mut_slice() {
                    [Expr::Text { value }] if path == "rowl.var_get" && is_name(value) => {
                        let name = std::mem::take(value);
                        Expr::Variable { name }
                    }
                    _ => Expr::Call { name: path, of },
                }
            } else {
                self.next = from;
                match self.is_condition {
                    true => Expr::Variable { name },
                    false => Expr::Local { name },
                }
            }
        };
        let mut inside = depth;
        while self.take(".").is_some() {
            inside += 1;
            if inside > DEEPEST {
                return None;
            }
            let of = Box::new(operand);
            let name = self.name()?;
            operand = Expr::Field { name, of };
        }
        self.ends_operand().then_some(operand)
    }

    /// Whether nothing follows that belongs to the value before.
    fn ends_operand(&self) -> bool {
        !matches!(self.kind(), Some(Kind::Text | Kind::Long))
            && !matches!(self.word(), "(" | "{" | "[" | "." | ":" | "::" | "^" | "//")
    }

    /// The rest of a table: either a list, or values with names.
    fn table(&mut self, depth: usize) -> Option<Expr> {
        let named = is_name(self.word()) && self.text(self.next + 1) == "=";
        let (mut of, mut fields) = (Vec::new(), Vec::new());
        while self.take("}").is_none() {
            if named {
                let name = self.name()?;
                self.take("=")?;
                let value = self.value(0, depth + 3)?;
                fields.push(Entry { name, value });
            } else {
                if self.text(self.next + 1) == "=" {
                    return None;
                }
                of.push(self.value(0, depth + 2)?);
            }
            if self.word() != "}" {
                self.take(",").or_else(|| self.take(";"))?;
            }
        }
        Some(match named {
            true => Expr::Table { fields },
            false => Expr::List { of },
        })
    }

    /// A value up to `end`, whatever it is.
    fn value_until(&mut self, end: &str, depth: usize) -> Option<Expr> {
        let from = self.next;
        let value = self.value(0, depth).filter(|_| self.word() == end);
        if value.is_none() {
            self.next = from;
            self.skip(|reader| reader.word() == end);
        }
        let to = self.next;
        self.take(end)?;
        let inside = self.tokens.get(from..to).filter(|all| !all.is_empty())?;
        // There is no place for them in front of the blocks.
        if inside.iter().any(|token| token.kind == Kind::Comment) {
            return None;
        }
        let text = dedent(self.code, self.span(from, to));
        let value = value.unwrap_or(Expr::Code { text: text.clone() });
        let written = write_value(&value, self.is_condition, 0).ok();
        self.remember(true, written, text);
        Some(value)
    }

    fn remember(&mut self, in_if: bool, written: Option<String>, was: String) {
        if let Some(written) = written.filter(|written| *written != was) {
            self.was.entry((in_if, written)).or_insert(was);
        }
    }

    /// Goes on until `ends` says so outside of all brackets and blocks, or nothing is left.
    fn skip(&mut self, mut ends: impl FnMut(&Self) -> bool) {
        #[derive(PartialEq)]
        enum Open {
            Bracket,
            /// Closed by `end` or `until`.
            Block,
            /// `if a then b else c` as a value has no end.
            Value,
        }
        let mut open: Vec<Open> = Vec::new();
        let from = self.next;
        // After the `else` of a value comes another value.
        let (mut value_next, mut before) = (false, "");
        while self.next < self.tokens.len() {
            if open.is_empty() && self.next > from && !value_next && ends(self) {
                return;
            }
            if self.kind() == Some(Kind::Comment) {
                self.next += 1;
                continue;
            }
            let word = self.word();
            let was_value_next = std::mem::take(&mut value_next);
            match word {
                "(" | "[" | "{" => open.push(Open::Bracket),
                ")" | "]" | "}" => while open.pop().is_some_and(|open| open != Open::Bracket) {},
                "if" => {
                    let in_value = open.last() == Some(&Open::Value)
                        && matches!(before, "then" | "elseif" | "if");
                    let after_sign = sign(before).is_some()
                        || matches!(
                            before,
                            "=" | "("
                                | "["
                                | "{"
                                | ","
                                | "return"
                                | "not"
                                | "#"
                                | "^"
                                | "//"
                                | "in"
                                | "until"
                                | "while"
                                | "if"
                                | "elseif"
                                | "+="
                                | "-="
                                | "*="
                                | "/="
                                | "%="
                                | "^="
                                | "..="
                                | "//="
                        );
                    let is_value = in_value || after_sign || was_value_next;
                    open.push(if is_value { Open::Value } else { Open::Block });
                }
                "else" if open.last() == Some(&Open::Value) => {
                    open.pop();
                    value_next = true;
                }
                "function" | "do" | "repeat" => open.push(Open::Block),
                "end" | "until" => while open.pop().is_some_and(|open| open != Open::Block) {},
                _ => {}
            }
            before = self.text(self.next);
            self.next += 1;
        }
    }

    /// The blocks up to the end of what they are in.
    fn blocks(&mut self, depth: usize) -> Vec<Block> {
        let (mut all, mut lines) = (Vec::new(), 0);
        while self.next < self.tokens.len() && !CLOSERS.contains(&self.word()) {
            lines += self.tokens[self.next].lines;
            if self.take(";").is_some() {
                continue;
            }
            let gap = std::mem::take(&mut lines) > 1 && !all.is_empty();
            self.rows.push(self.tokens[self.next].at.start);
            let act = self.act(depth);
            all.push(Block { gap, act });
        }
        all
    }

    fn act(&mut self, depth: usize) -> Act {
        let (from, rows) = (self.next, self.rows.len());
        let known = (depth < DEEPEST).then(|| self.known(depth)).flatten();
        let is_whole = |act: &Act| matches!(act, Act::Note { .. }) || !self.goes_on();
        if let Some(act) = known.filter(is_whole) {
            if matches!(act, Act::Local { .. } | Act::Set { .. } | Act::Call { .. }) {
                let was = dedent(self.code, self.span(from, self.next));
                self.remember(false, line_of(&act).ok(), was);
            }
            return act;
        }
        self.next = from;
        self.rows.truncate(rows);
        let is_comment = self.kind() == Some(Kind::Comment);
        if is_comment {
            self.next += 1;
        } else {
            self.skip(|reader| {
                let word = reader.before();
                let is_new = reader.tokens[reader.next].lines > 0 || reader.word() == ";";
                let ends = matches!(word, "end" | "true" | "false" | "nil" | "break");
                let waits = sign(word).is_some()
                    || (KEYWORDS.contains(&word) && !ends)
                    || matches!(
                        word,
                        "=" | "," | "#" | "::" | ":" | "." | "^" | "//" | "|" | "&" | "->"
                    )
                    || (word.ends_with('=') && !word.is_empty())
                    || word.starts_with('@');
                CLOSERS.contains(&reader.word()) || (is_new && !waits && !reader.goes_on())
            });
        }
        let text = dedent(self.code, self.span(from, self.next));
        Act::Code { text }
    }

    /// The name, keyword or sign before what is next, whatever comments are there, or nothing.
    fn before(&self) -> &'a str {
        let mut before = (0..self.next).rev();
        let last = before.find(|at| self.tokens[*at].kind != Kind::Comment);
        let last = last.filter(|at| self.tokens[*at].kind == Kind::Word);
        last.map_or("", |at| self.text(at))
    }

    /// Whether nothing but comments comes in this part of the script.
    fn is_last(&self) -> bool {
        let mut after = self.next..self.tokens.len();
        let next = after.find(|at| self.tokens[*at].kind != Kind::Comment);
        next.is_none_or(|at| CLOSERS.contains(&self.text(at)))
    }

    /// Whether what is next still belongs to what was before.
    fn goes_on(&self) -> bool {
        let mut after = self.next..self.tokens.len();
        let next = after.find(|at| self.tokens[*at].kind != Kind::Comment);
        next.is_some_and(|at| {
            let word = self.text(at);
            let own =
                is_name(word) || KEYWORDS.contains(&word) || word == ";" || word.starts_with('@');
            // Nothing that has an end can be called.
            let is_new = own || (word == "(" && self.before() == "end");
            matches!(word, "and" | "or") || !is_new
        })
    }

    /// What there is a block for.
    fn known(&mut self, depth: usize) -> Option<Act> {
        if self.kind() == Some(Kind::Comment) {
            let text = self.text(self.next).strip_prefix("--")?;
            let plain = |c: char| c == ' ' || c.is_alphanumeric();
            // `--!strict` tells Luau something, and `--[[` may go on for lines.
            if !text.is_empty() && !text.starts_with(plain) {
                return None;
            }
            self.next += 1;
            let text = text.strip_prefix(' ').unwrap_or(text).trim_end().to_owned();
            return Some(Act::Note { text });
        }
        match self.word() {
            "function" => {
                self.next += 1;
                let name = self.name()?;
                self.take("(")?;
                let mut params = Vec::new();
                while self.take(")").is_none() {
                    if !params.is_empty() {
                        self.take(",")?;
                    }
                    params.push(self.name()?);
                }
                let body = self.blocks(depth + 2);
                self.take("end")?;
                Some(Act::On { name, params, body })
            }
            "if" => {
                let (mut cases, mut otherwise) = (Vec::new(), None);
                self.next += 1;
                loop {
                    let when = self.value_until("then", depth + 3)?;
                    let body = self.blocks(depth + 4);
                    cases.push(Case { when, body });
                    let at = self.tokens.get(self.next).map(|token| token.at.start);
                    if self.take("elseif").is_some() {
                        self.rows.extend(at);
                        continue;
                    }
                    if self.take("else").is_some() {
                        self.rows.extend(at);
                        otherwise = Some(self.blocks(depth + 2));
                    }
                    self.take("end")?;
                    return Some(Act::If { cases, otherwise });
                }
            }
            "for" => {
                self.next += 1;
                let first = self.name()?;
                if self.take("=").is_some() {
                    let is_one = self.kind() == Some(Kind::Number) && self.text(self.next) == "1";
                    if !is_one {
                        return None;
                    }
                    self.next += 1;
                    self.take(",")?;
                    // A step after another comma is no part of a value.
                    let count = self.value(0, depth + 1)?;
                    self.take("do")?;
                    let body = self.blocks(depth + 2);
                    self.take("end")?;
                    let name = first;
                    return Some(Act::Repeat { name, count, body });
                }
                self.take(",")?;
                let name = self.name()?;
                self.take("in")?;
                let all = self.value(0, depth + 1)?;
                self.take("do")?;
                let body = self.blocks(depth + 2);
                self.take("end")?;
                let index = first;
                Some(Act::Each {
                    index,
                    name,
                    all,
                    body,
                })
            }
            "local" => {
                self.next += 1;
                let name = self.name()?;
                self.take("=")?;
                let value = self.value(0, depth + 1)?;
                Some(Act::Local { name, value })
            }
            "return" => {
                self.next += 1;
                self.take(";");
                self.is_last().then_some(Act::Leave)
            }
            // The only way to leave before something else.
            "do" => {
                self.next += 1;
                self.take("return")?;
                self.take("end")?;
                (!self.is_last()).then_some(Act::Leave)
            }
            _ if self.text(self.next + 1) == "=" => {
                let name = self.name()?;
                self.next += 1;
                let value = self.value(0, depth + 1)?;
                Some(Act::Set { name, value })
            }
            _ => match self.operand(depth)? {
                Expr::Call { name, of } => Some(Act::Call { name, of }),
                // Nobody needs it, but it is there.
                Expr::Variable { name } if !self.is_condition => Some(Act::Call {
                    name: "rowl.var_get".to_owned(),
                    of: vec![Expr::Text { value: name }],
                }),
                _ => None,
            },
        }
    }
}

fn invalid<T>(what: &str, name: &str) -> Result<T, EditError> {
    Err(EditError::Invalid(format!("{name:?} is no {what}")))
}

fn named(name: &str) -> Result<&str, EditError> {
    match is_name(name) {
        true => Ok(name),
        false => invalid("name", name),
    }
}

fn path(name: &str) -> Result<&str, EditError> {
    match name.split('.').all(is_name) {
        true => Ok(name),
        false => invalid("function", name),
    }
}

/// A value as text, in brackets if something binds it tighter than it holds together.
fn write_value(value: &Expr, is_condition: bool, least: u8) -> Result<String, EditError> {
    let write = |value: &Expr, least| write_value(value, is_condition, least);
    let list = |all: &[Expr]| -> Result<String, EditError> {
        let all = all.iter().map(|one| write(one, 0));
        Ok(all.collect::<Result<Vec<_>, _>>()?.join(", "))
    };
    let chain = |all: &[Expr], word: &str, own: u8| -> Result<(String, u8), EditError> {
        // Without anything in it, "all" is right and "any" is not.
        match all {
            [] => Ok(((word == "and").to_string(), WHOLE)),
            [one] => Ok((write(one, least)?, WHOLE)),
            all => {
                let all = all.iter().map(|one| write(one, own + 1));
                let all: Vec<_> = all.collect::<Result<_, _>>()?;
                Ok((all.join(&format!(" {word} ")), own))
            }
        }
    };
    let before = |sign: &str, of: &Expr| -> Result<(String, u8), EditError> {
        let inside = write(of, UNARY)?;
        // `--` would begin a comment.
        Ok(match sign == "-" && inside.starts_with('-') {
            true => (format!("-({inside})"), UNARY),
            false => (format!("{sign}{inside}"), UNARY),
        })
    };
    let (text, own) = match value {
        Expr::Nothing => ("nil".to_owned(), WHOLE),
        Expr::Truth { value } => (value.to_string(), WHOLE),
        Expr::Number { value } => {
            let plain = value.strip_prefix('-').unwrap_or(value);
            let starts = plain.trim_start_matches('.');
            if !starts.starts_with(|c: char| c.is_ascii_digit())
                || number_len(plain) != plain.len()
                || check_condition(plain).is_some()
            {
                return invalid("number", value);
            }
            let own = if plain == value { WHOLE } else { UNARY };
            (value.clone(), own)
        }
        Expr::Text { value } => (quote(value), WHOLE),
        Expr::Variable { name } if is_condition => (named(name)?.to_owned(), WHOLE),
        Expr::Variable { name } => (format!("rowl.var_get({})", quote(named(name)?)), WHOLE),
        Expr::Local { name } => (named(name)?.to_owned(), WHOLE),
        Expr::All { of } => chain(of, "and", 3)?,
        Expr::Any { of } => chain(of, "or", 1)?,
        Expr::Not { of } => before("not ", of)?,
        Expr::Negative { of } => before("-", of)?,
        Expr::Count { of } => before("#", of)?,
        Expr::Op { op, left, right } => {
            let known = sign(op).filter(|(op, ..)| !matches!(*op, "and" | "or"));
            let Some((op, own, other)) = known else {
                return invalid("sign", op);
            };
            // `..` groups to the right, all others to the left.
            let first = if other > own { own } else { own + 1 };
            let (left, right) = (write(left, first)?, write(right, other)?);
            (format!("{left} {op} {right}"), own)
        }
        Expr::Field { name, of } => {
            let literal = !matches!(
                **of,
                Expr::Variable { .. } | Expr::Local { .. } | Expr::Field { .. } | Expr::Call { .. }
            );
            let of = write(of, if literal { WHOLE + 1 } else { WHOLE })?;
            (format!("{of}.{}", named(name)?), WHOLE)
        }
        Expr::Call { name, of } => (format!("{}({})", path(name)?, list(of)?), WHOLE),
        Expr::List { of } => (format!("{{{}}}", list(of)?), WHOLE),
        Expr::Table { fields } => {
            let fields = fields.iter().map(|Entry { name, value }| {
                Ok(format!("{} = {}", named(name)?, write(value, 0)?))
            });
            let fields: Vec<_> = fields.collect::<Result<_, EditError>>()?;
            (format!("{{{}}}", fields.join(", ")), WHOLE)
        }
        Expr::Code { text } => {
            let mut text = text.trim().to_owned();
            // A comment at its end must not hide what comes after it.
            let last = tokens(&text).pop();
            if last.is_some_and(|last| last.kind == Kind::Comment) {
                text.push('\n');
            }
            (text, 0)
        }
    };
    Ok(match own < least {
        true => format!("({text})"),
        false => text,
    })
}

/// A block that has no others in it, without the place where it stands.
fn line_of(act: &Act) -> Result<String, EditError> {
    let value = |value: &Expr| write_value(value, false, 0);
    Ok(match act {
        Act::Local { name, value: own } => format!("local {} = {}", named(name)?, value(own)?),
        Act::Set { name, value: own } => format!("{} = {}", named(name)?, value(own)?),
        Act::Call { name, of } => {
            let (name, of) = (name.clone(), of.clone());
            value(&Expr::Call { name, of })?
        }
        Act::Leave => "return".to_owned(),
        Act::Note { text } => {
            let text = text.replace('\r', "");
            let lines = text.split('\n').map(|line| format!("-- {line}"));
            let lines: Vec<_> = lines.map(|line| line.trim_end().to_owned()).collect();
            lines.join("\n")
        }
        Act::Code { text } => text.trim_end().to_owned(),
        _ => String::new(),
    })
}

struct Writer<'a> {
    text: String,
    was: &'a Was,
}

impl Writer<'_> {
    fn line(&mut self, depth: usize, line: &str) {
        let indent = "    ".repeat(depth);
        if is_stiff(line) {
            self.text += &format!("{indent}{line}\n");
            return;
        }
        for line in line.split('\n') {
            // Lines with nothing in them have no spaces either.
            let indent = if line.is_empty() { "" } else { &indent };
            self.text += &format!("{indent}{line}\n");
        }
    }

    fn known(&self, in_if: bool, written: String) -> String {
        let own = (in_if, written);
        self.was.get(&own).cloned().unwrap_or(own.1)
    }

    fn blocks(&mut self, blocks: &[Block], depth: usize) -> Result<(), EditError> {
        let mut is_after = false;
        let is_empty = |act: &Act| matches!(act, Act::Code { text } if text.trim().is_empty());
        let is_silent = |act: &Act| match act {
            Act::Note { .. } => true,
            Act::Code { text } => tokens(text).iter().all(|own| own.kind == Kind::Comment),
            _ => false,
        };
        // Somebody still has to write what is in an empty one.
        let blocks = blocks.iter().filter(|block| !is_empty(&block.act));
        let blocks: Vec<_> = blocks.collect();
        let runs = blocks.iter().rposition(|block| !is_silent(&block.act));
        for (at, block) in blocks.into_iter().enumerate() {
            if block.gap && at > 0 {
                self.text.push('\n');
            }
            let from = self.text.len();
            match &block.act {
                Act::On { name, params, body } => {
                    let params = params.iter().map(|name| named(name));
                    let params = params.collect::<Result<Vec<_>, _>>()?.join(", ");
                    self.line(depth, &format!("function {}({params})", named(name)?));
                    self.blocks(body, depth + 1)?;
                    self.line(depth, "end");
                }
                Act::If { cases, otherwise } => {
                    if cases.is_empty() {
                        return invalid("choice", "if");
                    }
                    for (at, Case { when, body }) in cases.iter().enumerate() {
                        let word = if at == 0 { "if" } else { "elseif" };
                        let when = self.known(true, write_value(when, false, 0)?);
                        self.line(depth, &format!("{word} {when} then"));
                        self.blocks(body, depth + 1)?;
                    }
                    if let Some(body) = otherwise {
                        self.line(depth, "else");
                        self.blocks(body, depth + 1)?;
                    }
                    self.line(depth, "end");
                }
                Act::Repeat { name, count, body } => {
                    let (name, count) = (named(name)?, write_value(count, false, 0)?);
                    self.line(depth, &format!("for {name} = 1, {count} do"));
                    self.blocks(body, depth + 1)?;
                    self.line(depth, "end");
                }
                Act::Each {
                    index,
                    name,
                    all,
                    body,
                } => {
                    let (index, name) = (named(index)?, named(name)?);
                    let all = write_value(all, false, 0)?;
                    self.line(depth, &format!("for {index}, {name} in {all} do"));
                    self.blocks(body, depth + 1)?;
                    self.line(depth, "end");
                }
                Act::Leave if runs.is_some_and(|last| at < last) => {
                    self.line(depth, "do return end");
                }
                act => {
                    let line = self.known(false, line_of(act)?);
                    self.line(depth, &line);
                }
            }
            let new = tokens(&self.text[from..]);
            if let Some(first) = new.iter().find(|token| token.kind != Kind::Comment) {
                let at = from + first.at.start;
                // It would call what is before it.
                if is_after && self.text[at..].starts_with('(') {
                    self.text.insert(at, ';');
                }
                is_after = true;
            }
        }
        Ok(())
    }
}

fn write(blocks: &[Block], was: &Was) -> Result<String, EditError> {
    let text = String::new();
    let mut writer = Writer { text, was };
    writer.blocks(blocks, 0)?;
    Ok(writer.text)
}

/// Whether C# can read this as JSON.
fn is_flat(value: &impl Serialize) -> bool {
    fn depth(value: &Json) -> usize {
        let inside = match value {
            Json::Array(all) => all.iter().map(depth).max(),
            Json::Object(all) => all.values().map(depth).max(),
            _ => return 0,
        };
        1 + inside.unwrap_or(0)
    }
    serde_json::to_value(value).is_ok_and(|value| depth(&value) <= DEEPEST + 8)
}

/// A script as blocks, how its parts were written, and the line where each of [`Reader::rows`] is.
/// It has to be right.
fn read(code: &str) -> (Vec<Block>, Was, Vec<usize>) {
    let mut reader = Reader::new(code, false);
    let blocks = reader.blocks(1);
    let is_same = reader.next == reader.tokens.len()
        && is_flat(&blocks)
        && write(&blocks, &reader.was).is_ok_and(|text| is_same(&text, code, ""));
    if is_same {
        let line = |at: usize| code[..at].matches('\n').count() + 1;
        let lines = reader.rows.into_iter().map(line).collect();
        return (blocks, reader.was, lines);
    }
    // Rather no blocks than a script that does something else.
    let text = code.trim_end().to_owned();
    let act = Act::Code { text };
    (vec![Block { gap: false, act }], BTreeMap::new(), vec![1])
}

/// A condition as blocks. It has to be right.
fn read_condition(source: &str) -> Expr {
    let mut reader = Reader::new(source, true);
    let value = reader.value(0, 1);
    let is_whole = reader.next == reader.tokens.len();
    let same = |value: &Expr| {
        is_flat(value)
            && write_value(value, true, 0).is_ok_and(|text| is_same(&text, source, "return "))
    };
    let text = source.trim().to_owned();
    value
        .filter(|value| is_whole && same(value))
        .unwrap_or(Expr::Code { text })
}

/// The value of something that is always the same.
fn constant(value: &Expr) -> Option<Json> {
    Some(match value {
        Expr::Truth { value } => json!(value),
        Expr::Text { value } => json!(value),
        Expr::Number { value } => match value.parse::<i64>() {
            Ok(whole) => json!(whole),
            Err(_) => json!(value.parse::<f64>().ok().filter(|own| own.is_finite())?),
        },
        Expr::List { of } => Json::Array(of.iter().map(constant).collect::<Option<_>>()?),
        Expr::Table { fields } => {
            let fields = fields.iter();
            let fields = fields.map(|own| Some((own.name.clone(), constant(&own.value)?)));
            Json::Object(fields.collect::<Option<_>>()?)
        }
        _ => return None,
    })
}

/// What `rowl.set_variables` would have in `ops` to do the same as a block. `variable` finds a
/// variable by its name.
fn op_of<'a>(act: &Act, variable: &impl Fn(&str) -> Option<&'a Variable>) -> Option<Json> {
    let Act::Call { name, of } = act else {
        return None;
    };
    let text = |value: &Expr| match value {
        Expr::Text { value } => Some(value.clone()),
        _ => None,
    };
    let (var, how, value, key) = match (name.as_str(), of.as_slice()) {
        ("rowl.var_set", [var, value]) => (var, "set".to_owned(), Some(value), None),
        ("rowl.var_change", [var, how, rest @ ..]) if rest.len() <= 2 => {
            (var, text(how)?, rest.first(), rest.get(1))
        }
        _ => return None,
    };
    let own = variable(&text(var)?)?;
    let kind: VarOp = how.parse().ok()?;
    let mut key = key.map_or(Some(String::new()), text)?;
    let value = value.filter(|value| **value != Expr::Nothing);
    let mut value = value.map_or(Some(Json::Null), constant)?;
    if matches!(own.type_name, VarType::Map(_)) {
        match &value {
            // Scripts tell what goes away as the value.
            Json::String(name) if kind == VarOp::Remove && key.is_empty() => {
                key.clone_from(name);
                value = Json::Null;
            }
            // Luau writes a list and a map in the same way if nothing is in them.
            Json::Array(all) if kind == VarOp::Set && all.is_empty() => value = json!({}),
            _ => {}
        }
    }
    let mut op = json!({"var": own.id.to_string(), "op": how});
    // Scripts take more than the component does, such as `"5"` for a number.
    let given: Value = serde_json::from_value(value.clone()).ok()?;
    let mut now = own.default.clone();
    own.type_name.apply(&mut now, kind, &key, &given).ok()?;
    if !key.is_empty() {
        op["key"] = key.into();
    }
    if !value.is_null() {
        op["value"] = value;
    }
    Some(op)
}

fn mistake(wrong: Mistake, text: &str) -> Json {
    // Something that is missing at the end may be missed only on the next line.
    let last = text.lines().count().max(1);
    json!({"line": wrong.line.min(last), "message": wrong.what})
}

impl Model {
    /// A script or a condition as blocks, or the `mistake` that keeps it from being any.
    pub(crate) fn blocks(&self, text: &str, is_condition: bool) -> Result<Json, EditError> {
        let text = text.replace("\r\n", "\n");
        let is_empty = text.trim().is_empty();
        let wrong = match is_condition {
            true if is_empty => return Ok(json!({"value": null, "is_data": true})),
            true => check_condition(&text),
            false => check(&text),
        };
        if let Some(wrong) = wrong {
            return Ok(json!({"mistake": mistake(wrong, &text)}));
        }
        let bad = |error: serde_json::Error| EditError::Invalid(error.to_string());
        if is_condition {
            let value = serde_json::to_value(read_condition(&text)).map_err(bad)?;
            return Ok(json!({"value": value, "is_data": Condition::parse(&text).is_ok()}));
        }
        let (blocks, _, lines) = read(&text);
        let ops = self.ops_of(&blocks);
        let blocks = serde_json::to_value(blocks).map_err(bad)?;
        Ok(json!({"blocks": blocks, "lines": lines, "ops": ops}))
    }

    /// The text of blocks, written as in the text `before` where nothing changed.
    pub(crate) fn text_of_blocks(&self, blocks: Json, before: &str) -> Result<Json, EditError> {
        let bad = |error: serde_json::Error| EditError::Invalid(error.to_string());
        let blocks: Vec<Block> = serde_json::from_value(blocks).map_err(bad)?;
        let before = before.replace("\r\n", "\n");
        let was = match check(&before) {
            None => read(&before).1,
            Some(_) => BTreeMap::new(),
        };
        let text = write(&blocks, &was)?;
        let (wrong, ops) = (self.check_script(&text), self.ops_of(&blocks));
        Ok(json!({"text": text, "wrong": wrong, "ops": ops}))
    }

    /// The text of the blocks of a condition, and whether the story itself can read it.
    pub(crate) fn text_of_condition(&self, value: Json) -> Result<Json, EditError> {
        let bad = |error: serde_json::Error| EditError::Invalid(error.to_string());
        let value: Option<Expr> = serde_json::from_value(value).map_err(bad)?;
        let Some(value) = value else {
            return Ok(json!({"text": "", "is_data": true}));
        };
        let text = write_value(&value, true, 0)?;
        let is_data = Condition::parse(&text).is_ok();
        Ok(match check_condition(&text) {
            Some(wrong) => {
                json!({"text": text, "is_data": is_data, "mistake": mistake(wrong, &text)})
            }
            None => json!({"text": text, "is_data": is_data}),
        })
    }

    /// The `ops` of `rowl.set_variables` that do the same when the scene begins, if there are any:
    /// then the scene needs no script.
    fn ops_of(&self, blocks: &[Block]) -> Option<Json> {
        let [
            Block {
                act: Act::On { name, params, body },
                ..
            },
        ] = blocks
        else {
            return None;
        };
        if name != "on_enter" || body.is_empty() || params.iter().any(|name| name == "rowl") {
            return None;
        }
        let variable = |name: &str| {
            let mut all = self.read.values().filter_map(|file| match file {
                ProjectFile::Variables(all) => Some(&all.variables),
                _ => None,
            });
            all.find_map(|all| all.iter().find(|own| own.name == name))
        };
        let ops = body.iter().map(|block| op_of(&block.act, &variable));
        ops.collect::<Option<Vec<_>>>().map(Json::Array)
    }
}

#[cfg(test)]
mod tests;
