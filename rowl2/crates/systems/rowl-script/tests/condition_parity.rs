//! Conditions computed by `rowl-story` must agree with Luau on whatever it accepts.
//!
//! Only one difference is allowed: `rowl-story` may refuse what Luau computes, for text used as
//! a number and for comparing lists.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use mlua::Lua;
use rowl_schema::Value;
use rowl_story::{Condition, ConditionErrorKind, EvalError};

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 16) % u64::try_from(limit).unwrap()).unwrap()
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

const TEXTS: [&str; 6] = ["", "abc", "5", "Ğüş", "x", "key"];

fn variables(r: &mut Random) -> BTreeMap<&'static str, Value> {
    const NUMBERS: [f64; 8] = [0.0, 1.0, -3.0, 2.5, 10.0, 0.1, 1e20, 1e-7];
    let mut love = BTreeMap::new();
    if r.below(2) == 0 {
        love.insert("margot".to_owned(), Value::Float(NUMBERS[r.below(8)]));
    }
    let bag = ["lamp", "key", "x"].map(|item| Value::Text(item.into()));
    BTreeMap::from([
        ("n", Value::Float(NUMBERS[r.below(8)])),
        ("m", Value::Int(i64::try_from(r.below(20)).unwrap() - 10)),
        ("s", Value::Text(r.pick(&TEXTS).into())),
        ("t", Value::Text(r.pick(&TEXTS).into())),
        ("b", Value::Bool(r.below(2) == 0)),
        ("bag", Value::List(bag[..r.below(4)].to_vec())),
        ("love", Value::Map(love)),
    ])
}

/// Parentheses are rare, so that the binding of operators is tested as well.
fn expression(r: &mut Random, depth: usize) -> String {
    const SIGNS: [&str; 14] = [
        "+", "-", "*", "/", "%", "..", "==", "~=", "<", "<=", ">", ">=", "and", "or",
    ];
    if depth == 0 || r.below(5) == 0 {
        return match r.below(4) {
            0 => r
                .pick(&["0", "1", "2.5", "100", ".5", "3.", "1e2", "7e-3"])
                .to_owned(),
            1 => format!("\"{}\"", r.pick(&TEXTS)),
            2 => r
                .pick(&["true", "false", "nil", "love.margot", "love.x"])
                .to_owned(),
            _ => r.pick(&["n", "m", "s", "t", "b", "bag", "love"]).to_owned(),
        };
    }
    let a = expression(r, depth - 1);
    match r.below(12) {
        0 => format!("not {a}"),
        1 => format!("- {a}"),
        2 => format!("#{a}"),
        3 => format!("({a})"),
        4 => format!("({a}).margot"),
        5 => format!("has({a}, {})", expression(r, depth - 1)),
        _ => {
            let sign = r.pick(&SIGNS);
            format!("{a} {sign} {}", expression(r, depth - 1))
        }
    }
}

fn to_luau(lua: &Lua, value: &Value) -> mlua::Value {
    match value {
        Value::Bool(value) => mlua::Value::Boolean(*value),
        Value::Int(value) => mlua::Value::Number(f64::from(i32::try_from(*value).unwrap())),
        Value::Float(value) => mlua::Value::Number(*value),
        Value::Text(value) => mlua::Value::String(lua.create_string(value).unwrap()),
        Value::List(items) => {
            let items = items.iter().map(|item| to_luau(lua, item));
            mlua::Value::Table(lua.create_sequence_from(items).unwrap())
        }
        Value::Map(items) => {
            let items = items
                .iter()
                .map(|(key, item)| (key.as_str(), to_luau(lua, item)));
            mlua::Value::Table(lua.create_table_from(items).unwrap())
        }
        Value::Null | Value::UInt(_) => mlua::Value::Nil,
    }
}

fn same(ours: &Value, luau: &mlua::Value) -> bool {
    match (ours, luau) {
        (Value::Null, mlua::Value::Nil) => true,
        (Value::Bool(a), mlua::Value::Boolean(b)) => a == b,
        (Value::Float(a), mlua::Value::Number(b)) => {
            a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
        }
        (Value::Float(a), mlua::Value::Integer(b)) => format!("{a}") == b.to_string(),
        (Value::Text(a), mlua::Value::String(b)) => *b.as_bytes() == *a.as_bytes(),
        (Value::List(a), mlua::Value::Table(b)) => a.len() == b.raw_len(),
        (Value::Map(a), mlua::Value::Table(b)) => {
            a.keys().all(|key| b.contains_key(key.as_str()).unwrap())
        }
        _ => false,
    }
}

