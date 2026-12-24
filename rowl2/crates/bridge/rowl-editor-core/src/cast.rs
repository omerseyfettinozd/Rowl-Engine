//! The layers and expressions of characters. Other files know them only by their names, so those
//! change everywhere at once.

use rowl_schema::{ProjectFile, Value};
use rowl_util::Id;
use serde_json::{Value as Json, json};

use crate::error::EditError;
use crate::find::Spot;
use crate::json_edit::Step;
use crate::model::{Model, Place, key};
use crate::work::Work;

fn text<'a>(map: &'a std::collections::BTreeMap<String, Value>, name: &str) -> &'a str {
    match map.get(name) {
        Some(Value::Text(text)) => text,
        _ => "",
    }
}

/// `list` such as `winter, happy` with another name in it, or without that name.
fn with(list: &str, from: &str, to: Option<&str>) -> Option<String> {
    let mut names: Vec<&str> = list.split(',').map(str::trim).collect();
    if !names.contains(&from) {
        return None;
    }
    match to {
        Some(to) => names
            .iter_mut()
            .filter(|one| **one == from)
            .for_each(|one| *one = to),
        None => names.retain(|one| *one != from),
    }
    Some(names.join(", "))
}

impl Model {
    /// Every place that asks for an expression of a character, with all that it asks for.
    fn asked(&self, character: Id) -> Result<Vec<(Place, String)>, EditError> {
        let place = self.place(character)?;
        let Some(ProjectFile::Character(known)) = self.read.get(&place.file) else {
            return Err(EditError::NotFound(format!("the character {character}")));
        };
        let id = character.to_string();
        let mut asked = Vec::new();
        for (file, read) in &self.read {
            let ProjectFile::Scene(scene) = read else {
                continue;
            };
            for (at, object) in scene.objects.iter().enumerate() {
                for (part, own) in object.components.iter().enumerate() {
                    let way = [
                        key("objects"),
                        Step::Item(at),
                        key("components"),
                        Step::Item(part),
                        key("data"),
                    ];
                    let mut add = |more: &[Step], value: &str| {
                        if !value.is_empty() {
                            let way = way.iter().chain(more).cloned().collect();
                            asked.push((
                                Place {
                                    file: file.clone(),
                                    way,
                                },
                                value.to_owned(),
                            ));
                        }
                    };
                    match own.type_name.as_str() {
                        "rowl.character" if text(&own.data, "definition") == id => {
                            add(&[key("expression")], text(&own.data, "expression"));
                        }
                        "rowl.dialogue" => {
                            let speaker = text(&own.data, "speaker_character");
                            let named = speaker.is_empty()
                                && !known.name.is_empty()
                                && text(&own.data, "speaker") == known.name;
                            let Some(Value::List(lines)) =
                                own.data.get("lines").filter(|_| speaker == id || named)
                            else {
                                continue;
                            };
                            for (line, value) in lines.iter().enumerate() {
                                if let Value::Map(value) = value {
                                    add(
                                        &[key("lines"), Step::Item(line), key("expression")],
                                        text(value, "expression"),
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(asked)
    }

    /// Where an expression of a character is seen.
    pub(crate) fn uses_of_expression(
        &self,
        character: Id,
        name: &str,
    ) -> Result<Vec<Spot>, EditError> {
        let mut asked = self.asked(character)?;
        asked.retain(|(_, list)| list.split(',').any(|one| one.trim() == name));
        Ok(asked
            .iter()
            .map(|(place, _)| self.spot(&place.file, &place.way))
            .collect())
    }
}

impl Work<'_> {
    /// Before a value inside of what an expression shows of a layer changes: what was only an
    /// image, or as it always is, becomes something that can have more values.
    pub(crate) fn open_look(&mut self, at: &Place) -> Result<(), EditError> {
        let file = self.model.read.get(&at.file);
        let is_cast = matches!(file, Some(ProjectFile::Character(_)));
        let [Step::Key(all), _, layer, _, ..] = at.way.as_slice() else {
            return Ok(());
        };
        if !is_cast || all != "expressions" {
            return Ok(());
        }
        let layer = match layer {
            Step::Key(name) => name.clone(),
            Step::Item(number) => number.to_string(),
        };
        let look = Place {
            file: at.file.clone(),
            way: at.way[..3].to_vec(),
        };
        let own = match self.json(&look)? {
            Some(Json::Object(_)) => return Ok(()),
            Some(Json::String(image)) => json!({"image": image}),
            Some(_) => json!({}),
            None => {
                let layers = Place {
                    file: at.file.clone(),
                    way: vec![key("layers")],
                };
                let layers = self.json(&layers)?.unwrap_or(Json::Null);
                let mut layers = layers.as_array().into_iter().flatten();
                let mut own = layers.find(|one| one["name"] == layer.as_str()).cloned();
                if let Some(Json::Object(own)) = &mut own {
                    own.remove("name");
                }
                own.unwrap_or_else(|| json!({}))
            }
        };
        self.set(&look, &own)
    }

    fn known(&self, character: Id, name: &str) -> Result<(Place, Json), EditError> {
        let mut place = self.model.place(character)?.clone();
        place.way.push(key(name));
        let value = self.json(&place)?.unwrap_or(Json::Null);
        Ok((place, value))
    }

    /// Gives an expression another name, or takes it away without one. Whoever asked for it asks
    /// for the new name, or for what is left.
    pub(crate) fn rename_expression(
        &mut self,
        character: Id,
        from: &str,
        to: Option<&str>,
    ) -> Result<(), EditError> {
        let to = to.map(str::trim);
        if to.is_some_and(|to| to.is_empty() || to.contains(',')) {
            return Err(EditError::Invalid(
                "an expression needs a name without a comma".to_owned(),
            ));
        }
        let asked = self.model.asked(character)?;
        let (mut place, all) = self.known(character, "expressions")?;
        let value = all.get(from).cloned();
        let value = value.ok_or_else(|| EditError::NotFound(format!("the expression {from:?}")))?;
        if to == Some(from) {
            return Ok(());
        }
        if let Some(to) = to.filter(|to| all.get(to).is_some()) {
            return Err(EditError::Invalid(format!(
                "there is an expression {to:?} already"
            )));
        }
        place.way.push(key(from));
        self.unset(&place)?;
        if let Some(to) = to {
            *place.way.last_mut().expect("it was just put there") = key(to);
            self.set(&place, &value)?;
        }
        for (place, list) in asked {
            if let Some(list) = with(&list, from, to) {
                self.set(&place, &list.into())?;
            }
        }
        Ok(())
    }

    /// Gives a layer another name, or takes it away without one. The expressions follow.
    pub(crate) fn rename_layer(
        &mut self,
        character: Id,
        at: usize,
        to: Option<&str>,
    ) -> Result<(), EditError> {
        let to = to.map(str::trim);
        if to == Some("") {
            return Err(EditError::Invalid("a layer needs a name".to_owned()));
        }
        let (mut place, layers) = self.known(character, "layers")?;
        let layers = layers.as_array().cloned().unwrap_or_default();
        let name = |layer: &Json| layer["name"].as_str().unwrap_or_default().to_owned();
        let from = layers.get(at).map(name);
        let from = from.ok_or_else(|| EditError::NotFound(format!("the layer {at}")))?;
        if to == Some(from.as_str()) {
            return Ok(());
        }
        let others: Vec<String> = layers
            .iter()
            .map(name)
            .enumerate()
            .filter(|(other, _)| *other != at)
            .map(|(_, name)| name)
            .collect();
        if let Some(to) = to.filter(|to| others.iter().any(|other| other == to)) {
            return Err(EditError::Invalid(format!(
                "there is a layer {to:?} already"
            )));
        }
        place.way.push(Step::Item(at));
        match to {
            Some(to) => {
                place.way.push(key("name"));
                self.set(&place, &to.into())?;
            }
            None => self.unset(&place)?,
        }
        // Another layer with the same name keeps what the expressions say about it.
        if others.contains(&from) {
            return Ok(());
        }
        let (place, all) = self.known(character, "expressions")?;
        for (expression, layers) in all.as_object().into_iter().flatten() {
            let Some(value) = layers.get(&from) else {
                continue;
            };
            let mut own = place.clone();
            own.way.extend([key(expression), key(&from)]);
            self.unset(&own)?;
            if let Some(to) = to {
                *own.way.last_mut().expect("it was just put there") = key(to);
                self.set(&own, value)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_among_others_becomes_another_one() {
        assert_eq!(with("happy", "happy", Some("glad")).unwrap(), "glad");
        assert_eq!(
            with("winter,happy", "happy", Some("glad")).unwrap(),
            "winter, glad"
        );
        assert_eq!(with("winter, happy", "happy", None).unwrap(), "winter");
        assert_eq!(with("happy", "happy", None).unwrap(), "");
        assert_eq!(with("unhappy", "happy", None), None);
    }
}
