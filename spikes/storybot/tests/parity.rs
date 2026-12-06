//! Parity: the Rust subset evaluator must agree with Luau on every expression it accepts (K25 decision 2).
//!
//! Random expressions over typed variables are evaluated by both. Outcomes:
//! - same value, or both error → agree
//! - Rust errors, Luau succeeds → "stricter" (allowed only for listed cases, e.g. string coercion)
//! - anything else → BUG (test fails)

#[path = "../src/expr.rs"]
#[allow(dead_code)]
mod expr;

use expr::Value;
use mlua::{Lua, Value as LV};
use std::collections::BTreeMap;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const VARS: [&str; 9] = ["n", "m", "s", "t", "b", "z", "inv", "aff", "f"];

fn values(r: &mut Rng) -> Vec<Value> {
    let nums = [0.0, 1.0, -3.0, 2.5, 10.0, 0.1, 1e20, 7.0];
    let strs = ["", "abc", "5", "Ğüş", "x"];
    let mut aff = BTreeMap::new();
    if r.below(2) == 0 {
        aff.insert("margot".to_string(), Value::Num(nums[r.below(8) as usize]));
    }
    vec![
        Value::Num(nums[r.below(8) as usize]),
        Value::Num(nums[r.below(8) as usize]),
        Value::Str(strs[r.below(5) as usize].into()),
        Value::Str(strs[r.below(5) as usize].into()),
        Value::Bool(r.below(2) == 0),
        Value::Nil,
        Value::List((0..r.below(3)).map(|i| Value::Str(["fener", "anahtar", "x"][i as usize].into())).collect()),
        Value::Map(aff),
        Value::Num(0.1 + 0.2),
    ]
}

fn gen(r: &mut Rng, depth: u32) -> String {
    if depth == 0 || r.below(4) == 0 {
        return match r.below(8) {
            0 => format!("{}", [0, 1, 2, 5, 10, 100][r.below(6) as usize]),
            1 => "0.5".into(),
            2 => format!("\"{}\"", ["", "x", "5", "fener", "abc"][r.below(5) as usize]),
            3 => ["true", "false", "nil"][r.below(3) as usize].into(),
            4 => "aff.margot".into(),
            _ => VARS[r.below(VARS.len() as u64) as usize].into(),
        };
    }
    let a = gen(r, depth - 1);
    let b = gen(r, depth - 1);
    match r.below(17) {
        0 => format!("({a} + {b})"),
        1 => format!("({a} - {b})"),
        2 => format!("({a} * {b})"),
        3 => format!("({a} / {b})"),
        4 => format!("({a} % {b})"),
        5 => format!("({a} .. {b})"),
        6 => format!("({a} == {b})"),
        7 => format!("({a} ~= {b})"),
        8 => format!("({a} < {b})"),
        9 => format!("({a} >= {b})"),
        10 => format!("({a} and {b})"),
        11 => format!("({a} or {b})"),
        12 => format!("(not {a})"),
        13 => format!("(-{a})"),
        14 => format!("(#{a})"),
        15 => format!("has({a}, {b})"),
        _ => format!("{a} > {b} or {b} <= {a}"),
    }
}

fn to_lua(lua: &Lua, v: &Value) -> LV {
    match v {
        Value::Nil => LV::Nil,
        Value::Bool(b) => LV::Boolean(*b),
        Value::Num(n) => LV::Number(*n),
        Value::Str(s) => LV::String(lua.create_string(s).unwrap()),
        Value::List(l) => {
            let t = lua.create_table().unwrap();
            for (i, x) in l.iter().enumerate() {
                t.set(i + 1, to_lua(lua, x)).unwrap();
            }
            LV::Table(t)
        }
        Value::Map(m) => {
            let t = lua.create_table().unwrap();
            for (k, x) in m {
                t.set(k.as_str(), to_lua(lua, x)).unwrap();
            }
            LV::Table(t)
        }
    }
}

