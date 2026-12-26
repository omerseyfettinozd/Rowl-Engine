use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use rowl_scene::{Commands, Scene};
use rowl_schema::{FieldSchema, FieldType, SchemaRegistry};

use crate::error::{RegisterError, RegisterErrorKind as Kind, SystemError};
use crate::event::{EventBus, EventTypeDesc, EventTypeId};
use crate::module::{Module, ModuleId, ModuleManifest, Registrar, Registries};
use crate::order::order;
use crate::system::{
    EventCtx, FrameTime, ResCtx, SceneAccess, SetupCtx, Stage, System, SystemCtx, SystemDesc,
};
use crate::type_map::{Resources, Services};

/// What `asset:` and `ref:` fields may point to.
const ASSETS: [&str; 5] = ["audio", "font", "image", "script", "video"];
const REFS: [&str; 8] = [
    "character",
    "chat",
    "item",
    "object",
    "scene",
    "screen",
    "style",
    "variable",
];

/// All modules put together and checked; nothing can be registered any more.
pub struct Assembly {
    /// Every component type.
    pub schemas: Arc<SchemaRegistry>,
    /// The modules in the order they registered.
    pub modules: Vec<ModuleManifest>,
    /// The systems in running order.
    pub systems: Vec<SystemSlot>,
    /// Services by type.
    pub services: Services,
    /// Resources by type.
    pub resources: Resources,
    events: Arc<[EventTypeDesc]>,
    event_names: BTreeMap<String, EventTypeId>,
}

impl fmt::Debug for Assembly {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let systems = self.systems.iter().map(|slot| &slot.desc.name);
        f.debug_list().entries(systems).finish()
    }
}

/// A system with its place in the frame.
pub struct SystemSlot {
    /// The module that registered it.
    pub module: ModuleId,
    /// Its description.
    pub desc: SystemDesc,
    system: Box<dyn System>,
    /// The first event it has not seen.
    cursor: u64,
}

impl fmt::Debug for SystemSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SystemSlot").field(&self.desc.name).finish()
    }
}

impl SystemSlot {
    /// Prepares the system for a new scene.
    pub fn setup(
        &mut self,
        scene: &mut Scene,
        services: &Services,
        resources: &mut Resources,
    ) -> Result<(), SystemError> {
        self.system.setup(&mut SetupCtx {
            scene,
            services,
            resources,
        })
    }

    /// Runs the system once.
    pub fn run(
        &mut self,
        scene: &mut Scene,
        commands: &mut Commands,
        bus: &mut EventBus,
        resources: &mut Resources,
        time: FrameTime,
    ) -> Result<(), SystemError> {
        let access = &self.desc.access;
        self.system.run(&mut SystemCtx {
            scene: SceneAccess { scene, access },
            commands,
            events: EventCtx {
                bus,
                access,
                source: &self.module,
                stage: self.desc.stage,
                cursor: &mut self.cursor,
            },
            res: ResCtx { resources, access },
            time,
        })
    }
}

