//! Text with tags, as authors write it: `Wait<pause=0.5>, <b>what</b>?`
//!
//! Tags that are wrong stay in the text as they are, with a warning; nothing an author writes
//! can break a game. Except for the newer tags `font`, `link` and `ruby` and for variables, the
//! rules are those of the first engine (`docs/RICH_TEXT_MARKUP_CONTRACT.md`).

use std::ops::{Range, RangeInclusive};
use std::sync::Arc;

use rowl_frame::Color;

/// Longer text is not looked at for tags, in bytes.
pub const MAX_MARKUP: usize = 256 << 10;
/// More warnings are only counted.
const MAX_WARNINGS: usize = 128;
/// Longest name of a variable, in bytes.
const MAX_NAME: usize = 128;

/// How a piece of text looks and how it appears.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// `<b>`
    pub bold: bool,
    /// `<i>`
    pub italic: bool,
    /// `<u>`
    pub underline: bool,
    /// `<color=#ff8800>`, `<color=#f80>` or `<color=orange>`
    pub color: Option<Color>,
    /// `<size=40>`
    pub size: Option<f32>,
    /// `<font=title>`: the name the project has for a font.
    pub font: Option<Arc<str>>,
    /// `<link=city>`: what a click on it is about.
    pub link: Option<Arc<str>>,
    /// `<speed=0.5>`: how much faster than usual the letters appear.
    pub speed: f32,
    /// `<shake intensity=3>`: how far the letters jump.
    pub shake: Option<f32>,
    /// `<wave speed=2 amplitude=4>`: how fast and how far the letters go up and down.
    pub wave: Option<[f32; 2]>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            bold: false,
            italic: false,
            underline: false,
            color: None,
            size: None,
            font: None,
            link: None,
            speed: 1.0,
            shake: None,
            wave: None,
        }
    }
}

/// `<ruby=reading>base</ruby>`: how something is read, in small letters above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ruby {
    /// Where the base is in the text.
    pub base: Range<usize>,
    /// What stands above it.
    pub reading: String,
}

/// What is wrong with a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// There is no such tag.
    Unknown,
    /// It has no `>`.
    Unterminated,
    /// It cannot be read as a tag at all.
    Malformed,
    /// Its value is missing, not of the right kind, or too large or small.
    Value,
    /// It closes what is not open.
    Stray,
    /// It is never closed; it holds until the end.
    Unclosed,
    /// There is no variable of this name.
    Variable,
    /// The text is longer than [`MAX_MARKUP`]; none of its tags count.
    TooLong,
}

/// Something in a text that is probably not meant so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// What is wrong.
    pub problem: Problem,
    /// Where, in the text with tags.
    pub at: Range<usize>,
}

/// Text without its tags, and what they say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Markup {
    /// What there is to read.
    pub text: String,
    /// The styles of all of it, in order: each holds up to this byte.
    pub styles: Vec<(usize, Style)>,
    /// Seconds to wait before the letter at this byte appears; the length of the text for after
    /// the last one.
    pub pauses: Vec<(usize, f32)>,
    /// Readings above the text, in order.
    pub ruby: Vec<Ruby>,
    /// What is probably wrong.
    pub warnings: Vec<Warning>,
    /// The number of warnings that are left out because there are too many.
    pub more_warnings: usize,
}

/// The kinds of tags that hold until they are closed.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Bold,
    Italic,
    Underline,
    Color,
    Size,
    Font,
    Link,
    Speed,
    Shake,
    Wave,
    Ruby,
}

const KINDS: [(&str, Kind); 11] = [
    ("b", Kind::Bold),
    ("i", Kind::Italic),
    ("u", Kind::Underline),
    ("color", Kind::Color),
    ("size", Kind::Size),
    ("font", Kind::Font),
    ("link", Kind::Link),
    ("speed", Kind::Speed),
    ("shake", Kind::Shake),
    ("wave", Kind::Wave),
    ("ruby", Kind::Ruby),
];

#[derive(Clone)]
enum Value {
    None,
    Color(Color),
    Number(f32),
    Two([f32; 2]),
    Name(Arc<str>),
}

