use rowl_util::{ErrorCode, Severity};

/// One problem found while loading a project file set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Problem {
    /// The project-relative path of the file containing the problem.
    path: String,
    /// The stable code identifying the problem class.
    code: ErrorCode,
    /// A human-readable description of the problem.
    message: String,
    /// How seriously the problem should be treated.
    severity: Severity,
}

impl Problem {
    /// Creates one loading problem.
    pub(crate) fn new(path: String, code: ErrorCode, message: String, severity: Severity) -> Self {
        Self {
            path,
            code,
            message,
            severity,
        }
    }

    /// Returns the project-relative path containing the problem.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the stable code identifying this problem.
    pub fn code(&self) -> ErrorCode {
        self.code
    }

    /// Returns a human-readable description of this problem.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns how seriously this problem should be treated.
    pub fn severity(&self) -> Severity {
        self.severity
    }
}
