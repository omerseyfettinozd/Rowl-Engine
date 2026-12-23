//! Every built-in component schema must be usable and canonical.
#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rowl_schema::{ComponentSchema, Document, FieldSchema, FieldType, SchemaRegistry};

fn every_field<'a>(fields: &'a [FieldSchema], out: &mut Vec<&'a FieldSchema>) {
    for field in fields {
        out.push(field);
        every_field(&field.fields, out);
    }
}

#[test]
fn built_in_schemas_are_valid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../schemas");
    let mut schemas = BTreeMap::new();
    let mut registry = SchemaRegistry::default();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            let bytes = fs::read(&path).unwrap();
            let schema = ComponentSchema::from_json(&bytes).unwrap();
            let name = schema.type_name.as_str().to_owned();
            assert_eq!(path.file_stem().unwrap().to_str(), Some(name.as_str()));
            assert_eq!(schema.check(), [""; 0], "{name}");
            assert!(schema.extra.is_empty(), "{name}: {:?}", schema.extra);
            let text = String::from_utf8(bytes).unwrap();
            assert_eq!(String::from_utf8(schema.to_json()).unwrap(), text, "{name}");
            registry.register(schema.clone()).unwrap();
            let mut data = BTreeMap::new();
            schema.fill(&mut data);
            assert_eq!(schema.check_data(&data), [""; 0], "{name}");
            let published = jsonschema::validator_for(&schema.to_json_schema()).unwrap();
            assert!(
                published.is_valid(&serde_json::to_value(&data).unwrap()),
                "{name}"
            );
            schemas.insert(name, schema);
        }
    }
    assert_eq!(schemas.len(), 11);
    assert_eq!(registry.missing_requirements(), []);
    for (name, schema) in &schemas {
        let mut fields = Vec::new();
        every_field(&schema.fields, &mut fields);
        for field in fields {
            let at = format!("{name}: {}", field.name);
            assert!(field.extra.is_empty(), "{at}: {:?}", field.extra);
            assert!(field.label.is_some(), "{at} has no label");
            let starts_null = matches!(
                field.type_name,
                FieldType::Asset(_) | FieldType::Ref(_) | FieldType::Any
            );
            assert!(
                field.default.is_some() || starts_null || field.name.ends_with("id"),
                "{at} has no default"
            );
        }
    }
}
