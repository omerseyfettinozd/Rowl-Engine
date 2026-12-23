use std::fmt;

use rowl_schema::RegistryError;
use rowl_util::{Coded, ErrorCode, Severity};

use crate::module::ModuleId;

/// Why the modules cannot work together. The game does not start with one of these.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegisterError {
    /// The module at fault.
    pub module: ModuleId,
    /// What is wrong.
    pub kind: RegisterErrorKind,
}

/// See [`RegisterError`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegisterErrorKind {
    /// Two modules have the same id.
    DuplicateModule,
    /// A module it depends on is not there.
    MissingModule(ModuleId),
    /// Modules depend on each other in a circle.
    ModuleCycle,
    /// The name belongs to the engine or to another module.
    Namespace(String),
    /// Only built-in modules may register this.
    NotAllowed(&'static str),
    /// A component schema was refused, or a component or field was not found.
    Schema(RegistryError),
    /// A required component is not registered.
    MissingComponent(String),
    /// A field refers to something that does not exist, such as `ref:scnee`.
    UnknownKind(String),
    /// An event type or system of this name exists already.
    Duplicate(String),
    /// No such event type.
    UnknownEvent(String),
    /// `before` or `after` names a system that is not in the same stage.
    UnknownSystem(String),
    /// Systems wait for each other in a circle.
    SystemCycle(String),
    /// A service it needs was not registered.
    MissingService(&'static str),
}

impl fmt::Display for RegisterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use RegisterErrorKind as K;
        write!(f, "module `{}`: ", self.module)?;
        match &self.kind {
            K::DuplicateModule => write!(f, "is there twice"),
            K::MissingModule(id) => write!(f, "needs the module `{id}`"),
            K::ModuleCycle => write!(f, "depends on itself through other modules"),
            K::Namespace(name) => write!(f, "may not register `{name}`"),
            K::NotAllowed(what) => write!(f, "may not register a {what}"),
            K::Schema(error) => write!(f, "{error}"),
            K::MissingComponent(name) => write!(f, "component `{name}` is required but missing"),
            K::UnknownKind(kind) => write!(f, "`{kind}` does not exist"),
            K::Duplicate(name) => write!(f, "`{name}` is registered twice"),
            K::UnknownEvent(name) => write!(f, "event `{name}` is not registered"),
            K::UnknownSystem(name) => write!(f, "system `{name}` is not in the same stage"),
            K::SystemCycle(name) => write!(f, "system `{name}` waits for itself"),
            K::MissingService(name) => write!(f, "needs the service `{name}`"),
        }
    }
}

impl std::error::Error for RegisterError {}

impl Coded for RegisterError {
    fn code(&self) -> ErrorCode {
        ErrorCode::new("module.register")
    }

    fn severity(&self) -> Severity {
        Severity::Fatal
    }
}

/// An error a system returns. `Fatal` stops the game loop, the others are reported.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SystemError {
    /// Stable code such as `audio.decode_failed`.
    pub code: ErrorCode,
    /// For developers, in English; never shown to players.
    pub message: String,
    /// How bad it is.
    pub severity: Severity,
}

impl SystemError {
    /// Turns any engine error into one of a system.
    pub fn from_coded(error: &(impl Coded + fmt::Display)) -> Self {
        Self {
            code: error.code(),
            message: error.to_string(),
            severity: error.severity(),
        }
    }
}

impl fmt::Display for SystemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for SystemError {}

impl Coded for SystemError {
    fn code(&self) -> ErrorCode {
        self.code
    }

    fn severity(&self) -> Severity {
        self.severity
    }
}
