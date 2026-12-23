use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use rowl_schema::{
    ComponentSchema, ComponentTypeId, Field, Object, Scene as SceneDoc, SchemaRegistry, Value,
};
use rowl_util::Id;

use crate::dynamic::RowId;
use crate::error::SceneError;
use crate::row::{Cell, CellRef, ReadField, Row};

/// A live object. It ends with the object and must never be written to a file.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EntityId(pub(crate) Entity);

impl EntityId {
    /// For passing through a C interface; the bits have no meaning of their own.
    pub fn to_bits(self) -> u64 {
        self.0.to_bits()
    }

    /// The inverse of [`EntityId::to_bits`]; `None` for bits that never were an object.
    pub fn from_bits(bits: u64) -> Option<Self> {
        Entity::try_from_bits(bits).map(Self)
    }
}

/// What every object has besides its components.
#[derive(Component, Debug)]
pub(crate) struct Meta {
    id: Id,
    /// The scene file it came from; `None` when created during play.
    scene: Option<Id>,
    name: String,
    parent: Option<Entity>,
    children: Vec<Entity>,
    /// Creation order, which is also the drawing order.
    pub(crate) order: u64,
    active: bool,
    /// Active, and so are all its parents.
    pub(crate) live: bool,
    /// The scene's stamp when `live` last became true again.
    pub(crate) shown: u64,
}

/// The live objects of a running game.
pub struct Scene {
    pub(crate) world: World,
    schemas: Arc<SchemaRegistry>,
    /// By [`ComponentTypeId::index`].
    rows: Vec<RowId>,
    by_id: HashMap<Id, Entity>,
    next_order: u64,
    /// Raised before every change, so a change is always later than any query before it.
    stamp: u64,
}

impl std::fmt::Debug for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scene")
            .field("objects", &self.by_id.len())
            .finish_non_exhaustive()
    }
}

impl Scene {
    /// An empty scene that knows every registered component type.
    pub fn new(schemas: Arc<SchemaRegistry>) -> Self {
        let mut world = World::new();
        let rows = schemas
            .iter()
            .map(|_| RowId::register(&mut world))
            .collect();
        Self {
            world,
            schemas,
            rows,
            by_id: HashMap::new(),
            next_order: 0,
            stamp: 0,
        }
    }

    /// The component types of this scene.
    pub fn schemas(&self) -> &Arc<SchemaRegistry> {
        &self.schemas
    }

    /// Number of objects, inactive ones included.
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Whether there are no objects.
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub(crate) fn stamp(&self) -> u64 {
        self.stamp
    }

    pub(crate) fn row_id(&self, kind: ComponentTypeId) -> Option<RowId> {
        self.rows.get(kind.index()).copied()
    }

    pub(crate) fn meta(&self, object: EntityId) -> Option<&Meta> {
        self.world.get::<Meta>(object.0)
    }

    /// Adds the objects of a scene file. What does not fit is left out and reported.
    pub fn load(&mut self, scene: &SceneDoc) -> Vec<SceneError> {
        let mut problems = Vec::new();
        let mut added = Vec::new();
        for object in &scene.objects {
            match self.create(object.id, Some(scene.id), &object.name, object.active) {
                Ok(entity) => {
                    self.load_components(entity, object, &mut problems);
                    added.push((entity, object));
                }
                Err(error) => problems.push(error),
            }
        }
        // A child may come before its parent in the file.
        for (entity, object) in added {
            let Some(parent) = object.parent else {
                continue;
            };
            let parent = self.by_id(parent);
            if !parent.is_some_and(|parent| self.attach(entity, parent)) {
                problems.push(SceneError::BadParent(object.id));
            }
        }
        problems
    }

    fn load_components(
        &mut self,
        entity: EntityId,
        object: &Object,
        problems: &mut Vec<SceneError>,
    ) {
        let schemas = Arc::clone(&self.schemas);
        for component in &object.components {
            let name = &component.type_name;
            let kind = schemas.lookup(name.as_str());
            let Some((kind, schema)) = kind.ok().and_then(|id| Some((id, schemas.get(id)?))) else {
                problems.push(SceneError::UnknownComponent(component.id, name.clone()));
                continue;
            };
            if self.component(entity, kind).is_some() {
                problems.push(SceneError::DuplicateComponent(object.id, name.clone()));
                continue;
            }
            let (mut row, bad) = Row::new(schema, component.id, component.data.clone());
            row.enabled = component.enabled;
            let report = |reason| SceneError::BadField(component.id, reason);
            problems.extend(bad.into_iter().map(report));
            self.put(entity, kind, row);
        }
    }

    pub(crate) fn create(
        &mut self,
        id: Id,
        scene: Option<Id>,
        name: &str,
        active: bool,
    ) -> Result<EntityId, SceneError> {
        if self.by_id.contains_key(&id) {
            return Err(SceneError::DuplicateObject(id));
        }
        let meta = Meta {
            id,
            scene,
            name: name.to_owned(),
            parent: None,
            children: Vec::new(),
            order: self.next_order,
            active,
            live: active,
            shown: 0,
        };
        self.next_order += 1;
        let entity = self.world.spawn(meta).id();
        self.by_id.insert(id, entity);
        Ok(EntityId(entity))
    }

