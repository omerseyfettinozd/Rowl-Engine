//! The screens around the story: which one is open, and what its buttons do.

use rowl_schema::{Document, ProjectFile, Screen, Value};
use rowl_ui::{Data, Way};

use crate::play::Play;
use crate::screen::ScreenView;
use crate::words::words;

/// The engine's own screens. They are files like those of an author, who can replace them all.
const OWN: [(&str, &str); 4] = [
    ("title", include_str!("../screens/title.screen.json")),
    ("pause", include_str!("../screens/pause.screen.json")),
    ("quit", include_str!("../screens/quit.screen.json")),
    ("leave", include_str!("../screens/leave.screen.json")),
];
/// More screens over each other than this are a mistake.
const DEEPEST: usize = 16;

/// What a button wants that only the window can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Back to the title: the game is to be opened anew.
    Title,
    /// The program is to end.
    Quit,
    /// Lines go on by themselves.
    Auto,
    /// Lines that were read are skipped.
    Skip,
}

struct Open {
    name: String,
    view: ScreenView,
}

/// The screens that are open. Only the last one is seen and used; the story waits.
#[derive(Default)]
pub struct Menus {
    open: Vec<Open>,
    /// What went wrong the last time.
    problem: &'static str,
}

impl std::fmt::Debug for Menus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = self.open.iter().map(|open| &open.name);
        f.debug_list().entries(names).finish()
    }
}

/// The screen for something: what the project says, one of that name, or the engine's own.
fn find(play: &Play, name: &str) -> Option<Screen> {
    let project = play.project();
    let screens = project.project().map(|info| &info.screens);
    if let Some(chosen) = screens.and_then(|screens| screens.get(name)) {
        return match project.file(project.path_of((*chosen)?)?)? {
            ProjectFile::Screen(screen) => Some(screen.clone()),
            _ => None,
        };
    }
    let mut named = project.files().filter_map(|(_, file)| match file {
        ProjectFile::Screen(screen) if screen.name == name => Some(screen.clone()),
        _ => None,
    });
    named.next().or_else(|| {
        let (_, own) = OWN.iter().find(|(own, _)| *own == name)?;
        Screen::from_json(own.as_bytes()).ok()
    })
}

impl Menus {
    /// Begins with the title. A game that has none begins with its story.
    pub fn at_title(play: &mut Play) -> Self {
        let mut menus = Self::default();
        if !menus.show(play, "title") {
            play.begin(None);
        }
        menus
    }

    /// Opens a screen over the others. Tells whether there is one of that name.
    pub fn show(&mut self, play: &Play, name: &str) -> bool {
        if self.open.len() >= DEEPEST {
            return false;
        }
        let Some(screen) = find(play, name) else {
            tracing::warn!("there is no screen {name}");
            return false;
        };
        let (view, complaints) = ScreenView::new(&screen, play.fonts());
        for complaint in complaints {
            tracing::warn!("screen {name}: {complaint}");
        }
        self.open.push(Open {
            name: name.to_owned(),
            view,
        });
        self.fill(play);
        true
    }

    /// Closes the last one. The title stays while there is no story to go on with.
    pub fn close(&mut self, play: &Play) {
        if self.open.len() > 1 || play.playing() {
            self.open.pop();
            self.forget();
            self.fill(play);
        }
    }

    /// The name of the screen that is seen.
    pub fn name(&self) -> Option<&str> {
        self.open.last().map(|open| &*open.name)
    }

    /// The screen that is seen.
    pub fn view(&mut self) -> Option<&mut ScreenView> {
        self.open.last_mut().map(|open| &mut open.view)
    }

    /// The pictures of letters are gone, or belong to another screen.
    pub fn forget(&mut self) {
        for open in &mut self.open {
            open.view.forget();
        }
    }

    /// Goes on to another button.
    pub fn go(&mut self, way: Way) {
        if let Some(view) = self.view() {
            view.go(way);
        }
    }

    /// Tells the screen how things are now.
    fn fill(&mut self, play: &Play) {
        let problem = self.problem;
        let Some(view) = self.view() else {
            return;
        };
        let info = play.project().project();
        let text = |text: &str| Value::Text(text.to_owned());
        // What the game calls its own settings must not hide the rest.
        let mut data: Data = play.all_settings();
        for (name, word) in words(info) {
            data.insert(format!("word_{name}"), text(word));
        }
        let healthy = play.saves().iter().any(|slot| slot.content.is_ok());
        let known = [
            ("title", text(play.title())),
            ("version", text(info.map_or("", |info| &info.version))),
            ("has_title", Value::Bool(find(play, "title").is_some())),
            ("playing", Value::Bool(play.playing())),
            ("can_continue", Value::Bool(healthy)),
            ("has_problem", Value::Bool(!problem.is_empty())),
        ];
        data.extend(known.map(|(name, value)| (name.to_owned(), value)));
        let problem = data.get(&format!("word_{problem}")).cloned();
        data.insert("problem".to_owned(), problem.unwrap_or(text("")));
        view.fill(data);
    }

    /// Does what the chosen button is for.
    pub fn press(&mut self, play: &mut Play) -> Option<Wish> {
        let action = self.open.last()?.view.choose()?.clone();
        let with = |name: &str| match action.with.get(name) {
            Some(Value::Text(text)) => text.as_str(),
            _ => "",
        };
        self.problem = "";
        // Whether the story goes on now.
        let done = match action.name.as_str() {
            "start" => {
                play.begin(None);
                true
            }
            "continue" => self.expect(play.resume_newest()),
            "load" => self.expect(play.resume(with("slot"))),
            "back" | "auto" | "skip" if !play.playing() => {
                tracing::warn!("`{}` needs a story that has begun", action.name);
                return None;
            }
            "back" => {
                play.back();
                play.step(0.0);
                true
            }
            "open" => {
                self.show(play, with("screen"));
                return None;
            }
            "close" => {
                self.close(play);
                return None;
            }
            "set" => {
                play.set(with("name"), action.with.get("value").cloned());
                false
            }
            "title" => return Some(Wish::Title),
            "quit" => return Some(Wish::Quit),
            "auto" | "skip" => {
                self.open.clear();
                let auto = action.name == "auto";
                return Some(if auto { Wish::Auto } else { Wish::Skip });
            }
            name => {
                tracing::warn!("no button can do `{name}`");
                return None;
            }
        };
        if done {
            self.open.clear();
        } else {
            self.fill(play);
        }
        None
    }

    fn expect(&mut self, loaded: bool) -> bool {
        if !loaded {
            self.problem = "not_loaded";
        }
        loaded
    }
}
