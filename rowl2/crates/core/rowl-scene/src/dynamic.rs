//! The only unsafe code of the crate: components whose type is known by id, not by Rust type.
//!
//! Every one of them has the same Rust type, [`Row`], and only ids that this module registered
//! with that layout exist outside it. That one fact is what each block below relies on.
#![allow(unsafe_code)]

use bevy_ecs::component::{ComponentDescriptor, ComponentId};
use bevy_ecs::entity::Entity;
use bevy_ecs::ptr::OwningPtr;
use bevy_ecs::world::World;

use crate::row::Row;

/// A component id registered with the layout of [`Row`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RowId(ComponentId);

impl RowId {
    /// Registers one more component type in `world`; ids must not be used with another world.
    pub(crate) fn register(world: &mut World) -> Self {
        Self(world.register_component_with_descriptor(ComponentDescriptor::new::<Row>()))
    }

    /// For building queries.
    pub(crate) fn id(self) -> ComponentId {
        self.0
    }

    /// Adds the component, or replaces it. Does nothing when the entity is gone.
    pub(crate) fn insert(self, world: &mut World, entity: Entity, row: Row) {
        if let Ok(mut entity) = world.get_entity_mut(entity) {
            OwningPtr::make(row, |row| {
                // SAFETY: the id was registered with the descriptor of `Row`, in this world, and
                // the pointer owns a `Row` that nobody uses afterwards.
                unsafe { entity.insert_by_id(self.0, row) };
            });
        }
    }

    pub(crate) fn get(self, world: &World, entity: Entity) -> Option<&Row> {
        let row = world.get_entity(entity).ok()?.get_by_id(self.0).ok()?;
        // SAFETY: the id was registered with the descriptor of `Row`, so the pointer is to one;
        // the lifetime is the one of the borrowed world.
        Some(unsafe { row.deref::<Row>() })
    }

    pub(crate) fn get_mut(self, world: &mut World, entity: Entity) -> Option<&mut Row> {
        let entity = world.get_entity_mut(entity).ok()?;
        let row = entity.into_mut_by_id(self.0).ok()?;
        // SAFETY: as in `get`; the world is borrowed exclusively for the same lifetime.
        Some(unsafe { row.into_inner().deref_mut::<Row>() })
    }

    /// Whether the component was there.
    pub(crate) fn remove(self, world: &mut World, entity: Entity) -> bool {
        let Ok(mut entity) = world.get_entity_mut(entity) else {
            return false;
        };
        let found = entity.contains_id(self.0);
        entity.remove_by_id(self.0);
        found
    }
}
