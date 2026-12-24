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
    /// The id or the name that the problem is about.
    what: Option<String>,
    /// The one-based line, when the file could not be read.
    line: Option<usize>,
}

impl Problem {
    /// Creates one loading problem.
    pub(crate) fn new(path: String, code: ErrorCode, message: String, severity: Severity) -> Self {
        Self {
            path,
            code,
            message,
            severity,
            what: None,
            line: None,
        }
    }

    pub(crate) fn about(mut self, what: impl ToString) -> Self {
        self.what = Some(what.to_string());
        self
    }

    pub(crate) fn at_line(mut self, line: Option<usize>) -> Self {
        self.line = line;
        self
    }

    /// Returns the id or the name that this problem is about, such as that of a missing scene.
    pub fn what(&self) -> Option<&str> {
        self.what.as_deref()
    }

    /// Returns the one-based line of a problem that keeps the file from being read.
    pub fn line(&self) -> Option<usize> {
        self.line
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
