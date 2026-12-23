use std::collections::HashMap;
use std::fmt;
use std::num::NonZeroU32;

use crate::id::Id;

/// A dense four-byte index into an [`IdTable`].
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ShortId(NonZeroU32);

impl ShortId {
    /// Returns the zero-based index represented by this identifier.
    pub fn index(self) -> usize {
        (self.0.get() - 1) as usize
    }

    fn from_index(index: usize) -> Option<ShortId> {
        let stored = u32::try_from(index).ok()?.checked_add(1)?;
        Some(ShortId(NonZeroU32::new(stored)?))
    }
}

/// Error returned when an [`IdTable`] refuses a new entry.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct IdTableFull;

impl fmt::Display for IdTableFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "id table full")
    }
}

impl std::error::Error for IdTableFull {}

/// A dense bidirectional mapping between [`Id`] values and [`ShortId`] values.
#[derive(Clone, Debug)]
pub struct IdTable {
    limit: u32,
    entries: Vec<Id>,
    positions: HashMap<Id, ShortId>,
}

impl IdTable {
    /// Creates an empty table that accepts up to `u32::MAX` entries.
    pub fn new() -> Self {
        Self::with_limit(u32::MAX)
    }

    /// Creates an empty table that accepts at most `max` entries.
    pub fn with_limit(max: u32) -> Self {
        IdTable {
            limit: max,
            entries: Vec::new(),
            positions: HashMap::new(),
        }
    }

    /// Returns the existing short identifier or inserts `id` as the next entry.
    pub fn intern(&mut self, id: Id) -> Result<ShortId, IdTableFull> {
        if let Some(short_id) = self.positions.get(&id) {
            return Ok(*short_id);
        }
        if self.entries.len() >= self.limit as usize {
            return Err(IdTableFull);
        }
        let Some(short_id) = ShortId::from_index(self.entries.len()) else {
            return Err(IdTableFull);
        };
        self.entries.push(id);
        self.positions.insert(id, short_id);
        Ok(short_id)
    }

    /// Returns the short identifier for `id` when it is present.
    pub fn get(&self, id: Id) -> Option<ShortId> {
        self.positions.get(&id).copied()
    }

    /// Returns the identifier for `short_id` when it is present.
    pub fn resolve(&self, short_id: ShortId) -> Option<Id> {
        self.entries.get(short_id.index()).copied()
    }

    /// Returns the number of entries in this table.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether this table has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over entries in index order.
    pub fn iter(&self) -> impl Iterator<Item = (ShortId, Id)> + '_ {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(index, &id)| ShortId::from_index(index).map(|short_id| (short_id, id)))
    }
}

impl Default for IdTable {
    fn default() -> Self {
        Self::new()
    }
}
