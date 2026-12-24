use std::fmt;

use rowl_util::{Coded, ErrorCode, Severity};

use crate::kinds::Kind;

/// An error that prevents reading a project document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DocError {
    /// The bytes are not syntactically valid JSON.
    Syntax {
        /// A human-readable description of the syntax problem.
        message: String,
        /// The one-based line of the syntax problem.
        line: usize,
        /// The one-based column of the syntax problem.
        column: usize,
    },
    /// The document does not declare the expected project format.
    BadFormat {
        /// A human-readable description of the format problem.
        message: String,
    },
    /// The document declares a different project file kind.
    WrongKind {
        /// The kind expected by the caller.
        expected: Kind,
        /// The complete format text found in the document.
        found: String,
    },
    /// The document declares a newer format version than this crate supports.
    NewerVersion {
        /// The version found in the document.
        found: u32,
        /// The newest version supported by this crate.
        supported: u32,
    },
    /// A field value does not satisfy the document schema.
    Invalid {
        /// A human-readable description of the field problem.
        message: String,
        /// The one-based line of the problem when known.
        line: usize,
        /// The one-based column of the problem when known.
        column: usize,
    },
}

impl DocError {
    /// The one-based line of the problem when known.
    pub fn line(&self) -> Option<usize> {
        match self {
            DocError::Syntax { line, .. } | DocError::Invalid { line, .. } => {
                Some(*line).filter(|line| *line > 0)
            }
            _ => None,
        }
    }
}

impl fmt::Display for DocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocError::Syntax {
                message,
                line,
                column,
            }
            | DocError::Invalid {
                message,
                line,
                column,
            } => write!(f, "{message} at line {line} column {column}"),
            DocError::BadFormat { message } => write!(f, "bad format: {message}"),
            DocError::WrongKind { expected, found } => {
                write!(f, "expected a {} file, found {found}", expected.name())
            }
            DocError::NewerVersion { found, supported } => write!(
                f,
                "made with a newer version: format {found}, this version reads up to {supported}"
            ),
        }
    }
}

impl std::error::Error for DocError {}

impl Coded for DocError {
    fn code(&self) -> ErrorCode {
        match self {
            DocError::Syntax { .. } => ErrorCode::new("schema.syntax"),
            DocError::BadFormat { .. } => ErrorCode::new("schema.bad_format"),
            DocError::WrongKind { .. } => ErrorCode::new("schema.wrong_kind"),
            DocError::NewerVersion { .. } => ErrorCode::new("schema.newer_version"),
            DocError::Invalid { .. } => ErrorCode::new("schema.invalid"),
        }
    }

    fn severity(&self) -> Severity {
        match self {
            DocError::NewerVersion { .. } => Severity::Fatal,
            _ => Severity::Recoverable,
        }
    }
}
