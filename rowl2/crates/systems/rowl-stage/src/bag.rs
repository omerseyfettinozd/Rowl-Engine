//! What the player carries, as a screen sees it, and the screen that is always there.

use std::collections::BTreeSet;
use std::time::Duration;

use rowl_frame::{DrawList, ImagePart};
use rowl_schema::{Screen, Value};
use rowl_story::Story;
use rowl_ui::{Action, Data};

use crate::aloud::{self, Goal, Heard};
use crate::films::Pictures;
use crate::fonts::Fonts;
use crate::menus::{always, find};
use crate::play::Play;
use crate::screen::ScreenView;
use crate::shot::overlay;
use crate::talk::Pace;

/// The screen over the story, whose buttons can be used while it goes on.
pub(crate) const HUD: &str = "hud";
/// Its pictures of letters; see the other screens.
const HUD_LETTERS: u64 = 6 << 32;

/// Whether the game has things to carry. A script may put in what nobody described.
pub(crate) fn has_items(play: &Play) -> bool {
    play.story()
        .is_some_and(|story| !story.book().items().is_empty() || story.bag().next().is_some())
}

/// Whether there is a place now where something could be used.
pub(crate) fn can_use(play: &Play) -> bool {
    let menu = play.story().and_then(Story::menu);
    menu.is_some_and(|mut options| options.any(|(option, _)| option.is_spot))
}

/// What an item is called, and its picture.
pub(crate) fn look(play: &Play, key: &str) -> (String, Option<String>) {
    let items = play.story().map(|story| story.book().items());
    let item = items.unwrap_or_default().iter().find(|own| own.key == key);
    match item {
        Some(item) => {
            let name = play.told(Some(item.id), &item.name);
            let icon = item.icon.clone().filter(|icon| !icon.trim().is_empty());
            (name, icon)
        }
        // A script may put in what nobody described.
        None => (key.to_owned(), None),
    }
}

/// The list `items` for every screen.
pub(crate) fn values(play: &Play) -> Data {
    let mut kinds: Vec<(&str, i64)> = Vec::new();
    for key in play.story().into_iter().flat_map(Story::bag) {
        match kinds.iter_mut().find(|(own, _)| *own == key) {
            Some((_, count)) => *count += 1,
            None => kinds.push((key, 1)),
        }
    }
    let items = play.story().map(|story| story.book().items());
    let items = items.unwrap_or_default();
    let place = |key: &str| items.iter().position(|own| own.key == key);
    // In the order of the author.
    kinds.sort_by_key(|(key, _)| place(key).unwrap_or(usize::MAX));
    let count = kinds.iter().map(|(_, count)| count).sum();
    let entries = kinds.into_iter().map(|(key, count)| {
        let (name, icon) = look(play, key);
        let about = place(key).and_then(|at| items.get(at));
        let about = about.map(|item| play.told(item.text_id, &item.text));
        let about = about.unwrap_or_default();
        let entry = [
            ("item", Value::Text(key.to_owned())),
            ("name", Value::Text(name)),
            ("has_text", Value::Bool(!about.trim().is_empty())),
            ("text", Value::Text(about)),
            ("has_icon", Value::Bool(icon.is_some())),
            ("icon", icon.map_or(Value::Null, Value::Text)),
            ("count", Value::Int(count)),
            ("many", Value::Bool(count > 1)),
        ];
        Value::Map(entry.map(|(name, value)| (name.to_owned(), value)).into())
    });
    let all = [
        ("items", Value::List(entries.collect())),
        ("bag_count", Value::Int(count)),
        ("can_use", Value::Bool(can_use(play))),
    ];
    all.map(|(name, value)| (name.to_owned(), value)).into()
}

/// The item that a button takes out of the bag.
pub(crate) fn takes_out(action: &Action) -> bool {
    action.name == "hold"
}

/// The screen [`HUD`] over the story.
#[derive(Default)]
pub(crate) struct Hud {
    shown: Option<(Screen, ScreenView)>,
    fonts: Fonts,
}

impl Hud {
    /// Takes in what the story says now.
    pub(crate) fn refresh(&mut self, play: &Play, pace: Pace) {
        let runs = play.playing() && play.story().is_some_and(|story| !story.is_over());
        let Some(screen) = runs.then(|| find(play, HUD)).flatten() else {
            self.shown = None;
            return;
        };
        let same = |(own, _): &(Screen, ScreenView)| *own == screen;
        if self.fonts != *play.fonts() || !self.shown.as_ref().is_some_and(same) {
            self.fonts = play.fonts().clone();
            let (view, complaints) = ScreenView::with_letters(&screen, &self.fonts, HUD_LETTERS);
            for complaint in complaints {
                tracing::warn!("screen {HUD}: {complaint}");
            }
            self.shown = Some((screen, view));
        }
        if let Some((screen, view)) = &mut self.shown {
            let mut data = always(play);
            data.extend(screen.values.clone());
            data.extend(values(play));
            data.insert("auto".to_owned(), Value::Bool(pace == Pace::Auto));
            data.insert("skipping".to_owned(), Value::Bool(pace.skips()));
            view.fill(data);
        }
    }

    fn view(&mut self) -> Option<&mut ScreenView> {
        self.shown.as_mut().map(|(_, view)| view)
    }

    /// Finds out where its buttons are.
    pub(crate) fn lay_out(&mut self, size: [f32; 2], picture: impl Fn(&str) -> Option<[u32; 2]>) {
        if let Some(view) = self.view() {
            view.lay_out(size, picture);
        }
    }

    /// The button at a place, and whether it can be used.
    pub(crate) fn button_at(&self, place: [f32; 2]) -> Option<(bool, Action)> {
        let (_, view) = self.shown.as_ref()?;
        view.button_at(place)
            .map(|(_, open, action)| (open, action))
    }

    /// Its parts, for a player who hears them.
    pub(crate) fn aloud(&self) -> Vec<Heard> {
        let Some((_, view)) = &self.shown else {
            return Vec::new();
        };
        let parts = view.parts().into_iter();
        let parts = parts.map(|own| {
            let does = view.press_part(&own.key);
            aloud::part(HUD, own, does.map_or(Goal::Nothing, Goal::Does))
        });
        parts.collect()
    }

    /// The pointer is somewhere. Tells whether a button is there.
    pub(crate) fn hover(&mut self, place: Option<[f32; 2]>) -> bool {
        let Some(view) = self.view() else {
            return false;
        };
        let button = place.and_then(|place| view.button_at(place));
        let button = button.map(|(at, _, _)| at);
        view.mark(button);
        button.is_some()
    }

    pub(crate) fn images(&self) -> BTreeSet<&str> {
        let view = self.shown.as_ref().map(|(_, view)| view.images());
        view.unwrap_or_default()
    }

    pub(crate) fn moves(&self) -> bool {
        self.shown.as_ref().is_some_and(|(_, view)| view.moves())
    }

    /// Puts it over a picture for a window of this size.
    pub(crate) fn draw(
        &mut self,
        list: &mut DrawList,
        now: Duration,
        size: [u32; 2],
        images: &Pictures,
    ) {
        if let Some(view) = self.view() {
            overlay(list, view, now, size, images);
        }
    }

    pub(crate) fn new_parts(&mut self) -> Vec<ImagePart> {
        self.view().map(ScreenView::new_parts).unwrap_or_default()
    }

    pub(crate) fn forget(&mut self) {
        if let Some(view) = self.view() {
            view.forget();
        }
    }
}
