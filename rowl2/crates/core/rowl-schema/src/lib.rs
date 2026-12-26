//! Project file formats. Reads bytes, never files.
#![deny(unsafe_code)]

mod component;
mod doc;
mod docs;
mod error;
mod json_schema;
mod kinds;
mod object;
mod problem;
mod project_set;
mod registry;
mod save;
mod types;
mod value;
mod var_ops;

pub use component::{ComponentSchema, FieldSchema, FieldType, check_fields, fill_fields};
pub use doc::{Document, ProjectFile};
pub use docs::{
    Achievement, Achievements, Chapter, ChapterValue, Character, Chat, Chats, Component, Edge,
    EditorLayout, Ending, Endings, Flow, Gallery, GalleryPicture, Item, Items, Locale, LocaleEntry,
    MusicRoom, Object, Project, Redirects, Scene, Screen, ScreenNode, Style, Theme, Track,
    Variable, Variables,
};
pub use error::DocError;
pub use kinds::{Kind, kind_of_path};
pub use problem::Problem;
pub use project_set::{ModInfo, ProjectSet, valid_variable_name};
pub use registry::{ComponentTypeId, Field, FieldValue, RegistryError, SchemaRegistry};
pub use save::{
    HistoryEntry, Playing, Position, Profile, Resume, ResumeVia, RollbackStep, Save, SaveLabel,
    SavedMod, Unlock,
};
pub use types::{ComponentType, IfFalse, Scope, TypeError, VarType};
pub use value::Value;
pub use var_ops::{VarOp, VarOpError};
