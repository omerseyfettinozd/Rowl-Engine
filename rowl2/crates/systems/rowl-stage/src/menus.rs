//! The screens around the story: which one is open, and what its buttons do.

use rowl_platform::RandomRead;
use rowl_save::Slot;
use rowl_schema::{Document, ProjectFile, Screen, Value};
use rowl_story::{ExtraKind, INSTALLED_MODS};
use rowl_ui::{Action, Complaint, Data, Way};
use rowl_util::Id;

use crate::bag::{self, HUD};
use crate::extras::{self, Heard, Room};
use crate::goals;
use crate::history;
use crate::keys::{self, Asked, Given};
use crate::mods;
use crate::play::Play;
use crate::screen::ScreenView;
use crate::settings;
use crate::slots;
use crate::talk;
use crate::words;

/// The engine's own screens. They are files like those of an author, who can replace them all.
const OWN: [(&str, &str); 26] = [
    ("title", include_str!("../screens/title.screen.json")),
    ("pause", include_str!("../screens/pause.screen.json")),
    ("bag", include_str!("../screens/bag.screen.json")),
    (HUD, include_str!("../screens/hud.screen.json")),
    ("history", include_str!("../screens/history.screen.json")),
    (
        "achievements",
        include_str!("../screens/achievements.screen.json"),
    ),
    ("unlocked", include_str!("../screens/unlocked.screen.json")),
    ("extras", include_str!("../screens/extras.screen.json")),
    ("chapters", include_str!("../screens/chapters.screen.json")),
    ("endings", include_str!("../screens/endings.screen.json")),
    ("gallery", include_str!("../screens/gallery.screen.json")),
    ("picture", include_str!("../screens/picture.screen.json")),
    (
        "music_room",
        include_str!("../screens/music_room.screen.json"),
    ),
    ("phone", include_str!("../screens/phone.screen.json")),
    ("language", include_str!("../screens/language.screen.json")),
    ("quit", include_str!("../screens/quit.screen.json")),
    ("leave", include_str!("../screens/leave.screen.json")),
    ("saves", include_str!("../screens/saves.screen.json")),
    (
        "preferences",
        include_str!("../screens/preferences.screen.json"),
    ),
    ("keys", include_str!("../screens/keys.screen.json")),
    (
        "overwrite",
        include_str!("../screens/overwrite.screen.json"),
    ),
    ("delete", include_str!("../screens/delete.screen.json")),
    ("stopped", include_str!("../screens/stopped.screen.json")),
    ("mods", include_str!("../screens/mods.screen.json")),
    ("mod_ask", include_str!("../screens/mod_ask.screen.json")),
    (
        "mod_remove",
        include_str!("../screens/mod_remove.screen.json"),
    ),
];
/// What is said, as a screen that looks like the usual boxes. It is not used by itself: with a
/// screen `talk` the author gives up the styles of the lines.
const TALK: &str = include_str!("../screens/talk.screen.json");
/// What a player has to know before anything is shown, such as that the game flashes. It is not used
/// by itself either: a game that has a screen `warning` begins with it until it was closed once.
const WARNING: &str = include_str!("../screens/warning.screen.json");
const WARNING_NAME: &str = "warning";
/// The setting that tells that it was.
const WARNED: &str = "warned";
/// Everything that can be written into a part of a screen, for an editor: `groups` of values in its
/// `layout` and `look`, and the `actions` of its buttons with what stands in `with`.
pub const SCREEN_PARTS: &str = include_str!("../screens/parts.json");
/// What can be written into a style, as JSON.
pub const STYLE_PARTS: &str = include_str!("../screens/style_parts.json");
/// More screens over each other than this are a mistake.
const DEEPEST: usize = 16;

/// What a button wants that only the window can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Back to the title: the game is to be opened anew.
    Title,
    /// The program is to end.
    Quit,
    /// The window is to fill the screen, or no longer.
    Fullscreen,
    /// Lines go on by themselves.
    Auto,
    /// Lines that were read are skipped.
    Skip,
    /// The player has seen enough of what was seen again: [`Play::leave_replay`].
    Return,
    /// What was written down when the game stopped the last time is to be shown.
    Report,
    /// The player takes this out of the bag, to use it in the scene.
    Hold(String),
    /// This slot is to be written; [`Menus::saved`] is to be told.
    Save(String),
}

