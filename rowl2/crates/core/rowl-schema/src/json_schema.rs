use serde_json::{Map, Value as Json, json};

use crate::component::{ComponentSchema, FieldSchema, FieldType};

const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Accepts what `FieldSchema::check_value` accepts, except that a JSON Schema `integer`
/// also allows `1.0`.
fn value_schema(field: &FieldSchema, kind: &FieldType) -> Json {
    match kind {
        FieldType::Bool => json!({"type": "boolean"}),
        FieldType::Int => json!({"type": "integer", "minimum": i64::MIN, "maximum": i64::MAX}),
        FieldType::Float => json!({"type": "number"}),
        FieldType::Text | FieldType::Translated => json!({"type": "string"}),
        FieldType::Color => {
            json!({"type": "string", "pattern": "^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$"})
        }
        FieldType::Vec2 => {
            json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2})
        }
        FieldType::Enum => json!({"enum": field.values}),
        FieldType::Struct => object_schema(&field.fields),
        FieldType::Any => json!({}),
        FieldType::Asset(_) => json!({"type": ["string", "null"], "pattern": r"^asset:[\s\S]"}),
        FieldType::Ref(_) | FieldType::Id => json!({"type": ["string", "null"], "format": "uuid"}),
        FieldType::List(item) => json!({"type": "array", "items": value_schema(field, item)}),
    }
}

/// Unknown members stay allowed, and none is required: a missing one takes its default.
fn object_schema(fields: &[FieldSchema]) -> Json {
    let mut properties = Map::new();
    for field in fields {
        let mut schema = value_schema(field, &field.type_name);
        if let (Json::Object(schema), Some(default)) = (&mut schema, &field.default) {
            schema.insert("default".to_owned(), json!(default));
        }
        properties.insert(field.name.clone(), schema);
    }
    json!({"type": "object", "properties": properties})
}

impl ComponentSchema {
    /// The standard JSON Schema of the component's data, for editors and other outside tools.
    pub fn to_json_schema(&self) -> Json {
        let mut schema = object_schema(&self.fields);
        schema["$schema"] = json!(DIALECT);
        schema["title"] = json!(self.type_name);
        schema
    }
}