/// A tag that is open.
struct Open {
    /// Where the tag is, in the text with tags.
    at: Range<usize>,
    /// Where it begins to hold, in the text without them.
    from: usize,
    value: Value,
}

impl Markup {
    /// Reads text without variables.
    pub fn new(source: &str) -> Self {
        Self::with_variables(source, |_| None)
    }

    /// Reads text in which `{name}` stands for the value of a variable. Tags in the value do
    /// not count, so a player can be called anything. `{{` stands for a single `{`.
    pub fn with_variables(source: &str, value: impl Fn(&str) -> Option<String>) -> Self {
        let mut parser = Parser {
            source,
            out: Self::default(),
            style: Style::default(),
            open: Default::default(),
        };
        if source.len() > MAX_MARKUP {
            parser.warn(Problem::TooLong, 0..source.len());
            parser.push(source);
        } else {
            parser.run(value);
        }
        parser.out
    }

    /// The style of the letter at a byte.
    pub fn style_at(&self, at: usize) -> &Style {
        static PLAIN: Style = Style {
            bold: false,
            italic: false,
            underline: false,
            color: None,
            size: None,
            font: None,
            link: None,
            speed: 1.0,
            shake: None,
            wave: None,
        };
        let index = self.styles.partition_point(|(end, _)| *end <= at);
        self.styles.get(index).map_or(&PLAIN, |(_, style)| style)
    }
}

struct Parser<'a> {
    source: &'a str,
    out: Markup,
    style: Style,
    /// The open tags of each kind.
    open: [Vec<Open>; KINDS.len()],
}

