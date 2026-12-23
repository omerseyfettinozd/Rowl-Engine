use std::any::{TypeId, type_name};
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use rowl_schema::{
    ComponentSchema, ComponentType, ComponentTypeId, Field, FieldValue, RegistryError,
    SchemaRegistry, TypeError,
};

use crate::error::{RegisterError, RegisterErrorKind};
use crate::event::{EventTypeDesc, EventTypeId};
use crate::system::{System, SystemDesc};
use crate::type_map::{Resources, Services};

/// The first part of every name that belongs to the engine.
const ENGINE: &str = "rowl";

/// The name of a module, such as `author.mod`; written like a component type.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ModuleId(ComponentType);

impl fmt::Display for ModuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_str())
    }
}

impl FromStr for ModuleId {
    type Err = TypeError;

    fn from_str(text: &str) -> Result<Self, TypeError> {
        text.parse().map(Self)
    }
}

/// Where a module comes from, which decides what it may register.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ModuleKind {
    /// Part of the engine: everything.
    Builtin,
    /// The game itself: components and events under any name that is not the engine's.
    Project,
    /// A mod with data only: components under its own name.
    Content,
    /// A mod with scripts: components and events under its own name.
    Script,
}

/// What a module says about itself.
#[derive(Clone, Debug)]
pub struct ModuleManifest {
    /// Its name.
    pub id: ModuleId,
    /// Its version, for reports.
    pub version: String,
    /// Modules that must be there and register first.
    pub depends: Vec<ModuleId>,
    /// Where it comes from.
    pub kind: ModuleKind,
}

/// A part of the engine or of a game. Built-in ones and mods enter through the same door.
pub trait Module: Send + 'static {
    /// Who it is.
    fn manifest(&self) -> &ModuleManifest;

    /// Registers what it brings. Modules it depends on have registered already.
    fn register(&mut self, registrar: &mut Registrar<'_>) -> Result<(), RegisterErrorKind>;
}

/// Everything registered so far.
#[derive(Default)]
pub(crate) struct Registries {
    pub(crate) schemas: SchemaRegistry,
    /// The module of each component type.
    pub(crate) owners: Vec<ModuleId>,
    pub(crate) events: Vec<EventTypeDesc>,
    pub(crate) event_names: BTreeMap<String, EventTypeId>,
    pub(crate) systems: Vec<(ModuleId, SystemDesc, Box<dyn System>)>,
    pub(crate) services: Services,
    /// Services that modules rely on.
    pub(crate) needed: Vec<(ModuleId, TypeId, &'static str)>,
    pub(crate) resources: Resources,
}

/// What a module registers through.
pub struct Registrar<'a> {
    pub(crate) all: &'a mut Registries,
    pub(crate) module: &'a ModuleManifest,
}

impl fmt::Debug for Registrar<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Registrar").field(&self.module.id).finish()
    }
}

impl From<RegistryError> for RegisterErrorKind {
    fn from(error: RegistryError) -> Self {
        RegisterErrorKind::Schema(error)
    }
}

