use std::fmt;

use serde::{Deserialize, Serialize};

use crate::id::IdError;
use crate::short_id::IdTableFull;

/// How seriously an error should be treated.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// A warning that does not by itself stop execution.
    Warn,
    /// An error from which execution can recover.
    Recoverable,
    /// An error that must stop execution.
    Fatal,
}

/// A stable dotted code identifying an error class.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ErrorCode(&'static str);

impl ErrorCode {
    /// Creates a validated code; invalid text fails const evaluation.
    pub const fn new(code: &'static str) -> Self {
        assert!(is_valid_code(code), "invalid error code");
        Self(code)
    }

    /// Returns the code text.
    pub fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

const fn is_valid_code(code: &str) -> bool {
    let bytes = code.as_bytes();
    let mut dots = 0;
    let mut part_start = true;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'.' if part_start => return false,
            b'.' => {
                dots += 1;
                part_start = true;
            }
            b'a'..=b'z' => part_start = false,
            b'0'..=b'9' | b'_' if !part_start => {}
            _ => return false,
        }
        index += 1;
    }
    dots == 1 && !part_start
}

/// An error with a stable [`ErrorCode`] and [`Severity`].
pub trait Coded: std::error::Error {
    /// Returns the stable code identifying this error.
    fn code(&self) -> ErrorCode;

    /// Returns the severity of this error.
    fn severity(&self) -> Severity;
}

impl Coded for IdError {
    fn code(&self) -> ErrorCode {
        match self {
            IdError::Syntax => ErrorCode::new("util.id_syntax"),
            IdError::Nil => ErrorCode::new("util.id_nil"),
        }
    }

    fn severity(&self) -> Severity {
        Severity::Recoverable
    }
}

impl Coded for IdTableFull {
    fn code(&self) -> ErrorCode {
        ErrorCode::new("util.id_table_full")
    }

    fn severity(&self) -> Severity {
        Severity::Fatal
    }
}