impl Parser<'_> {
    fn run(&mut self, value: impl Fn(&str) -> Option<String>) {
        let source = self.source;
        let mut at = 0;
        while let Some(found) = source[at..].find(['<', '{', '\\']) {
            self.push(&source[at..at + found]);
            at += found;
            let rest = &source[at..];
            at += match rest.as_bytes() {
                [b'\\', b'<', ..] => self.literal("<", 2),
                [b'{', b'{', ..] => self.literal("{", 2),
                [b'{', ..] => self.variable(at, &value),
                [b'<', b'/' | b'>' | b'a'..=b'z' | b'A'..=b'Z', ..] => self.tag(at),
                _ => self.literal(&rest[..1], 1),
            };
        }
        self.push(&source[at..]);
        let end = self.out.text.len();
        if let Some(Open {
            from,
            value: Value::Name(reading),
            ..
        }) = self.open[Kind::Ruby as usize].first()
        {
            let (base, reading) = (*from..end, Arc::clone(reading));
            self.ruby(base, &reading);
        }
        let open = self.open.iter_mut().flat_map(std::mem::take);
        let mut unclosed: Vec<_> = open.map(|open| open.at).collect();
        unclosed.sort_by_key(|at| at.start);
        for at in unclosed {
            self.warn(Problem::Unclosed, at);
        }
    }

    fn warn(&mut self, problem: Problem, at: Range<usize>) {
        if self.out.warnings.len() < MAX_WARNINGS {
            self.out.warnings.push(Warning { problem, at });
        } else {
            self.out.more_warnings += 1;
        }
    }

    /// Adds text that has no tags; every kind of line end becomes `\n`.
    fn push(&mut self, text: &str) {
        let mut parts = text.split('\r');
        self.out.text.extend(parts.next());
        for part in parts {
            self.out.text.push('\n');
            self.out
                .text
                .push_str(part.strip_prefix('\n').unwrap_or(part));
        }
        let end = self.out.text.len();
        match self.out.styles.last_mut() {
            Some((last, style)) if *style == self.style => *last = end,
            Some((last, _)) if *last == end => {}
            None if end == 0 => {}
            _ => self.out.styles.push((end, self.style.clone())),
        }
    }

    fn literal(&mut self, text: &str, length: usize) -> usize {
        self.push(text);
        length
    }

    fn variable(&mut self, at: usize, value: &impl Fn(&str) -> Option<String>) -> usize {
        let rest = &self.source[at + 1..];
        let end = rest.find(['}', '{', '<', '\n']);
        let name = end.filter(|end| rest[*end..].starts_with('}') && *end <= MAX_NAME);
        let Some(name) = name
            .map(|end| rest[..end].trim())
            .filter(|name| !name.is_empty())
        else {
            return self.literal("{", 1);
        };
        let length = end.unwrap_or(0) + 2;
        match value(name) {
            Some(value) => self.push(&value),
            None => {
                self.warn(Problem::Variable, at..at + length);
                self.push(&self.source[at..at + length]);
            }
        }
        length
    }

    /// Reads the tag that begins here and tells its length.
    fn tag(&mut self, at: usize) -> usize {
        let rest = &self.source[at..];
        let end = rest[1..].find(['<', '>']).map(|end| end + 1);
        let Some(end) = end.filter(|end| rest[*end..].starts_with('>')) else {
            self.warn(Problem::Unterminated, at..self.source.len());
            return self.literal("<", 1);
        };
        let place = at..at + end + 1;
        if let Err(problem) = self.apply(&rest[1..end], place.clone()) {
            self.warn(problem, place);
            self.push(&rest[..=end]);
        }
        end + 1
    }

    fn apply(&mut self, inner: &str, at: Range<usize>) -> Result<(), Problem> {
        let inner = trim(inner);
        let (inner, closes) = match inner.strip_prefix('/') {
            Some(inner) => (trim(inner), true),
            None => (inner, false),
        };
        let letters = inner.bytes().take_while(u8::is_ascii_alphabetic).count();
        let (name, tail) = inner.split_at(letters);
        let (name, mut tail) = (name.to_ascii_lowercase(), trim(tail));
        let kind = KINDS.iter().find(|(known, _)| *known == name);
        if closes {
            let (_, kind) = kind.filter(|_| tail.is_empty()).ok_or(Problem::Malformed)?;
            return self.close(*kind);
        }
        if let ("br" | "pause", Some(rest)) = (name.as_str(), tail.strip_suffix('/')) {
            tail = trim(rest);
        }
        match (name.as_str(), kind) {
            ("", _) => Err(Problem::Malformed),
            ("br", _) if tail.is_empty() => {
                self.push("\n");
                Ok(())
            }
            ("br", _) => Err(Problem::Value),
            ("pause", _) => {
                let time = number(tail, 0.0..=60.0).ok_or(Problem::Value)?;
                let at = self.out.text.len();
                match self.out.pauses.last_mut() {
                    Some((last, sum)) if *last == at => *sum += time,
                    _ => self.out.pauses.push((at, time)),
                }
                Ok(())
            }
            (_, Some((_, kind))) => {
                let value = value(*kind, tail).ok_or(Problem::Value)?;
                if *kind == Kind::Ruby && !self.open[Kind::Ruby as usize].is_empty() {
                    // There is no third line above the second.
                    return Err(Problem::Malformed);
                }
                let from = self.out.text.len();
                self.open[*kind as usize].push(Open { at, from, value });
                self.restyle(*kind);
                Ok(())
            }
            _ => Err(Problem::Unknown),
        }
    }

    fn close(&mut self, kind: Kind) -> Result<(), Problem> {
        let open = self.open[kind as usize].pop().ok_or(Problem::Stray)?;
        if let (Kind::Ruby, Value::Name(reading)) = (kind, &open.value) {
            self.ruby(open.from..self.out.text.len(), reading);
        }
        self.restyle(kind);
        Ok(())
    }

    fn ruby(&mut self, base: Range<usize>, reading: &str) {
        if !base.is_empty() {
            let reading = reading.to_owned();
            self.out.ruby.push(Ruby { base, reading });
        }
    }

    /// The innermost open tag of a kind counts.
    fn restyle(&mut self, kind: Kind) {
        let value = self.open[kind as usize].last().map(|open| &open.value);
        let style = &mut self.style;
        let number = match value {
            Some(Value::Number(number)) => Some(*number),
            _ => None,
        };
        let name = match value {
            Some(Value::Name(name)) => Some(Arc::clone(name)),
            _ => None,
        };
        match kind {
            Kind::Bold => style.bold = value.is_some(),
            Kind::Italic => style.italic = value.is_some(),
            Kind::Underline => style.underline = value.is_some(),
            Kind::Color => {
                style.color = match value {
                    Some(Value::Color(color)) => Some(*color),
                    _ => None,
                }
            }
            Kind::Size => style.size = number,
            Kind::Font => style.font = name,
            Kind::Link => style.link = name,
            Kind::Speed => style.speed = number.unwrap_or(1.0),
            Kind::Shake => style.shake = number,
            Kind::Wave => {
                style.wave = match value {
                    Some(Value::Two(two)) => Some(*two),
                    _ => None,
                }
            }
            Kind::Ruby => {}
        }
    }
}

