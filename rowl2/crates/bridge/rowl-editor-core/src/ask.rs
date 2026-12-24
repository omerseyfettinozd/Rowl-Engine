use std::collections::HashMap;

use rowl_history::{Kind, Moment};
use rowl_schema::{ProjectFile, Scene, Value, kind_of_path};
use rowl_util::Id;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::error::EditError;
use crate::model::{Model, Place};
use crate::work::{Target, Work};

/// Everything that can be asked about a project, as JSON: `{"ask": "scene", "id": "…"}`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case", deny_unknown_fields)]
pub enum Ask {
    /// The project with its chapters, scenes and characters.
    Outline,
    /// The objects of a scene with the names of their components.
    Scene { id: Id },
    /// A component with its data and the description of its fields.
    Component { id: Id },
    /// Everything that is not right.
    Problems,
    /// Where a text is written; the answer has the number of all places in `total` and the first
    /// `count` of them in `found`. With `field` only what stands under this name counts.
    Search {
        text: String,
        field: Option<String>,
        #[serde(default = "hundred")]
        count: usize,
    },
    /// Every place that uses something: an id, or an asset such as `asset:images/a.png`.
    Uses { what: String },
    /// The files in `assets/` with what they are, their size and how often they are used.
    Assets,
    /// The kinds of components that an object can have.
    Types,
    /// What is written in a file, or in the part of it that has an id.
    File { target: String },
    /// What `paste` needs to put copies of these elsewhere.
    Copy { ids: Vec<Id> },
    /// How many steps can be taken back and done again, and since when something is tried out.
    Steps,
    /// What happened, the newest first: `count` moments before the moment `before`.
    History {
        before: Option<u64>,
        #[serde(default = "hundred")]
        count: usize,
    },
    /// The texts of the files that were not as they are now right after a moment.
    Moment { moment: u64 },
}

fn hundred() -> usize {
    100
}

fn as_json(value: Result<Json, serde_json::Error>) -> Result<Json, EditError> {
    value.map_err(|error| EditError::Invalid(error.to_string()))
}

/// What a step is called in the history: the command, and what it was about in words.
pub(crate) fn label(command: &str, name: &str) -> String {
    format!("{command}\t{name}")
}

pub(crate) fn moment(moment: Moment) -> Json {
    let (command, name) = moment.label.split_once('\t').unwrap_or((&moment.label, ""));
    let kind = match moment.kind {
        Kind::Change | Kind::Failed => "change",
        Kind::Outside => "outside",
        Kind::Undo => "undo",
        Kind::Redo => "redo",
        Kind::Point => "point",
        Kind::Thinned => "thinned",
    };
    json!({"moment": moment.number, "at": moment.at, "kind": kind, "command": command,
        "name": name, "about": moment.about, "files": moment.files})
}

impl Model {
    pub(crate) fn outline(&self) -> Json {
        let mut project = Json::Null;
        let (mut chapters, mut scenes, mut characters) = (Vec::new(), Vec::new(), Vec::new());
        let mut start = None;
        for (path, file) in &self.read {
            match file {
                ProjectFile::Project(info) => {
                    start = info.start_scene;
                    project = json!({"id": info.id.to_string(), "name": info.name,
                        "start_scene": info.start_scene.map(|id| id.to_string()),
                        "resolution": info.resolution});
                }
                ProjectFile::Chapter(chapter) => chapters.push((
                    chapter.order,
                    json!({"id": chapter.id.to_string(), "title": chapter.title, "path": path}),
                )),
                ProjectFile::Character(known) => {
                    let color = match known.extra.get("color") {
                        Some(Value::Text(color)) => Some(color),
                        _ => None,
                    };
                    let expressions: Vec<&String> = match known.extra.get("expressions") {
                        Some(Value::Map(all)) => all.keys().collect(),
                        _ => Vec::new(),
                    };
                    characters.push(json!({"id": known.id.to_string(), "name": known.name,
                        "path": path, "color": color, "expressions": expressions}));
                }
                ProjectFile::Scene(scene) => scenes.push((path, scene)),
                _ => {}
            }
        }
        chapters.sort_by_key(|(order, _)| *order);
        let order = in_story(start, &scenes);
        let scenes: Vec<Json> = order
            .into_iter()
            .map(|(path, scene)| {
                json!({"id": scene.id.to_string(), "title": scene.title, "path": path,
                    "chapter": scene.chapter.to_string()})
            })
            .collect();
        let chapters: Vec<Json> = chapters.into_iter().map(|(_, chapter)| chapter).collect();
        json!({"project": project, "chapters": chapters, "scenes": scenes,
            "characters": characters})
    }

