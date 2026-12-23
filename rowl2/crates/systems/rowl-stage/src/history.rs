//! What was said so far, as a screen sees it.

use rowl_schema::Value;
use rowl_text::Markup;
use rowl_ui::Data;

use crate::panel::{Read, fields};
use crate::play::Play;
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
    // Tags have no place in a list. Their text has.
    let plain =
        |text: &str| Value::Text(Markup::with_variables(text, |name| play.variable(name)).text);
    let history = story.map_or(&[][..], |story| story.history());
    let entries = &history[history.len().saturating_sub(length)..];
    let entries = entries.iter().filter_map(|entry| {
        // The author may have taken it out since.
        let scene = story?.book().scene(entry.scene)?;
        let line = scene
            .lines
            .iter()
            .find(|line| line.id == Some(entry.line))?;
        let (data, _) = component(scene, line.component)?;
        let data = Read(Some(data));
        let text = fields(data.list("lines").get(line.index)).text("text");
        let speaker = speaker(play.project(), &data);
        let entry = [
            ("text", plain(text)),
            ("speaker", plain(speaker)),
            ("has_speaker", Value::Bool(!speaker.trim().is_empty())),
            ("scene", Value::Text(scene.doc().title.clone())),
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
