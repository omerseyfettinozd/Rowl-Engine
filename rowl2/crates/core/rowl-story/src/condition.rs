//! The `when` conditions of edges and options.
//!
//! The language is a strict part of Luau's expressions, so the same text means the same there.
//! What Luau accepts beyond it is [`ConditionErrorKind::Unsupported`]: such a story needs the
//! script engine. `rowl-script` tests that both agree.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use rowl_schema::Value;

/// Longer conditions go to the script engine; the limits keep recursion shallow.
const MAX_TOKENS: usize = 512;
const MAX_DEPTH: usize = 32;

const KEYWORDS: [&str; 21] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local",
    "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// Why a condition cannot be read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConditionError {
    /// Byte offset in the text.
    pub at: usize,
    /// What is wrong there.
    pub kind: ConditionErrorKind,
}

/// See [`ConditionError`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConditionErrorKind {
    /// Perhaps valid Luau, but only the script engine can run it.
    Unsupported,
    /// No valid expression.
    Syntax,
}

impl fmt::Display for ConditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ConditionErrorKind::Unsupported => "needs the script engine",
            ConditionErrorKind::Syntax => "is not an expression",
        };
        write!(f, "condition {what}, at byte {}", self.at)
    }
}

impl std::error::Error for ConditionError {}

/// Why a condition has no result. Luau stops with an error too, except where noted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EvalError {
    /// No variable has this name; Luau would take `nil`.
    UnknownVariable(String),
    /// An operation got types it does not work on, such as `number + nil`. Text is never turned
    /// into a number and lists are never compared, unlike in Luau.
    Type(String),
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::UnknownVariable(name) => write!(f, "no variable is named `{name}`"),
            EvalError::Type(what) => write!(f, "cannot compute {what}"),
        }
    }
}

