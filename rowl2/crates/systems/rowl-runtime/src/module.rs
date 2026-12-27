use std::collections::BTreeMap;

use rowl_module::{
    EventPolicy, EventTypeDesc, Module, ModuleId, ModuleKind, ModuleManifest, RegisterErrorKind,
    Registrar,
};
use rowl_schema::{ComponentSchema, Document, FieldSchema, FieldType, Value};
use rowl_util::Severity;

/// The name of the engine's own module.
pub(crate) const ENGINE: &str = "rowl.engine";
/// Something went wrong; the game goes on, or stops if it was fatal.
pub(crate) const ERROR: &str = "rowl.engine.error";

/// A module without code: the built-in component types, a game or a mod.
#[derive(Debug)]
pub struct DataModule {
    manifest: ModuleManifest,
    schemas: Vec<ComponentSchema>,
    events: Vec<EventTypeDesc>,
}

impl DataModule {
    /// A module that brings component and event types.
    pub fn new(
        manifest: ModuleManifest,
        schemas: Vec<ComponentSchema>,
        events: Vec<EventTypeDesc>,
    ) -> Self {
        Self {
            manifest,
            schemas,
            events,
        }
    }

    /// What every game has: the events of the runtime itself and the plain components.
    pub(crate) fn engine(id: ModuleId) -> Self {
        let error = EventTypeDesc {
            name: ERROR.to_owned(),
            fields: vec![
                FieldSchema::new("code", FieldType::Text),
                FieldSchema::new("message", FieldType::Text),
                FieldSchema::new("severity", FieldType::Text),
                FieldSchema::new("system", FieldType::Text),
                FieldSchema::new("count", FieldType::Int),
            ],
            private: Vec::new(),
            policy: EventPolicy {
                scripts: false,
                editor: true,
                telemetry: true,
            },
        };
        let manifest = ModuleManifest {
            id,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            depends: Vec::new(),
            kind: ModuleKind::Builtin,
        };
        // They are part of the program; a test makes sure that none is left out here.
        let schemas = COMPONENTS.map(|text| ComponentSchema::from_json(text.as_bytes()));
        Self::new(
            manifest,
            schemas.into_iter().flatten().collect(),
            vec![error],
        )
    }
}

/// The built-in components that every game has, with or without a screen. What shows them, such
/// as the module of the renderer, finds their fields here.
const COMPONENTS: [&str; 11] = [
    include_str!("../../../../schemas/rowl.transform.json"),
    include_str!("../../../../schemas/rowl.sprite.json"),
    include_str!("../../../../schemas/rowl.video.json"),
    include_str!("../../../../schemas/rowl.particles.json"),
    include_str!("../../../../schemas/rowl.character.json"),
    include_str!("../../../../schemas/rowl.animation.json"),
    include_str!("../../../../schemas/rowl.camera.json"),
    include_str!("../../../../schemas/rowl.transition.json"),
    include_str!("../../../../schemas/rowl.ambience.json"),
    include_str!("../../../../schemas/rowl.music.json"),
    include_str!("../../../../schemas/rowl.sound.json"),
];

/// The data of an [`ERROR`] event.
pub(crate) fn error_data(
    code: &str,
    message: String,
    severity: Severity,
    system: &str,
    count: u64,
) -> BTreeMap<String, Value> {
    let severity = match severity {
        Severity::Warn => "warn",
        Severity::Recoverable => "recoverable",
        Severity::Fatal => "fatal",
    };
    let text = |text: &str| Value::Text(text.to_owned());
    BTreeMap::from([
        ("code".to_owned(), text(code)),
        ("message".to_owned(), Value::Text(message)),
        ("severity".to_owned(), text(severity)),
        ("system".to_owned(), text(system)),
        (
            "count".to_owned(),
            Value::Int(i64::try_from(count).unwrap_or(i64::MAX)),
        ),
    ])
}

impl Module for DataModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.manifest
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        for schema in self.schemas.drain(..) {
            registrar.component(schema)?;
        }
        for event in self.events.drain(..) {
            registrar.event(event)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_component_can_be_read() {
        let engine = DataModule::engine(ENGINE.parse().unwrap());
        assert_eq!(engine.schemas.len(), COMPONENTS.len());
    }
}
