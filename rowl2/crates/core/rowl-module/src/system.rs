use std::any::{TypeId, type_name};
use std::collections::{BTreeMap, BTreeSet};

use rowl_scene::{Commands, ComponentMut, ComponentRef, EntityId, PreparedQuery, QuerySpec, Scene};
use rowl_schema::{ComponentTypeId, Value};
use rowl_util::{ErrorCode, Severity};

use crate::error::SystemError;
use crate::event::{EventBus, EventRecord, EventTypeId};
use crate::module::ModuleId;
use crate::type_map::{Resources, Services};

/// The parts of a frame, in the order they run.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Stage {
    /// Turns input into actions.
    Input,
    /// Lines, choices, variables.
    Story,
    /// Handlers of scripts.
    Script,
    /// Changes over time.
    Anim,
    /// Commands to the mixer.
    Audio,
    /// Everything the renderer needs.
    RenderPrep,
}

impl Stage {
    /// Every stage in running order.
    pub const ALL: [Stage; 6] = [
        Stage::Input,
        Stage::Story,
        Stage::Script,
        Stage::Anim,
        Stage::Audio,
        Stage::RenderPrep,
    ];
}

/// What a system touches. Anything else is refused, so that a later version can run systems at
/// the same time.
#[derive(Clone, Debug, Default)]
pub struct Access {
    read: BTreeSet<ComponentTypeId>,
    write: BTreeSet<ComponentTypeId>,
    res_read: BTreeSet<TypeId>,
    res_write: BTreeSet<TypeId>,
    pub(crate) listen: BTreeSet<EventTypeId>,
    pub(crate) emit: BTreeSet<EventTypeId>,
}

impl Access {
    /// Touches nothing.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a component type.
    #[must_use]
    pub fn reads(mut self, kind: ComponentTypeId) -> Self {
        self.read.insert(kind);
        self
    }

    /// Reads and writes a component type.
    #[must_use]
    pub fn writes(mut self, kind: ComponentTypeId) -> Self {
        self.write.insert(kind);
        self
    }

    /// Reads a resource.
    #[must_use]
    pub fn reads_res<T: 'static>(mut self) -> Self {
        self.res_read.insert(TypeId::of::<T>());
        self
    }

    /// Reads and writes a resource.
    #[must_use]
    pub fn writes_res<T: 'static>(mut self) -> Self {
        self.res_write.insert(TypeId::of::<T>());
        self
    }

    /// Receives events of a type.
    #[must_use]
    pub fn listens(mut self, kind: EventTypeId) -> Self {
        self.listen.insert(kind);
        self
    }

    /// Emits events of a type.
    #[must_use]
    pub fn emits(mut self, kind: EventTypeId) -> Self {
        self.emit.insert(kind);
        self
    }
}

/// How a system takes part in the frame.
#[derive(Clone, Debug)]
pub struct SystemDesc {
    /// Unique, such as `rowl.ui.layout`.
    pub name: String,
    /// When it runs.
    pub stage: Stage,
    /// Systems of the same stage that run before this one.
    pub after: Vec<String>,
    /// Systems of the same stage that run after this one.
    pub before: Vec<String>,
    /// What it touches.
    pub access: Access,
}

impl SystemDesc {
    /// A system without wishes about its place in the stage.
    pub fn new(name: impl Into<String>, stage: Stage, access: Access) -> Self {
        Self {
            name: name.into(),
            stage,
            after: Vec::new(),
            before: Vec::new(),
            access,
        }
    }
}

/// Something that runs once per frame.
pub trait System: Send + 'static {
    /// Called once, when all modules are in and the scene exists.
    fn setup(&mut self, _cx: &mut SetupCtx<'_>) -> Result<(), SystemError> {
        Ok(())
    }

    /// Called in every frame.
    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError>;
}

/// What a system gets when the game starts.
#[derive(Debug)]
pub struct SetupCtx<'a> {
    /// The empty scene.
    pub scene: &'a mut Scene,
    /// Every service.
    pub services: &'a Services,
    /// Every resource, for those that need the scene or services to be made.
    pub resources: &'a mut Resources,
}

impl SetupCtx<'_> {
    /// Prepares a query for [`SceneAccess::query`].
    pub fn prepare(&mut self, spec: QuerySpec) -> PreparedQuery {
        self.scene.prepare(spec)
    }
}

/// The clock of a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameTime {
    /// Counts from 1.
    pub frame: u64,
    /// Seconds since the last frame.
    pub delta: f64,
    /// Seconds since the start.
    pub total: f64,
}