    /// Puts an object that has no parent yet below another one; a cycle is refused.
    pub(crate) fn attach(&mut self, child: EntityId, parent: EntityId) -> bool {
        let mut above = Some(parent);
        while let Some(object) = above {
            if object == child {
                return false;
            }
            above = self.parent(object);
        }
        let Some(mut meta) = self.world.get_mut::<Meta>(parent.0) else {
            return false;
        };
        meta.children.push(child.0);
        if let Some(mut meta) = self.world.get_mut::<Meta>(child.0) {
            meta.parent = Some(parent.0);
        }
        self.refresh_live(child);
        true
    }

    /// Recomputes `live` from an object downwards.
    fn refresh_live(&mut self, object: EntityId) {
        self.stamp += 1;
        let mut open = vec![object.0];
        while let Some(entity) = open.pop() {
            let above = self.world.get::<Meta>(entity).and_then(|meta| meta.parent);
            let above = above.and_then(|parent| self.world.get::<Meta>(parent));
            let above = above.is_none_or(|parent| parent.live);
            if let Some(mut meta) = self.world.get_mut::<Meta>(entity) {
                let live = above && meta.active;
                if live && !meta.live {
                    meta.shown = self.stamp;
                }
                meta.live = live;
                open.extend_from_slice(&meta.children);
            }
        }
    }

    pub(crate) fn put(&mut self, entity: EntityId, kind: ComponentTypeId, mut row: Row) {
        self.stamp += 1;
        row.changed = self.stamp;
        if let Some(id) = self.row_id(kind) {
            id.insert(&mut self.world, entity.0, row);
        }
    }

    /// Removes an object with everything below it.
    pub(crate) fn destroy(&mut self, object: EntityId) -> Result<(), SceneError> {
        let parent = self.meta(object).ok_or(SceneError::Gone)?.parent;
        if let Some(mut meta) = parent.and_then(|parent| self.world.get_mut::<Meta>(parent)) {
            meta.children.retain(|child| *child != object.0);
        }
        let mut open = vec![object.0];
        while let Some(entity) = open.pop() {
            if let Some(meta) = self.world.get::<Meta>(entity) {
                open.extend_from_slice(&meta.children);
                self.by_id.remove(&meta.id);
            }
            self.world.despawn(entity);
        }
        Ok(())
    }

    /// Removes the objects of one scene file, and whatever was put below them during play.
    pub fn unload(&mut self, scene: Id) {
        // In creation order, so that the places they leave are reused the same way every time.
        let of_scene = |object: &EntityId| {
            let meta = self.meta(*object);
            meta.is_some_and(|meta| meta.scene == Some(scene))
        };
        let gone: Vec<EntityId> = self.iter_ids().filter(of_scene).collect();
        for entity in gone {
            // An error only means that it went with its parent.
            let _ = self.destroy(entity);
        }
    }

    /// The live object with this id.
    pub fn by_id(&self, id: Id) -> Option<EntityId> {
        self.by_id.get(&id).copied().map(EntityId)
    }

    /// Every object, inactive ones included, in creation order.
    pub fn iter_ids(&self) -> impl ExactSizeIterator<Item = EntityId> + use<> {
        let order = |entity: &Entity| self.world.get::<Meta>(*entity).map(|meta| meta.order);
        let mut all: Vec<Entity> = self.by_id.values().copied().collect();
        all.sort_unstable_by_key(order);
        all.into_iter().map(EntityId)
    }

    /// The id of an object in its scene file.
    pub fn id_of(&self, object: EntityId) -> Option<Id> {
        Some(self.meta(object)?.id)
    }

    /// The name of an object.
    pub fn name(&self, object: EntityId) -> Option<&str> {
        Some(&self.meta(object)?.name)
    }

    /// The object this one moves with.
    pub fn parent(&self, object: EntityId) -> Option<EntityId> {
        self.meta(object)?.parent.map(EntityId)
    }

    /// Whether the object and everything above it is active.
    pub fn is_active(&self, object: EntityId) -> bool {
        self.meta(object).is_some_and(|meta| meta.live)
    }

    /// Switches an object on or off, and with it everything below.
    pub fn set_active(&mut self, object: EntityId, active: bool) -> Result<(), SceneError> {
        let mut meta = self
            .world
            .get_mut::<Meta>(object.0)
            .ok_or(SceneError::Gone)?;
        meta.active = active;
        self.refresh_live(object);
        Ok(())
    }

