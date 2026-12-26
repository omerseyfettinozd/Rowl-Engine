//! The gallery, the music room, the ends and the chapters as a screen sees them, and what is heard.

use std::time::{Duration, Instant};

use rowl_audio::Playhead;
use rowl_platform::local_time;
use rowl_schema::{GalleryPicture, Track, Value};
use rowl_story::{ExtraKind, Opens};
use rowl_ui::Data;
use rowl_util::Id;

use crate::play::Play;

/// More than anybody can see at once.
const MOST: usize = 100;
/// How long music may take to begin.
const PATIENCE: Duration = Duration::from_secs(3);

fn text(text: impl Into<String>) -> Value {
    Value::Text(text.into())
}

fn count(count: usize) -> Value {
    Value::Int(count as i64)
}

fn named<const N: usize>(values: [(&str, Value); N]) -> Data {
    let values = values.into_iter();
    values
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// Whether the player can come back to it.
pub(crate) fn is_open(play: &Play, id: Id) -> bool {
    let own = play.extras().get(id);
    play.unlocked().contains_key(&id) || own.is_some_and(|own| matches!(own.opens, Opens::Always))
}

/// What kinds of extras the player sees something of. Hidden ones do not tell that they are there.
pub(crate) fn kinds(play: &Play) -> Vec<ExtraKind> {
    let extras = play.extras();
    let pictures = extras.pictures().iter().map(|own| (own.id, own.hidden));
    let tracks = extras.tracks().iter().map(|own| (own.id, own.hidden));
    let endings = extras.endings().iter().map(|own| (own.id, own.hidden));
    let chapters = extras.chapters().iter().map(|own| (own.id, own.hidden));
    let all = pictures.chain(tracks).chain(endings).chain(chapters);
    let seen = all.filter(|(id, hidden)| !hidden || is_open(play, *id));
    seen.filter_map(|(id, _)| Some(extras.get(id)?.kind))
        .collect()
}

/// The images of an entry that the player may look at.
fn images<'a>(play: &Play, own: &'a GalleryPicture) -> Vec<&'a str> {
    if !is_open(play, own.id) {
        return Vec::new();
    }
    let all = own.images.iter().map(String::as_str);
    let all: Vec<_> = all.filter(|image| !image.is_empty()).collect();
    let extra = play.extras().get(own.id);
    let one_by_one = extra.is_some_and(|own| matches!(own.opens, Opens::Met));
    let Some(seen) = play.seen_images(own.id).filter(|_| one_by_one) else {
        return all;
    };
    let seen: Vec<_> = all
        .iter()
        .copied()
        .filter(|image| seen.iter().any(|seen| seen == image))
        .collect();
    // The author may have other images since.
    if seen.is_empty() { all } else { seen }
}

/// The entries that the player knows of, with the images that can be looked at.
fn pictures(play: &Play) -> impl Iterator<Item = (&GalleryPicture, Vec<&str>)> {
    let all = play.extras().pictures().iter();
    let all = all.map(|own| (own, images(play, own)));
    all.filter(|(own, images)| !own.hidden || !images.is_empty())
}

fn per_page(values: &Data) -> usize {
    match values.get("per_page") {
        Some(Value::Int(each)) => (*each).clamp(1, MOST as i64) as usize,
        _ => 9,
    }
}

/// How many pages a screen has whose value `pages_of` tells what is on them: the entries of the
/// `gallery`, or one of its `images` on each.
pub(crate) fn pages(play: &Play, values: &Data) -> Option<i64> {
    let Some(Value::Text(what)) = values.get("pages_of") else {
        return None;
    };
    let pages = match what.as_str() {
        "gallery" => pictures(play).count().div_ceil(per_page(values)),
        "images" => pictures(play).map(|(_, images)| images.len()).sum(),
        _ => return None,
    };
    Some(pages.max(1) as i64)
}

