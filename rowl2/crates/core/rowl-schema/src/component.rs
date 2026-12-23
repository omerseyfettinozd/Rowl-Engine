use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use rowl_util::Id;
use serde::de::{Error, IgnoredAny, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::doc::{Document, FORMAT_KEY, read_document, write_document};
use crate::error::DocError;
use crate::kinds::Kind;
use crate::object::object;
use crate::types::{ComponentType, TypeError};
use crate::value::{UniqueKeys, Value, read_unique};

object! {
    /// `schemas/<name>.json`: the description of one component type, built in or from a mod.
    ComponentSchema = ComponentSchema {
        /// The component type it describes.
        type_name "type": ComponentType = required,
        /// Raised when old data needs a migration.
        version "version": u32 = required,
        /// Key of the translated name.
        label "label": String = required,
        /// Icon name in the editor.
        icon "icon": Option<String> = omit(None),
        /// Group in the editor's component menu.
        category "category": Option<String> = omit(None),
        /// Components that must be on the same object.
        requires "requires": Vec<ComponentType> = omit(Vec::<ComponentType>::new()),
        /// Fields in the order the inspector shows them.
        fields "fields": Vec<FieldSchema> = required,
        /// Scripts by step, such as `1->2`.
        migrations "migrations": BTreeMap<String, String> = omit_map,
    }
}

object! {
    /// One field of a component, or of a `struct` field.
    FieldSchema {
        /// Key in the component data.
        name "name": String = required,
        /// Type of the value.
        type_name "type": FieldType = required,
        /// Key of the translated name.
        label "label": Option<String> = omit(None),
        /// Value of a missing field; without it the type's own empty value is used.
        default "default": Option<Value> = omit(None),
        /// The choices of an `enum`.
        values "values": Vec<String> = omit(Vec::<String>::new()),
        /// The members of a `struct`.
        fields "fields": Vec<FieldSchema> = omit(Vec::<FieldSchema>::new()),
        /// A change during play is stored in saves.
        saved "saved": bool = omit(false),
        /// Hints for the inspector only.
        inspector "inspector": BTreeMap<String, Value> = omit_map,
    }
}

/// The type of a component field, written as `bool`, `asset:image` or `list<ref:scene>`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "String", into = "String")]
pub enum FieldType {
    /// `bool`
    Bool,
    /// `int`, 64 signed bits
    Int,
    /// `float`; an integer value is accepted too
    Float,
    /// `string`, not translated
    Text,
    /// `text`, translated by its content id
    Translated,
    /// `color`, `#rrggbb` or `#rrggbbaa`
    Color,
    /// `vec2`, a list of two numbers
    Vec2,
    /// `enum`, one of the field's `values`
    Enum,
    /// `struct`, with the field's `fields`
    Struct,
    /// `any`, a value whose type depends on something else, such as a variable
    Any,
    /// `id`, the identity of the value itself; `null` until the editor gives one
    Id,
    /// `asset:<kind>`, text such as `asset:images/a.png`; `null` when not chosen yet
    Asset(String),
    /// `ref:<kind>`, an id; `null` when not chosen yet
    Ref(String),
    /// `list<T>`
    List(Box<FieldType>),
}

const SIMPLE: [(&str, FieldType); 11] = [
    ("bool", FieldType::Bool),
    ("int", FieldType::Int),
    ("float", FieldType::Float),
    ("string", FieldType::Text),
    ("text", FieldType::Translated),
    ("color", FieldType::Color),
    ("vec2", FieldType::Vec2),
    ("enum", FieldType::Enum),
    ("struct", FieldType::Struct),
    ("any", FieldType::Any),
    ("id", FieldType::Id),
];
const MAX_DEPTH: usize = 8;

fn is_word(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

impl FieldType {
    fn parse(text: &str, depth: usize) -> Result<Self, TypeError> {
        if depth > MAX_DEPTH {
            return Err(TypeError("field type is nested too deeply"));
        }
        if let Some((_, simple)) = SIMPLE.iter().find(|(name, _)| *name == text) {
            return Ok(simple.clone());
        }
        let list = text.strip_prefix("list<").and_then(|t| t.strip_suffix('>'));
        match (list, text.split_once(':')) {
            (Some(item), _) => Ok(FieldType::List(Box::new(Self::parse(item, depth + 1)?))),
            (None, Some(("asset", kind))) if is_word(kind) => Ok(FieldType::Asset(kind.to_owned())),
            (None, Some(("ref", kind))) if is_word(kind) => Ok(FieldType::Ref(kind.to_owned())),
            _ => Err(TypeError("unknown field type")),
        }
    }

    /// The type of the items for a list, the type itself otherwise.
    pub fn innermost(&self) -> &FieldType {
        match self {
            FieldType::List(item) => item.innermost(),
            other => other,
        }
    }
}

impl fmt::Display for FieldType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FieldType::Asset(kind) => write!(f, "asset:{kind}"),
            FieldType::Ref(kind) => write!(f, "ref:{kind}"),
            FieldType::List(item) => write!(f, "list<{item}>"),
            simple => {
                let name = SIMPLE.iter().find(|(_, kind)| kind == simple);
                f.write_str(name.map_or("", |(name, _)| name))
            }
        }
    }
}

