use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_module::{
    Access, EventPolicy, EventTypeDesc, EventTypeId, Module, ModuleKind, ModuleManifest,
    RegisterErrorKind, Registrar, Stage, System, SystemCtx, SystemDesc, SystemError,
};
use rowl_schema::{ComponentSchema, DocError, Document, FieldSchema, FieldType, Value};
use rowl_story::StoryScripts;

use crate::luau::LuauScripts;

/// Brings scripts into a game: the component `rowl.script`, the service the story runs them
/// with, and what they print as `rowl.script.print` events.
#[derive(Debug)]
pub struct ScriptModule {
    manifest: ModuleManifest,
    scripts: Arc<LuauScripts>,
}

impl ScriptModule {
    /// Runs the scripts of a game with `scripts`.
    pub fn new(scripts: Arc<LuauScripts>) -> Result<Self, RegisterErrorKind> {
        let bad = |_| RegisterErrorKind::Namespace("rowl.script".to_owned());
        let manifest = ModuleManifest {
            id: "rowl.script".parse().map_err(bad)?,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            depends: Vec::new(),
            kind: ModuleKind::Builtin,
        };
        Ok(Self { manifest, scripts })
    }
}

impl Module for ScriptModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.manifest
    }

    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind> {
        let schema = include_str!("../../../../schemas/rowl.script.json");
        let bad = |error: DocError| RegisterErrorKind::Namespace(error.to_string());
        registrar.component(ComponentSchema::from_json(schema.as_bytes()).map_err(bad)?)?;
        let print = registrar.event(EventTypeDesc {
            name: "rowl.script.print".to_owned(),
            fields: vec![FieldSchema::new("text", FieldType::Text)],
            // It may hold what the player typed.
            private: vec!["text".to_owned()],
            policy: EventPolicy {
                scripts: false,
                editor: true,
                telemetry: true,
            },
        })?;
        let scripts: Arc<dyn StoryScripts> = self.scripts.clone();
        registrar.service(scripts)?;
        let access = Access::new().emits(print);
        let system = Prints {
            scripts: Arc::clone(&self.scripts),
            print,
        };
        registrar.system(
            SystemDesc::new("rowl.script.prints", Stage::Script, access),
            system,
        )
    }
}

struct Prints {
    scripts: Arc<LuauScripts>,
    print: EventTypeId,
}

impl System for Prints {
    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError> {
        for text in self.scripts.take_prints() {
            let data = BTreeMap::from([("text".to_owned(), Value::Text(text))]);
            cx.events.emit(self.print, data)?;
        }
        Ok(())
    }
}