/// The list `pictures`, or the image of the page.
fn gallery(play: &Play, values: &Data) -> Data {
    let page = match values.get("page") {
        Some(Value::Int(page)) => (*page).max(1) as usize - 1,
        _ => 0,
    };
    let of = |what: &str| matches!(values.get("pages_of"), Some(Value::Text(own)) if own == what);
    let locked = play.catalog().words().remove("locked").unwrap_or_default();
    let (mut entries, mut shown, mut before, mut done) = (Vec::new(), None, 0, 0);
    for (own, images) in pictures(play) {
        let open = !images.is_empty();
        let name = || play.told(Some(own.id), &own.name);
        let about = || play.told(own.text_id, &own.text);
        if let Some(image) = images.get(page.wrapping_sub(before))
            && of("images")
        {
            let about = about();
            shown = Some(named([
                ("image", text(*image)),
                ("image_name", text(name())),
                ("has_image_text", Value::Bool(!about.trim().is_empty())),
                ("image_text", text(about)),
            ]));
        }
        let about = if open {
            about()
        } else {
            play.told(own.hint_id, &own.hint)
        };
        entries.push(Value::Map(named([
            ("open", Value::Bool(open)),
            ("name", text(if open { name() } else { locked.to_owned() })),
            ("has_text", Value::Bool(!about.trim().is_empty())),
            ("text", text(about)),
            (
                "image",
                images.first().map_or(Value::Null, |image| text(*image)),
            ),
            ("count", count(images.len())),
            ("many", Value::Bool(images.len() > 1)),
            // Where the images of the entry begin among those that can be looked at.
            ("page", count(before + 1)),
        ])));
        before += images.len();
        done += usize::from(open);
    }
    let all = entries.len();
    if of("gallery") {
        let each = per_page(values);
        let last = all.div_ceil(each).saturating_sub(1);
        entries = entries
            .into_iter()
            .skip(page.min(last) * each)
            .take(each)
            .collect();
    }
    let mut data = named([
        ("pictures_open", count(done)),
        ("pictures_all", count(all)),
        ("pictures", Value::List(entries)),
        ("has_image", Value::Bool(shown.is_some())),
        ("image", Value::Null),
        ("image_name", text("")),
        ("has_image_text", Value::Bool(false)),
        ("image_text", text("")),
    ]);
    data.extend(shown.unwrap_or_default());
    data
}

/// Minutes and seconds.
fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn track(play: &Play, own: &Track, heard: bool) -> Data {
    let open = can_hear(play, own);
    let about = match open {
        true => play.told(own.text_id, &own.text),
        false => play.told(own.hint_id, &own.hint),
    };
    let locked = || play.catalog().words().remove("locked").unwrap_or_default();
    let icon = own.icon.clone().filter(|icon| open && !icon.is_empty());
    let artist = if open { own.artist.trim() } else { "" };
    named([
        ("track", text(own.id.to_string())),
        ("open", Value::Bool(open)),
        ("heard", Value::Bool(heard)),
        (
            "name",
            text(match open {
                true => play.told(Some(own.id), &own.name),
                false => locked().to_owned(),
            }),
        ),
        ("has_artist", Value::Bool(!artist.is_empty())),
        ("artist", text(artist)),
        ("has_text", Value::Bool(!about.trim().is_empty())),
        ("text", text(about)),
        ("has_icon", Value::Bool(icon.is_some())),
        ("icon", icon.map_or(Value::Null, Value::Text)),
    ])
}

fn can_hear(play: &Play, own: &Track) -> bool {
    !own.track.is_empty() && is_open(play, own.id)
}

fn tracks(play: &Play, room: Option<&Room>) -> Data {
    let (mut entries, mut now) = (Vec::new(), None);
    let mut done = 0;
    for own in play.extras().tracks() {
        let open = can_hear(play, own);
        if own.hidden && !open {
            continue;
        }
        let heard = room.is_some_and(|room| room.track == own.id);
        let entry = track(play, own, heard);
        if heard {
            now = Some(entry.clone());
        }
        done += usize::from(open);
        entries.push(Value::Map(entry));
    }
    let mut now = now.unwrap_or_default();
    let mut of = |name: &str| now.remove(name).unwrap_or(Value::Null);
    let word = |value| match value {
        Value::Null => text(""),
        value => value,
    };
    let is = |value| Value::Bool(value == Value::Bool(true));
    named([
        ("tracks_open", count(done)),
        ("tracks_all", count(entries.len())),
        ("tracks", Value::List(entries)),
        ("listening", Value::Bool(room.is_some())),
        ("track_name", word(of("name"))),
        ("has_track_artist", is(of("has_artist"))),
        ("track_artist", word(of("artist"))),
        ("has_track_icon", is(of("has_icon"))),
        ("track_icon", of("icon")),
        (
            "track_time",
            text(clock(room.map_or(0.0, |room| room.second as f64))),
        ),
    ])
}

/// What an end and a chapter have in common.
struct Place<'a> {
    id: Id,
    name: &'a str,
    text: String,
    hint: String,
    image: Option<&'a String>,
    hidden: bool,
}

