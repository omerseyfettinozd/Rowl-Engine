use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use rowl_util::Id;

use crate::component::{ComponentSchema, FieldType};
use crate::types::ComponentType;
use crate::value::Value;

/// A registered component type; valid only for the registry that gave it.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ComponentTypeId(u32);

impl ComponentTypeId {
    /// Position in registration order, for tables indexed by type.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A field found once by name; reading through it needs no name search.
pub struct Field<T> {
    component: ComponentTypeId,
    index: u32,
    kind: PhantomData<fn() -> T>,
}

impl<T> Field<T> {
    /// The component type the field belongs to.
    pub fn component(self) -> ComponentTypeId {
        self.component
    }

    /// Position in [`ComponentSchema::fields`].
    pub fn index(self) -> usize {
        self.index as usize
    }
}

impl<T> Clone for Field<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Field<T> {}

impl<T> fmt::Debug for Field<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Field({}, {})", self.component.0, self.index)
    }
}

/// Rust types a field can be read as.
pub trait FieldValue {
    /// Whether every value of the field type can be read as this type.
    fn reads(kind: &FieldType) -> bool;
}

macro_rules! field_value {
    ($($rust:ty: $pattern:pat,)*) => {
        $(impl FieldValue for $rust {
            fn reads(kind: &FieldType) -> bool {
                matches!(kind, $pattern)
            }
        })*
    };
}

field_value! {
    bool: FieldType::Bool,
    i64: FieldType::Int,
    f64: FieldType::Float,
    [f64; 2]: FieldType::Vec2,
    String: FieldType::Text | FieldType::Translated | FieldType::Color | FieldType::Enum,
    Option<String>: FieldType::Asset(_),
    Option<Id>: FieldType::Ref(_) | FieldType::Id,
    Value: _,
}

/// Why a schema could not be registered or found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegistryError {
    /// The schema contradicts itself; one entry per problem.
    Invalid(ComponentType, Vec<String>),
    /// The type is registered already.
    Duplicate(ComponentType),
    /// No such type.
    UnknownComponent(String),
    /// The type has no such field.
    UnknownField(ComponentType, String),
    /// The field has another type than the one asked for.
    WrongType(ComponentType, String, FieldType),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::Invalid(name, problems) => {
                write!(
                    f,
                    "component `{name}` has a bad schema: {}",
                    problems.join("; ")
                )
            }
            RegistryError::Duplicate(name) => write!(f, "component `{name}` is registered twice"),
            RegistryError::UnknownComponent(name) => {
                write!(f, "component `{name}` is not registered")
            }
            RegistryError::UnknownField(name, field) => {
                write!(f, "component `{name}` has no field `{field}`")
            }
            RegistryError::WrongType(name, field, kind) => {
                write!(f, "field `{field}` of component `{name}` is `{kind}`")
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// Every known component type. Built-in and mod schemas enter through the same door.
#[derive(Clone, Debug, Default)]
pub struct SchemaRegistry {
    schemas: Vec<ComponentSchema>,
    names: BTreeMap<ComponentType, ComponentTypeId>,
}

impl SchemaRegistry {
    /// Adds a schema after checking it.
    pub fn register(&mut self, schema: ComponentSchema) -> Result<ComponentTypeId, RegistryError> {
        let name = schema.type_name.clone();
        let problems = schema.check();
        if !problems.is_empty() {
            return Err(RegistryError::Invalid(name, problems));
        }
        if self.names.contains_key(&name) {
            return Err(RegistryError::Duplicate(name));
        }
        let id = ComponentTypeId(u32::try_from(self.schemas.len()).unwrap_or(u32::MAX));
        self.schemas.push(schema);
        self.names.insert(name, id);
        Ok(id)
    }

    /// Finds a type by name.
    pub fn lookup(&self, name: &str) -> Result<ComponentTypeId, RegistryError> {
        name.parse::<ComponentType>()
            .ok()
            .and_then(|name| self.names.get(&name).copied())
            .ok_or_else(|| RegistryError::UnknownComponent(name.to_owned()))
    }

    /// The schema of a type; `None` for an id of another registry.
    pub fn get(&self, id: ComponentTypeId) -> Option<&ComponentSchema> {
        self.schemas.get(id.index())
    }

    /// Finds a field and checks that it can be read as `T`.
    pub fn field<T: FieldValue>(
        &self,
        component: &str,
        name: &str,
    ) -> Result<Field<T>, RegistryError> {
        let id = self.lookup(component)?;
        let schema = &self.schemas[id.index()];
        let found = (0u32..).zip(&schema.fields).find(|(_, f)| f.name == name);
        let Some((index, field)) = found else {
            let component = schema.type_name.clone();
            return Err(RegistryError::UnknownField(component, name.to_owned()));
        };
        if !T::reads(&field.type_name) {
            return Err(RegistryError::WrongType(
                schema.type_name.clone(),
                name.to_owned(),
                field.type_name.clone(),
            ));
        }
        Ok(Field {
            component: id,
            index,
            kind: PhantomData,
        })
    }

    /// Every schema in registration order.
    pub fn iter(&self) -> impl Iterator<Item = (ComponentTypeId, &ComponentSchema)> {
        (0u32..).map(ComponentTypeId).zip(&self.schemas)
    }

    /// Components that are required but not registered, as (who, what). Ask once all are in.
    pub fn missing_requirements(&self) -> Vec<(&ComponentType, &ComponentType)> {
        self.schemas
            .iter()
            .flat_map(|s| s.requires.iter().map(move |r| (&s.type_name, r)))
            .filter(|(_, required)| !self.names.contains_key(*required))
            .collect()
    }
}