/// Built-in modules by name, then the game, then mods in load order; dependencies go first.
fn sort_modules(modules: &mut Vec<Box<dyn Module>>) -> Result<(), Vec<RegisterError>> {
    use crate::module::ModuleKind::{Builtin, Project};
    modules.sort_by_cached_key(|module| {
        let manifest = module.manifest();
        // The sort is stable, so mods keep their order.
        match manifest.kind {
            Builtin => (0, Some(manifest.id.clone())),
            Project => (1, Some(manifest.id.clone())),
            _ => (2, None),
        }
    });
    let mut errors = Vec::new();
    let mut places = BTreeMap::new();
    for (place, module) in modules.iter().enumerate() {
        let id = &module.manifest().id;
        if places.insert(id.clone(), place).is_some() {
            errors.push(Kind::DuplicateModule.of(id));
        }
    }
    let mut pairs = Vec::new();
    for (place, module) in modules.iter().enumerate() {
        let manifest = module.manifest();
        for needed in &manifest.depends {
            match places.get(needed) {
                Some(first) => pairs.push((*first, place)),
                None => errors.push(Kind::MissingModule(needed.clone()).of(&manifest.id)),
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let sorted = order(modules.len(), &pairs).map_err(|stuck| {
        let error = |place: &usize| Kind::ModuleCycle.of(&modules[*place].manifest().id);
        stuck.iter().map(error).collect::<Vec<_>>()
    })?;
    let mut taken: Vec<_> = modules.drain(..).map(Some).collect();
    modules.extend(sorted.into_iter().filter_map(|place| taken[place].take()));
    Ok(())
}

/// By stage, then by `before` and `after`, then in registration order.
fn sort_systems(
    mut systems: Vec<(ModuleId, SystemDesc, Box<dyn System>)>,
    errors: &mut Vec<RegisterError>,
) -> Vec<SystemSlot> {
    systems.sort_by_key(|(_, desc, _)| desc.stage);
    let mut pairs = Vec::new();
    for (place, (module, desc, _)) in systems.iter().enumerate() {
        let mut find = |name: &String| {
            let same = |(_, other, _): &(_, SystemDesc, _)| {
                other.name == *name && other.stage == desc.stage
            };
            let found = systems.iter().position(same);
            if found.is_none() {
                errors.push(Kind::UnknownSystem(name.clone()).of(module));
            }
            found
        };
        pairs.extend(
            desc.after
                .iter()
                .filter_map(&mut find)
                .map(|first| (first, place)),
        );
        pairs.extend(
            desc.before
                .iter()
                .filter_map(&mut find)
                .map(|second| (place, second)),
        );
    }
    let sorted = order(systems.len(), &pairs).unwrap_or_else(|stuck| {
        for place in stuck {
            let (module, desc, _) = &systems[place];
            errors.push(Kind::SystemCycle(desc.name.clone()).of(module));
        }
        Vec::new()
    });
    let mut taken: Vec<_> = systems.into_iter().map(Some).collect();
    let mut slots: Vec<SystemSlot> = sorted
        .into_iter()
        .filter_map(|place| taken[place].take())
        .map(|(module, desc, system)| SystemSlot {
            module,
            desc,
            system,
            cursor: 0,
        })
        .collect();
    // The order knows nothing of stages, so a free system may have moved ahead of its stage.
    slots.sort_by_key(|slot| slot.desc.stage);
    slots
}

fn check_kinds(fields: &[FieldSchema], unknown: &mut impl FnMut(String)) {
    for field in fields {
        let known = match field.type_name.innermost() {
            FieldType::Asset(kind) => ASSETS.contains(&kind.as_str()),
            FieldType::Ref(kind) => REFS.contains(&kind.as_str()),
            _ => true,
        };
        if !known {
            unknown(field.type_name.to_string());
        }
        check_kinds(&field.fields, unknown);
    }
}

fn check_components(all: &Registries, errors: &mut Vec<RegisterError>) {
    for ((_, schema), owner) in all.schemas.iter().zip(&all.owners) {
        for required in &schema.requires {
            if all.schemas.lookup(required.as_str()).is_err() {
                errors.push(Kind::MissingComponent(required.to_string()).of(owner));
            }
        }
        check_kinds(&schema.fields, &mut |kind| {
            errors.push(Kind::UnknownKind(kind).of(owner));
        });
    }
}

impl Assembly {
    /// Registers all modules and checks that they fit together. Reports everything it finds.
    pub fn build(mut modules: Vec<Box<dyn Module>>) -> Result<Self, Vec<RegisterError>> {
        sort_modules(&mut modules)?;
        let mut all = Registries::default();
        let mut errors = Vec::new();
        let mut manifests = Vec::new();
        for module in &mut modules {
            let manifest = module.manifest().clone();
            let done = module.register(&mut Registrar {
                all: &mut all,
                module: &manifest,
            });
            if let Err(kind) = done {
                errors.push(kind.of(&manifest.id));
            }
            manifests.push(manifest);
        }
        check_components(&all, &mut errors);
        for (module, service, name) in &all.needed {
            if !all.services.has(*service) {
                errors.push(Kind::MissingService(name).of(module));
            }
        }
        let systems = sort_systems(all.systems, &mut errors);
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(Self {
            schemas: Arc::new(all.schemas),
            modules: manifests,
            systems,
            services: all.services,
            resources: all.resources,
            events: all.events.into(),
            event_names: all.event_names,
        })
    }

    /// A new, empty event bus for these event types.
    pub fn event_bus(&self) -> EventBus {
        EventBus::new(Arc::clone(&self.events))
    }

    /// Finds an event type.
    pub fn event(&self, name: &str) -> Option<EventTypeId> {
        self.event_names.get(name).copied()
    }

    /// The systems of one stage in running order, and the resources they run with.
    pub fn stage(&mut self, stage: Stage) -> (&mut [SystemSlot], &mut Resources) {
        let from = self.systems.partition_point(|slot| slot.desc.stage < stage);
        let to = self
            .systems
            .partition_point(|slot| slot.desc.stage <= stage);
        (&mut self.systems[from..to], &mut self.resources)
    }
}
