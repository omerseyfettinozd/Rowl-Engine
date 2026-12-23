//! Module trait, registries, stages, system context and event bus.
#![deny(unsafe_code)]

mod assembly;
mod error;
mod event;
mod module;
mod order;
mod system;
mod type_map;

pub use assembly::{Assembly, SystemSlot};
pub use error::{RegisterError, RegisterErrorKind, SystemError};
pub use event::{EventBus, EventPolicy, EventRecord, EventSink, EventTypeDesc, EventTypeId};
pub use module::{Module, ModuleId, ModuleKind, ModuleManifest, Registrar};
pub use system::{
    Access, EventCtx, FrameTime, ResCtx, SceneAccess, SetupCtx, Stage, System, SystemCtx,
    SystemDesc,
};
pub use type_map::{Resources, Services};
