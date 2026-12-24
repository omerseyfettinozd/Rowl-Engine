use std::fmt;

use rowl_game::GameError;
use rowl_history::HistoryError;
use rowl_platform::FileError;
use rowl_util::Id;

/// Why something cannot be done. Nothing was changed then.
#[derive(Debug)]
pub enum EditError {
    /// The project cannot be opened.
    Project(GameError),
    /// A file cannot be read or written.
    File(FileError),
    /// Nothing has this id, or the path leads nowhere.
    NotFound(String),
    /// Several things have this id, so it is not clear which one is meant.
    Unclear(Id),
    /// The project would not be right any more.
    Invalid(String),
    /// Another program changed the file since, so a change cannot be taken back.
    Changed(String),
    /// There is nothing to take back or to do again.
    Nothing,
    /// The picture cannot be made.
    Picture(String),
    /// The changes of the project cannot be read or written.
    History(HistoryError),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::Project(error) => write!(f, "{error}"),
            EditError::File(error) => write!(f, "{error}"),
            EditError::NotFound(what) => write!(f, "{what} does not exist"),
            EditError::Unclear(id) => write!(f, "{id} is there more than once"),
            EditError::Invalid(why) => f.write_str(why),
            EditError::Changed(path) => write!(f, "another program changed {path}"),
            EditError::Nothing => f.write_str("there is nothing to undo or redo"),
            EditError::Picture(why) => f.write_str(why),
            EditError::History(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<HistoryError> for EditError {
    fn from(error: HistoryError) -> Self {
        match error {
            HistoryError::File(error) => Self::File(error),
            HistoryError::Changed(path) => Self::Changed(path),
            HistoryError::Name(path) => Self::NotFound(path),
            other => Self::History(other),
        }
    }
}