impl std::error::Error for EvalError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Op {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Concat,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

/// Operators by text, with how tightly they bind on each side.
const OPERATORS: [(&str, Op, u8, u8); 14] = [
    ("or", Op::Or, 1, 2),
    ("and", Op::And, 3, 4),
    ("==", Op::Eq, 5, 6),
    ("~=", Op::Ne, 5, 6),
    ("<", Op::Lt, 5, 6),
    ("<=", Op::Le, 5, 6),
    (">", Op::Gt, 5, 6),
    (">=", Op::Ge, 5, 6),
    // Groups to the right.
    ("..", Op::Concat, 8, 7),
    ("+", Op::Add, 9, 10),
    ("-", Op::Sub, 9, 10),
    ("*", Op::Mul, 11, 12),
    ("/", Op::Div, 11, 12),
    ("%", Op::Mod, 11, 12),
];
/// `not`, `-` and `#` bind tighter than any operator above.
const UNARY: u8 = 13;

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Nil,
    Bool(bool),
    Number(f64),
    Text(String),
    Variable(String),
    Member(Box<Expr>, String),
    Not(Box<Expr>),
    Negate(Box<Expr>),
    Length(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    /// `has(list, value)` or `has(map, key)`
    Has(Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
enum Token<'a> {
    Number(f64),
    Text(&'a str),
    /// Names, keywords and signs.
    Word(&'a str),
}

fn error<T>(at: usize, kind: ConditionErrorKind) -> Result<T, ConditionError> {
    Err(ConditionError { at, kind })
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Length of the number at the start of `text`, read as greedily as Luau does.
fn number_len(text: &[u8]) -> usize {
    let digits = text
        .iter()
        .take_while(|b| b.is_ascii_digit() || **b == b'.');
    let mut len = digits.count();
    if text.get(len).is_some_and(|b| b.eq_ignore_ascii_case(&b'e')) {
        len += 1;
        len += usize::from(text.get(len).is_some_and(|b| matches!(b, b'+' | b'-')));
    }
    len + text[len..].iter().take_while(|b| is_word(**b)).count()
}

fn tokens(source: &str) -> Result<Vec<(usize, Token<'_>)>, ConditionError> {
    use ConditionErrorKind::{Syntax, Unsupported};
    const SIGNS: [&str; 17] = [
        "==", "~=", "<=", ">=", "..", "<", ">", "+", "-", "*", "/", "%", "(", ")", ",", ".", "#",
    ];
    // `--` starts a comment.
    const BEYOND: [&str; 9] = ["--", "//", "...", "[", "{", ":", "^", "`", "::"];
    let bytes = source.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let rest = &source[at..];
        let next_is_digit = bytes.get(at + 1).is_some_and(u8::is_ascii_digit);
        let (token, len) = if byte.is_ascii_whitespace() {
            at += 1;
            continue;
        } else if byte.is_ascii_digit() || (byte == b'.' && next_is_digit) {
            let len = number_len(rest.as_bytes());
            let text = &rest[..len];
            let plain = |b: u8| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-');
            match text.parse() {
                Ok(number) => (Token::Number(number), len),
                // Such as `0xff` and `1_000`.
                _ if !text.bytes().all(plain) => return error(at, Unsupported),
                _ => return error(at, Syntax),
            }
        } else if byte == b'"' || byte == b'\'' {
            let end = rest
                .bytes()
                .skip(1)
                .position(|b| matches!(b, b'\\' | b'\n' | b'\r') || b == byte);
            let Some(end) = end.map(|end| end + 1) else {
                return error(at, Syntax);
            };
            match rest.as_bytes()[end] {
                b'\\' => return error(at + end, Unsupported),
                b'\n' | b'\r' => return error(at, Syntax),
                _ => (Token::Text(&rest[1..end]), end + 1),
            }
        } else if is_word(byte) {
            let len = rest.bytes().take_while(|b| is_word(*b)).count();
            (Token::Word(&rest[..len]), len)
        } else if BEYOND.iter().any(|sign| rest.starts_with(sign)) {
            return error(at, Unsupported);
        } else {
            match SIGNS.iter().find(|sign| rest.starts_with(**sign)) {
                Some(sign) => (Token::Word(sign), sign.len()),
                None => return error(at, Syntax),
            }
        };
        if found.len() == MAX_TOKENS {
            return error(at, Unsupported);
        }
        found.push((at, token));
        at += len;
    }
    Ok(found)
}

struct Parser<'a> {
    tokens: Vec<(usize, Token<'a>)>,
    next: usize,
    end: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn word(&self) -> Option<&'a str> {
        match self.tokens.get(self.next) {
            Some((_, Token::Word(word))) => Some(word),
            _ => None,
        }
    }

    fn take(&mut self, word: &str) -> bool {
        let found = self.word() == Some(word);
        self.next += usize::from(found);
        found
    }

    fn fail<T>(&self, kind: ConditionErrorKind) -> Result<T, ConditionError> {
        error(
            self.tokens.get(self.next).map_or(self.end, |(at, _)| *at),
            kind,
        )
    }

    fn expect(&mut self, word: &str) -> Result<(), ConditionError> {
        if self.take(word) {
            Ok(())
        } else {
            self.fail(ConditionErrorKind::Syntax)
        }
    }

    /// Reads an expression whose operators bind at least as tightly as `least`.
    fn expression(&mut self, least: u8) -> Result<Expr, ConditionError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.fail(ConditionErrorKind::Unsupported);
        }
        let mut left = if self.take("not") {
            Expr::Not(Box::new(self.expression(UNARY)?))
        } else if self.take("-") {
            Expr::Negate(Box::new(self.expression(UNARY)?))
        } else if self.take("#") {
            Expr::Length(Box::new(self.expression(UNARY)?))
        } else {
            self.operand()?
        };
        while let Some(word) = self.word() {
            let operator = OPERATORS.iter().find(|(text, ..)| *text == word);
            let Some((_, op, _, right)) = operator.filter(|(_, _, left, _)| *left >= least) else {
                break;
            };
            self.next += 1;
            left = Expr::Binary(*op, Box::new(left), Box::new(self.expression(*right)?));
        }
        self.depth -= 1;
        Ok(left)
    }

    fn operand(&mut self) -> Result<Expr, ConditionError> {
        let Some((_, token)) = self.tokens.get(self.next).cloned() else {
            return self.fail(ConditionErrorKind::Syntax);
        };
        let word = match token {
            Token::Number(number) => {
                self.next += 1;
                return Ok(Expr::Number(number));
            }
            Token::Text(text) => {
                self.next += 1;
                return Ok(Expr::Text(text.to_owned()));
            }
            Token::Word(word) => word,
        };
        let simple = match word {
            "nil" => Some(Expr::Nil),
            "true" => Some(Expr::Bool(true)),
            "false" => Some(Expr::Bool(false)),
            "if" | "function" => return self.fail(ConditionErrorKind::Unsupported),
            _ => None,
        };
        if let Some(simple) = simple {
            self.next += 1;
            return Ok(simple);
        }
        let name = word.bytes().all(is_word) && !KEYWORDS.contains(&word);
        if word != "(" && !name {
            return self.fail(ConditionErrorKind::Syntax);
        }
        self.next += 1;
        let mut operand = if word == "(" {
            let inner = self.expression(0)?;
            self.expect(")")?;
            inner
        } else if word == "has" && self.take("(") {
            let place = self.expression(0)?;
            self.expect(",")?;
            let wanted = self.expression(0)?;
            self.expect(")")?;
            Expr::Has(Box::new(place), Box::new(wanted))
        } else {
            Expr::Variable(word.to_owned())
        };
        while self.take(".") {
            let member = self.word().filter(|word| word.bytes().all(is_word));
            let Some(member) = member.filter(|word| !KEYWORDS.contains(word)) else {
                return self.fail(ConditionErrorKind::Syntax);
            };
            self.next += 1;
            operand = Expr::Member(Box::new(operand), member.to_owned());
        }
        // A call of anything but `has`; a text right after a name is a call as well.
        let text = matches!(self.tokens.get(self.next), Some((_, Token::Text(_))));
        if text || self.word() == Some("(") {
            return self.fail(ConditionErrorKind::Unsupported);
        }
        Ok(operand)
    }
}

/// A value while computing; numbers are what they are in Luau.
#[derive(Clone, Debug)]
enum Part<'a> {
    Nil,
    Bool(bool),
    Number(f64),
    Text(Cow<'a, str>),
    List(&'a [Value]),
    Map(&'a BTreeMap<String, Value>),
}

#[allow(clippy::cast_precision_loss, reason = "Luau has only 64-bit floats")]
impl<'a> Part<'a> {
    fn of(value: &'a Value) -> Self {
        match value {
            Value::Null => Part::Nil,
            Value::Bool(value) => Part::Bool(*value),
            Value::Int(value) => Part::Number(*value as f64),
            Value::UInt(value) => Part::Number(*value as f64),
            Value::Float(value) => Part::Number(*value),
            Value::Text(value) => Part::Text(Cow::Borrowed(value)),
            Value::List(value) => Part::List(value),
            Value::Map(value) => Part::Map(value),
        }
    }

    fn holds(&self) -> bool {
        !matches!(self, Part::Nil | Part::Bool(false))
    }

    fn type_name(&self) -> &'static str {
        match self {
            Part::Nil => "nil",
            Part::Bool(_) => "bool",
            Part::Number(_) => "number",
            Part::Text(_) => "text",
            Part::List(_) => "list",
            Part::Map(_) => "map",
        }
    }

    /// `None` for lists and maps, which Luau compares by identity.
    #[allow(clippy::float_cmp, reason = "`==` of the language")]
    fn equals(&self, other: &Part<'_>) -> Option<bool> {
        Some(match (self, other) {
            (Part::List(_) | Part::Map(_), _) | (_, Part::List(_) | Part::Map(_)) => return None,
            (Part::Nil, Part::Nil) => true,
            (Part::Bool(a), Part::Bool(b)) => a == b,
            (Part::Number(a), Part::Number(b)) => a == b,
            (Part::Text(a), Part::Text(b)) => a == b,
            _ => false,
        })
    }
}

/// `tostring` of Luau: the shortest digits that read back the same, with an exponent only for
/// very large and very small numbers.
fn number_text(number: f64) -> String {
    if number.is_nan() {
        return "nan".to_owned();
    }
    if number.is_infinite() {
        return if number > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    let mut text = format!("{:e}", number.abs());
    // Between two shortest texts that are equally near, Rust takes the upper one and Luau the
    // even one, which is also what rounding to that many digits gives.
    let decimals = text.find('e').unwrap_or(0).saturating_sub(2);
    let even = format!("{:.decimals$e}", number.abs());
    if even.parse() == Ok(number.abs()) {
        text = even;
    }
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits = mantissa.replace('.', "");
    let digits = digits.as_str();
    let sign = if number.is_sign_negative() { "-" } else { "" };
    let size = usize::try_from(exponent.unsigned_abs()).unwrap_or(0);
    match exponent {
        0..=20 if digits.len() <= size + 1 => format!("{sign}{digits:0<width$}", width = size + 1),
        0..=20 => format!("{sign}{}.{}", &digits[..=size], &digits[size + 1..]),
        -6..=-1 => format!("{sign}0.{}{digits}", "0".repeat(size - 1)),
        _ => format!("{sign}{mantissa}e{exponent:+03}"),
    }
}

fn type_error<T>(what: String) -> Result<T, EvalError> {
    Err(EvalError::Type(what))
}

type Lookup<'a, 'v> = &'a dyn Fn(&str) -> Option<&'v Value>;

fn eval<'v>(expr: &'v Expr, variables: Lookup<'_, 'v>) -> Result<Part<'v>, EvalError> {
    let get = |expr| eval(expr, variables);
    Ok(match expr {
        Expr::Nil => Part::Nil,
        Expr::Bool(value) => Part::Bool(*value),
        Expr::Number(value) => Part::Number(*value),
        Expr::Text(value) => Part::Text(Cow::Borrowed(value)),
        Expr::Variable(name) => {
            let found = variables(name);
            Part::of(found.ok_or_else(|| EvalError::UnknownVariable(name.clone()))?)
        }
        Expr::Member(place, name) => match get(place)? {
            Part::Map(map) => map.get(name).map_or(Part::Nil, Part::of),
            Part::List(_) => Part::Nil,
            other => return type_error(format!("`.{name}` of {}", other.type_name())),
        },
        Expr::Not(value) => Part::Bool(!get(value)?.holds()),
        Expr::Negate(value) => match get(value)? {
            Part::Number(number) => Part::Number(-number),
            other => return type_error(format!("- {}", other.type_name())),
        },
        #[allow(clippy::cast_precision_loss, reason = "lengths are far below 2^53")]
        Expr::Length(value) => match get(value)? {
            Part::Text(text) => Part::Number(text.len() as f64),
            Part::List(list) => Part::Number(list.len() as f64),
            // Luau counts only what is numbered from 1.
            Part::Map(_) => Part::Number(0.0),
            other => return type_error(format!("# {}", other.type_name())),
        },
        Expr::Has(place, wanted) => {
            let (place, wanted) = (get(place)?, get(wanted)?);
            match (&place, &wanted) {
                (Part::List(_) | Part::Map(_), Part::List(_) | Part::Map(_)) => {
                    return type_error(format!("has(…, {})", wanted.type_name()));
                }
                (Part::List(list), _) => {
                    let same = |item| Part::of(item).equals(&wanted) == Some(true);
                    Part::Bool(list.iter().any(same))
                }
                (Part::Map(map), Part::Text(key)) => {
                    Part::Bool(map.get(&**key).is_some_and(|value| *value != Value::Null))
                }
                (Part::Map(_), _) => Part::Bool(false),
                _ => return type_error(format!("has({}, …)", place.type_name())),
            }
        }
        Expr::Binary(op @ (Op::And | Op::Or), left, right) => {
            let left = get(left)?;
            if left.holds() == (*op == Op::And) {
                get(right)?
            } else {
                left
            }
        }
        Expr::Binary(op, left, right) => binary(*op, get(left)?, get(right)?)?,
    })
}

fn binary<'v>(op: Op, left: Part<'v>, right: Part<'v>) -> Result<Part<'v>, EvalError> {
    let sign = OPERATORS.iter().find(|(_, other, ..)| *other == op);
    let sign = sign.map_or("?", |(sign, ..)| sign);
    let wrong = format!("{} {sign} {}", left.type_name(), right.type_name());
    let order = |test: fn(std::cmp::Ordering) -> bool| {
        let order = match (&left, &right) {
            (Part::Number(a), Part::Number(b)) => a.partial_cmp(b),
            (Part::Text(a), Part::Text(b)) => Some(a.cmp(b)),
            _ => return type_error(wrong.clone()),
        };
        // Nothing is before or after "not a number".
        Ok(Part::Bool(order.is_some_and(test)))
    };
    let numbers = |compute: fn(f64, f64) -> f64| match (&left, &right) {
        (Part::Number(a), Part::Number(b)) => Ok(Part::Number(compute(*a, *b))),
        _ => type_error(wrong.clone()),
    };
    let text = |part: &Part<'_>| match part {
        Part::Text(text) => Ok(text.to_string()),
        Part::Number(number) => Ok(number_text(*number)),
        _ => type_error(wrong.clone()),
    };
    match op {
        Op::Eq | Op::Ne => match left.equals(&right) {
            Some(same) => Ok(Part::Bool(same == (op == Op::Eq))),
            None => type_error(wrong.clone()),
        },
        Op::Lt => order(std::cmp::Ordering::is_lt),
        Op::Le => order(std::cmp::Ordering::is_le),
        Op::Gt => order(std::cmp::Ordering::is_gt),
        Op::Ge => order(std::cmp::Ordering::is_ge),
        Op::Add => numbers(|a, b| a + b),
        Op::Sub => numbers(|a, b| a - b),
        Op::Mul => numbers(|a, b| a * b),
        Op::Div => numbers(|a, b| a / b),
        // Not Rust's `%`: the result has the sign of `b`.
        Op::Mod => numbers(|a, b| a - (a / b).floor() * b),
        Op::Concat => Ok(Part::Text(Cow::Owned(text(&left)? + &text(&right)?))),
        // Handled before the right side is computed.
        Op::And | Op::Or => type_error(wrong.clone()),
    }
}

