use std::fmt;

use rowl_schema::VarOpError;
use rowl_util::{Coded, ErrorCode, Id, Severity};

use crate::condition::{ConditionError, EvalError};

/// Something in a scene that does not work. The story goes on without it.
#[derive(Clone, Debug, PartialEq)]
pub struct StoryProblem {
    /// The scene.
    pub scene: Id,
    /// The component, option or edge.
    pub place: Id,
    /// What is wrong.
    pub error: StoryError,
}

/// See [`StoryProblem`].
#[derive(Clone, Debug, PartialEq)]
pub enum StoryError {
    /// The condition cannot be read; it never holds.
    Condition(ConditionError),
    /// There is no script engine to run a script or a condition; the condition does not hold.
    NeedsScript,
    /// The script engine could not compute the condition; it does not hold.
    Script(String),
    /// A script of the scene failed; its changes are undone.
    ScriptFailed(String),
    /// The condition has no result; it does not hold.
    Eval(EvalError),
    /// The target scene does not exist; the option or edge never holds.
    DeadLink(String),
    /// A change of a variable that does not exist or with an unknown operation; left out.
    BadOperation(String),
    /// A variable refused a change and keeps its value.
    Refused(VarOpError),
    /// The scene has a second choice; only the first one is asked.
    SecondChoice,
    /// The time of the choice ends, but no option is for that; the first one is taken.
    NobodyLate,
    /// No item has this id.
    UnknownItem(String),
    /// No conversation has this id; its lines are shown like others.
    UnknownChat(String),
    /// Items are used, but this variable for what the player carries is no list of texts.
    NoBag(String),
    /// A line without `content_id`: saves find it only by its position.
    LineWithoutId,
    /// No option of the choice holds.
    AllFalse,
    /// The scene has ways on but none of their conditions holds, so the story ends here.
    NoWayOn,
    /// The story ran through many scenes that show nothing without ever stopping.
    Endless,
}

impl Coded for StoryError {
    fn code(&self) -> ErrorCode {
        ErrorCode::new(match self {
            StoryError::Condition(_) => "story.bad_condition",
            StoryError::NeedsScript => "story.needs_script",
            StoryError::Script(_) => "story.condition_script",
            StoryError::ScriptFailed(_) => "story.script_failed",
            StoryError::Eval(_) => "story.condition_failed",
            StoryError::DeadLink(_) => "story.dead_link",
            StoryError::BadOperation(_) => "story.bad_operation",
            StoryError::Refused(_) => "story.operation_refused",
            StoryError::SecondChoice => "story.second_choice",
            StoryError::NobodyLate => "story.nobody_late",
            StoryError::UnknownItem(_) => "story.unknown_item",
            StoryError::UnknownChat(_) => "story.unknown_chat",
            StoryError::NoBag(_) => "story.no_bag",
            StoryError::LineWithoutId => "story.line_without_id",
            StoryError::AllFalse => "story.all_false",
            StoryError::NoWayOn => "story.no_way_on",
            StoryError::Endless => "story.endless",
        })
    }

    fn severity(&self) -> Severity {
        match self {
            StoryError::SecondChoice
            | StoryError::NobodyLate
            | StoryError::LineWithoutId
            | StoryError::AllFalse => Severity::Warn,
            _ => Severity::Recoverable,
        }
    }
}

impl fmt::Display for StoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoryError::Condition(error) => write!(f, "{error}"),
            StoryError::NeedsScript => f.write_str("there is no script engine to run it"),
            StoryError::Script(error) => write!(f, "the condition failed: {error}"),
            StoryError::ScriptFailed(error) => write!(f, "the script failed: {error}"),
            StoryError::Eval(error) => write!(f, "the condition failed: {error}"),
            StoryError::DeadLink(scene) => write!(f, "scene {scene} does not exist"),
            StoryError::BadOperation(what) => f.write_str(what),
            StoryError::Refused(error) => write!(f, "{error}"),
            StoryError::SecondChoice => f.write_str("only the first choice of a scene is asked"),
            StoryError::NobodyLate => {
                f.write_str("no option says what happens when time is over; the first one is taken")
            }
            StoryError::UnknownItem(key) => write!(f, "there is no item with the id `{key}`"),
            StoryError::UnknownChat(id) => write!(f, "there is no chat with the id `{id}`"),
            StoryError::NoBag(name) => {
                write!(
                    f,
                    "items need a variable `{name}` of the type `list<string>`"
                )
            }
            StoryError::LineWithoutId => f.write_str("the line has no content id"),
            StoryError::AllFalse => f.write_str("no option of the choice holds"),
            StoryError::NoWayOn => f.write_str("no condition of the ways on holds"),
            StoryError::Endless => f.write_str("the story runs in circles without a stop"),
        }
    }
}

impl std::error::Error for StoryError {}