impl Registrar<'_> {
    fn check_name(&self, name: &str) -> Result<(), RegisterErrorKind> {
        let below = |id: &str| {
            name.strip_prefix(id)
                .is_some_and(|rest| rest.starts_with('.'))
        };
        let free = match self.module.kind {
            ModuleKind::Builtin => below(ENGINE),
            ModuleKind::Project => !below(ENGINE),
            ModuleKind::Content | ModuleKind::Script => {
                !below(ENGINE) && below(self.module.id.0.as_str())
            }
        };
        let valid = name.parse::<ComponentType>().is_ok();
        if free && valid {
            Ok(())
        } else {
            Err(RegisterErrorKind::Namespace(name.to_owned()))
        }
    }

    fn builtin_only(&self, what: &'static str) -> Result<(), RegisterErrorKind> {
        if self.module.kind == ModuleKind::Builtin {
            Ok(())
        } else {
            Err(RegisterErrorKind::NotAllowed(what))
        }
    }

    /// Adds a component type.
    pub fn component(
        &mut self,
        schema: ComponentSchema,
    ) -> Result<ComponentTypeId, RegisterErrorKind> {
        self.check_name(schema.type_name.as_str())?;
        let id = self.all.schemas.register(schema)?;
        self.all.owners.push(self.module.id.clone());
        Ok(id)
    }

    /// Finds a component type of this module or of one it depends on.
    pub fn lookup(&self, name: &str) -> Result<ComponentTypeId, RegisterErrorKind> {
        Ok(self.all.schemas.lookup(name)?)
    }

    /// Finds a field to read as `T`.
    pub fn field<T: FieldValue>(
        &self,
        component: &str,
        name: &str,
    ) -> Result<Field<T>, RegisterErrorKind> {
        Ok(self.all.schemas.field(component, name)?)
    }

    /// Adds an event type.
    pub fn event(&mut self, desc: EventTypeDesc) -> Result<EventTypeId, RegisterErrorKind> {
        if self.module.kind == ModuleKind::Content {
            return Err(RegisterErrorKind::NotAllowed("event type"));
        }
        self.check_name(&desc.name)?;
        if self.all.event_names.contains_key(&desc.name) {
            return Err(RegisterErrorKind::Duplicate(desc.name));
        }
        let id = EventTypeId(u32::try_from(self.all.events.len()).unwrap_or(u32::MAX));
        self.all.event_names.insert(desc.name.clone(), id);
        self.all.events.push(desc);
        Ok(id)
    }

    /// Finds an event type of this module or of one it depends on.
    pub fn lookup_event(&self, name: &str) -> Result<EventTypeId, RegisterErrorKind> {
        let found = self.all.event_names.get(name).copied();
        found.ok_or_else(|| RegisterErrorKind::UnknownEvent(name.to_owned()))
    }

    /// Adds a system.
    pub fn system(
        &mut self,
        desc: SystemDesc,
        system: impl System,
    ) -> Result<(), RegisterErrorKind> {
        self.builtin_only("system")?;
        self.check_name(&desc.name)?;
        if self.all.systems.iter().any(|(_, d, _)| d.name == desc.name) {
            return Err(RegisterErrorKind::Duplicate(desc.name));
        }
        let module = self.module.id.clone();
        self.all.systems.push((module, desc, Box::new(system)));
        Ok(())
    }

    /// Offers the implementation of a trait to other modules.
    pub fn service<S: ?Sized + Send + Sync + 'static>(
        &mut self,
        service: Arc<S>,
    ) -> Result<(), RegisterErrorKind> {
        self.builtin_only("service")?;
        if self.all.services.insert(service) {
            Ok(())
        } else {
            Err(RegisterErrorKind::Duplicate(type_name::<S>().to_owned()))
        }
    }

    /// Declares that this module cannot work without a service; checked once all are in.
    pub fn needs_service<S: ?Sized + Send + Sync + 'static>(&mut self) {
        let need = (self.module.id.clone(), TypeId::of::<S>(), type_name::<S>());
        self.all.needed.push(need);
    }

    /// Puts a resource in. There is one per Rust type, so modules use types of their own.
    pub fn resource<T: Send + Sync + 'static>(
        &mut self,
        value: T,
    ) -> Result<(), RegisterErrorKind> {
        self.builtin_only("resource")?;
        if self.all.resources.get::<T>().is_some() {
            return Err(RegisterErrorKind::Duplicate(type_name::<T>().to_owned()));
        }
        self.all.resources.insert(value);
        Ok(())
    }
}

impl RegisterErrorKind {
    pub(crate) fn of(self, module: &ModuleId) -> RegisterError {
        RegisterError {
            module: module.clone(),
            kind: self,
        }
    }
}