    /// A component of an object, also of an inactive one.
    pub fn component(&self, object: EntityId, kind: ComponentTypeId) -> Option<ComponentRef<'_>> {
        let row = self.row_id(kind)?.get(&self.world, object.0)?;
        Some(ComponentRef { row, kind })
    }

    /// The component types of an object, in registration order.
    pub fn components(&self, object: EntityId) -> impl Iterator<Item = ComponentTypeId> {
        let kinds = self.schemas.iter().map(|(kind, _)| kind);
        kinds.filter(move |kind| self.component(object, *kind).is_some())
    }

    /// A component to change.
    pub fn component_mut(
        &mut self,
        object: EntityId,
        kind: ComponentTypeId,
    ) -> Option<ComponentMut<'_>> {
        let schema = self.schemas.get(kind)?;
        let id = self.rows.get(kind.index())?;
        let row = id.get_mut(&mut self.world, object.0)?;
        self.stamp += 1;
        Some(ComponentMut {
            row,
            kind,
            schema,
            stamp: self.stamp,
        })
    }

    /// What a save needs: by component id, the `saved` fields that changed since loading.
    pub fn state(&self) -> BTreeMap<Id, BTreeMap<String, Value>> {
        let mut state = BTreeMap::new();
        let objects: Vec<EntityId> = self.iter_ids().collect();
        for (kind, schema) in self.schemas.iter() {
            for object in &objects {
                let Some(ComponentRef { row, .. }) = self.component(*object, kind) else {
                    continue;
                };
                let fields = schema.fields.iter().zip(&row.cells).zip(&row.touched);
                let changed: BTreeMap<_, _> = fields
                    .filter(|((field, _), touched)| field.saved && **touched)
                    .map(|((field, cell), _)| (field.name.clone(), cell.to_value()))
                    .collect();
                if !changed.is_empty() {
                    state.insert(row.id, changed);
                }
            }
        }
        state
    }

    /// Puts saved fields back; what no longer exists or fits is skipped.
    pub fn restore(&mut self, state: &BTreeMap<Id, BTreeMap<String, Value>>) {
        let schemas = Arc::clone(&self.schemas);
        let objects: Vec<EntityId> = self.iter_ids().collect();
        for (kind, schema) in schemas.iter() {
            for &object in &objects {
                let saved = self
                    .component(object, kind)
                    .and_then(|c| state.get(&c.id()));
                let Some(saved) = saved else { continue };
                if let Some(mut component) = self.component_mut(object, kind) {
                    for (name, value) in schema.saved_part(saved) {
                        // `saved_part` returns only fields that exist and fit.
                        let _ = component.set_by_name(&name, &value);
                    }
                }
            }
        }
    }
}

/// A component to read.
#[derive(Clone, Copy, Debug)]
pub struct ComponentRef<'a> {
    pub(crate) row: &'a Row,
    pub(crate) kind: ComponentTypeId,
}

impl<'a> ComponentRef<'a> {
    /// Identity of the component in its scene file.
    pub fn id(&self) -> Id {
        self.row.id
    }

    /// Whether the component is switched on.
    pub fn is_enabled(&self) -> bool {
        self.row.enabled
    }

    /// Reads a field; `None` only for a field of another component type.
    pub fn read<T: ReadField>(&self, field: Field<T>) -> Option<T::Out<'a>> {
        if field.component() != self.kind {
            return None;
        }
        T::read(CellRef(self.row.cells.get(field.index())?))
    }

    /// Reads a list, struct or `any` field in place.
    pub fn json(&self, field: Field<Value>) -> Option<&'a Value> {
        match self.row.cells.get(field.index())? {
            Cell::Json(value) if field.component() == self.kind => Some(value),
            _ => None,
        }
    }
}

/// A component to change. Changes show up in queries for changed components and in saves.
#[derive(Debug)]
pub struct ComponentMut<'a> {
    row: &'a mut Row,
    kind: ComponentTypeId,
    schema: &'a ComponentSchema,
    stamp: u64,
}

impl ComponentMut<'_> {
    /// For reading; the same as [`Scene::component`].
    pub fn as_ref(&self) -> ComponentRef<'_> {
        ComponentRef {
            row: self.row,
            kind: self.kind,
        }
    }

    /// Switches the component on or off.
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.row.enabled != enabled {
            self.row.enabled = enabled;
            self.row.changed = self.stamp;
        }
    }

    /// Writes a field; a value that does not fit its schema is refused.
    pub fn set<T>(&mut self, field: Field<T>, value: &Value) -> Result<(), SceneError> {
        if field.component() != self.kind {
            return Err(SceneError::NotThere);
        }
        self.set_at(field.index(), value)
    }

    /// Writes a field found by name, for scripts and the editor.
    pub fn set_by_name(&mut self, name: &str, value: &Value) -> Result<(), SceneError> {
        let index = self.schema.fields.iter().position(|f| f.name == name);
        self.set_at(index.ok_or(SceneError::NotThere)?, value)
    }

    fn set_at(&mut self, index: usize, value: &Value) -> Result<(), SceneError> {
        let field = self.schema.fields.get(index);
        let field = field.ok_or(SceneError::NotThere)?;
        let cell = Some(value).filter(|value| field.accepts(value));
        let cell = cell.and_then(|value| Cell::from_value(&field.type_name, value));
        let Some(cell) = cell else {
            let reason = format!("{}: does not fit `{}`", field.name, field.type_name);
            return Err(SceneError::BadField(self.row.id, reason));
        };
        if self.row.cells[index] != cell {
            self.row.cells[index] = cell;
            self.row.touched[index] = true;
            self.row.changed = self.stamp;
        }
        Ok(())
    }
}
