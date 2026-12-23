use std::fmt;

use rowl_schema::ComponentType;
use rowl_util::{Coded, ErrorCode, Id, Severity};

/// What went wrong with the scene; the rest of it goes on working.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SceneError {
    /// An object with this id is live already.
    DuplicateObject(Id),
    /// The object already has a component of this type; the second one was left out.
    DuplicateComponent(Id, ComponentType),
    /// The component's type is not registered; the component was left out.
    UnknownComponent(Id, ComponentType),
    /// A field did not fit its schema and took its default: component and `path: reason`.
    BadField(Id, String),
    /// The parent of this object is missing or below it; the object stands alone.
    BadParent(Id),
    /// The object is not live any more.
    Gone,
    /// The object has no such component, or the component no such field.
    NotThere,
    /// Another component of the object needs this one.
    Required(ComponentType),
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SceneError::DuplicateObject(id) => write!(f, "object {id} is live already"),
            SceneError::DuplicateComponent(id, kind) => {
                write!(f, "object {id} has two components `{kind}`")
            }
            SceneError::UnknownComponent(id, kind) => {
                write!(f, "component {id} has the unknown type `{kind}`")
            }
            SceneError::BadField(id, reason) => write!(f, "component {id}: {reason}"),
            SceneError::BadParent(id) => write!(f, "object {id} has no usable parent"),
            SceneError::Gone => write!(f, "the object is gone"),
            SceneError::NotThere => write!(f, "no such component or field"),
            SceneError::Required(kind) => write!(f, "`{kind}` of the same object needs it"),
        }
    }
}

impl std::error::Error for SceneError {}

impl Coded for SceneError {
    fn code(&self) -> ErrorCode {
        ErrorCode::new(match self {
            SceneError::DuplicateObject(_) => "scene.duplicate_object",
            SceneError::DuplicateComponent(..) => "scene.duplicate_component",
            SceneError::UnknownComponent(..) => "scene.unknown_component",
            SceneError::BadField(..) => "scene.bad_field",
            SceneError::BadParent(_) => "scene.bad_parent",
            SceneError::Gone => "scene.gone",
            SceneError::NotThere => "scene.not_there",
            SceneError::Required(_) => "scene.required",
        })
    }

    fn severity(&self) -> Severity {
        Severity::Recoverable
    }
}