struct Open {
    name: String,
    view: ScreenView,
    /// What it was opened with.
    values: Data,
}

/// The screens that are open. Only the last one is seen and used; the story waits.
#[derive(Default)]
pub struct Menus {
    open: Vec<Open>,
    /// What went wrong the last time.
    problem: &'static str,
    /// The saves, as they were when a screen was opened or one of them changed.
    slots: Vec<Slot>,
    /// The language they are in.
    language: String,
    /// Whether the last screen goes away once its slot is written.
    close_then: bool,
    /// What is heard in the music room.
    room: Option<Room>,
    /// The key that the player is asked for.
    asked: Option<Asked>,
    /// Some key was pressed.
    keyed: bool,
    /// How many screens were open when a line was heard again.
    said: Option<usize>,
}

impl std::fmt::Debug for Menus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = self.open.iter().map(|open| &open.name);
        f.debug_list().entries(names).finish()
    }
}

/// The screen for something: what the project says, one of that name, or the engine's own. In the
/// language of the player.
pub(crate) fn find(play: &Play, name: &str) -> Option<Screen> {
    let mut screen = written(play, name)?;
    words::translate(&mut screen, play.catalog());
    Some(screen)
}

fn written(play: &Play, name: &str) -> Option<Screen> {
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

/// The screens that come with the engine, by name. An author who wants to change one takes it as a
/// file of the project.
pub fn ready_screens() -> impl Iterator<Item = (&'static str, &'static str)> {
    OWN.into_iter()
        .chain([("talk", TALK), (WARNING_NAME, WARNING)])
}

/// A screen as players see it, for its author. Where the game has nothing to show yet, such as in
/// the slots before anybody saved, `usual` steps in; `values` are what they are there in any case.
/// Tells also what cannot work, and all values that the screen can use.
pub fn preview(
    play: &Play,
    screen: &Screen,
    usual: &Data,
    values: &Data,
) -> (ScreenView, Vec<Complaint>, Data) {
    let mut screen = screen.clone();
    words::translate(&mut screen, play.catalog());
    let (mut view, complaints) = ScreenView::new(&screen, play.fonts());
    let mut own = std::mem::take(&mut screen.values);
    own.extend(values.clone());
    let mut data = always(play);
    let word = |name: &str| data.get(&format!("word_{name}")).cloned();
    let slots = slots::values(play, &[], &own, |name| word(name).unwrap_or(Value::Null));
    data.extend(own.clone());
    data.extend(slots);
    data.extend(history::values(play, &own));
    data.extend(goals::values(play));
    data.extend(extras::values(play, &own, None));
    data.extend(bag::values(play));
    data.extend(mods::values(play, &own));
    data.extend(keys::values(play, None));
    data.extend(talk::now(play, &own));
    let known = [
        ("has_title", find(play, "title").is_some()),
        ("can_continue", false),
        ("has_saves", false),
        ("has_problem", false),
        ("auto", false),
        ("skipping", false),
    ];
    data.extend(known.map(|(name, value)| (name.to_owned(), Value::Bool(value))));
    data.insert("problem".to_owned(), Value::Text(String::new()));
    step_in(&mut data, usual);
    data.extend(values.clone());
    view.fill(data.clone());
    (view, complaints, data)
}

/// Puts what is usual where nothing is.
fn step_in(data: &mut Data, usual: &Data) {
    for (name, usual) in usual {
        let nothing = match data.get(name) {
            None | Some(Value::Null | Value::Bool(false)) => true,
            Some(Value::Text(text)) => text.trim().is_empty(),
            // What is said, with its look.
            Some(Value::Map(rich)) => {
                matches!(rich.get("markup"), Some(Value::Text(text)) if text.trim().is_empty())
            }
            Some(Value::List(list)) => list.is_empty(),
            Some(_) => false,
        };
        if nothing {
            data.insert(name.clone(), usual.clone());
        } else if let (Some(Value::List(there)), Value::List(usual)) = (data.get_mut(name), usual) {
            for entry in there.iter_mut().zip(usual) {
                let (Value::Map(there), Value::Map(usual)) = entry else {
                    continue;
                };
                if there.get("empty") == Some(&Value::Bool(true)) {
                    there.extend(usual.clone());
                }
            }
        }
    }
}

/// What every screen knows.
pub(crate) fn always(play: &Play) -> Data {
    let info = play.project().project();
    let text = |text: &str| Value::Text(text.to_owned());
    // What the game calls its own settings must not hide the rest.
    let mut data: Data = play.all_settings();
    data.extend(settings::known(&data));
    data.extend(words::values(play));
    let story = play.story();
    let variables = story.iter().flat_map(|story| story.book().variables());
    // They have names of their own, so that none hides what a screen needs.
    data.extend(variables.filter_map(|own| {
        let value = story?.variable(&own.name)?;
        Some((format!("var_{}", own.name), value.clone()))
    }));
    let installed = story.and_then(|story| story.variable(INSTALLED_MODS));
    // The title screen can offer what is there before any story runs.
    let installed = installed.cloned().unwrap_or_else(|| {
        let mods = play.project().mods().iter();
        Value::List(mods.map(|one| text(&one.id)).collect())
    });
    let kinds = extras::kinds(play);
    let has = |kind| kinds.contains(&kind);
    let known = [
        (INSTALLED_MODS, installed),
        ("title", text(play.title())),
        ("version", text(info.map_or("", |info| &info.version))),
        (
            "has_window",
            Value::Bool(!cfg!(any(target_os = "android", target_os = "ios"))),
        ),
        (
            "has_keys",
            Value::Bool(!cfg!(any(target_os = "android", target_os = "ios"))),
        ),
        ("playing", Value::Bool(play.playing())),
        ("replays", Value::Bool(play.replays())),
        (
            "has_timed_choices",
            Value::Bool(story.is_some_and(|story| {
                let mut scenes = story.book().scenes();
                scenes.any(|scene| {
                    scene
                        .choice
                        .as_ref()
                        .is_some_and(|own| own.seconds.is_some())
                })
            })),
        ),
        (
            "has_spots",
            Value::Bool(story.is_some_and(|story| {
                let scenes = story.book().scenes();
                let choices = scenes.filter_map(|scene| scene.choice.as_ref());
                choices
                    .into_iter()
                    .any(|own| own.options.iter().any(|own| own.is_spot))
            })),
        ),
        ("has_items", Value::Bool(bag::has_items(play))),
        (
            "has_achievements",
            Value::Bool(play.goals().all().len() > 0),
        ),
        ("has_gallery", Value::Bool(has(ExtraKind::Picture))),
        ("has_music_room", Value::Bool(has(ExtraKind::Track))),
        ("has_endings", Value::Bool(has(ExtraKind::Ending))),
        ("has_chapters", Value::Bool(has(ExtraKind::Chapter))),
        (
            "has_extras",
            Value::Bool(!kinds.is_empty() || play.goals().all().len() > 0),
        ),
    ];
    data.extend(known.map(|(name, value)| (name.to_owned(), value)));
    data
}

impl Menus {
    /// Begins with the title. A game that has none begins with its story.
    pub fn at_title(play: &mut Play) -> Self {
        let mut menus = Self::default();
        if !menus.show(play, "title") {
            play.begin(None);
        }
        let warned = play.setting(WARNED) == Some(&Value::Bool(true));
        if !warned && find(play, WARNING_NAME).is_some() {
            menus.show(play, WARNING_NAME);
        }
        menus
    }

    /// Opens a screen over the others. Tells whether there is one of that name.
    pub fn show(&mut self, play: &Play, name: &str) -> bool {
        self.show_with(play, name, &Data::new())
    }

    /// The same with values for it.
    fn show_with(&mut self, play: &Play, name: &str, with: &Data) -> bool {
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
        let mut values = screen.values;
        let with = with.iter().filter(|(name, _)| *name != "screen");
        values.extend(with.map(|(name, value)| (name.clone(), value.clone())));
        self.open.push(Open {
            name: name.to_owned(),
            view,
            values,
        });
        self.slots = play.saves();
        self.fill(play);
        true
    }

    /// Closes the last one. The title stays while there is no story to go on with.
    pub fn close(&mut self, play: &mut Play) {
        if self.name() == Some(WARNING_NAME) {
            play.set(WARNED, Some(Value::Bool(true)));
        }
        self.asked = None;
        if self.open.len() > 1 || play.playing() {
            self.open.pop();
            self.forget();
            self.fill(play);
        }
    }

    /// How many are open.
    pub fn depth(&self) -> usize {
        self.open.len()
    }

    /// Installs a mod and shows it among the others. Tells whether there is anything to see.
    pub fn add_mod(&mut self, play: &Play, source: Box<dyn RandomRead>) -> bool {
        let Some(shelf) = play.shelf() else {
            return false;
        };
        let added = shelf.install(source);
        self.problem = "";
        if let Err(error) = &added {
            tracing::warn!("a mod was not installed: {error}");
            self.problem = mods::problem(error.code());
        }
        if self.name() == Some("mods") {
            self.fill(play);
        } else if !self.show(play, "mods") {
            return false;
        }
        if let Ok(id) = added
            && mods::is_stranger(shelf, &id)
        {
            let with = Data::from([("mod".to_owned(), Value::Text(id))]);
            self.show_with(play, "mod_ask", &with);
        }
        true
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
    /// Something else is so now, such as a setting.
    pub fn refill(&mut self, play: &Play) {
        if !self.open.is_empty() {
            self.fill(play);
        }
    }

    fn fill(&mut self, play: &Play) {
        if self.language != play.catalog().language() {
            play.catalog().language().clone_into(&mut self.language);
            self.translate(play);
        }
        let problem = self.problem;
        let Some(Open { view, values, .. }) = self.open.last_mut() else {
            return;
        };
        let text = |text: &str| Value::Text(text.to_owned());
        if let Some(pages) = extras::pages(play, values) {
            values.insert("pages".to_owned(), Value::Int(pages));
        }
        let mut data = always(play);
        let word = |name: &str| {
            let word = data.get(&format!("word_{name}")).cloned();
            word.unwrap_or(text(""))
        };
        let slots = slots::values(play, &self.slots, values, word);
        data.extend(values.clone());
        data.extend(slots);
        data.extend(history::values(play, values));
        data.extend(goals::values(play));
        data.extend(extras::values(play, values, self.room.as_ref()));
        data.extend(bag::values(play));
        data.extend(mods::values(play, values));
        data.extend(keys::values(play, self.asked.as_ref()));
        if self.keyed {
            data.insert("has_keys".to_owned(), Value::Bool(true));
        }
        let healthy = self.slots.iter().any(|slot| slot.content.is_ok());
        let known = [
            ("has_title", Value::Bool(find(play, "title").is_some())),
            ("can_continue", Value::Bool(healthy)),
            ("has_saves", Value::Bool(!self.slots.is_empty())),
            ("has_problem", Value::Bool(!problem.is_empty())),
        ];
        data.extend(known.map(|(name, value)| (name.to_owned(), value)));
        let problem = data.get(&format!("word_{problem}")).cloned();
        data.insert("problem".to_owned(), problem.unwrap_or(text("")));
        view.fill(data);
    }

    /// Does what the chosen button is for.
    pub fn press(&mut self, play: &mut Play) -> Option<Wish> {
        let view = &self.open.last()?.view;
        let action = view.choose().filter(|_| !view.slides())?;
        self.act(play, &action)
    }

    /// Moves the chosen slider with a key. Tells whether it is one, and this key is for it.
    pub fn slide(&mut self, play: &mut Play, way: Way) -> bool {
        let action = self.view().and_then(|view| view.slide(way));
        action.is_some_and(|action| {
            self.slid(play, action);
            true
        })
    }

    /// Puts the knob of the chosen slider at a place. Tells whether it is one.
    pub fn slide_to(&mut self, play: &mut Play, place: [f32; 2]) -> bool {
        let action = self.view().and_then(|view| view.slide_to(place));
        action.is_some_and(|action| {
            self.slid(play, action);
            true
        })
    }

    /// Puts the chosen slider so far, from 0 to 1. Tells whether it is one.
    pub(crate) fn put(&mut self, play: &mut Play, part: f32) -> bool {
        let action = self.view().and_then(|view| view.put(part));
        action.is_some_and(|action| {
            self.slid(play, action);
            true
        })
    }

    /// Many of these come while a knob is held, so nothing else may happen.
    fn slid(&mut self, play: &mut Play, mut action: Action) {
        if matches!(action.name.as_str(), "set" | "change") {
            action.with.remove("close");
            let name = match action.with.get("name") {
                Some(Value::Text(name)) if action.name == "set" => name.as_str(),
                _ => "",
            };
            if !name.is_empty() && play.setting(name) == action.with.get("value") {
                return;
            }
            self.act(play, &action);
        } else {
            tracing::warn!("no slider can do `{}`", action.name);
        }
    }

    /// Does what a button is for, also one that is in no menu.
    pub fn act(&mut self, play: &mut Play, action: &Action) -> Option<Wish> {
        let with = |name: &str| match action.with.get(name) {
            Some(Value::Text(text)) => text.as_str(),
            _ => "",
        };
        let close = action.with.get("close") == Some(&Value::Bool(true));
        self.problem = "";
        // Whether the story goes on now.
        let done = match action.name.as_str() {
            "start" => {
                let place = ["chapter", "ending"].map(with);
                let place = place.into_iter().find(|place| !place.is_empty());
                match place {
                    None => {
                        play.begin(None);
                        true
                    }
                    Some(place) => {
                        let replay = action.with.get("replay") == Some(&Value::Bool(true));
                        let id = place.parse().ok();
                        id.is_some_and(|id| play.begin_extra(id, replay))
                    }
                }
            }
            "return" => {
                if !play.replays() {
                    tracing::warn!("`return` is for a part of the story that is seen again");
                    return None;
                }
                self.open.clear();
                return Some(Wish::Return);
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
                if !self.show_with(play, with("screen"), &action.with) {
                    self.fill(play);
                }
                return None;
            }
            "close" => {
                self.close(play);
                return None;
            }
            "set" => {
                play.set(with("name"), action.with.get("value").cloned());
                return self.did(play, close);
            }
            "change" => {
                let value = action.with.get("value").cloned().unwrap_or(Value::Null);
                self.change(with("name"), value);
                return self.did(play, close);
            }
            "turn" => {
                let by = match action.with.get("by") {
                    Some(Value::Int(by)) => *by,
                    _ => 1,
                };
                let [page, pages] = slots::page_of(&self.open.last()?.values);
                let page = page.saturating_add(by).clamp(1, pages);
                self.change("page", Value::Int(page));
                return self.did(play, close);
            }
            "listen" => {
                let now = self.room.as_ref().map(|room| room.track);
                let to = match action.with.get("by") {
                    Some(Value::Int(by)) => extras::after(play, now, *by),
                    // The one that is heard stops.
                    _ => with("track").parse().ok().filter(|to| Some(*to) != now),
                };
                self.listen(play, to);
                return self.did(play, close);
            }
            "delete" => {
                let done = play.delete(with("slot"));
                self.slots = play.saves();
                self.problem = if done { "" } else { "not_deleted" };
                return self.did(play, close && done);
            }
            "save" => {
                let (slot, ask) = (with("slot"), with("ask"));
                self.slots = play.saves();
                let taken = self.slots.iter().any(|it| it.name == slot);
                if taken && !ask.is_empty() {
                    if !self.show_with(play, ask, &action.with) {
                        self.problem = "not_saved";
                        self.fill(play);
                    }
                    return None;
                }
                self.close_then = close;
                return Some(Wish::Save(slot.to_owned()));
            }
            "mod_on" => {
                let (id, ask) = (with("mod"), with("ask"));
                let on = action.with.get("value") != Some(&Value::Bool(false));
                let shelf = play.shelf()?;
                if on && !ask.is_empty() && mods::is_stranger(shelf, id) {
                    self.show_with(play, ask, &action.with);
                    return None;
                }
                shelf.set_on(id, on);
                return self.did(play, close);
            }
            "mod_trust" => {
                play.shelf()?.trust(with("mod"));
                return self.did(play, close);
            }
            "mod_move" => {
                let by = match action.with.get("by") {
                    Some(Value::Int(by)) => *by,
                    _ => 1,
                };
                play.shelf()?.shift(with("mod"), by);
                return self.did(play, close);
            }
            "mod_remove" => {
                let done = play.shelf()?.remove(with("mod"));
                if let Err(error) = &done {
                    tracing::warn!("{error}");
                    self.problem = "mod_not_removed";
                }
                return self.did(play, close && done.is_ok());
            }
            "reset" => {
                let names: Vec<String> = match action.with.get("keys") {
                    Some(Value::Bool(true)) => keys::settings().collect(),
                    _ => settings::known(&Data::new()).into_keys().collect(),
                };
                for name in names {
                    if play.is_set(&name) {
                        play.set(&name, None);
                    }
                }
                return self.did(play, close);
            }
            "ask_key" => {
                let name = with("for").to_owned();
                if !keys::is_known(&name) {
                    tracing::warn!("no key can be for `{name}`");
                    return None;
                }
                let pad = action.with.get("button") == Some(&Value::Bool(true));
                self.asked = Some(Asked { name, pad });
                return self.did(play, close);
            }
            "say" => {
                let voice = with("voice").to_owned();
                self.said = Some(self.open.len());
                play.say_again(Some(voice).filter(|voice| !voice.is_empty()));
                return self.did(play, close);
            }
            "hold" => {
                let item = with("item").to_owned();
                if !bag::can_use(play) || !play.story().is_some_and(|own| own.carries(&item)) {
                    return None;
                }
                self.open.clear();
                return Some(Wish::Hold(item));
            }
            "fullscreen" => return Some(Wish::Fullscreen),
            "title" => return Some(Wish::Title),
            "quit" => return Some(Wish::Quit),
            "report" => return Some(Wish::Report),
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
            // One that broke meanwhile is no longer there.
            self.slots = play.saves();
            self.fill(play);
        }
        None
    }

    /// Plays an entry of the music room, or nothing more.
    fn listen(&mut self, play: &mut Play, to: Option<Id>) {
        let depth = self.open.len();
        let was = self.room.take();
        // Without a screen there is no room, and nobody could stop it.
        let to = to.filter(|_| depth > 0);
        self.room = to.and_then(|to| Room::play(play, to, depth));
        if was.is_some() && self.room.is_none() {
            play.listen(None);
        }
    }

    /// There are keys, also on a phone.
    pub(crate) fn keyed(&mut self, play: &Play) {
        if !std::mem::replace(&mut self.keyed, true) {
            self.refill(play);
        }
    }

    /// Whether the next key is for something else than the screen.
    pub(crate) fn asks(&self) -> bool {
        self.asked.is_some()
    }

    /// The player pressed the key they were asked for, or something else instead.
    pub(crate) fn give(&mut self, play: &mut Play, key: Option<(&str, Option<&str>)>) {
        let Some(asked) = &self.asked else {
            return;
        };
        let given = key.map_or(Given::Cancelled, |(code, writes)| {
            keys::give(play, asked, code, writes)
        });
        if given != Given::Not {
            self.asked = None;
            self.fill(play);
        }
    }

    /// Whether something is heard in the music room.
    pub(crate) fn listens(&self) -> bool {
        self.room.is_some()
    }

    /// Goes on with the music room, to be called again and again while something is heard there.
    /// Tells whether another entry is heard now.
    pub fn tend(&mut self, play: &mut Play) -> bool {
        if self.said.is_some_and(|depth| self.open.len() < depth) {
            self.said = None;
            play.say_again(None);
        }
        let Some(room) = &mut self.room else {
            return false;
        };
        if self.open.len() < room.depth {
            // The player left the room.
            self.listen(play, None);
            self.fill(play);
            return true;
        }
        let heard = room.look(play);
        match heard {
            Heard::Same => return false,
            Heard::Later => {}
            Heard::Over => {
                let (now, depth) = (room.track, room.depth);
                let then = self.open.get(depth - 1);
                let then = match then.and_then(|open| open.values.get("then")) {
                    Some(Value::Text(then)) => then.as_str(),
                    _ => "next",
                };
                let to = match then {
                    "stop" => None,
                    "again" => Some(now),
                    _ => extras::after(play, Some(now), 1),
                };
                self.listen(play, to);
                if let Some(room) = &mut self.room {
                    room.depth = depth;
                }
            }
        }
        self.fill(play);
        heard == Heard::Over
    }

    /// The slot that a button wanted was written, or could not be.
    pub fn saved(&mut self, play: &mut Play, done: bool) {
        self.slots = play.saves();
        self.problem = if done { "" } else { "not_saved" };
        let close = std::mem::take(&mut self.close_then) && done;
        self.did(play, close);
    }

    /// All screens that are open change with the language.
    fn translate(&mut self, play: &Play) {
        for open in &mut self.open {
            if let Some(screen) = find(play, &open.name) {
                open.view.change(&screen, play.fonts());
            }
        }
    }

    fn change(&mut self, name: &str, value: Value) {
        if let Some(open) = self.open.last_mut() {
            open.values.insert(name.to_owned(), value);
        }
    }

    /// Shows what came of a button.
    fn did(&mut self, play: &mut Play, close: bool) -> Option<Wish> {
        if close {
            self.close(play);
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