fn value(kind: Kind, tail: &str) -> Option<Value> {
    match kind {
        Kind::Bold | Kind::Italic | Kind::Underline => tail.is_empty().then_some(Value::None),
        Kind::Color => color(given(tail)?).map(Value::Color),
        Kind::Size => number(tail, 1.0..=512.0).map(Value::Number),
        Kind::Speed => number(tail, 0.0..=100.0)
            .filter(|speed| *speed > 0.0)
            .map(Value::Number),
        Kind::Shake => effect(tail, ["intensity"]).map(|[far]| Value::Number(far)),
        Kind::Wave => effect(tail, ["speed", "amplitude"]).map(Value::Two),
        Kind::Font | Kind::Link | Kind::Ruby => {
            let name = given(tail).filter(|name| !name.is_empty())?;
            Some(Value::Name(name.into()))
        }
    }
}

fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r'])
}

fn unquote(text: &str) -> &str {
    let text = trim(text);
    let inner = ['"', '\'']
        .iter()
        .find_map(|quote| text.strip_prefix(*quote)?.strip_suffix(*quote));
    trim(inner.unwrap_or(text))
}

/// The value in `=value`.
fn given(tail: &str) -> Option<&str> {
    tail.strip_prefix('=').map(unquote)
}

/// Reads a number as every author writes it, whatever the language of the computer.
fn decimal(text: &str) -> Option<f32> {
    let plain = |byte: u8| byte.is_ascii_digit() || b"+-.eE".contains(&byte);
    let number = (text.len() <= 64 && text.bytes().all(plain)).then_some(text)?;
    let number = number.parse::<f64>().ok()? as f32;
    number.is_finite().then_some(number)
}

fn number(tail: &str, range: RangeInclusive<f32>) -> Option<f32> {
    decimal(given(tail)?).filter(|number| range.contains(number))
}

/// The values in `name=1 other=2`, in any order; all of them, and no others.
fn effect<const N: usize>(tail: &str, names: [&str; N]) -> Option<[f32; N]> {
    let mut quote = None;
    let parts = tail.split(|letter: char| {
        match quote {
            Some(open) if letter == open => quote = None,
            Some(_) => {}
            None if letter == '"' || letter == '\'' => quote = Some(letter),
            None => return letter.is_whitespace(),
        }
        false
    });
    let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
    let mut found = [None; N];
    for part in &parts {
        let (name, value) = part.split_once('=')?;
        let slot = names
            .iter()
            .position(|known| name.eq_ignore_ascii_case(known))?;
        found[slot] = decimal(unquote(value)).filter(|value| (0.0..=100.0).contains(value));
    }
    if quote.is_some() || parts.len() != N || found.contains(&None) {
        return None;
    }
    Some(found.map(Option::unwrap_or_default))
}

