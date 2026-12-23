use rowl_schema::IfFalse;

/// One option of a choice at the moment the menu appears.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OptionState {
    /// Its condition holds, or it has none.
    pub passes: bool,
    /// What it asks for when the condition fails; `None` takes the project's setting.
    pub if_false: Option<IfFalse>,
    /// The author's way out when no option passes.
    pub always: bool,
}

/// How an option is shown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shown {
    /// It can be chosen.
    Open,
    /// It is visible with its hint but cannot be chosen.
    Locked,
    /// It is not there.
    Hidden,
}

/// What the player gets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Menu {
    /// A menu with at least one open option; one entry per option, in the same order.
    Options {
        /// How each option is shown.
        shown: Vec<Shown>,
        /// No option passed and one was opened so that the game goes on: report it.
        all_false: bool,
    },
    /// No option passed; go on along the scene's `flow.next` instead. Report it too.
    Continue,
}

/// Decides which options the player sees. The result never leaves the player stuck.
///
/// When no condition holds, the first `always` option opens; without one the scene's own exits are
/// taken, given by `has_exit`; without those the first option opens. No options at all: continue.
pub fn choice_menu(options: &[OptionState], project: IfFalse, has_exit: bool) -> Menu {
    let all_false = !options.iter().any(|option| option.passes);
    let mut rescued = None;
    if all_false {
        rescued = options.iter().position(|option| option.always);
        if rescued.is_none() && (has_exit || options.is_empty()) {
            return Menu::Continue;
        }
        rescued = rescued.or(Some(0));
    }
    let shown = options.iter().enumerate().map(|(index, option)| {
        if option.passes || rescued == Some(index) {
            return Shown::Open;
        }
        match option.if_false.unwrap_or(project) {
            IfFalse::Hidden => Shown::Hidden,
            IfFalse::Locked => Shown::Locked,
        }
    });
    Menu::Options {
        shown: shown.collect(),
        all_false,
    }
}
