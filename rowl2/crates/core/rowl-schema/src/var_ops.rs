use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use crate::types::{TypeError, VarType};
use crate::value::Value;

/// A change of one variable, as the story writes it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VarOp {
    /// `set`: any type.
    Set,
    /// `add`: int and float.
    Add,
    /// `sub`: int and float.
    Sub,
    /// `toggle`: bool; the value is not used.
    Toggle,
    /// `push`: adds to the end of a list.
    Push,
    /// `remove`: the first equal item of a list, or the entry `key` of a map.
    Remove,
    /// `set_key`: the entry `key` of a map.
    SetKey,
}

const NAMES: [(&str, VarOp); 7] = [
    ("set", VarOp::Set),
    ("add", VarOp::Add),
    ("sub", VarOp::Sub),
    ("toggle", VarOp::Toggle),
    ("push", VarOp::Push),
    ("remove", VarOp::Remove),
    ("set_key", VarOp::SetKey),
];

impl VarOp {
    /// Every operation by the name that stories and scripts call it.
    pub const ALL: [(&'static str, VarOp); 7] = NAMES;
}

impl FromStr for VarOp {
    type Err = TypeError;

    fn from_str(text: &str) -> Result<Self, TypeError> {
        let found = NAMES.iter().find(|(name, _)| *name == text);
        found
            .map(|(_, op)| *op)
            .ok_or(TypeError("unknown variable operation"))
    }
}

/// Why a variable was left as it was.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum VarOpError {
    /// The operation does not exist for this type.
    WrongType(VarOp, VarType),
    /// The operand does not fit the variable.
    WrongValue(VarOp, VarType),
}

impl fmt::Display for VarOpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (VarOpError::WrongType(op, kind) | VarOpError::WrongValue(op, kind)) = self;
        let name = NAMES.iter().find(|(_, other)| other == op);
        let name = name.map_or("", |(name, _)| name);
        match self {
            VarOpError::WrongType(..) => write!(f, "`{name}` does not work on `{kind}`"),
            VarOpError::WrongValue(..) => write!(f, "value of `{name}` does not fit `{kind}`"),
        }
    }
}

impl std::error::Error for VarOpError {}

impl VarType {
    /// `value` as this type stores it: integers in a float variable become floats.
    /// `None` when it does not fit.
    pub fn store(&self, value: &Value) -> Option<Value> {
        self.accepts(value).then(|| self.normal(value))
    }

    #[allow(clippy::cast_precision_loss, reason = "a float variable rounds")]
    fn normal(&self, value: &Value) -> Value {
        match (self, value) {
            (VarType::Float, Value::Int(n)) => Value::Float(*n as f64),
            (VarType::Float, Value::UInt(n)) => Value::Float(*n as f64),
            (VarType::List(item), Value::List(values)) => {
                Value::List(values.iter().map(|v| item.normal(v)).collect())
            }
            (VarType::Map(item), Value::Map(values)) => {
                let normal = |(key, v): (&String, &Value)| (key.clone(), item.normal(v));
                Value::Map(values.iter().map(normal).collect())
            }
            _ => value.clone(),
        }
    }

    /// Carries a value of another type over, for saves made before the author changed the type.
    ///
    /// A list or map converts only if every item does.
    pub fn convert(&self, value: &Value) -> Option<Value> {
        if let Some(stored) = self.store(value) {
            return Some(stored);
        }
        match (self, value) {
            (VarType::Bool, Value::Int(0)) => Some(Value::Bool(false)),
            (VarType::Bool, Value::Int(1)) => Some(Value::Bool(true)),
            (VarType::Bool, Value::Text(text)) => text.parse().ok().map(Value::Bool),
            (VarType::Int, Value::Bool(value)) => Some(Value::Int(i64::from(*value))),
            (VarType::Int, Value::Float(number)) => whole(*number),
            (VarType::Int, Value::Text(text)) => match text.parse() {
                Ok(number) => Some(Value::Int(number)),
                Err(_) => whole(text.parse().ok()?),
            },
            (VarType::Float, Value::Text(text)) => {
                let number: f64 = text.parse().ok()?;
                number.is_finite().then_some(Value::Float(number))
            }
            (VarType::Text, Value::Bool(value)) => Some(Value::Text(value.to_string())),
            (VarType::Text, Value::Int(number)) => Some(Value::Text(number.to_string())),
            (VarType::Text, Value::UInt(number)) => Some(Value::Text(number.to_string())),
            (VarType::Text, Value::Float(number)) => Some(Value::Text(number.to_string())),
            (VarType::List(item), Value::List(values)) => {
                let converted: Option<Vec<_>> = values.iter().map(|v| item.convert(v)).collect();
                converted.map(Value::List)
            }
            (VarType::Map(item), Value::Map(values)) => {
                let convert = |(key, v): (&String, &Value)| Some((key.clone(), item.convert(v)?));
                let converted: Option<BTreeMap<_, _>> = values.iter().map(convert).collect();
                converted.map(Value::Map)
            }
            _ => None,
        }
    }

    /// Applies `op` to `current`, a value this type has stored.
    ///
    /// Integers stop at their limits instead of wrapping around, so gold never turns negative.
    pub fn apply(
        &self,
        current: &mut Value,
        op: VarOp,
        key: &str,
        value: &Value,
    ) -> Result<(), VarOpError> {
        let wrong_value = || VarOpError::WrongValue(op, self.clone());
        let operand = |kind: &VarType| kind.store(value).ok_or_else(wrong_value);
        match (op, self, &mut *current) {
            (VarOp::Set, _, _) => *current = operand(self)?,
            (VarOp::Toggle, VarType::Bool, Value::Bool(on)) => *on = !*on,
            (VarOp::Add | VarOp::Sub, VarType::Int, Value::Int(number)) => {
                let Value::Int(by) = operand(self)? else {
                    return Err(wrong_value());
                };
                *number = match op {
                    VarOp::Add => number.saturating_add(by),
                    _ => number.saturating_sub(by),
                };
            }
            (VarOp::Add | VarOp::Sub, VarType::Float, Value::Float(number)) => {
                let Value::Float(by) = operand(self)? else {
                    return Err(wrong_value());
                };
                let sum = if op == VarOp::Add {
                    *number + by
                } else {
                    *number - by
                };
                *number = sum.clamp(f64::MIN, f64::MAX);
            }
            (VarOp::Push, VarType::List(item), Value::List(items)) => items.push(operand(item)?),
            (VarOp::Remove, VarType::List(item), Value::List(items)) => {
                let gone = operand(item)?;
                if let Some(index) = items.iter().position(|other| *other == gone) {
                    items.remove(index);
                }
            }
            (VarOp::Remove, VarType::Map(_), Value::Map(entries)) => {
                entries.remove(key);
            }
            (VarOp::SetKey, VarType::Map(item), Value::Map(entries)) => {
                entries.insert(key.to_owned(), operand(item)?);
            }
            _ => return Err(VarOpError::WrongType(op, self.clone())),
        }
        Ok(())
    }
}

/// The integer part of a number, if 64 bits can hold it.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the range is checked and the fraction is meant to go"
)]
fn whole(number: f64) -> Option<Value> {
    // `i64::MAX as f64` rounds up to 2^63, which no longer fits.
    let fits = number >= i64::MIN as f64 && number < i64::MAX as f64;
    fits.then_some(Value::Int(number as i64))
}