fn color(text: &str) -> Option<Color> {
    let code = match text.strip_prefix('#') {
        Some(digits) if digits.bytes().all(|digit| digit.is_ascii_hexdigit()) => {
            let code = u32::from_str_radix(digits, 16).ok()?;
            match digits.len() {
                3 => ((code & 0xf00) << 8 | (code & 0xf0) << 4 | code & 0xf) * 0x11,
                6 => code,
                _ => return None,
            }
        }
        Some(_) => return None,
        None => match text.to_ascii_lowercase().as_str() {
            "black" => 0x00_00_00,
            "white" => 0xff_ff_ff,
            "red" => 0xff_00_00,
            "green" | "lime" => 0x00_ff_00,
            "blue" => 0x00_00_ff,
            "navy" => 0x00_00_80,
            "yellow" => 0xff_ff_00,
            "cyan" | "aqua" => 0x00_ff_ff,
            "magenta" | "fuchsia" => 0xff_00_ff,
            "gray" | "grey" => 0x80_80_80,
            "orange" => 0xff_a5_00,
            "purple" => 0x80_00_80,
            "pink" => 0xff_c0_cb,
            "brown" => 0xa5_2a_2a,
            "teal" => 0x00_80_80,
            "olive" => 0x80_80_00,
            _ => return None,
        },
    };
    let part = |shift: u32| (code >> shift & 0xff) as f32 / 255.0;
    Some([part(16), part(8), part(0), 1.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(source: &str) -> Vec<(Problem, Range<usize>)> {
        let warnings = Markup::new(source).warnings.into_iter();
        warnings
            .map(|warning| (warning.problem, warning.at))
            .collect()
    }

    #[test]
    fn tags_give_styles() {
        let source = "a<b>b<I>c</b>d</i><u>e</u><color=#F00>f<color='orange'>g</color>h</color>\
            <size=\"24\">i</size><font=title>j</font><link = city >k</link><speed=2>l</speed>\
            <shake intensity=3>m</shake><wave amplitude=4 SPEED='2'>n</wave>o";
        let markup = Markup::new(source);
        assert_eq!(markup.text, "abcdefghijklmno");
        assert_eq!((markup.warnings.len(), markup.styles.len()), (0, 15));
        let plain = Style::default();
        let red = Some([1.0, 0.0, 0.0, 1.0]);
        let bold = || Style {
            bold: true,
            ..plain.clone()
        };
        let color = |color| Style {
            color,
            ..plain.clone()
        };
        let expected = [
            plain.clone(),
            bold(),
            Style {
                italic: true,
                ..bold()
            },
            Style {
                italic: true,
                ..plain.clone()
            },
            Style {
                underline: true,
                ..plain.clone()
            },
            color(red),
            color(Some([1.0, 165.0 / 255.0, 0.0, 1.0])),
            color(red),
            Style {
                size: Some(24.0),
                ..plain.clone()
            },
            Style {
                font: Some("title".into()),
                ..plain.clone()
            },
            Style {
                link: Some("city".into()),
                ..plain.clone()
            },
            Style {
                speed: 2.0,
                ..plain.clone()
            },
            Style {
                shake: Some(3.0),
                ..plain.clone()
            },
            Style {
                wave: Some([2.0, 4.0]),
                ..plain.clone()
            },
            plain.clone(),
        ];
        for (at, style) in expected.iter().enumerate() {
            assert_eq!(markup.style_at(at), style, "{at}");
        }
        assert_eq!(markup.style_at(99), &plain);
    }

    #[test]
    fn lines_and_pauses() {
        let markup = Markup::new("a\r\nb\rc\nd<br>e<BR />f<pause=.5><pause=1/>g<pause=2>");
        assert_eq!(markup.text, "a\nb\nc\nd\ne\nfg");
        assert_eq!(markup.pauses, [(11, 1.5), (12, 2.0)]);
        assert_eq!(markup.warnings, []);
    }

    #[test]
    fn what_is_wrong_stays_in_the_text() {
        for (source, problem) in [
            ("<dragon>", Problem::Unknown),
            ("<>", Problem::Malformed),
            ("</>", Problem::Malformed),
            ("</br>", Problem::Malformed),
            ("</pause>", Problem::Malformed),
            ("</b x>", Problem::Malformed),
            ("</b>", Problem::Stray),
            ("<b x>", Problem::Value),
            ("<br x>", Problem::Value),
            ("<color>", Problem::Value),
            ("<color=>", Problem::Value),
            ("<color=#12345>", Problem::Value),
            ("<color=#ggg>", Problem::Value),
            ("<color=#+ff>", Problem::Value),
            ("<color=blurple>", Problem::Value),
            ("<size=0.9>", Problem::Value),
            ("<size=513>", Problem::Value),
            ("<size=1,5>", Problem::Value),
            ("<size=nan>", Problem::Value),
            ("<size 12>", Problem::Value),
            ("<speed=0>", Problem::Value),
            ("<speed=101>", Problem::Value),
            ("<pause=-1>", Problem::Value),
            ("<pause=61>", Problem::Value),
            ("<shake>", Problem::Value),
            ("<shake intensity=101>", Problem::Value),
            ("<shake intensity=1 intensity=1>", Problem::Value),
            ("<shake intensity='1>", Problem::Value),
            ("<wave speed=1 speed=1>", Problem::Value),
            ("<wave speed=1>", Problem::Value),
            ("<font=>", Problem::Value),
            ("<ruby>", Problem::Value),
        ] {
            let markup = Markup::new(&format!("ş{source}."));
            assert_eq!(markup.text, format!("ş{source}."));
            let at = 2..2 + source.len();
            assert_eq!(markup.warnings, [Warning { problem, at }], "{source}");
            assert_eq!(markup.styles, [(markup.text.len(), Style::default())]);
        }
        assert_eq!(problems("a<b x"), [(Problem::Unterminated, 1..5)]);
        assert_eq!(problems("a<b <i>x</i>"), [(Problem::Unterminated, 1..12)]);
        let open = Markup::new("<i>a<b>b");
        assert!(open.style_at(1).bold && open.style_at(1).italic);
        let unclosed = [(Problem::Unclosed, 0..3), (Problem::Unclosed, 4..7)];
        assert_eq!(problems("<i>a<b>b"), unclosed);
        for fine in [
            "a < b",
            "<3",
            "<",
            "\\<b>",
            "\\",
            "a\\b",
            "{",
            "{}",
            "{ }",
            "{a",
            "{a<b>}</b>",
        ] {
            assert_eq!(problems(fine), [], "{fine}");
        }
        assert_eq!(Markup::new("\\<b>").text, "<b>");
    }

    #[test]
    fn variables_are_not_markup() {
        let value = |name: &str| (name == "name").then(|| "<b>{x}\r\n".to_owned());
        let markup = Markup::with_variables("<i>{name}</i>{ name }{{name}{no}", value);
        assert_eq!(markup.text, "<b>{x}\n<b>{x}\n{name}{no}");
        assert_eq!(
            (markup.style_at(6).italic, markup.style_at(7).italic),
            (true, false)
        );
        let expected = Warning {
            problem: Problem::Variable,
            at: 28..32,
        };
        assert_eq!(markup.warnings, [expected]);
    }

    #[test]
    fn readings_stand_above_their_base() {
        let markup = Markup::new("<ruby=わがはい>吾輩</ruby>は<ruby=x></ruby><RUBY='ねこ'>猫");
        assert_eq!(markup.text, "吾輩は猫");
        let ruby = |base, reading: &str| Ruby {
            base,
            reading: reading.into(),
        };
        assert_eq!(markup.ruby, [ruby(0..6, "わがはい"), ruby(9..12, "ねこ")]);
        assert_eq!(markup.warnings.len(), 1);
        let nested = Markup::new("<ruby=a>b<ruby=c>d</ruby></ruby>");
        assert_eq!(nested.text, "b<ruby=c>d</ruby>");
        assert_eq!(nested.ruby, [ruby(0..10, "a")]);
    }

    #[test]
    fn floods_end() {
        let markup = Markup::new(&"</b>".repeat(5000));
        assert_eq!((markup.warnings.len(), markup.more_warnings), (128, 4872));
        let long = "<b>".repeat(MAX_MARKUP / 3 + 1);
        let markup = Markup::new(&long);
        assert_eq!((markup.text.len(), markup.styles.len()), (long.len(), 1));
        assert_eq!(markup.warnings[0].problem, Problem::TooLong);
    }
}
