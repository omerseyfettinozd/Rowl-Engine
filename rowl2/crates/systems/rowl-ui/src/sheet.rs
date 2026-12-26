use std::fmt;
use std::sync::Arc;

use rowl_schema::{Screen, ScreenNode, Value};
use rowl_story::Condition;
use rowl_util::Id;
use taffy::style::Overflow;

use crate::Data;
use crate::layout::style;
use crate::scroll::Scroll;

/// What a part of a screen is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Only holds other parts.
    #[default]
    Panel,
    /// Shows its text.
    Text,
    /// Shows a picture.
    Image,
    /// Does something.
    Button,
    /// Changes a number.
    Slider,
    /// Turns something on and off.
    Check,
    /// Shows how much there is of something.
    Meter,
}

impl Kind {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "box" => Self::Panel,
            "text" => Self::Text,
            "image" => Self::Image,
            "button" => Self::Button,
            "slider" => Self::Slider,
            "check" => Self::Check,
            "meter" => Self::Meter,
            _ => return None,
        })
    }

    /// Whether a player can use it.
    pub fn takes(self) -> bool {
        matches!(self, Self::Button | Self::Slider | Self::Check)
    }
}

/// Something in a screen that cannot work, for its author. The rest of the screen does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Complaint {
    /// The part it is about.
    pub part: Id,
    /// What is wrong.
    pub what: String,
}

impl fmt::Display for Complaint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.part, self.what)
    }
}

/// Whether something holds.
#[derive(Clone, Debug)]
pub(crate) enum Test {
    Always,
    /// It could not be read.
    Never,
    When(Condition),
}

#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub id: Id,
    pub kind: Kind,
    pub text: String,
    pub label: String,
    pub action: String,
    pub with: Data,
    pub when: Test,
    pub enabled: Test,
    pub each: Option<String>,
    /// A `Style` could not be sent to another thread.
    pub layout: Arc<Data>,
    pub scroll: Option<Scroll>,
    pub look: Data,
    pub children: Vec<Part>,
}

/// A screen, ready to be filled with values.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub(crate) root: Option<Part>,
}

fn test(text: Option<&str>, name: &str, complain: &mut dyn FnMut(String)) -> Test {
    match text.map(Condition::parse) {
        None => Test::Always,
        Some(Ok(condition)) => Test::When(condition),
        Some(Err(error)) => {
            complain(format!("`{name}` cannot be read: {error}"));
            Test::Never
        }
    }
}

fn part(node: &ScreenNode, in_button: bool, complaints: &mut Vec<Complaint>) -> Part {
    let mut complain = |what| {
        complaints.push(Complaint {
            part: node.id,
            what,
        });
    };
    let kind = Kind::parse(&node.type_name).unwrap_or_else(|| {
        complain(format!("there is no part `{}`", node.type_name));
        Kind::Panel
    });
    if kind.takes() && node.action.is_empty() {
        complain(format!("the {} does nothing", node.type_name));
    }
    if kind.takes() && in_button {
        complain("a button in a button cannot be reached with every key".to_owned());
    }
    if !node.text.is_empty() && !node.children.is_empty() {
        complain("a text next to other parts needs a part of its own".to_owned());
    }
    let when = test(node.when.as_deref(), "when", &mut complain);
    let enabled = test(node.enabled.as_deref(), "enabled", &mut complain);
    let scrolls = style(&node.layout, &mut complain).overflow.y == Overflow::Scroll;
    let scroll = scrolls.then(|| Scroll {
        end: matches!(node.layout.get("scroll"), Some(Value::Text(text)) if text == "end"),
        ..Scroll::default()
    });
    if scroll.is_some() && node.children.is_empty() {
        complain("only the parts in a part can be scrolled".to_owned());
    }
    let mut children: Vec<Part> = node
        .children
        .iter()
        .map(|child| part(child, in_button || kind.takes(), complaints))
        .collect();
    if scroll.is_some() {
        // There is always room for them, so they need not become smaller.
        for child in &mut children {
            let layout = Arc::make_mut(&mut child.layout);
            layout.entry("shrink".to_owned()).or_insert(Value::Int(0));
        }
    }
    Part {
        id: node.id,
        kind,
        text: node.text.clone(),
        label: node.label.clone(),
        action: node.action.clone(),
        with: node.with.clone(),
        when,
        enabled,
        each: node.each.clone(),
        layout: Arc::new(node.layout.clone()),
        look: node.look.clone(),
        scroll,
        children,
    }
}

impl Sheet {
    /// Reads a screen, and tells what in it cannot work.
    pub fn new(screen: &Screen) -> (Self, Vec<Complaint>) {
        let mut complaints = Vec::new();
        let root = screen.root.as_ref();
        let root = root.map(|root| part(root, false, &mut complaints));
        if let Some(root) = root.as_ref().filter(|root| root.each.is_some()) {
            complaints.push(Complaint {
                part: root.id,
                what: "the whole screen cannot be repeated".to_owned(),
            });
        }
        (Self { root }, complaints)
    }
}