/// A condition ready to be tested again and again.
#[derive(Clone, Debug, PartialEq)]
pub struct Condition(Expr);

impl Condition {
    /// Reads the text of a condition.
    pub fn parse(source: &str) -> Result<Self, ConditionError> {
        let mut parser = Parser {
            tokens: tokens(source)?,
            next: 0,
            end: source.len(),
            depth: 0,
        };
        let expr = parser.expression(0)?;
        if parser.next < parser.tokens.len() {
            return parser.fail(ConditionErrorKind::Syntax);
        }
        Ok(Self(expr))
    }

    /// The variables it uses, so that unknown names are found before the game runs.
    pub fn variables(&self) -> Vec<&str> {
        let mut found = Vec::new();
        let mut open = vec![&self.0];
        while let Some(expr) = open.pop() {
            match expr {
                Expr::Variable(name) => found.push(name.as_str()),
                Expr::Member(a, _) | Expr::Not(a) | Expr::Negate(a) | Expr::Length(a) => {
                    open.push(a)
                }
                Expr::Binary(_, a, b) | Expr::Has(a, b) => open.extend([&**a, b]),
                Expr::Nil | Expr::Bool(_) | Expr::Number(_) | Expr::Text(_) => {}
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Whether the condition holds: any result but `nil` and `false` does.
    pub fn holds<'v>(
        &'v self,
        variables: impl Fn(&str) -> Option<&'v Value>,
    ) -> Result<bool, EvalError> {
        Ok(eval(&self.0, &variables)?.holds())
    }

    /// The result itself, for showing it to the author. Numbers come back as floats.
    pub fn value<'v>(
        &'v self,
        variables: impl Fn(&str) -> Option<&'v Value>,
    ) -> Result<Value, EvalError> {
        Ok(match eval(&self.0, &variables)? {
            Part::Nil => Value::Null,
            Part::Bool(value) => Value::Bool(value),
            Part::Number(value) => Value::Float(value),
            Part::Text(value) => Value::Text(value.into_owned()),
            Part::List(value) => Value::List(value.to_vec()),
            Part::Map(value) => Value::Map(value.clone()),
        })
    }
}
