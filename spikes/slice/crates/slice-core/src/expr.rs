//! Source: copied verbatim from `spikes/storybot/src/expr.rs` (K25 subset evaluator).
//! Subset evaluator for `when` conditions (K25 decision 2).
//!
//! The syntax is a strict subset of Luau expressions, so the same text also runs in Luau.
//! Anything outside the subset is rejected at parse time with `Unsupported`; such a story
//! counts as "scripted" (K25 decision 1). Numbers are f64 like Luau.

use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nil,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<Value>),
    Map(BTreeMap<String, Value>),
}

impl Value {
    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::List(_) | Value::Map(_) => "table",
        }
    }
    pub fn from_json(v: &serde_json::Value) -> Value {
        match v {
            serde_json::Value::Null => Value::Nil,
            serde_json::Value::Bool(b) => Value::Bool(*b),
            serde_json::Value::Number(n) => Value::Num(n.as_f64().unwrap_or(0.0)),
            serde_json::Value::String(s) => Value::Str(s.clone()),
            serde_json::Value::Array(a) => Value::List(a.iter().map(Value::from_json).collect()),
            serde_json::Value::Object(o) => {
                Value::Map(o.iter().map(|(k, v)| (k.clone(), Value::from_json(v))).collect())
            }
        }
    }
    /// Stable byte encoding used for state de-duplication.
    pub fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Value::Nil => out.push(0),
            Value::Bool(b) => out.extend([1, *b as u8]),
            Value::Num(n) => {
                out.push(2);
                out.extend(n.to_bits().to_le_bytes());
            }
            Value::Str(s) => {
                out.push(3);
                out.extend((s.len() as u32).to_le_bytes());
                out.extend(s.as_bytes());
            }
            Value::List(l) => {
                out.push(4);
                out.extend((l.len() as u32).to_le_bytes());
                l.iter().for_each(|v| v.encode(out));
            }
            Value::Map(m) => {
                out.push(5);
                out.extend((m.len() as u32).to_le_bytes());
                for (k, v) in m {
                    out.extend((k.len() as u32).to_le_bytes());
                    out.extend(k.as_bytes());
                    v.encode(out);
                }
            }
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nil => write!(f, "nil"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Num(n) => write!(f, "{n}"),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::List(l) => write!(f, "{l:?}"),
            Value::Map(m) => write!(f, "{m:?}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinOp {
    Add, Sub, Mul, Div, Mod, Concat,
    Eq, Ne, Lt, Le, Gt, Ge,
    And, Or,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Lit(Value),
    /// Variable slot index into the state vector.
    Var(usize),
    /// `map.key`
    Field(Box<Expr>, String),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Len(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    /// `has(list, value)` — the only built-in function.
    Has(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    /// Valid Luau perhaps, but outside the subset: the story becomes "scripted".
    Unsupported(String),
    Syntax(String),
    UnknownVariable(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Unsupported(s) => write!(f, "alt küme dışı: {s}"),
            ParseError::Syntax(s) => write!(f, "sözdizimi: {s}"),
            ParseError::UnknownVariable(s) => write!(f, "bilinmeyen değişken: {s}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Name(String),
    Sym(&'static str),
}

fn lex(src: &str) -> Result<Vec<Tok>, ParseError> {
    let b = src.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    const SYMS: [&str; 23] = [
        "==", "~=", "<=", ">=", "..", "//", "<", ">", "+", "-", "*", "/", "%", "(", ")", ",",
        ".", "#", "[", "]", "{", ":", "^",
    ];
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let s = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                // `1..2` would be concat; the subset does not need that edge case.
                if b[i] == b'.' && i + 1 < b.len() && b[i + 1] == b'.' {
                    break;
                }
                i += 1;
            }
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                i += 1;
                if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                    i += 1;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let t = &src[s..i];
            out.push(Tok::Num(t.parse().map_err(|_| ParseError::Syntax(format!("sayı {t}")))?));
        } else if c == b'"' || c == b'\'' {
            let q = c;
            i += 1;
            let s = i;
            while i < b.len() && b[i] != q {
                if b[i] == b'\\' {
                    return Err(ParseError::Unsupported("metinde kaçış karakteri".into()));
                }
                i += 1;
            }
            if i >= b.len() {
                return Err(ParseError::Syntax("kapanmayan metin".into()));
            }
            out.push(Tok::Str(src[s..i].to_string()));
            i += 1;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Name(src[s..i].to_string()));
        } else {
            let rest = &src[i..];
            match SYMS.iter().find(|s| rest.starts_with(**s)) {
                Some(s) => {
                    out.push(Tok::Sym(s));
                    i += s.len();
                }
                None => return Err(ParseError::Syntax(format!("beklenmeyen karakter {:?}", c as char))),
            }
        }
    }
    Ok(out)
}

struct Parser<'a> {
    toks: Vec<Tok>,
    pos: usize,
    vars: &'a dyn Fn(&str) -> Option<usize>,
}

const RESERVED: [&str; 8] = ["function", "local", "if", "then", "end", "return", "while", "for"];

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Sym(x)) if *x == s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_name(&mut self, s: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Name(x)) if x == s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    // Luau precedence (low → high): or; and; comparison; ..(right); + -; * / %; unary; ^
    fn or(&mut self) -> Result<Expr, ParseError> {
        let mut l = self.and()?;
        while self.eat_name("or") {
            l = Expr::Bin(BinOp::Or, Box::new(l), Box::new(self.and()?));
        }
        Ok(l)
    }
    fn and(&mut self) -> Result<Expr, ParseError> {
        let mut l = self.cmp()?;
        while self.eat_name("and") {
            l = Expr::Bin(BinOp::And, Box::new(l), Box::new(self.cmp()?));
        }
        Ok(l)
    }
    fn cmp(&mut self) -> Result<Expr, ParseError> {
        let mut l = self.concat()?;
        loop {
            let op = [("==", BinOp::Eq), ("~=", BinOp::Ne), ("<=", BinOp::Le), (">=", BinOp::Ge), ("<", BinOp::Lt), (">", BinOp::Gt)]
                .into_iter()
                .find(|(s, _)| self.eat_sym(s));
            match op {
                Some((_, op)) => l = Expr::Bin(op, Box::new(l), Box::new(self.concat()?)),
                None => return Ok(l),
            }
        }
    }
    fn concat(&mut self) -> Result<Expr, ParseError> {
        let l = self.add()?;
        if self.eat_sym("..") {
            return Ok(Expr::Bin(BinOp::Concat, Box::new(l), Box::new(self.concat()?)));
        }
        Ok(l)
    }
    fn add(&mut self) -> Result<Expr, ParseError> {
        let mut l = self.mul()?;
        loop {
            let op = if self.eat_sym("+") {
                BinOp::Add
            } else if self.eat_sym("-") {
                BinOp::Sub
            } else {
                return Ok(l);
            };
            l = Expr::Bin(op, Box::new(l), Box::new(self.mul()?));
        }
    }
    fn mul(&mut self) -> Result<Expr, ParseError> {
        let mut l = self.unary()?;
        loop {
            if self.eat_sym("//") || self.eat_sym("^") {
                return Err(ParseError::Unsupported("tam bölme // ya da üs ^".into()));
            }
            let op = if self.eat_sym("*") {
                BinOp::Mul
            } else if self.eat_sym("/") {
                BinOp::Div
            } else if self.eat_sym("%") {
                BinOp::Mod
            } else {
                return Ok(l);
            };
            l = Expr::Bin(op, Box::new(l), Box::new(self.unary()?));
        }
    }
    fn unary(&mut self) -> Result<Expr, ParseError> {
        if self.eat_name("not") {
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        if self.eat_sym("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        if self.eat_sym("#") {
            return Ok(Expr::Len(Box::new(self.unary()?)));
        }
        self.postfix()
    }
    fn postfix(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.primary()?;
        if matches!(self.peek(), Some(Tok::Sym("^"))) {
            return Err(ParseError::Unsupported("üs ^".into()));
        }
        loop {
            if self.eat_sym(".") {
                match self.peek().cloned() {
                    Some(Tok::Name(n)) => {
                        self.pos += 1;
                        e = Expr::Field(Box::new(e), n);
                    }
                    _ => return Err(ParseError::Syntax("'.' sonrası ad bekleniyordu".into())),
                }
            } else if matches!(self.peek(), Some(Tok::Sym("[" | "(" | ":"))) {
                return Err(ParseError::Unsupported("indeksleme, çağrı ya da yöntem".into()));
            } else {
                return Ok(e);
            }
        }
    }
    fn primary(&mut self) -> Result<Expr, ParseError> {
        let t = self.peek().cloned().ok_or_else(|| ParseError::Syntax("ifade eksik".into()))?;
        self.pos += 1;
        match t {
            Tok::Num(n) => Ok(Expr::Lit(Value::Num(n))),
            Tok::Str(s) => Ok(Expr::Lit(Value::Str(s))),
            Tok::Sym("(") => {
                let e = self.or()?;
                if !self.eat_sym(")") {
                    return Err(ParseError::Syntax("')' eksik".into()));
                }
                Ok(e)
            }
            Tok::Sym("{") => Err(ParseError::Unsupported("tablo kurucu".into())),
            Tok::Sym(s) => Err(ParseError::Syntax(format!("beklenmeyen {s}"))),
            Tok::Name(n) => match n.as_str() {
                "true" => Ok(Expr::Lit(Value::Bool(true))),
                "false" => Ok(Expr::Lit(Value::Bool(false))),
                "nil" => Ok(Expr::Lit(Value::Nil)),
                "has" if self.eat_sym("(") => {
                    let a = self.or()?;
                    if !self.eat_sym(",") {
                        return Err(ParseError::Syntax("has(liste, değer)".into()));
                    }
                    let b = self.or()?;
                    if !self.eat_sym(")") {
                        return Err(ParseError::Syntax("')' eksik".into()));
                    }
                    Ok(Expr::Has(Box::new(a), Box::new(b)))
                }
                _ if RESERVED.contains(&n.as_str()) => Err(ParseError::Unsupported(format!("anahtar sözcük {n}"))),
                _ => match (self.vars)(&n) {
                    Some(i) => Ok(Expr::Var(i)),
                    None => {
                        if matches!(self.peek(), Some(Tok::Sym("(" | "." | ":"))) {
                            // Most likely a Luau library (`string.lower`, `math.max`) or a function.
                            Err(ParseError::Unsupported(format!("Luau kütüphanesi ya da işlev: {n}")))
                        } else {
                            Err(ParseError::UnknownVariable(n))
                        }
                    }
                },
            },
        }
    }
}

