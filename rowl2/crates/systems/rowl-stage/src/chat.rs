//! Conversations on the phone of the story, as a screen sees them.
//!
//! The history of the story is all that is needed: what was written in earlier scenes is there,
//! saved with the game, and gone when the player goes back.

use rowl_schema::{Chat, ProjectFile, Value};
use rowl_story::{Line, StoryScene};
use rowl_ui::Data;
use rowl_util::Id;

use crate::panel::{Fields, Read, fields, teller};
use crate::play::Play;
use crate::rich::rich;
use crate::talk::{component, speaker};

/// The screen that shows them.
pub(crate) const SCREEN: &str = "phone";
/// So many messages at most, if the screen does not say it as `messages_length`.
const LENGTH: i64 = 60;
const MOST: i64 = 1000;
/// Nobody waits longer than this for a message, in seconds.
pub(crate) const LONGEST: f32 = 3.0;

/// Whose message it is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum From {
    /// Of the player.
    Me,
    /// Of somebody else.
    Other,
    /// Of nobody, such as the day it is.
    Nobody,
}

/// The conversation that the line on the screen belongs to.
pub(crate) fn current(play: &Play) -> Option<&Chat> {
    let story = play.story()?;
    let id = story.line()?.chat?;
    story.book().chats().iter().find(|own| own.id == id)
}

/// Whose line it is.
pub(crate) fn from(play: &Play, chat: &Chat, data: &Read<'_>, line: &Line) -> From {
    let who = teller(data, line.index).id("speaker_character");
    let is_named = !speaker(play, data, line).trim().is_empty();
    match chat.me {
        Some(me) if who == Some(me) => From::Me,
        // Also somebody whose name is not known, or not told.
        _ if is_named || who.is_some() => From::Other,
        Some(_) => From::Nobody,
        None => From::Me,
    }
}

struct Message {
    from: From,
    text: Value,
    speaker: String,
    color: Option<String>,
    picture: Option<String>,
}

/// The color of a character, if it has one of its own.
pub(crate) fn color(play: &Play, who: Option<Id>) -> Option<String> {
    let project = play.project();
    match project.file(project.path_of(who?)?)? {
        ProjectFile::Character(known) => match known.extra.get("color") {
            Some(Value::Text(color)) if !color.is_empty() => Some(color.clone()),
            _ => None,
        },
        _ => None,
    }
}

fn message(play: &Play, chat: &Chat, scene: &StoryScene, line: &Line) -> Option<Message> {
    let (data, _) = component(scene, line.component)?;
    let data = Read(Some(data));
    let own = fields(data.list("lines").get(line.index));
    let picture = own.text("picture").trim();
    let who = teller(&data, line.index).id("speaker_character");
    Some(Message {
        from: from(play, chat, &data, line),
        text: rich(&play.told(line.id, own.text("text")), play),
        speaker: speaker(play, &data, line),
        color: color(play, who),
        picture: (!picture.is_empty()).then(|| picture.to_owned()),
    })
}

/// What the player answered.
fn answer(play: &Play, scene: &StoryScene, option: Id) -> Option<String> {
    let choice = scene.choice.as_ref()?;
    let at = choice.options.iter().position(|own| own.id == option)?;
    let (data, _): (&Fields, _) = component(scene, choice.component)?;
    let own = fields(Read(Some(data)).list("options").get(at));
    Some(play.told(own.id("content_id"), own.text("text")))
}

/// The same with who the player is, for the history of everything that was said.
pub(crate) fn answered(play: &Play, scene: &StoryScene, option: Id) -> Option<(String, String)> {
    let text = answer(play, scene, option)?;
    let chat = scene.lines.last()?.chat?;
    let mut chats = play.story()?.book().chats().iter();
    let me = chats.find(|own| own.id == chat)?.me;
    let project = play.project();
    let file = me.and_then(|me| project.file(project.path_of(me)?));
    let name = match file {
        Some(ProjectFile::Character(known)) => play.told(Some(known.id), &known.name),
        _ => String::new(),
    };
    Some((text, name))
}

