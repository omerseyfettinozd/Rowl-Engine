use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::value::Value;

/// The text does not name a component, variable or field type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TypeError(pub(crate) &'static str);

impl fmt::Display for TypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for TypeError {}

/// How long a variable lives.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// Stored in each save.
    #[default]
    Game,
    /// Stored in the player profile, shared by all saves.
    Persistent,
}

/// What the player sees of an option whose condition fails.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IfFalse {
    /// Nothing.
    #[default]
    Hidden,
    /// The option, but it cannot be chosen.
    Locked,
}

/// A component type name such as `author.mod.kind`.
///
/// 2 to 8 parts joined by dots, at most 128 bytes; a part is a lowercase letter followed by
/// lowercase letters, digits, `_` or `-`.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct ComponentType(String);

impl ComponentType {
    /// Returns the full name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ComponentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ComponentType {
    type Error = TypeError;

    fn try_from(text: String) -> Result<Self, TypeError> {
        let part = |part: &str| {
            part.starts_with(|c: char| c.is_ascii_lowercase())
                && part
                    .bytes()
                    .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
        };
        let parts = text.split('.').count();
        if text.len() <= 128 && (2..=8).contains(&parts) && text.split('.').all(part) {
            Ok(Self(text))
        } else {
            Err(TypeError("invalid component type name"))
        }
    }
}

impl From<ComponentType> for String {
    fn from(name: ComponentType) -> Self {
        name.0
    }
}

impl FromStr for ComponentType {
    type Err = TypeError;

    fn from_str(text: &str) -> Result<Self, TypeError> {
        text.to_owned().try_into()
    }
}

/// The declared type of a variable, written as `int` or `map<string,list<int>>`.
#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(try_from = "String", into = "String")]
pub enum VarType {
    /// `bool`
    Bool,
    /// `int`, 64 signed bits
    Int,
    /// `float`; an integer value is accepted too
    Float,
    /// `string`
    Text,
    /// `list<T>`
    List(Box<VarType>),
    /// `map<string,T>`
    Map(Box<VarType>),
}

const MAX_TYPE_DEPTH: usize = 8;

impl VarType {
    /// Tells whether `value` may be stored in a variable of this type.
    pub fn accepts(&self, value: &Value) -> bool {
        match (self, value) {
            (VarType::Bool, Value::Bool(_))
            | (VarType::Int, Value::Int(_))
            | (VarType::Float, Value::Int(_) | Value::UInt(_))
            | (VarType::Text, Value::Text(_)) => true,
            (VarType::Float, Value::Float(number)) => number.is_finite(),
            (VarType::List(item), Value::List(values)) => values.iter().all(|v| item.accepts(v)),
            (VarType::Map(item), Value::Map(values)) => values.values().all(|v| item.accepts(v)),
            _ => false,
        }
    }

    fn parse(text: &str, depth: usize) -> Result<Self, TypeError> {
        if depth > MAX_TYPE_DEPTH {
            return Err(TypeError("variable type is nested too deeply"));
        }
        let inner = |prefix: &str| text.strip_prefix(prefix)?.strip_suffix('>');
        Ok(match text {
            "bool" => VarType::Bool,
            "int" => VarType::Int,
            "float" => VarType::Float,
            "string" => VarType::Text,
            _ => {
                if let Some(item) = inner("list<") {
                    VarType::List(Box::new(Self::parse(item, depth + 1)?))
                } else if let Some(item) = inner("map<string,") {
                    VarType::Map(Box::new(Self::parse(item, depth + 1)?))
                } else {
                    return Err(TypeError("unknown variable type"));
                }
            }
        })
    }
}

impl fmt::Display for VarType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VarType::Bool => f.write_str("bool"),
            VarType::Int => f.write_str("int"),
            VarType::Float => f.write_str("float"),
            VarType::Text => f.write_str("string"),
            VarType::List(item) => write!(f, "list<{item}>"),
            VarType::Map(item) => write!(f, "map<string,{item}>"),
        }
    }
}

impl FromStr for VarType {
    type Err = TypeError;

    fn from_str(text: &str) -> Result<Self, TypeError> {
        Self::parse(text, 0)
    }
}

impl TryFrom<String> for VarType {
    type Error = TypeError;

    fn try_from(text: String) -> Result<Self, TypeError> {
        text.parse()
    }
}

impl From<VarType> for String {
    fn from(kind: VarType) -> Self {
        kind.to_string()
    }
}
