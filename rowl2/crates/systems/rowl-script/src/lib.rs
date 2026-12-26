//! Luau scripting, condition evaluation and quotas.
//!
//! Only this crate knows the script language; the story sees [`rowl_story::StoryScripts`].
#![deny(unsafe_code)]

mod check;
mod luau;
mod module;

pub use check::{
    ALONE, HANDLERS, Mistake, ROWL, check, check_condition, compiled, definitions, names,
};
pub use luau::{Limits, LuauScripts};
pub use module::ScriptModule;
