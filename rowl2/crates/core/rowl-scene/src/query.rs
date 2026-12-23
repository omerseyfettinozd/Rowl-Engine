use bevy_ecs::query::{QueryBuilder, QueryState};
use rowl_schema::ComponentTypeId;

use crate::scene::{ComponentRef, EntityId, Meta, Scene};

/// Which objects a system wants.
#[derive(Clone, Debug, Default)]
pub struct QuerySpec {
    with: Vec<ComponentTypeId>,
    without: Vec<ComponentTypeId>,
    changed: Vec<ComponentTypeId>,
}

impl QuerySpec {
    /// Every active object.
    pub fn new() -> Self {
        Self::default()
    }

    /// Only objects with this component, switched on.
    #[must_use]
    pub fn with(mut self, kind: ComponentTypeId) -> Self {
        self.with.push(kind);
        self
    }

    /// Only objects without this component, or with it switched off.
    #[must_use]
    pub fn without(mut self, kind: ComponentTypeId) -> Self {
        self.without.push(kind);
        self
    }

    /// Only objects with this component, added or changed since the last run of this query, or
    /// switched on again since then: a change while they were off would be missed otherwise.
    /// With several, one changed is enough.
    #[must_use]
    pub fn changed(mut self, kind: ComponentTypeId) -> Self {
        self.with.push(kind);
        self.changed.push(kind);
        self
    }
}

/// A query ready to run. Each system keeps its own: it remembers what it has seen.
pub struct PreparedQuery {
    spec: QuerySpec,
    state: QueryState<(bevy_ecs::entity::Entity, &'static Meta)>,
    seen: u64,
}

impl std::fmt::Debug for PreparedQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("PreparedQuery").field(&self.spec).finish()
    }
}

/// An object found by a query.
#[derive(Clone, Copy, Debug)]
pub struct ObjectRef<'a> {
    scene: &'a Scene,
    id: EntityId,
}

impl<'a> ObjectRef<'a> {
    /// The object.
    pub fn id(&self) -> EntityId {
        self.id
    }

    /// One of its components.
    pub fn get(&self, kind: ComponentTypeId) -> Option<ComponentRef<'a>> {
        self.scene.component(self.id, kind)
    }
}

impl Scene {
    /// Prepares a query; it may only run on this scene.
    pub fn prepare(&mut self, spec: QuerySpec) -> PreparedQuery {
        let ids = |kinds: &[ComponentTypeId]| -> Vec<_> {
            kinds.iter().filter_map(|kind| self.row_id(*kind)).collect()
        };
        let with = ids(&spec.with);
        let mut builder = QueryBuilder::new(&mut self.world);
        for row in with {
            builder.with_id(row.id());
        }
        PreparedQuery {
            state: builder.build(),
            spec,
            seen: 0,
        }
    }

    /// Runs a query over the active objects, in creation order, so that every run of the game
    /// sees them in the same order.
    pub fn query<'a>(
        &'a self,
        query: &mut PreparedQuery,
    ) -> impl ExactSizeIterator<Item = ObjectRef<'a>> + use<'a> {
        let since = std::mem::replace(&mut query.seen, self.stamp());
        let spec = &query.spec;
        let mut found: Vec<(u64, EntityId)> = Vec::new();
        for (entity, meta) in query.state.iter(&self.world) {
            let object = EntityId(entity);
            let row = |kind: &ComponentTypeId| self.component(object, *kind).map(|c| c.row);
            let on = |kind: &ComponentTypeId| row(kind).is_some_and(|row| row.enabled);
            let new = |kind: &ComponentTypeId| {
                row(kind).is_some_and(|row| row.changed.max(meta.shown) > since)
            };
            if meta.live
                && spec.with.iter().all(on)
                && !spec.without.iter().any(on)
                && (spec.changed.is_empty() || spec.changed.iter().any(new))
            {
                found.push((meta.order, object));
            }
        }
        found.sort_unstable();
        found
            .into_iter()
            .map(|(_, id)| ObjectRef { scene: self, id })
    }
}