/// A list of places, how many are open, and how many there are.
fn places<'a>(
    play: &Play,
    what: &str,
    all: impl Iterator<Item = (Place<'a>, bool)>,
) -> (Value, usize, usize) {
    let locked = play.catalog().words().remove("locked").unwrap_or_default();
    let (mut entries, mut done) = (Vec::new(), 0);
    for (own, replays) in all {
        let open = is_open(play, own.id);
        if own.hidden && !open {
            continue;
        }
        done += usize::from(open);
        let name = if open {
            play.told(Some(own.id), own.name)
        } else {
            locked.to_owned()
        };
        let about = if open { own.text } else { own.hint };
        let image = own.image.filter(|image| open && !image.is_empty());
        let time = play.unlocked().get(&own.id);
        let time = time.map(|time| local_time(time).unwrap_or(time.clone()));
        let goes = play.extras().get(own.id);
        let goes = goes.is_some_and(|own| own.scene.is_some());
        entries.push(Value::Map(named([
            (what, text(own.id.to_string())),
            ("number", count(entries.len() + 1)),
            ("open", Value::Bool(open)),
            ("name", text(name)),
            ("has_text", Value::Bool(!about.trim().is_empty())),
            ("text", text(about)),
            ("has_image", Value::Bool(image.is_some())),
            (
                "image",
                image.map_or(Value::Null, |image| text(image.as_str())),
            ),
            ("time", text(time.unwrap_or_default())),
            ("can_play", Value::Bool(open && goes && replays)),
        ])));
    }
    let all = entries.len();
    (Value::List(entries), done, all)
}

fn story_places(play: &Play) -> Data {
    let own = play.extras();
    let endings = own.endings().iter().map(|own| {
        let place = Place {
            id: own.id,
            name: &own.name,
            text: play.told(own.text_id, &own.text),
            hint: play.told(own.hint_id, &own.hint),
            image: own.image.as_ref(),
            hidden: own.hidden,
        };
        (place, own.replay)
    });
    let (endings, ends_open, ends) = places(play, "ending", endings);
    let chapters = own.chapters().iter().map(|own| {
        let place = Place {
            id: own.id,
            name: &own.title,
            text: play.told(own.text_id, &own.text),
            hint: play.told(own.hint_id, &own.hint),
            image: own.image.as_ref(),
            hidden: own.hidden,
        };
        (place, true)
    });
    let (chapters, chapters_open, all) = places(play, "chapter", chapters);
    named([
        ("endings", endings),
        ("endings_open", count(ends_open)),
        ("endings_all", count(ends)),
        ("chapters", chapters),
        ("chapters_open", count(chapters_open)),
        ("chapters_all", count(all)),
    ])
}

/// What every screen that is open knows of them. `values` are its own.
pub(crate) fn values(play: &Play, values: &Data, room: Option<&Room>) -> Data {
    let mut data = gallery(play, values);
    data.extend(story_places(play));
    data.extend(tracks(play, room));
    data
}

/// What is heard in the music room.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Room {
    /// The entry.
    pub track: Id,
    /// How many screens were open when it began; it ends with the last of them.
    pub depth: usize,
    /// Whole seconds from its beginning, as the screen shows them.
    second: u64,
    /// It was heard. Before that the speaker may still tell of what was there earlier.
    begun: bool,
    since: Instant,
}

/// What became of the music in a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// It is as it was.
    Same,
    /// The time that the player reads is another one.
    Later,
    /// It came to its end.
    Over,
}

impl Room {
    /// Begins to play an entry. `None` if the player cannot hear it.
    pub(crate) fn play(play: &mut Play, id: Id, depth: usize) -> Option<Self> {
        let mut all = play.extras().tracks().iter();
        let own = all.find(|own| own.id == id)?;
        if !can_hear(play, own) {
            return None;
        }
        play.listen(Some(own.track.clone()));
        Some(Self {
            track: id,
            depth,
            second: 0,
            begun: false,
            since: Instant::now(),
        })
    }

    /// Looks how far it is.
    pub(crate) fn look(&mut self, play: &Play) -> Heard {
        let is_own = |head: &Playhead| {
            let mut all = play.extras().tracks().iter();
            all.any(|own| own.id == self.track && own.track == head.asset)
        };
        let head = play.heard().filter(is_own).filter(|head| !head.over);
        let Some(head) = head else {
            // A file that cannot be read never begins, and a very short one is over at once.
            let is_over = self.begun || self.since.elapsed() > PATIENCE;
            return if is_over { Heard::Over } else { Heard::Same };
        };
        self.begun = true;
        let second = head.seconds.max(0.0) as u64;
        match std::mem::replace(&mut self.second, second) == second {
            true => Heard::Same,
            false => Heard::Later,
        }
    }
}

/// The entry `by` places after another one, around and around, among those that can be heard.
pub(crate) fn after(play: &Play, now: Option<Id>, by: i64) -> Option<Id> {
    let all = play.extras().tracks().iter();
    let all: Vec<Id> = all
        .filter(|own| can_hear(play, own))
        .map(|own| own.id)
        .collect();
    let at = now.and_then(|now| all.iter().position(|id| *id == now));
    let Some(at) = at else {
        let first = if by < 0 { all.last() } else { all.first() };
        return first.copied();
    };
    let to = (at as i64 + by % all.len() as i64).rem_euclid(all.len() as i64);
    all.get(to as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_is_in_minutes_and_seconds() {
        for (seconds, told) in [(0.0, "0:00"), (61.9, "1:01"), (3_600.0, "60:00")] {
            assert_eq!(clock(seconds), told);
        }
    }
}
