//! Story flow, variables and condition calls.
#![deny(unsafe_code)]

mod book;
mod choice;
mod condition;
mod extras;
mod goals;
mod module;
mod problem;
mod story;

pub use book::{
    Change, Choice, ChoiceOption, Exit, INSTALLED_MODS, Line, SceneScript, StoryBook, StoryScene,
    When,
};
pub use choice::{Late, Menu, OptionState, Shown, choice_menu};
pub use condition::{Condition, ConditionError, ConditionErrorKind, EvalError};
pub use extras::{Extra, ExtraKind, Extras, Opens};
pub use goals::{GoalProblem, Goals};
pub use module::{FLOW, StoryModule, start_scene};
pub use problem::{StoryError, StoryProblem};
pub use story::{Pace, Past, ScriptHost, ScriptMoment, Story, StoryEvent, StoryScripts};
