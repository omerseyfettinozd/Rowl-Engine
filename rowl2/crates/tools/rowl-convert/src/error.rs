use std::fmt;

/// Why nothing was converted.
#[derive(Debug)]
pub enum ConvertError {
    /// A file without which there is nothing to convert is missing.
    Missing(&'static str),
    /// A file cannot be read as what it should be.
    Invalid {
        /// The file in the old project.
        file: String,
        /// What is wrong with it.
        reason: String,
    },
    /// Two old files would end up at the same new path.
    PathClash(String),
    /// The target folder may not be written.
    Target(String),
    /// The file system refused an operation.
    Io {
        /// What was being read or written.
        path: String,
        /// The system's message.
        reason: String,
    },
}

impl ConvertError {
    pub(crate) fn invalid(file: &str, reason: impl Into<String>) -> Self {
        Self::Invalid {
            file: file.to_owned(),
            reason: reason.into(),
        }
    }
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(what) => write!(f, "missing {what}"),
            Self::Invalid { file, reason } => write!(f, "{file}: {reason}"),
            Self::PathClash(path) => write!(f, "two old files would both become {path}"),
            Self::Target(reason) => write!(f, "cannot use the target folder: {reason}"),
            Self::Io { path, reason } => write!(f, "{path}: {reason}"),
        }
    }
}

impl std::error::Error for ConvertError {}
