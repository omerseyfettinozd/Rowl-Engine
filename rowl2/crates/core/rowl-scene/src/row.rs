use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_schema::{ComponentSchema, FieldType, FieldValue, Value};
use rowl_util::Id;

/// The value of one field in the form systems read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Cell {
    Bool(bool),
    Int(i64),
    Float(f64),
    Vec2([f64; 2]),
    Text(Arc<str>),
    Asset(Option<Arc<str>>),
    Id(Option<Id>),
    /// Lists, structs and `any`.
    Json(Value),
}

/// The data of one component of any type. `Component` only gives the descriptor its layout.
#[derive(bevy_ecs::component::Component, Clone, Debug)]
pub(crate) struct Row {
    /// Identity of the component in the scene file.
    pub(crate) id: Id,
    pub(crate) enabled: bool,
    /// The scene's stamp of the last change.
    pub(crate) changed: u64,
    /// One cell per field of the schema, in its order.
    pub(crate) cells: Box<[Cell]>,
    /// Which cells changed since the scene was loaded.
    pub(crate) touched: Box<[bool]>,
}

#[allow(clippy::cast_precision_loss, reason = "a float field rounds")]
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::UInt(n) => Some(*n as f64),
        Value::Float(n) => Some(*n),
        _ => None,
    }
}

impl Cell {
    /// `None` when the value does not have the shape of `kind`; finer checks are the schema's.
    pub(crate) fn from_value(kind: &FieldType, value: &Value) -> Option<Self> {
        Some(match (kind, value) {
            (FieldType::Bool, Value::Bool(value)) => Cell::Bool(*value),
            (FieldType::Int, Value::Int(value)) => Cell::Int(*value),
            (FieldType::Float, value) => Cell::Float(number(value)?),
            (FieldType::Vec2, Value::List(items)) => match items.as_slice() {
                [x, y] => Cell::Vec2([number(x)?, number(y)?]),
                _ => return None,
            },
            (
                FieldType::Text | FieldType::Translated | FieldType::Color | FieldType::Enum,
                Value::Text(text),
            ) => Cell::Text(text.as_str().into()),
            (FieldType::Asset(_), Value::Null) => Cell::Asset(None),
            (FieldType::Asset(_), Value::Text(text)) => Cell::Asset(Some(text.as_str().into())),
            (FieldType::Ref(_) | FieldType::Id, Value::Null) => Cell::Id(None),
            (FieldType::Ref(_) | FieldType::Id, Value::Text(id)) => {
                Cell::Id(Some(id.parse().ok()?))
            }
            (FieldType::List(_), Value::List(_))
            | (FieldType::Struct, Value::Map(_))
            | (FieldType::Any, _) => Cell::Json(value.clone()),
            _ => return None,
        })
    }

    pub(crate) fn to_value(&self) -> Value {
        let text = |text: &str| Value::Text(text.to_owned());
        match self {
            Cell::Bool(value) => Value::Bool(*value),
            Cell::Int(value) => Value::Int(*value),
            Cell::Float(value) => Value::Float(*value),
            Cell::Vec2([x, y]) => Value::List(vec![Value::Float(*x), Value::Float(*y)]),
            Cell::Text(value) => text(value),
            Cell::Asset(value) => value.as_deref().map_or(Value::Null, text),
            Cell::Id(value) => value.map_or(Value::Null, |id| Value::Text(id.to_string())),
            Cell::Json(value) => value.clone(),
        }
    }
}

impl Row {
    /// Takes the place of `old`: what differs from it, or did from the scene, is a change.
    pub(crate) fn follow(&mut self, old: &Row) {
        let cells = self.cells.iter().zip(&old.cells);
        for (touched, ((new, old), before)) in self.touched.iter_mut().zip(cells.zip(&old.touched))
        {
            *touched = *before || new != old;
        }
    }

    /// Builds the row of a component; fields that are missing or do not fit take their default.
    ///
    /// Returns the fields that did not fit as well, as `path: reason`.
    pub(crate) fn new(
        schema: &ComponentSchema,
        id: Id,
        mut data: BTreeMap<String, Value>,
    ) -> (Self, Vec<String>) {
        let problems = schema.check_data(&data);
        if !problems.is_empty() {
            data.retain(|name, value| {
                let field = schema.fields.iter().find(|field| field.name == *name);
                field.is_none_or(|field| field.accepts(value))
            });
        }
        schema.fill(&mut data);
        let cell = |field: &rowl_schema::FieldSchema| {
            let value = data.get(&field.name).unwrap_or(&Value::Null);
            // Filled data that passed the check always has the right shape.
            Cell::from_value(&field.type_name, value).unwrap_or(Cell::Json(Value::Null))
        };
        let row = Self {
            id,
            enabled: true,
            changed: 0,
            cells: schema.fields.iter().map(cell).collect(),
            touched: vec![false; schema.fields.len()].into(),
        };
        (row, problems)
    }
}

/// Rust types that systems read fields as.
pub trait ReadField: FieldValue {
    /// What reading gives; text is borrowed from the component.
    type Out<'a>;

    #[doc(hidden)]
    fn read(cell: CellRef<'_>) -> Option<Self::Out<'_>>;
}

/// Keeps the storage of a field private.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct CellRef<'a>(pub(crate) &'a Cell);

macro_rules! read_field {
    ($($rust:ty => $out:ty: $pattern:pat => $value:expr,)*) => {
        $(impl ReadField for $rust {
            type Out<'a> = $out;

            fn read(cell: CellRef<'_>) -> Option<Self::Out<'_>> {
                match cell.0 {
                    $pattern => Some($value),
                    _ => None,
                }
            }
        })*
    };
}

read_field! {
    bool => bool: Cell::Bool(value) => *value,
    i64 => i64: Cell::Int(value) => *value,
    f64 => f64: Cell::Float(value) => *value,
    [f64; 2] => [f64; 2]: Cell::Vec2(value) => *value,
    String => &'a str: Cell::Text(value) => value,
    Option<String> => Option<&'a str>: Cell::Asset(value) => value.as_deref(),
    Option<Id> => Option<Id>: Cell::Id(value) => *value,
}

impl ReadField for Value {
    type Out<'a> = Value;

    fn read(cell: CellRef<'_>) -> Option<Value> {
        Some(cell.0.to_value())
    }
}
