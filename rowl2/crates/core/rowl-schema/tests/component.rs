//! Contract tests for component schemas.
#![deny(unsafe_code)]

use std::collections::BTreeMap;

use rowl_schema::{ComponentSchema, Document, FieldType, RegistryError, SchemaRegistry, Value};
use rowl_util::Id;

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
        ("id", vec!["null", id], vec!["\"x\"", "1"]),
        ("list<int>", vec!["[]", "[1]"], vec!["1", "[1.5]"]),
    ] {
        let s = schema(&format!(r#"{{"name":"x","type":"{kind}"}}"#));
        assert_eq!(s.check(), [""; 0], "{kind}");
        let published = jsonschema::options()
            .should_validate_formats(true)
            .build(&s.to_json_schema())
            .unwrap();
        let outside =
            |v: &str| published.is_valid(&serde_json::from_str(&format!("{{\"x\":{v}}}")).unwrap());
        for v in good {
            assert!(outside(v), "{kind} {v}");
            assert_eq!(
                s.check_data(&data(&format!("{{\"x\":{v}}}"))),
                [""; 0],
                "{kind} {v}"
            );
        }
        for v in bad {
            assert!(!outside(v) || v == "1.0", "{kind} {v}");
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

#[test]
fn missing_fields_take_their_values() {
    let s = schema(
        r#"{"name":"n","type":"int","default":7},{"name":"c","type":"color"},{"name":"e","type":"enum","values":["p","q"]},{"name":"r","type":"ref:scene"},{"name":"v","type":"vec2"},{"name":"s","type":"struct","fields":[{"name":"x","type":"bool"}]},{"name":"l","type":"list<struct>","fields":[{"name":"y","type":"string"}]}"#,
    );
    let mut filled = data(r#"{"l":[{"z":1}],"new":2}"#);
    s.fill(&mut filled);
    assert_eq!(
        filled,
        data(
            r##"{"n":7,"c":"#ffffff","e":"p","r":null,"v":[0.0,0.0],"s":{"x":false},"l":[{"y":"","z":1}],"new":2}"##
        )
    );
    assert_eq!(s.check_data(&filled), [""; 0]);
    // Values of the wrong shape are left for `check_data` to report.
    let wrong = data(r#"{"s":[{}],"l":[[{}],{}],"n":[]}"#);
    let mut kept = wrong.clone();
    s.fill(&mut kept);
    assert_eq!((&kept["s"], &kept["n"]), (&wrong["s"], &wrong["n"]));
    let expected = data(r#"{"l":[[{}],{"y":""}]}"#);
    assert_eq!(kept["l"], expected["l"]);
    let mut set = data(r#"{"n":1}"#);
    s.fill(&mut set);
    assert_eq!(set["n"], Value::Int(1));
}

#[test]
fn the_registry_finds_types_and_fields_once() {
    let mut registry = SchemaRegistry::default();
    let first = schema(r#"{"name":"a","type":"vec2"},{"name":"b","type":"ref:scene"}"#);
    let id = registry.register(first.clone()).unwrap();
    assert!(matches!(
        registry.register(first.clone()),
        Err(RegistryError::Duplicate(_))
    ));
    assert!(matches!(
        registry.register(schema(r#"{"name":"x","type":"enum"}"#)),
        Err(RegistryError::Invalid(_, problems)) if problems.len() == 1
    ));
    let mut second = schema("");
    second.type_name = "a.c".parse().unwrap();
    second.requires = vec!["a.b".parse().unwrap(), "a.missing".parse().unwrap()];
    let second_id = registry.register(second).unwrap();
    assert_eq!((id.index(), second_id.index()), (0, 1));
    assert_eq!(registry.lookup("a.b"), Ok(id));
    assert_eq!(registry.get(id), Some(&first));
    assert_eq!(
        registry.iter().map(|(id, _)| id).collect::<Vec<_>>(),
        [id, second_id]
    );
    let missing = registry.missing_requirements();
    assert_eq!(missing.len(), 1);
    assert_eq!(
        (missing[0].0.as_str(), missing[0].1.as_str()),
        ("a.c", "a.missing")
    );

    let field = registry.field::<Option<Id>>("a.b", "b").unwrap();
    assert_eq!((field.component(), field.index()), (id, 1));
    assert_eq!(format!("{field:?}"), "Field(0, 1)");
    assert_eq!(registry.field::<[f64; 2]>("a.b", "a").unwrap().index(), 0);
    assert!(registry.field::<Value>("a.b", "a").is_ok());
    assert!(matches!(
        registry.field::<f64>("a.b", "a"),
        Err(RegistryError::WrongType(..))
    ));
    assert!(matches!(
        registry.field::<f64>("a.b", "z"),
        Err(RegistryError::UnknownField(..))
    ));
    let message = |e: RegistryError| e.to_string();
    let wrong = registry.field::<f64>("a.b", "a").unwrap_err();
    assert_eq!(message(wrong), "field `a` of component `a.b` is `vec2`");
    let twice = registry.register(first).unwrap_err();
    assert_eq!(message(twice), "component `a.b` is registered twice");
    for unknown in ["a.z", "not a name"] {
        assert!(matches!(
            registry.field::<f64>(unknown, "a"),
            Err(RegistryError::UnknownComponent(_))
        ));
    }
}