fn engine() -> Lua {
    let lua = Lua::new();
    let has = r#"function has(place, wanted)
        if type(place) ~= "table" then error("has") end
        for _, item in ipairs(place) do if item == wanted then return true end end
        return type(wanted) == "string" and place[wanted] ~= nil
    end"#;
    lua.load(has).exec().unwrap();
    lua
}

#[test]
fn both_agree_on_random_conditions() {
    let lua = engine();
    let mut r = Random(0x5EED);
    let (mut agreed, mut computed, mut stricter) = (0, 0, 0);
    for _ in 0..60_000 {
        let source = expression(&mut r, 4);
        let variables = variables(&mut r);
        let condition = Condition::parse(&source).unwrap_or_else(|e| panic!("{source}: {e}"));
        for (name, value) in &variables {
            lua.globals().set(*name, to_luau(&lua, value)).unwrap();
        }
        let ours = condition.value(|name| variables.get(name));
        let luau: mlua::Result<mlua::Value> = lua.load(format!("return {source}")).eval();
        let allowed = |what: &str| {
            ["text", "list", "map"]
                .iter()
                .any(|kind| what.contains(kind))
        };
        match (&ours, &luau) {
            (Ok(a), Ok(b)) if same(a, b) => {
                agreed += 1;
                computed += 1;
            }
            (Err(_), Err(_)) => agreed += 1,
            (Err(EvalError::Type(what)), Ok(_)) if allowed(what) => stricter += 1,
            _ => panic!("{source}\n{variables:?}\nours: {ours:?}\nLuau: {luau:?}"),
        }
    }
    println!("agreed {agreed}, of these computed {computed}, stricter {stricter}");
    assert!(computed > 15_000 && stricter < 6_000);
}

#[test]
fn numbers_become_the_same_text() {
    let lua = engine();
    let mut r = Random(7);
    let mut numbers: Vec<f64> = vec![0.0, -0.0, 1e21, 1e-6, 1e-7, 9.999e-7, 5e-324];
    numbers.extend([f64::MAX, f64::INFINITY, f64::NAN]);
    for _ in 0..20_000 {
        r.below(2);
        numbers.push(f64::from_bits(r.0));
        numbers.push(f64::from(i32::try_from(r.below(2_000_000)).unwrap()) / 1000.0);
    }
    let condition = Condition::parse("'' .. n").unwrap();
    let luau: mlua::Function = lua.load("function(n) return '' .. n end").eval().unwrap();
    for number in numbers {
        let value = Value::Float(number);
        let ours = condition.value(|_| Some(&value)).unwrap();
        assert_eq!(ours, Value::Text(luau.call(number).unwrap()), "{number:e}");
    }
}

/// Whatever is refused as no expression must be refused by Luau too, and nothing is accepted
/// that Luau refuses.
#[test]
fn both_agree_on_what_an_expression_is() {
    const PIECES: [&str; 36] = [
        "n", "love", "margot", "has", "1", "2.5", ".5", "1e", "e3", "..", ".", "...", "+", "-",
        "*", "/", "==", "=", "~=", "~", "<", "(", ")", ",", "#", "not", "and", "end", "nil", "'a'",
        "\"", "\\", "\n", " ", "x7", "0x",
    ];
    let lua = engine();
    let mut r = Random(99);
    let mut accepted = 0;
    for _ in 0..60_000 {
        let source: String = (0..=r.below(6)).map(|_| r.pick(&PIECES)).collect();
        // The parentheses keep a line break or a comment from ending the statement early.
        let code = format!("return ({source}\n)");
        let valid = lua.load(code).into_function().is_ok();
        match Condition::parse(&source) {
            Ok(_) => {
                accepted += 1;
                assert!(valid, "Luau refuses {source:?}");
            }
            Err(error) if error.kind == ConditionErrorKind::Syntax => {
                // A closing one of its own would end ours: `1) + (2`.
                assert!(!valid || source.contains(')'), "Luau accepts {source:?}");
            }
            Err(_) => {}
        }
    }
    assert!(accepted > 1_000, "{accepted}");
}
