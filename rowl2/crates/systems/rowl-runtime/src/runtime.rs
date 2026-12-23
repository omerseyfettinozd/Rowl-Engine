use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use rowl_module::{
    Assembly, EventBus, EventSink, EventTypeId, FrameTime, Module, ModuleId, RegisterError, Stage,
    SystemError,
};
use rowl_scene::{Commands, Scene};
use rowl_schema::{Scene as SceneDoc, Value};
use rowl_util::{Coded, ErrorCode, Id, Severity};

use crate::module::{DataModule, ENGINE, ERROR, error_data};

/// Why a game could not start.
#[derive(Clone, Debug, PartialEq)]
pub enum BuildError {
    /// The modules do not fit together.
    Modules(Vec<RegisterError>),
    /// A system could not set itself up.
    Setup(String, SystemError),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::Modules(errors) => {
                for (place, error) in errors.iter().enumerate() {
                    let gap = if place == 0 { "" } else { "\n" };
                    write!(f, "{gap}{error}")?;
                }
                Ok(())
            }
            BuildError::Setup(system, error) => write!(f, "system `{system}`: {error}"),
        }
    }
}

impl std::error::Error for BuildError {}

/// Collects the modules of a game.
#[derive(Default)]
pub struct RuntimeBuilder {
    modules: Vec<Box<dyn Module>>,
    sinks: Vec<Box<dyn EventSink>>,
}

impl fmt::Debug for RuntimeBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let modules = self.modules.iter().map(|module| &module.manifest().id);
        f.debug_list().entries(modules).finish()
    }
}

impl RuntimeBuilder {
    /// Only the engine's own events. Without render and audio modules the game runs headless.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a module. Mods are added in their load order; the others may come in any order.
    #[must_use]
    pub fn module(mut self, module: impl Module) -> Self {
        self.modules.push(Box::new(module));
        self
    }

    /// Adds a receiver of all events.
    #[must_use]
    pub fn sink(mut self, sink: impl EventSink) -> Self {
        self.sinks.push(Box::new(sink));
        self
    }

    /// Checks the modules and sets up the systems.
    pub fn build(mut self) -> Result<Runtime, BuildError> {
        let engine: ModuleId = ENGINE
            .parse()
            .map_err(|_| BuildError::Modules(Vec::new()))?;
        self.modules
            .push(Box::new(DataModule::engine(engine.clone())));
        let mut assembly = Assembly::build(self.modules).map_err(BuildError::Modules)?;
        let error_event = assembly.event(ERROR);
        let error_event = error_event.ok_or_else(|| BuildError::Modules(Vec::new()))?;
        let mut scene = Scene::new(Arc::clone(&assembly.schemas));
        for slot in &mut assembly.systems {
            let done = slot.setup(&mut scene, &assembly.services, &mut assembly.resources);
            done.map_err(|error| BuildError::Setup(slot.desc.name.clone(), error))?;
        }
        let mut bus = assembly.event_bus();
        bus.begin_frame(1);
        Ok(Runtime {
            bus,
            assembly,
            scene,
            sinks: self.sinks,
            reporter: Reporter {
                engine,
                error_event,
                counts: BTreeMap::new(),
            },
            time: FrameTime::default(),
            stopped: None,
        })
    }
}

/// Turns errors into events. One that keeps coming is reported at its 1st, 2nd, 4th, 8th...
/// time, so that it cannot flood the log.
struct Reporter {
    engine: ModuleId,
    error_event: EventTypeId,
    counts: BTreeMap<(String, ErrorCode), u64>,
}

impl Reporter {
    fn report(
        &mut self,
        bus: &mut EventBus,
        stage: Option<Stage>,
        system: &str,
        error: &(impl Coded + fmt::Display),
    ) {
        let count = self
            .counts
            .entry((system.to_owned(), error.code()))
            .or_default();
        *count += 1;
        if count.is_power_of_two() {
            let code = error.code();
            let data = error_data(
                code.as_str(),
                error.to_string(),
                error.severity(),
                system,
                *count,
            );
            // The data always fits: both sides are in `module.rs`.
            let _ = bus.emit(&self.engine, stage, self.error_event, data);
        }
    }
}

/// A running game without a window.
pub struct Runtime {
    assembly: Assembly,
    scene: Scene,
    bus: EventBus,
    sinks: Vec<Box<dyn EventSink>>,
    reporter: Reporter,
    time: FrameTime,
    stopped: Option<SystemError>,
}

impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runtime")
            .field("time", &self.time)
            .field("scene", &self.scene)
            .field("systems", &self.assembly)
            .finish_non_exhaustive()
    }
}

impl Runtime {
    /// The live objects.
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// The live objects, to change between frames.
    pub fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }

    /// Everything that was registered.
    pub fn assembly(&self) -> &Assembly {
        &self.assembly
    }

    /// The state of a module, to change between frames.
    pub fn resource_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.assembly.resources.get_mut()
    }

    /// The clock of the last frame.
    pub fn time(&self) -> FrameTime {
        self.time
    }

    /// Emits an event from outside the systems, such as input. The next frame sees it from its
    /// first stage on. The error lists what does not fit, as `path: reason`.
    pub fn emit(
        &mut self,
        kind: EventTypeId,
        data: BTreeMap<String, Value>,
    ) -> Result<(), Vec<String>> {
        self.bus.emit(&self.reporter.engine, None, kind, data)
    }

    /// Adds the objects of a scene. Problems become error events; the rest of the scene loads.
    pub fn load_scene(&mut self, scene: &SceneDoc) {
        for problem in self.scene.load(scene) {
            self.reporter.report(&mut self.bus, None, "", &problem);
        }
    }

    /// Removes the objects of a scene.
    pub fn unload_scene(&mut self, scene: Id) {
        self.scene.unload(scene);
    }

    /// Runs one frame, `delta` seconds after the last one.
    ///
    /// The error is a fatal one of a system. The game has stopped then, and every later call
    /// returns the same error.
    pub fn frame(&mut self, delta: f64) -> Result<(), SystemError> {
        if let Some(error) = &self.stopped {
            return Err(error.clone());
        }
        let delta = if delta.is_finite() {
            delta.max(0.0)
        } else {
            0.0
        };
        self.time.frame += 1;
        self.time.delta = delta;
        self.time.total += delta;
        for stage in Stage::ALL {
            self.run_stage(stage);
            if self.stopped.is_some() {
                break;
            }
        }
        self.bus.drain_to(&mut self.sinks);
        // From here on, events belong to the next frame.
        self.bus.begin_frame(self.time.frame + 1);
        self.stopped.clone().map_or(Ok(()), Err)
    }

    fn run_stage(&mut self, stage: Stage) {
        let Self {
            assembly,
            scene,
            bus,
            reporter,
            ..
        } = self;
        let mut changes = Vec::new();
        let (systems, resources) = assembly.stage(stage);
        for slot in systems {
            let mut commands = Commands::default();
            let done = slot.run(scene, &mut commands, bus, resources, self.time);
            if !commands.is_empty() {
                changes.push((slot.desc.name.clone(), commands));
            }
            if let Err(error) = done {
                reporter.report(bus, Some(stage), &slot.desc.name, &error);
                if error.severity == Severity::Fatal {
                    self.stopped = Some(error);
                    return;
                }
            }
        }
        for (system, commands) in changes {
            for problem in scene.apply(commands) {
                reporter.report(bus, Some(stage), &system, &problem);
            }
        }
    }
}
