//! What a program that reads the screen aloud, or writes it in Braille, knows of a window, and what
//! its user wants done there.
//!
//! The words are ours, so that nothing else has to know which library talks to the system.

#[cfg(target_arch = "wasm32")]
#[path = "reader/page.rs"]
mod system;
#[cfg(not(target_arch = "wasm32"))]
mod system;

pub(crate) use system::Reader;

/// Everything that can be read and used in a window now, in the order in which it is read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    /// What the window is called.
    pub title: String,
    /// The language of the texts, such as `tr`.
    pub language: String,
    /// The parts.
    pub parts: Vec<Part>,
    /// The part that the keys are at.
    pub at: Option<u64>,
}

/// Something in a window.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Tells it from the others, also when it has changed. Not 0.
    pub id: u64,
    /// What it is.
    pub kind: PartKind,
    /// What it says, or what it is called.
    pub name: String,
    /// What else there is to know, such as why it cannot be used.
    pub about: String,
    /// Left, top, width and height in pixels of the window.
    pub area: [f32; 4],
    /// Whether it can be used.
    pub enabled: bool,
    /// It is read by itself when it comes or changes.
    pub live: bool,
}

/// What a part is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PartKind {
    /// Only to be read.
    Text,
    /// To be read, and pressing it goes on.
    Page,
    /// A picture.
    Image,
    /// Does something.
    Button,
    /// Turns something on and off. Whether it is on.
    Check(bool),
    /// Changes a number. Where it is, from 0 to 1.
    Slider(f32),
    /// Shows how much there is, from 0 to 1.
    Meter(f32),
}

/// What the user of such a program wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ask {
    /// The [`Part::id`] it is about.
    pub part: u64,
    /// What is to be done with it.
    pub what: Wanted,
}

/// What is to be done with a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wanted {
    /// The same as a click.
    Press,
    /// The keys are to be there.
    Go,
    /// It is to be seen.
    Show,
    /// A slider goes one step on.
    More,
    /// A slider goes one step back.
    Less,
    /// A slider goes there, from 0 to 1.
    Put(f32),
}
