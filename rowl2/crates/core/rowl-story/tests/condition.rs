//! What conditions mean and how wrong ones fail. `rowl-script` compares them with Luau.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_schema::Value;
use rowl_story::{Condition, ConditionErrorKind, EvalError};

fn variables() -> BTreeMap<String, Value> {
    let text = |text: &str| Value::Text(text.into());
    BTreeMap::from([
        ("gold".into(), Value::Int(10)),
        ("big".into(), Value::UInt(u64::MAX)),
        ("met".into(), Value::Bool(true)),
        ("name".into(), text("Ayaz")),
        ("bag".into(), Value::List(vec![text("key"), Value::Int(3)])),
        (
            "love".into(),
            Value::Map(BTreeMap::from([
                ("margot".into(), Value::Float(5.5)),
                ("none".into(), Value::Null),
            ])),
        ),
    ])
}

#[track_caller]
fn value(source: &str) -> Result<Value, EvalError> {
    let variables = variables();
    let condition = Condition::parse(source).unwrap_or_else(|e| panic!("{source}: {e}"));
    condition.value(|name| variables.get(name))
}

#[test]
fn conditions_compute_as_written() {
    for (source, expected) in [
        ("gold >= 10 and met", true),
        ("love.margot >= 5", true),
        ("love.nobody == nil", true),
        (r#"has(bag, "key")"#, true),
        ("has(bag, 3.0)", true),
        ("has(bag, 'map')", false),
        ("has(love, 'margot') and not has(love, 'none')", true),
        ("has(love, 3)", false),
        ("#bag == 2 and #love == 0 and #name == 4", true),
        ("1 + 2 * 3 == 7 and (1 + 2) * 3 == 9", true),
        ("10 - 4 - 3 == 3 and 2 - -1 == 3", true),
        ("-7 % 3 == 2 and 7 % -3 == -2", true),
        ("'a' .. 1 .. 2.5 == 'a12.5'", true),
        ("not met == false", true),
        ("not (gold < 5) and gold <= 10 and gold > 9", true),
        ("(false or nil and met) ~= nil", false),
        ("'Z' < 'a' and 'a' <= 'a'", true),
        (".5 + 5. == 5.5 and 1e2 == 100", true),
        ("big > 1.8e19", true),
        ("0/0 == 0/0", false),
        ("0/0 >= 0", false),
    ] {
        assert!(
            matches!(value(source), Ok(Value::Bool(b)) if b == expected),
            "{source}"
        );
    }
    // Only `nil` and `false` do not hold.
    let variables = variables();
    let holds = |source: &str| {
        let condition = Condition::parse(source).unwrap();
        condition.holds(|name| variables.get(name)).unwrap()
    };
    assert!(holds("0") && holds("''") && holds("bag") && !holds("nil") && !holds("not met"));
    assert_eq!(value("love.none or 'x'"), Ok(Value::Text("x".into())));
    assert_eq!(value("bag"), Ok(variables["bag"].clone()));
    assert_eq!(value("love"), Ok(variables["love"].clone()));
    assert_eq!(value("nil"), Ok(Value::Null));
    // The right side does not run when the left one decides.
    assert_eq!(value("met or missing"), Ok(Value::Bool(true)));
    assert_eq!(value("not met and missing"), Ok(Value::Bool(false)));
}

#[test]
fn numbers_turn_into_text_like_in_luau() {
    for (number, text) in [
        ("1e20", "100000000000000000000"),
        ("1e21", "1e+21"),
        ("1.5e300", "1.5e+300"),
        ("0.000001", "0.000001"),
        ("1.5e-7", "1.5e-07"),
        ("-1e-7", "-1e-07"),
        ("0.1 + 0.2", "0.30000000000000004"),
        ("1648554580242666.25", "1648554580242666.2"),
        ("-120", "-120"),
        ("-0", "-0"),
        ("1/0", "inf"),
        ("-1/0", "-inf"),
    ] {
        assert_eq!(
            value(&format!("'' .. ({number})")),
            Ok(Value::Text(text.into()))
        );
    }
}

#[test]
fn wrong_types_are_errors() {
    for (source, what) in [
        ("gold + name", "number + text"),
        ("'5' * 2", "text * number"),
        ("gold < nil", "number < nil"),
        ("name >= 1", "text >= number"),
        ("bag == bag", "list == list"),
        ("love ~= 1", "map ~= number"),
        ("met .. 'x'", "bool .. text"),
        ("-name", "- text"),
        ("#gold", "# number"),
        ("gold.x", "`.x` of number"),
        ("love.none.x", "`.x` of nil"),
        ("has(gold, 1)", "has(number, …)"),
        ("has(bag, love)", "has(…, map)"),
    ] {
        assert_eq!(value(source), Err(EvalError::Type(what.into())), "{source}");
    }
    let unknown = value("golld > 1").unwrap_err();
    assert_eq!(unknown.to_string(), "no variable is named `golld`");
    assert_eq!(
        value("gold.x").unwrap_err().to_string(),
        "cannot compute `.x` of number"
    );
}

#[test]
fn unreadable_conditions_say_where_and_why() {
    use ConditionErrorKind::{Syntax, Unsupported};
    for (source, at, kind) in [
        ("", 0, Syntax),
        ("gold >", 6, Syntax),
        ("gold gold", 5, Syntax),
        ("(gold", 5, Syntax),
        ("gold = 1", 5, Syntax),
        ("gold != 1", 5, Syntax),
        ("1..2", 0, Syntax),
        ("1e", 0, Syntax),
        ("'open", 0, Syntax),
        ("'a\nb'", 0, Syntax),
        ("'a'.x", 3, Syntax),
        ("love.end", 5, Syntax),
        ("love.'x'", 5, Syntax),
        ("and", 0, Syntax),
        ("has(bag)", 7, Syntax),
        ("has(bag, 1", 10, Syntax),
        ("ş", 0, Syntax),
        ("0x10", 0, Unsupported),
        ("1_000", 0, Unsupported),
        ("gold -- why", 5, Unsupported),
        ("gold // 2", 5, Unsupported),
        ("gold ^ 2", 5, Unsupported),
        ("bag[1]", 3, Unsupported),
        ("{} ", 0, Unsupported),
        ("name:upper()", 4, Unsupported),
        ("math.max(1, 2)", 8, Unsupported),
        ("f'x'", 1, Unsupported),
        (r"'a\n'", 2, Unsupported),
        ("if met then 1 else 2", 0, Unsupported),
        ("`x`", 0, Unsupported),
    ] {
        let error = Condition::parse(source).unwrap_err();
        assert_eq!((error.at, error.kind), (at, kind), "{source}");
    }
    let error = Condition::parse("1 +").unwrap_err();
    assert_eq!(
        error.to_string(),
        "condition is not an expression, at byte 3"
    );
    let error = Condition::parse("1 ^ 2").unwrap_err();
    assert_eq!(
        error.to_string(),
        "condition needs the script engine, at byte 2"
    );
}

#[test]
fn size_has_a_limit() {
    let nested = |depth| format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
    assert!(Condition::parse(&nested(31)).is_ok());
    assert!(Condition::parse(&nested(32)).is_err());
    assert!(Condition::parse(&"not ".repeat(100_000)).is_err());
    // 512 tokens: 256 numbers with 255 signs between them, and one more sign in front.
    let long = |numbers| format!("-{}", vec!["1"; numbers].join("+"));
    assert_eq!(value(&long(256)), Ok(Value::Float(254.0)));
    let error = Condition::parse(&long(257)).unwrap_err();
    assert_eq!(error.kind, ConditionErrorKind::Unsupported);
}

#[test]
fn the_variables_are_known_before_it_runs() {
    let condition = Condition::parse("not b.x and has(c, -a) or #b == 'd' .. 1").unwrap();
    assert_eq!(condition.variables(), ["a", "b", "c"]);
}