impl FromStr for FieldType {
    type Err = TypeError;

    fn from_str(text: &str) -> Result<Self, TypeError> {
        Self::parse(text, 0)
    }
}

impl TryFrom<String> for FieldType {
    type Error = TypeError;

    fn try_from(text: String) -> Result<Self, TypeError> {
        text.parse()
    }
}

impl From<FieldType> for String {
    fn from(kind: FieldType) -> Self {
        kind.to_string()
    }
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| matches!(hex.len(), 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl FieldSchema {
    /// A field with only a name and a type, for descriptions built in code.
    pub fn new(name: impl Into<String>, type_name: FieldType) -> Self {
        Self {
            name: name.into(),
            type_name,
            label: None,
            default: None,
            values: Vec::new(),
            fields: Vec::new(),
            saved: false,
            inspector: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }

    /// Whether `value` fits the field.
    pub fn accepts(&self, value: &Value) -> bool {
        let mut problems = Vec::new();
        self.check_value(&self.type_name, value, "", &mut problems);
        problems.is_empty()
    }

    /// Collects what is wrong with `value`, as `path: reason`.
    fn check_value(&self, kind: &FieldType, value: &Value, path: &str, out: &mut Vec<String>) {
        let number = |v: &Value| match v {
            Value::Int(_) | Value::UInt(_) => true,
            Value::Float(x) => x.is_finite(),
            _ => false,
        };
        let fits = match (kind, value) {
            (FieldType::Any, _)
            | (FieldType::Bool, Value::Bool(_))
            | (FieldType::Int, Value::Int(_))
            | (FieldType::Text | FieldType::Translated, Value::Text(_))
            | (FieldType::Asset(_) | FieldType::Ref(_) | FieldType::Id, Value::Null) => true,
            (FieldType::Float, value) => number(value),
            (FieldType::Color, Value::Text(text)) => is_color(text),
            (FieldType::Vec2, Value::List(items)) => items.len() == 2 && items.iter().all(number),
            (FieldType::Enum, Value::Text(text)) => self.values.contains(text),
            (FieldType::Asset(_), Value::Text(text)) => {
                text.strip_prefix("asset:").is_some_and(|p| !p.is_empty())
            }
            (FieldType::Ref(_) | FieldType::Id, Value::Text(text)) => text.parse::<Id>().is_ok(),
            (FieldType::List(item), Value::List(items)) => {
                for (index, value) in items.iter().enumerate() {
                    self.check_value(item, value, &format!("{path}[{index}]"), out);
                }
                true
            }
            (FieldType::Struct, Value::Map(members)) => {
                check_members(&self.fields, members, path, out);
                true
            }
            _ => false,
        };
        if !fits {
            out.push(format!("{path}: does not fit `{kind}`"));
        }
    }
}

/// Unknown members are not reported: they may come from a newer schema and must survive.
fn check_members(
    fields: &[FieldSchema],
    data: &BTreeMap<String, Value>,
    path: &str,
    out: &mut Vec<String>,
) {
    for field in fields {
        if let Some(value) = data.get(&field.name) {
            let path = if path.is_empty() {
                field.name.clone()
            } else {
                format!("{path}.{}", field.name)
            };
            field.check_value(&field.type_name, value, &path, out);
        }
    }
}

/// What does not fit in `data`, as `path: reason`; see [`ComponentSchema::check_data`].
pub fn check_fields(fields: &[FieldSchema], data: &BTreeMap<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    check_members(fields, data, "", &mut out);
    out
}

/// Checks the declarations themselves; recursion is bounded by the depth limit of the JSON reader.
fn check_declarations(fields: &[FieldSchema], path: &str, out: &mut Vec<String>) {
    let mut names = BTreeSet::new();
    for field in fields {
        let path = format!("{path}{}", field.name);
        if !is_word(&field.name) {
            out.push(format!("{path}: not a valid field name"));
        }
        if !names.insert(&field.name) {
            out.push(format!("{path}: declared twice"));
        }
        let innermost = field.type_name.innermost();
        if (*innermost == FieldType::Enum) == field.values.is_empty() {
            out.push(format!(
                "{path}: `values` belongs to an enum, which needs it"
            ));
        }
        if (*innermost == FieldType::Struct) == field.fields.is_empty() {
            out.push(format!(
                "{path}: `fields` belongs to a struct, which needs it"
            ));
        }
        if let Some(default) = &field.default {
            field.check_value(&field.type_name, default, &path, out);
        }
        check_declarations(&field.fields, &format!("{path}."), out);
    }
}

/// The value of a field without a default: the plainest one that fits.
fn empty_value(field: &FieldSchema) -> Value {
    match &field.type_name {
        FieldType::Bool => Value::Bool(false),
        FieldType::Int => Value::Int(0),
        FieldType::Float => Value::Float(0.0),
        FieldType::Text | FieldType::Translated => Value::Text(String::new()),
        FieldType::Color => Value::Text("#ffffff".to_owned()),
        FieldType::Vec2 => Value::List(vec![Value::Float(0.0), Value::Float(0.0)]),
        FieldType::Enum => Value::Text(field.values.first().cloned().unwrap_or_default()),
        FieldType::Struct => Value::Map(BTreeMap::new()),
        FieldType::Any | FieldType::Id | FieldType::Asset(_) | FieldType::Ref(_) => Value::Null,
        FieldType::List(_) => Value::List(Vec::new()),
    }
}

/// Gives every missing member of `data` its value; see [`ComponentSchema::fill`].
pub fn fill_fields(fields: &[FieldSchema], data: &mut BTreeMap<String, Value>) {
    for field in fields {
        let value = data
            .entry(field.name.clone())
            .or_insert_with(|| field.default.clone().unwrap_or_else(|| empty_value(field)));
        fill_value(field, &field.type_name, value);
    }
}

fn fill_value(field: &FieldSchema, kind: &FieldType, value: &mut Value) {
    match (kind, value) {
        (FieldType::Struct, Value::Map(members)) => fill_fields(&field.fields, members),
        (FieldType::List(item), Value::List(items)) => {
            items
                .iter_mut()
                .for_each(|value| fill_value(field, item, value));
        }
        _ => {}
    }
}

impl ComponentSchema {
    /// Gives every missing field its value, inside structs too; present ones are not touched.
    pub fn fill(&self, data: &mut BTreeMap<String, Value>) {
        fill_fields(&self.fields, data);
    }

    /// What is wrong with the schema itself, as `path: reason`; empty when it can be used.
    pub fn check(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.version == 0 {
            out.push("version: starts at 1".to_owned());
        }
        if self.requires.contains(&self.type_name) {
            out.push("requires: a component cannot require itself".to_owned());
        }
        check_declarations(&self.fields, "", &mut out);
        out
    }

    /// What does not fit in the data of a component, as `path: reason`.
    ///
    /// Missing fields take their default and unknown ones are kept, so neither is reported.
    pub fn check_data(&self, data: &BTreeMap<String, Value>) -> Vec<String> {
        check_fields(&self.fields, data)
    }
}