fn my_message(play: &Play, scene: &StoryScene, option: Id) -> Option<Message> {
    Some(Message {
        from: From::Me,
        text: rich(&answer(play, scene, option)?, play),
        speaker: String::new(),
        color: None,
        picture: None,
    })
}

fn is_empty(text: &Value) -> bool {
    match text {
        Value::Map(rich) => {
            matches!(rich.get("markup"), Some(Value::Text(text)) if text.trim().is_empty())
        }
        _ => false,
    }
}

/// What the screen [`SCREEN`] can show. While somebody still writes, `types` is true, and the last
/// message is not there yet.
pub(crate) fn values(play: &Play, chat: &Chat, values: &Data, types: bool) -> Data {
    let length = match values.get("messages_length") {
        Some(Value::Int(length)) => *length,
        _ => LENGTH,
    };
    let length = length.clamp(1, MOST) as usize;
    let mut messages = Vec::new();
    if let Some(story) = play.story() {
        // The newest first, so that no more are read than are shown.
        for entry in story.history().iter().rev() {
            if messages.len() >= length {
                break;
            }
            // The author may have taken it out since.
            let Some(scene) = story.book().scene(entry.scene) else {
                continue;
            };
            let mut lines = scene.lines.iter();
            let message = match lines.find(|line| line.id == Some(entry.line)) {
                Some(line) if line.chat == Some(chat.id) => message(play, chat, scene, line),
                Some(_) => None,
                // The answer belongs to where the last line of its scene was written.
                None => match scene.lines.last() {
                    Some(line) if line.chat == Some(chat.id) => my_message(play, scene, entry.line),
                    _ => None,
                },
            };
            messages.extend(message);
        }
        // One without an id is in no history.
        if let (Some(scene), Some(line)) = (story.scene(), story.line())
            && line.id.is_none()
        {
            messages.splice(0..0, message(play, chat, scene, line));
        }
    }
    let writes = match types {
        true if !messages.is_empty() => Some(messages.remove(0)),
        _ => None,
    };
    messages.reverse();
    let mut before: Option<(From, String)> = None;
    let entries = messages.into_iter().map(|message| {
        let Message {
            from,
            text,
            speaker,
            color,
            picture,
        } = message;
        let own = (from, speaker);
        // The first one of somebody tells who it is.
        let first = before.as_ref() != Some(&own);
        let named = first && from == From::Other;
        let speaker = own.1.clone();
        before = Some(own);
        let entry = [
            ("has_text", Value::Bool(!is_empty(&text))),
            ("text", text),
            ("mine", Value::Bool(from == From::Me)),
            ("theirs", Value::Bool(from == From::Other)),
            ("note", Value::Bool(from == From::Nobody)),
            ("first", Value::Bool(first)),
            ("has_speaker", Value::Bool(named && !speaker.is_empty())),
            ("speaker", rich(&speaker, play)),
            ("color", color.map_or(Value::Null, Value::Text)),
            ("has_picture", Value::Bool(picture.is_some())),
            ("picture", picture.map_or(Value::Null, Value::Text)),
        ];
        Value::Map(entry.map(|(name, value)| (name.to_owned(), value)).into())
    });
    let entries: Vec<Value> = entries.collect();
    let icon = chat.icon.clone().filter(|icon| !icon.trim().is_empty());
    let all = [
        ("chat", Value::Text(play.told(Some(chat.id), &chat.name))),
        ("has_chat_icon", Value::Bool(icon.is_some())),
        ("chat_icon", icon.map_or(Value::Null, Value::Text)),
        ("messages", Value::List(entries)),
        ("types", Value::Bool(writes.is_some())),
        (
            "typing_speaker",
            rich(writes.as_ref().map_or("", |own| &own.speaker), play),
        ),
    ];
    all.map(|(name, value)| (name.to_owned(), value)).into()
}