/// Variable slots an expression reads.
pub fn reads(e: &Expr, out: &mut Vec<usize>) {
    match e {
        Expr::Lit(_) => {}
        Expr::Var(i) => out.push(*i),
        Expr::Field(a, _) | Expr::Not(a) | Expr::Neg(a) | Expr::Len(a) => reads(a, out),
        Expr::Bin(_, a, b) | Expr::Has(a, b) => {
            reads(a, out);
            reads(b, out);
        }
    }
}

pub fn parse(src: &str, vars: &dyn Fn(&str) -> Option<usize>) -> Result<Expr, ParseError> {
    let mut p = Parser { toks: lex(src)?, pos: 0, vars };
    let e = p.or()?;
    if p.pos != p.toks.len() {
        return Err(ParseError::Syntax(format!("fazla belirteç: {:?}", p.toks[p.pos])));
    }
    Ok(e)
}

/// Runtime error text mirrors the *kind* of Luau error, not its exact wording.
pub type EvalError = String;

fn arith(op: BinOp, a: &Value, b: &Value) -> Result<Value, EvalError> {
    let (Value::Num(x), Value::Num(y)) = (a, b) else {
        return Err(format!("aritmetik: {} ile {}", a.type_name(), b.type_name()));
    };
    Ok(Value::Num(match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        BinOp::Div => x / y,
        // Luau: a % b == a - floor(a/b)*b
        BinOp::Mod => x - (x / y).floor() * y,
        _ => unreachable!(),
    }))
}

