//! What was said so far, as a screen sees it.

use rowl_schema::Value;
use rowl_ui::Data;

use crate::chat::answered;
use crate::panel::{Read, fields};
use crate::play::Play;
use crate::rich::rich;
use crate::talk::{component, speaker};

/// The story keeps no more either.
const MOST: i64 = 1000;

/// The list `history` for a screen whose value `history_length` tells how long it may be.
/// The newest line is the last one.
pub(crate) fn values(play: &Play, values: &Data) -> Data {
    let Some(Value::Int(length)) = values.get("history_length") else {
        return Data::new();
    };
    let length = (*length).clamp(0, MOST) as usize;
    let story = play.story();
    let history = story.map_or(&[][..], |story| story.history());
    let entries = &history[history.len().saturating_sub(length)..];
    let entries = entries.iter().filter_map(|entry| {
        // The author may have taken it out since.
        let scene = story?.book().scene(entry.scene)?;
        let mut lines = scene.lines.iter();
        let (text, speaker, voice) = match lines.find(|line| line.id == Some(entry.line)) {
            Some(line) => {
                let (data, _) = component(scene, line.component)?;
                let data = Read(Some(data));
                let own = fields(data.list("lines").get(line.index));
                let voice = own.text("voice").to_owned();
                let text = play.told(line.id, own.text("text"));
                (text, speaker(play, &data, line), voice)
            }
            None => {
                let (text, speaker) = answered(play, scene, entry.line)?;
                (text, speaker, String::new())
            }
        };
        let entry = [
            ("text", rich(&text, play)),
            ("speaker", rich(&speaker, play)),
            ("has_speaker", Value::Bool(!speaker.trim().is_empty())),
            ("has_voice", Value::Bool(!voice.is_empty())),
            ("voice", Value::Text(voice)),
            (
                "scene",
                Value::Text(play.told(Some(entry.scene), &scene.doc().title)),
            ),
        ];
        Some(Value::Map(
            entry.map(|(name, value)| (name.to_owned(), value)).into(),
        ))
    });
    let entries: Vec<Value> = entries.collect();
    Data::from([
        ("has_history".to_owned(), Value::Bool(!entries.is_empty())),
        ("history".to_owned(), Value::List(entries)),
    ])
}
