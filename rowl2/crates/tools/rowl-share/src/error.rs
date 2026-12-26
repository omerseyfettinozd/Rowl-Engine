use std::fmt;

use rowl_online::OnlineError;

/// Why a project was not shared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShareError {
    /// Nobody said where the common place is.
    NoPlace,
    /// This is no address of one.
    Address(String),
    /// The folder is a part of something bigger that is in git already.
    Inside(String),
    /// There is another project.
    Other(String),
    /// There is no project.
    NoProject,
    /// The folder where it should go has something in it.
    Full(String),
    /// Somebody used a newer editor, which writes this file in a way that is not known here.
    Newer(String),
    /// The network, or who is on the other side.
    Online(OnlineError),
    /// The other side did not want it, for this reason.
    Rejected(String),
    /// Others were always faster.
    Busy,
    /// Nobody wanted it any more.
    Stopped,
    /// A file cannot be read or written.
    File(String),
    /// Something else.
    Git(String),
}

impl ShareError {
    /// A name that programs understand.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoPlace => "no_place",
            Self::Address(_) | Self::Online(OnlineError::Address(_)) => "address",
            Self::Inside(_) => "inside",
            Self::Other(_) => "other",
            Self::NoProject => "no_project",
            Self::Full(_) => "full",
            Self::Newer(_) => "newer",
            Self::Online(OnlineError::Refused) => "refused",
            Self::Online(OnlineError::NotFound) => "not_found",
            Self::Online(OnlineError::Unsafe(_)) => "unsafe",
            Self::Online(OnlineError::Offline(_)) => "offline",
            Self::Online(OnlineError::Status(_)) => "server",
            Self::Rejected(_) => "rejected",
            Self::Busy => "busy",
            Self::Stopped => "stopped",
            Self::File(_) => "file",
            Self::Git(_) => "git",
        }
    }
}

impl fmt::Display for ShareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPlace => f.write_str("the project has no common place"),
            Self::Address(address) => write!(f, "{address} is no address of a common place"),
            Self::Inside(folder) => write!(f, "the project is part of what is in {folder}"),
            Self::Other(name) => write!(f, "there is another project: {name}"),
            Self::NoProject => f.write_str("there is no project"),
            Self::Full(folder) => write!(f, "{folder} is not empty"),
            Self::Newer(file) => write!(f, "{file} was written by a newer editor"),
            Self::Online(error) => error.fmt(f),
            Self::Busy => f.write_str("others were always faster"),
            Self::Stopped => f.write_str("stopped"),
            Self::Rejected(why) | Self::File(why) | Self::Git(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ShareError {}

/// What libgit2 answers. Nobody outside gets to see its errors, so this is no `From`.
pub(crate) trait Git<T> {
    fn git(self) -> Result<T, ShareError>;
}

impl<T> Git<T> for Result<T, git2::Error> {
    fn git(self) -> Result<T, ShareError> {
        self.map_err(|error| ShareError::Git(error.message().to_owned()))
    }
}

impl From<std::io::Error> for ShareError {
    fn from(error: std::io::Error) -> Self {
        Self::File(error.to_string())
    }
}