fn compare(op: BinOp, a: &Value, b: &Value) -> Result<bool, EvalError> {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => Ok(match op {
            BinOp::Lt => x < y,
            BinOp::Le => x <= y,
            BinOp::Gt => x > y,
            BinOp::Ge => x >= y,
            _ => unreachable!(),
        }),
        (Value::Str(x), Value::Str(y)) => Ok(match op {
            BinOp::Lt => x < y,
            BinOp::Le => x <= y,
            BinOp::Gt => x > y,
            BinOp::Ge => x >= y,
            _ => unreachable!(),
        }),
        _ => Err(format!("karşılaştırma: {} ile {}", a.type_name(), b.type_name())),
    }
}

/// Luau `tostring(number)`: shortest round-trip digits; fixed notation for 1e-7 < |n| < 1e21,
/// otherwise `d.ddde±XX` (at least two exponent digits). Checked by tests/parity.rs.
pub fn num_to_str(n: f64) -> String {
    if n.is_nan() {
        return "nan".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let sign = if n.is_sign_negative() { "-" } else { "" };
    if n == 0.0 {
        return format!("{sign}0");
    }
    let sci = format!("{:e}", n.abs());
    let (mant, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let body = if exp > -7 && exp < 21 {
        if exp >= 0 {
            let int_len = exp as usize + 1;
            if digits.len() <= int_len {
                format!("{digits}{}", "0".repeat(int_len - digits.len()))
            } else {
                format!("{}.{}", &digits[..int_len], &digits[int_len..])
            }
        } else {
            format!("0.{}{digits}", "0".repeat((-exp - 1) as usize))
        }
    } else {
        format!("{mant}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
    };
    format!("{sign}{body}")
}

pub fn eval(e: &Expr, vars: &[Value]) -> Result<Value, EvalError> {
    Ok(match e {
        Expr::Lit(v) => v.clone(),
        Expr::Var(i) => vars[*i].clone(),
        Expr::Field(m, k) => match eval(m, vars)? {
            Value::Map(m) => m.get(k).cloned().unwrap_or(Value::Nil),
            Value::List(_) => Value::Nil,
            other => return Err(format!("alan erişimi: {}", other.type_name())),
        },
        Expr::Not(a) => Value::Bool(!eval(a, vars)?.truthy()),
        Expr::Neg(a) => match eval(a, vars)? {
            Value::Num(n) => Value::Num(-n),
            other => return Err(format!("eksi: {}", other.type_name())),
        },
        Expr::Len(a) => match eval(a, vars)? {
            Value::Str(s) => Value::Num(s.len() as f64),
            Value::List(l) => Value::Num(l.len() as f64),
            // Luau `#` on a hash-only table is 0.
            Value::Map(_) => Value::Num(0.0),
            other => return Err(format!("uzunluk: {}", other.type_name())),
        },
        Expr::Has(l, x) => {
            let x = eval(x, vars)?;
            match eval(l, vars)? {
                Value::List(l) => Value::Bool(l.contains(&x)),
                Value::Map(m) => Value::Bool(matches!(x, Value::Str(ref k) if m.contains_key(k))),
                other => return Err(format!("has: {}", other.type_name())),
            }
        }
        Expr::Bin(op, a, b) => match op {
            BinOp::And => {
                let a = eval(a, vars)?;
                if a.truthy() { eval(b, vars)? } else { a }
            }
            BinOp::Or => {
                let a = eval(a, vars)?;
                if a.truthy() { a } else { eval(b, vars)? }
            }
            BinOp::Eq | BinOp::Ne => {
                let (a, b) = (eval(a, vars)?, eval(b, vars)?);
                // Tables compare by reference in Luau; two variables never alias here,
                // so table == table is false unless it is the same variable. Reject instead.
                if matches!(a, Value::List(_) | Value::Map(_)) || matches!(b, Value::List(_) | Value::Map(_)) {
                    return Err("tablo eşitliği alt küme dışı".into());
                }
                let eq = a == b;
                Value::Bool(if *op == BinOp::Eq { eq } else { !eq })
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                Value::Bool(compare(*op, &eval(a, vars)?, &eval(b, vars)?)?)
            }
            BinOp::Concat => {
                let s = |v: Value| match v {
                    Value::Str(s) => Ok(s),
                    Value::Num(n) => Ok(num_to_str(n)),
                    other => Err(format!("birleştirme: {}", other.type_name())),
                };
                Value::Str(s(eval(a, vars)?)? + &s(eval(b, vars)?)?)
            }
            _ => arith(*op, &eval(a, vars)?, &eval(b, vars)?)?,
        },
    })
}
