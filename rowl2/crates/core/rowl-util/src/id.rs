use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

/// A non-nil 128-bit identifier ordered by its byte representation.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Id {
    bytes: [u8; 16],
}

impl Id {
    /// Returns a new version 7 identifier, strictly increasing within this process.
    pub fn new_v7() -> Id {
        // The uuid crate keeps one process-wide counter for `now_v7`.
        Id {
            bytes: Uuid::now_v7().into_bytes(),
        }
    }

    /// Returns the RFC 9562 version 5 identifier for `name` in `namespace`.
    pub fn v5(namespace: Id, name: &str) -> Id {
        let uuid = Uuid::new_v5(&Uuid::from_bytes(namespace.bytes), name.as_bytes());
        Id {
            bytes: *uuid.as_bytes(),
        }
    }

    /// Creates an identifier from big-endian bytes unless they are all zero.
    pub fn from_bytes(bytes: [u8; 16]) -> Result<Id, IdError> {
        if bytes == [0u8; 16] {
            Err(IdError::Nil)
        } else {
            Ok(Id { bytes })
        }
    }

    /// Returns the identifier's big-endian byte representation.
    pub fn to_bytes(self) -> [u8; 16] {
        self.bytes
    }

    /// Returns `v5(project, "node:<node>")`; this formula may never change.
    pub fn legacy_node(project: Id, node: i64) -> Id {
        Self::v5(project, &format!("node:{node}"))
    }

    /// Returns `v5(project, "obj:<node>:<object>")`; this formula may never change.
    pub fn legacy_object(project: Id, node: i64, object: &str) -> Id {
        Self::v5(project, &format!("obj:{node}:{object}"))
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({self})")
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&Uuid::from_bytes(self.bytes).hyphenated(), f)
    }
}

impl FromStr for Id {
    type Err = IdError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        // Of the shapes uuid accepts, only the hyphenated one has 36 characters.
        if input.len() != 36 {
            return Err(IdError::Syntax);
        }
        let uuid = Uuid::try_parse(input).map_err(|_| IdError::Syntax)?;
        Self::from_bytes(uuid.into_bytes())
    }
}

impl Serialize for Id {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        text.parse::<Id>().map_err(serde::de::Error::custom)
    }
}

/// Errors that prevent creating a valid [`Id`].
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum IdError {
    /// The text is not a 36 character hyphenated identifier.
    Syntax,
    /// The identifier bytes are all zero.
    Nil,
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            IdError::Syntax => "invalid id syntax",
            IdError::Nil => "nil id",
        };
        write!(f, "{text}")
    }
}

impl std::error::Error for IdError {}