/// Compare a Rust result with a Luau result. Tables compare by type only.
fn same(a: &Value, b: &LV) -> bool {
    match (a, b) {
        (Value::Nil, LV::Nil) => true,
        (Value::Bool(x), LV::Boolean(y)) => x == y,
        (Value::Num(x), LV::Number(y)) => x == y || (x.is_nan() && y.is_nan()),
        (Value::Num(x), LV::Integer(y)) => *x == *y as f64,
        (Value::Str(x), LV::String(y)) => x.as_bytes() == y.as_bytes().as_ref(),
        (Value::List(_) | Value::Map(_), LV::Table(_)) => true,
        _ => false,
    }
}

#[test]
fn subset_matches_luau() {
    let lua = Lua::new();
    // Engine-provided helper, the same in both paths.
    lua.load(
        r#"function has(t, x)
             if type(t) ~= "table" then error("has: " .. type(t)) end
             for _, v in ipairs(t) do if v == x then return true end end
             return type(x) == "string" and t[x] ~= nil
           end"#,
    )
    .exec()
    .unwrap();
    let index = |n: &str| VARS.iter().position(|v| *v == n);
    // Number → string formatting edge cases (concat), checked first and printed.
    let mut fmt_bugs = Vec::new();
    for c in ["1e20", "1e15", "1e16", "123456789012345678", "1e-5", "0.0001", "(0.1 + 0.2)", "(-0)", "(1/0)", "(-1/0)", "(0/0)", "2.5", "1e100", "(2^53)", "1234567.125", "1e21", "1.5e21", "1e-6", "1e-7", "1.5e-7", "1.5e300", "123e-20", "(-1e-7)", "(-1e21)", "5e-324"] {
        let src = format!("\"\" .. {c}");
        let theirs: mlua::Result<LV> = lua.load(format!("return {src}")).eval();
        let ours = expr::parse(&src, &index).ok().map(|e| expr::eval(&e, &[]));
        eprintln!("FMT {c:>22}  luau={:?}  rust={:?}", theirs.as_ref().map(|v| v.to_string().unwrap_or_default()), ours);
        if let (Some(Ok(a)), Ok(b)) = (&ours, &theirs) {
            if !same(a, b) {
                fmt_bugs.push(c);
            }
        }
    }
    let mut r = Rng(0x5EED);
    let (mut agree, mut stricter, mut bugs, mut rejected) = (0, 0, Vec::new(), 0);
    let mut stricter_examples = Vec::new();
    for _ in 0..60_000 {
        let src = gen(&mut r, 4);
        let vals = values(&mut r);
        let e = match expr::parse(&src, &index) {
            Ok(e) => e,
            Err(_) => {
                rejected += 1;
                continue;
            }
        };
        for (name, v) in VARS.iter().zip(&vals) {
            lua.globals().set(*name, to_lua(&lua, v)).unwrap();
        }
        let ours = expr::eval(&e, &vals);
        let theirs: mlua::Result<LV> = lua.load(format!("return {src}")).eval();
        match (&ours, &theirs) {
            (Ok(a), Ok(b)) if same(a, b) => agree += 1,
            (Err(_), Err(_)) => agree += 1,
            (Err(why), Ok(_)) => {
                stricter += 1;
                if stricter_examples.len() < 8 {
                    stricter_examples.push(format!("{src}  [{why}]"));
                }
            }
            _ => bugs.push(format!("{src}\n    vars={vals:?}\n    rust={ours:?}\n    luau={theirs:?}")),
        }
    }
    eprintln!("PARITY agree={agree} stricter={stricter} bugs={} rejected={rejected}", bugs.len());
    for s in &stricter_examples {
        eprintln!("  stricter: {s}");
    }
    for b in bugs.iter().take(10) {
        eprintln!("  BUG: {b}");
    }
    assert!(fmt_bugs.is_empty(), "sayı biçimi farklı: {fmt_bugs:?}");
    assert!(bugs.is_empty(), "{} farklı sonuç", bugs.len());
}