    pub(crate) fn objects(&self, id: Id) -> Result<Json, EditError> {
        let (_, scene) = self.scene(id)?;
        let objects = scene.objects.iter().map(|object| {
            let components = object.components.iter().map(|component| {
                json!({"id": component.id.to_string(), "type": component.type_name.as_str(),
                    "enabled": component.enabled})
            });
            json!({"id": object.id.to_string(), "name": object.name, "active": object.active,
                "parent": object.parent.map(|id| id.to_string()),
                "components": components.collect::<Vec<Json>>()})
        });
        Ok(json!({"id": id.to_string(), "title": scene.title,
            "objects": objects.collect::<Vec<Json>>()}))
    }

    pub(crate) fn component(&self, id: Id) -> Result<Json, EditError> {
        let missing = || EditError::NotFound(format!("the component {id}"));
        let place = self.place(id)?;
        let Some(ProjectFile::Scene(scene)) = self.read.get(&place.file) else {
            return Err(missing());
        };
        let objects = scene.objects.iter();
        let all = objects.flat_map(|object| object.components.iter().map(move |own| (object, own)));
        let mut found = all.filter(|(_, component)| component.id == id);
        let (object, component) = found.next().ok_or_else(missing)?;
        let schema = self.schema(component.type_name.as_str());
        let fields = schema.map(|schema| serde_json::to_value(&schema.fields));
        Ok(
            json!({"id": id.to_string(), "type": component.type_name.as_str(),
            "enabled": component.enabled, "object": object.id.to_string(),
            "data": as_json(serde_json::to_value(&component.data))?,
            "label": schema.map(|schema| schema.label.as_str()),
            "fields": fields.map(as_json).transpose()?}),
        )
    }

    pub(crate) fn types(&self) -> Result<Json, EditError> {
        let types = self.types.iter().map(|(_, schema)| {
            let requires = schema.requires.iter().map(|name| name.as_str());
            Ok(
                json!({"type": schema.type_name.as_str(), "label": schema.label,
                "icon": schema.icon, "category": schema.category,
                "requires": requires.collect::<Vec<&str>>(),
                "fields": as_json(serde_json::to_value(&schema.fields))?}),
            )
        });
        let types: Result<Vec<Json>, EditError> = types.collect();
        Ok(Json::Array(types?))
    }

    /// What is written at a target; `null` for a file that a project may have and this has not.
    pub(crate) fn written(&mut self, target: &str) -> Result<Json, EditError> {
        let place = match Target::of(target)? {
            Target::Id(id) => self.place(id)?.clone(),
            Target::File(file) => {
                if !self.texts.contains_key(&file) && kind_of_path(&file).is_some() {
                    return Ok(Json::Null);
                }
                let way = Vec::new();
                Place { file, way }
            }
        };
        Ok(Work::new(self).json(&place)?.unwrap_or_default())
    }

    pub(crate) fn copy(&mut self, ids: &[Id]) -> Result<Json, EditError> {
        Work::new(self).copy(ids)
    }
}

/// The scenes as players come to them, first those that a choice leads to and then where the scene
/// goes on by itself. Those that nobody comes to follow behind them in the same way.
fn in_story<'a>(
    start: Option<Id>,
    scenes: &[(&'a String, &'a Scene)],
) -> Vec<(&'a String, &'a Scene)> {
    let by_id: HashMap<Id, usize> = (scenes.iter().enumerate())
        .map(|(at, (_, scene))| (scene.id, at))
        .collect();
    let (mut order, mut seen) = (Vec::new(), vec![false; scenes.len()]);
    let mut led_to = vec![false; scenes.len()];
    for to in scenes.iter().flat_map(|(_, scene)| ways(scene)) {
        if let Some(at) = by_id.get(&to) {
            led_to[*at] = true;
        }
    }
    let alone = (0..scenes.len()).filter(|at| !led_to[*at]);
    let begin = start.and_then(|start| by_id.get(&start).copied());
    for first in begin.into_iter().chain(alone).chain(0..scenes.len()) {
        let mut open = vec![first];
        while let Some(at) = open.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            let (_, scene) = scenes[at];
            order.push(scenes[at]);
            let mut next: Vec<usize> = ways(scene)
                .filter_map(|to| by_id.get(&to).copied())
                .collect();
            next.reverse();
            open.extend(next);
        }
    }
    order
}

/// Where a scene leads to.
fn ways(scene: &Scene) -> impl Iterator<Item = Id> {
    let parts = scene.objects.iter().flat_map(|object| &object.components);
    let options = parts
        .filter(|part| part.type_name.as_str() == "rowl.choice")
        .filter_map(|part| match part.data.get("options") {
            Some(Value::List(options)) => Some(options),
            _ => None,
        })
        .flatten()
        .filter_map(|option| match option {
            Value::Map(option) => option.get("to"),
            _ => None,
        })
        .filter_map(|to| match to {
            Value::Text(to) => to.parse().ok(),
            _ => None,
        });
    options.chain(scene.flow.next.iter().map(|edge| edge.to))
}
