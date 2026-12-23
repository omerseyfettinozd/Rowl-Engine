//! Contract tests for component schemas.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_schema::{ComponentSchema, Document, FieldType, Value};

fn schema(fields: &str) -> ComponentSchema {
    let text = format!(
        r#"{{"format":"rowl.component-schema/1","type":"a.b","version":1,"label":"L","fields":[{fields}]}}"#
    );
    ComponentSchema::from_json(text.as_bytes()).unwrap()
}

fn data(json: &str) -> BTreeMap<String, Value> {
    serde_json::from_str(json).unwrap()
}

#[test]
fn field_types_have_one_spelling() {
    for t in [
        "bool",
        "int",
        "float",
        "string",
        "text",
        "color",
        "vec2",
        "enum",
        "struct",
        "any",
        "asset:image",
        "ref:scene",
        "list<list<ref:object>>",
    ] {
        assert_eq!(t.parse::<FieldType>().unwrap().to_string(), t);
    }
    let nested =
        |n: usize| format!("{}int{}", "list<".repeat(n), ">".repeat(n)).parse::<FieldType>();
    assert!(nested(8).is_ok() && nested(9).is_err());
    for t in [
        "",
        "Bool",
        "asset:",
        "asset:Image",
        "ref",
        "ref:a b",
        "list<>",
        "list<int",
        "map<string,int>",
    ] {
        assert!(t.parse::<FieldType>().is_err(), "{t}");
    }
}

#[test]
fn values_are_checked_against_their_type() {
    let id = "\"3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b\"";
    for (kind, good, bad) in [
        ("bool", vec!["true"], vec!["1", "null"]),
        (
            "int",
            vec!["-1"],
            vec!["1.0", "\"1\"", "18446744073709551615"],
        ),
        ("float", vec!["1", "1.5"], vec!["\"1\"", "null"]),
        ("string", vec!["\"\""], vec!["null", "1"]),
        ("text", vec!["\"a\""], vec!["null"]),
        (
            "color",
            vec!["\"#ffCC00\"", "\"#ffcc0080\""],
            vec!["\"ffcc00\"", "\"#ffcc0\"", "\"#ffcc0g\""],
        ),
        (
            "vec2",
            vec!["[1, 2.5]"],
            vec!["[1]", "[1,2,3]", "[1,\"2\"]"],
        ),
        ("any", vec!["null", "[1]"], vec![]),
        (
            "asset:image",
            vec!["null", "\"asset:a.png\""],
            vec!["\"a.png\"", "\"asset:\"", "1"],
        ),
        ("ref:scene", vec!["null", id], vec!["\"x\"", "1"]),
        ("list<int>", vec!["[]", "[1]"], vec!["1", "[1.5]"]),
    ] {
        let s = schema(&format!(r#"{{"name":"x","type":"{kind}"}}"#));
        assert_eq!(s.check(), [""; 0], "{kind}");
        for v in good {
            assert_eq!(
                s.check_data(&data(&format!("{{\"x\":{v}}}"))),
                [""; 0],
                "{kind} {v}"
            );
        }
        for v in bad {
            assert_eq!(
                s.check_data(&data(&format!("{{\"x\":{v}}}"))).len(),
                1,
                "{kind} {v}"
            );
        }
    }
}

#[test]
fn nested_problems_have_their_path() {
    let s = schema(
        r#"{"name":"options","type":"list<struct>","fields":[{"name":"mode","type":"enum","values":["hidden","locked"]}]}"#,
    );
    assert_eq!(s.check(), [""; 0]);
    let found = s.check_data(&data(
        r#"{"options":[{"mode":"locked"},{"mode":"x","new":1}],"unknown":1}"#,
    ));
    assert_eq!(found, ["options[1].mode: does not fit `enum`"]);
    assert_eq!(ComponentSchema::from_json(&s.to_json()).unwrap(), s);
}

#[test]
fn bad_declarations_are_found() {
    for (fields, path) in [
        (r#"{"name":"X","type":"int"}"#, "X: "),
        (
            r#"{"name":"x","type":"int"},{"name":"x","type":"int"}"#,
            "x: declared twice",
        ),
        (r#"{"name":"x","type":"enum"}"#, "x: `values`"),
        (r#"{"name":"x","type":"int","values":["a"]}"#, "x: `values`"),
        (r#"{"name":"x","type":"list<struct>"}"#, "x: `fields`"),
        (
            r#"{"name":"x","type":"int","default":"1"}"#,
            "x: does not fit",
        ),
        (
            r#"{"name":"s","type":"struct","fields":[{"name":"x","type":"enum"}]}"#,
            "s.x: ",
        ),
    ] {
        let found = schema(fields).check();
        assert!(
            found.len() == 1 && found[0].starts_with(path),
            "{fields}: {found:?}"
        );
    }
    let mut s = schema("");
    s.version = 0;
    s.requires = vec![s.type_name.clone()];
    assert_eq!(s.check().len(), 2);
}
