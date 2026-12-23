use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_schema::{ComponentTypeId, Scene as SceneDoc, Value};
use rowl_util::Id;

use crate::error::SceneError;
use crate::row::Row;
use crate::scene::{EntityId, Scene};

/// An object in a command: a live one, or one that an earlier command of the same list creates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    /// A live object.
    Live(EntityId),
    /// The object with this id once the commands before have run.
    Id(Id),
}

impl From<EntityId> for Target {
    fn from(object: EntityId) -> Self {
        Target::Live(object)
    }
}

#[derive(Clone, Debug)]
enum Command {
    Spawn(Id, String, Option<Target>),
    Despawn(Target),
    Insert(Target, ComponentTypeId, BTreeMap<String, Value>),
    Remove(Target, ComponentTypeId),
    Load(Arc<SceneDoc>),
    Unload(Id),
    Restore(BTreeMap<Id, BTreeMap<String, Value>>),
}

/// Changes of the scene's structure, collected by systems and applied at the end of a stage.
#[derive(Clone, Debug, Default)]
pub struct Commands(Vec<Command>);

impl Commands {
    /// Creates an object, below `parent` if there is one.
    pub fn spawn(&mut self, id: Id, name: impl Into<String>, parent: Option<Target>) -> Target {
        self.0.push(Command::Spawn(id, name.into(), parent));
        Target::Id(id)
    }

    /// Removes an object and everything below it.
    pub fn despawn(&mut self, object: impl Into<Target>) {
        self.0.push(Command::Despawn(object.into()));
    }

    /// Adds a component, or replaces the one of the same type. Components it requires are added
    /// with their defaults.
    pub fn insert(
        &mut self,
        object: impl Into<Target>,
        kind: ComponentTypeId,
        data: BTreeMap<String, Value>,
    ) {
        self.0.push(Command::Insert(object.into(), kind, data));
    }

    /// Removes a component; refused while another one of the object requires it.
    pub fn remove(&mut self, object: impl Into<Target>, kind: ComponentTypeId) {
        self.0.push(Command::Remove(object.into(), kind));
    }

    /// Adds the objects of a scene file, as [`Scene::load`].
    pub fn load(&mut self, scene: Arc<SceneDoc>) {
        self.0.push(Command::Load(scene));
    }

    /// Removes the objects of a scene file, as [`Scene::unload`].
    pub fn unload(&mut self, scene: Id) {
        self.0.push(Command::Unload(scene));
    }

    /// Puts saved fields back, as [`Scene::restore`].
    pub fn restore(&mut self, state: BTreeMap<Id, BTreeMap<String, Value>>) {
        self.0.push(Command::Restore(state));
    }

    /// Whether there is nothing to do.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Adds the commands of `later` behind these.
    pub fn append(&mut self, later: &mut Commands) {
        self.0.append(&mut later.0);
    }
}

impl Scene {
    /// Applies commands in order. One that fails is reported and does not stop the rest.
    pub fn apply(&mut self, commands: Commands) -> Vec<SceneError> {
        let mut problems = Vec::new();
        for command in commands.0 {
            if let Err(error) = self.run(command, &mut problems) {
                problems.push(error);
            }
        }
        problems
    }

    fn find(&self, target: Target) -> Result<EntityId, SceneError> {
        match target {
            Target::Live(object) => self.meta(object).map(|_| object),
            Target::Id(id) => self.by_id(id),
        }
        .ok_or(SceneError::Gone)
    }

    fn run(&mut self, command: Command, problems: &mut Vec<SceneError>) -> Result<(), SceneError> {
        match command {
            Command::Spawn(id, name, parent) => {
                let parent = parent.map(|parent| self.find(parent)).transpose()?;
                let object = self.create(id, None, &name, true)?;
                if let Some(parent) = parent {
                    self.attach(object, parent);
                }
            }
            Command::Despawn(object) => {
                let object = self.find(object)?;
                self.destroy(object)?;
            }
            Command::Insert(object, kind, data) => {
                let object = self.find(object)?;
                self.insert_with_required(object, kind, data, problems)?;
            }
            Command::Remove(object, kind) => {
                let object = self.find(object)?;
                self.remove_component(object, kind)?;
            }
            Command::Load(scene) => problems.extend(self.load(&scene)),
            Command::Unload(scene) => self.unload(scene),
            Command::Restore(state) => self.restore(&state),
        }
        Ok(())
    }

    fn insert_with_required(
        &mut self,
        object: EntityId,
        kind: ComponentTypeId,
        data: BTreeMap<String, Value>,
        problems: &mut Vec<SceneError>,
    ) -> Result<(), SceneError> {
        let schemas = Arc::clone(self.schemas());
        let mut open = vec![(kind, data)];
        while let Some((kind, data)) = open.pop() {
            let schema = schemas.get(kind).ok_or(SceneError::NotThere)?;
            // A replaced component stays the same one for saves.
            let old = self
                .component(object, kind)
                .map(|component| component.row.clone());
            let id = old.as_ref().map_or_else(Id::new_v7, |old| old.id);
            let (mut row, bad) = Row::new(schema, id, data);
            if let Some(old) = old {
                row.follow(&old);
            }
            problems.extend(
                bad.into_iter()
                    .map(|reason| SceneError::BadField(id, reason)),
            );
            self.put(object, kind, row);
            for required in &schema.requires {
                if let Ok(kind) = schemas.lookup(required.as_str())
                    && self.component(object, kind).is_none()
                {
                    open.push((kind, BTreeMap::new()));
                }
            }
        }
        Ok(())
    }

    fn remove_component(
        &mut self,
        object: EntityId,
        kind: ComponentTypeId,
    ) -> Result<(), SceneError> {
        let schemas = Arc::clone(self.schemas());
        let name = &schemas.get(kind).ok_or(SceneError::NotThere)?.type_name;
        for other in self.components(object) {
            if let Some(schema) = schemas.get(other)
                && schema.requires.contains(name)
            {
                return Err(SceneError::Required(schema.type_name.clone()));
            }
        }
        let row = self.row_id(kind).ok_or(SceneError::NotThere)?;
        if !row.remove(&mut self.world, object.0) {
            return Err(SceneError::NotThere);
        }
        Ok(())
    }
}