/// What a system gets in a frame.
#[derive(Debug)]
pub struct SystemCtx<'a> {
    /// The live objects.
    pub scene: SceneAccess<'a>,
    /// Structural changes, applied at the end of the stage.
    pub commands: &'a mut Commands,
    /// Events.
    pub events: EventCtx<'a>,
    /// Resources.
    pub res: ResCtx<'a>,
    /// The clock.
    pub time: FrameTime,
}

fn undeclared(what: String) -> SystemError {
    SystemError {
        code: ErrorCode::new("module.undeclared_access"),
        message: format!("{what} is not in the system's `Access`"),
        severity: Severity::Recoverable,
    }
}

/// The scene, limited to what the system declared.
#[derive(Debug)]
pub struct SceneAccess<'a> {
    pub(crate) scene: &'a mut Scene,
    pub(crate) access: &'a Access,
}

impl SceneAccess<'_> {
    fn undeclared(&self, kind: ComponentTypeId) -> SystemError {
        let schema = self.scene.schemas().get(kind);
        let name = schema.map_or("?", |schema| schema.type_name.as_str());
        undeclared(format!("component `{name}`"))
    }

    /// A component of an object; `None` when the object does not have it.
    pub fn get(
        &self,
        object: EntityId,
        kind: ComponentTypeId,
    ) -> Result<Option<ComponentRef<'_>>, SystemError> {
        if self.access.read.contains(&kind) || self.access.write.contains(&kind) {
            Ok(self.scene.component(object, kind))
        } else {
            Err(self.undeclared(kind))
        }
    }

    /// A component to change.
    pub fn get_mut(
        &mut self,
        object: EntityId,
        kind: ComponentTypeId,
    ) -> Result<Option<ComponentMut<'_>>, SystemError> {
        if self.access.write.contains(&kind) {
            Ok(self.scene.component_mut(object, kind))
        } else {
            Err(self.undeclared(kind))
        }
    }

    /// Runs a query; see [`Scene::query`]. Its component types need no declaration, only reading
    /// them does.
    pub fn query(&self, query: &mut PreparedQuery) -> Vec<EntityId> {
        self.scene.query(query).map(|object| object.id()).collect()
    }

    /// The parts of the scene that every object has: ids, names, parents.
    pub fn objects(&self) -> &Scene {
        self.scene
    }
}

/// The event bus as one system sees it.
#[derive(Debug)]
pub struct EventCtx<'a> {
    pub(crate) bus: &'a mut EventBus,
    pub(crate) access: &'a Access,
    pub(crate) source: &'a ModuleId,
    pub(crate) stage: Stage,
    pub(crate) cursor: &'a mut u64,
}

impl EventCtx<'_> {
    /// The events of the declared types since the last call, each exactly once and in order.
    pub fn read(&mut self) -> Vec<EventRecord> {
        let new = self.bus.unseen(self.stage, self.cursor);
        new.filter(|event| self.access.listen.contains(&event.kind))
            .cloned()
            .collect()
    }

    /// Emits an event of a declared type.
    pub fn emit(
        &mut self,
        kind: EventTypeId,
        data: BTreeMap<String, Value>,
    ) -> Result<(), SystemError> {
        if !self.access.emit.contains(&kind) {
            let name = self.bus.desc(kind).map_or("?", |desc| &desc.name);
            return Err(undeclared(format!("event `{name}`")));
        }
        let done = self.bus.emit(self.source, Some(self.stage), kind, data);
        done.map_err(|problems| SystemError {
            code: ErrorCode::new("module.bad_event"),
            message: problems.join("; "),
            severity: Severity::Recoverable,
        })
    }
}

/// Resources, limited to what the system declared.
#[derive(Debug)]
pub struct ResCtx<'a> {
    pub(crate) resources: &'a mut Resources,
    pub(crate) access: &'a Access,
}

impl ResCtx<'_> {
    /// A resource; an error when it is not declared or was never registered.
    pub fn get<T: 'static>(&self) -> Result<&T, SystemError> {
        let key = TypeId::of::<T>();
        let declared = self.access.res_read.contains(&key) || self.access.res_write.contains(&key);
        let found = self.resources.get().filter(|_| declared);
        found.ok_or_else(|| undeclared(format!("resource `{}`", type_name::<T>())))
    }

    /// A resource to change.
    pub fn get_mut<T: 'static>(&mut self) -> Result<&mut T, SystemError> {
        let declared = self.access.res_write.contains(&TypeId::of::<T>());
        let found = self.resources.get_mut().filter(|_| declared);
        found.ok_or_else(|| undeclared(format!("resource `{}`", type_name::<T>())))
    }
}
