use std::collections::{BTreeMap, HashMap};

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
    /// Every scene in short, with all ways out of it and what the canvas has.
    Flow,
    /// The objects of a scene with the names of their components, the `layer` they are drawn on if
    /// they have one, and whether the author has `locked` them.
    Scene { id: Id },
    /// A component with its data and the description of its fields.
    Component { id: Id },
    /// Everything that is not right.
    Problems,
    /// Texts that players would not see as they are meant: wrong tags, unknown variables, and
    /// letters that no font has, in every language. As `problems` tells them.
    TextProblems,
    /// Where a text is written; the answer has the number of all places in `total` and the first
    /// `count` of them in `found`. With `field` only what stands under this name counts.
    Search {
        text: String,
        field: Option<String>,
        #[serde(default = "hundred")]
        count: usize,
    },
    /// Every place that uses something: an id, or an asset such as `asset:images/a.png`.
    /// With `expression` only where this expression of the character `what` is asked for.
    Uses {
        what: String,
        expression: Option<String>,
    },
    /// The files in `assets/` with what they are, their size and how often they are used.
    Assets,
    /// The kinds of components that an object can have.
    Types,
    /// All screens of the player: those that come with the engine, each with the `id` of the file
    /// of the project that takes its place, then those that only this project has.
    Screens,
    /// What is written in a screen that comes with the engine.
    ReadyScreen { name: String },
    /// What can be written into the parts of a screen.
    ScreenParts,
    /// What can be written into a style: how what is said and the options look.
    StyleParts,
    /// The languages of the game and how far each is translated, and those that many people read.
    Languages,
    /// Everything that a player reads, with what it is in a language.
    Translations { language: String },
    /// All scripts of the game: `asset` for a file, or the `id` of the component that has it.
    Scripts,
    /// The text of a script, by its `asset:` name or the id of its component.
    Script { about: String },
    /// What is not right with a script that somebody writes: each with its `line`.
    CheckScript { text: String },
    /// A script as `blocks`, or a condition as one `value`; `mistake` if it is not right. `lines`
    /// tells where each block and each further case of an `if` is, in the order of the text, `ops`
    /// is what `rowl.set_variables` would have to do the same without a script, and `is_data`
    /// whether a condition needs none.
    Blocks {
        text: String,
        #[serde(default)]
        condition: bool,
    },
    /// The text of blocks, with what is `wrong` with it. What nobody changed stays as it is written
    /// in the text `before`.
    FromBlocks {
        blocks: Json,
        #[serde(default)]
        before: String,
    },
    /// The text of the blocks of a condition.
    FromCondition { value: Json },
    /// Everything that has a name for scripts, by the library it is in.
    ScriptNames,
    /// What is written in a file, or in the part of it that has an id.
    File { target: String },
    /// What `paste` needs to put copies of these elsewhere.
    Copy { ids: Vec<Id> },
    /// How many steps can be taken back and done again, and since when something is tried out.
    Steps,
    /// What happened, the newest first: `count` moments before the moment `before`. Those that are
    /// one step are one moment, and its `first` is where the next answer goes on. It can be only
    /// what changed a scene, or only the moments that the author gave a name.
    History {
        before: Option<u64>,
        #[serde(default = "hundred")]
        count: usize,
        scene: Option<Id>,
        #[serde(default)]
        named: bool,
    },
    /// What is different now from what it was right after a moment, file by file.
    Compare { moment: u64 },
    /// The texts of the files that were not as they are now right after a moment, or only that of
    /// one file.
    Moment { moment: u64, file: Option<String> },
}

fn hundred() -> usize {
    100
}

pub(crate) fn as_json(value: Result<Json, serde_json::Error>) -> Result<Json, EditError> {
    value.map_err(|error| EditError::Invalid(error.to_string()))
}

/// What a step is called in the history: the command, and what it was about in words.
pub(crate) fn label(command: &str, name: &str) -> String {
    format!("{command}\t{name}")
}

pub(crate) fn moment(moment: &Moment) -> Json {
    let (command, name) = moment.label.split_once('\t').unwrap_or((&moment.label, ""));
    let kind = match moment.kind {
        Kind::Change | Kind::Failed => "change",
        Kind::Outside => "outside",
        Kind::Undo => "undo",
        Kind::Redo => "redo",
        Kind::Point => "point",
        Kind::Thinned => "thinned",
    };
    json!({"moment": moment.number, "first": moment.number, "at": moment.at, "kind": kind, "command": command,
        "name": name, "about": moment.about, "files": moment.files})
}

impl Model {
    pub(crate) fn outline(&self) -> Json {
        let mut project = Json::Null;
        let (mut chapters, mut scenes, mut characters) = (Vec::new(), Vec::new(), Vec::new());
        let (mut styles, mut variables) = (Vec::new(), Vec::new());
        let (mut achievements, mut items) = (Vec::new(), Vec::new());
        let (mut chats, mut endings) = (Vec::new(), Vec::new());
        let (mut pictures, mut tracks) = (Vec::new(), Vec::new());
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
                    json!({"id": chapter.id.to_string(), "title": chapter.title, "path": path,
                        "selectable": chapter.selectable}),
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
                ProjectFile::Style(style) => styles
                    .push(json!({"id": style.id.to_string(), "name": style.name, "path": path})),
                ProjectFile::Variables(all) => {
                    variables.extend(all.variables.iter().map(|own| {
                        json!({"id": own.id.to_string(), "name": own.name,
                            "type": own.type_name.to_string()})
                    }));
                }
                ProjectFile::Achievements(all) => {
                    achievements.extend(all.achievements.iter().map(|own| {
                        json!({"id": own.id.to_string(), "name": own.name, "secret": own.secret})
                    }));
                }
                ProjectFile::Chats(all) => chats.extend(all.chats.iter().map(
                    |own| json!({"id": own.id.to_string(), "name": own.name, "icon": own.icon}),
                )),
                ProjectFile::Endings(all) => endings.extend(all.endings.iter().map(|own| {
                    json!({"id": own.id.to_string(), "name": own.name,
                        "scene": own.scene.map(|id| id.to_string())})
                })),
                ProjectFile::Gallery(all) => pictures.extend(all.pictures.iter().map(
                    |own| json!({"id": own.id.to_string(), "name": own.name, "images": own.images}),
                )),
                ProjectFile::MusicRoom(all) => tracks.extend(all.tracks.iter().map(|own| {
                    json!({"id": own.id.to_string(), "name": own.name, "artist": own.artist,
                        "track": own.track, "icon": own.icon})
                })),
                ProjectFile::Items(all) => items.extend(all.items.iter().map(|own| {
                    json!({"id": own.id.to_string(), "name": own.name, "key": own.key,
                        "icon": own.icon})
                })),
                ProjectFile::Scene(scene) => scenes.push((path, scene)),
                _ => {}
            }
        }
        let order = in_story(start, &scenes);
        let scenes: Vec<Json> = order
            .into_iter()
            .map(|(path, scene)| {
                json!({"id": scene.id.to_string(), "title": scene.title, "path": path,
                    "chapter": scene.chapter.to_string()})
            })
            .collect();
        json!({"project": project, "chapters": in_order(chapters), "scenes": scenes,
            "characters": characters, "styles": styles, "variables": variables,
            "achievements": achievements, "items": items, "chats": chats,
            "pictures": pictures, "tracks": tracks, "endings": endings})
    }

    /// What somebody needs to see the whole story at once.
    pub(crate) fn flow(&self) -> Json {
        let mut start = None;
        let (mut chapters, mut scenes) = (Vec::new(), Vec::new());
        let mut canvas = Json::Null;
        for (path, file) in &self.read {
            match file {
                ProjectFile::Project(info) => start = info.start_scene,
                ProjectFile::Chapter(chapter) => chapters.push((
                    chapter.order,
                    json!({"id": chapter.id.to_string(), "title": chapter.title, "path": path}),
                )),
                ProjectFile::Scene(scene) => scenes.push((path, scene)),
                ProjectFile::EditorLayout(layout) => canvas = json!(layout.extra),
                _ => {}
            }
        }
        let scenes: Vec<Json> = (in_story(start, &scenes).into_iter())
            .map(|(_, scene)| in_short(scene))
            .collect();
        json!({"start": start.map(|id| id.to_string()), "chapters": in_order(chapters),
            "scenes": scenes, "canvas": canvas})
    }

    pub(crate) fn objects(&self, id: Id) -> Result<Json, EditError> {
        let (_, scene) = self.scene(id)?;
        let objects = scene.objects.iter().map(|object| {
            let components = object.components.iter().map(|component| {
                json!({"id": component.id.to_string(), "type": component.type_name.as_str(),
                    "enabled": component.enabled})
            });
            let layer = object.components.iter().find_map(|component| {
                let place = component.type_name.as_str() == "rowl.transform";
                component.data.get("layer").filter(|_| place)
            });
            let locked = matches!(object.extra.get("locked"), Some(Value::Bool(true)));
            json!({"id": object.id.to_string(), "name": object.name, "active": object.active,
                "locked": locked, "layer": layer,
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

    pub(crate) fn screens(&self) -> Json {
        let (mut chosen, mut files) = (None, Vec::new());
        for (path, file) in &self.read {
            match file {
                ProjectFile::Project(info) => chosen = Some(&info.screens),
                ProjectFile::Screen(screen) => files.push((path, screen)),
                _ => {}
            }
        }
        let mut taken = Vec::new();
        let mut all = Vec::new();
        for (name, _) in rowl_stage::ready_screens() {
            let chosen = chosen.and_then(|chosen| chosen.get(name));
            let file = match chosen {
                Some(id) => files.iter().find(|(_, screen)| Some(screen.id) == *id),
                None => files.iter().find(|(_, screen)| screen.name == name),
            };
            taken.extend(file.map(|(_, screen)| screen.id));
            all.push(json!({"name": name, "ready": true,
                "id": file.map(|(_, screen)| screen.id.to_string()),
                "path": file.map(|(path, _)| path), "gone": chosen == Some(&None)}));
        }
        let own = files.iter().filter(|(_, own)| !taken.contains(&own.id));
        all.extend(own.map(|(path, own)| {
            json!({"name": own.name, "ready": false, "id": own.id.to_string(), "path": path,
                "gone": false})
        }));
        Json::Array(all)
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
pub(crate) fn in_story<'a>(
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

fn in_order<T: Ord>(mut chapters: Vec<(T, Json)>) -> Vec<Json> {
    chapters.sort_by(|(one, _), (other, _)| one.cmp(other));
    chapters.into_iter().map(|(_, chapter)| chapter).collect()
}

/// The first words of a scene, how long it is, and what players can choose there.
fn in_short(scene: &Scene) -> Json {
    const LETTERS: usize = 160;
    let text = |value: Option<&Value>| match value {
        Some(Value::Text(text)) => Some(text.clone()),
        _ => None,
    };
    let (mut begins, mut lines) = (None, 0);
    // Those in the picture come after the menu, as in the game.
    let (mut options, mut spots) = (Vec::new(), Vec::new());
    let parts = scene.objects.iter().flat_map(|object| &object.components);
    for part in parts {
        match part.type_name.as_str() {
            "rowl.dialogue" => {
                let said = items(&part.data, "lines");
                lines += said.len();
                let mut said = said.iter().filter_map(|line| text(line.get("text")));
                begins = begins.or_else(|| said.find(|text| !text.trim().is_empty()));
            }
            "rowl.choice" => {
                let own = items(&part.data, "options").into_iter().enumerate();
                options.extend(own.map(|(at, option)| {
                    let id = text(option.get("id")).unwrap_or_else(|| format!("{}/{at}", part.id));
                    json!({"id": id, "text": text(option.get("text")),
                        "to": text(option.get("to")), "when": text(option.get("when"))})
                }));
            }
            "rowl.hotspot" => {
                let own = &part.data;
                spots.push(json!({"id": part.id, "text": text(own.get("text")),
                    "to": text(own.get("to")), "when": text(own.get("when"))}));
            }
            _ => {}
        }
    }
    options.extend(spots);
    let begins: Option<String> = begins.map(|text| text.chars().take(LETTERS).collect());
    let next = scene.flow.next.iter().map(
        |edge| json!({"id": edge.id.to_string(), "to": edge.to.to_string(), "when": edge.when}),
    );
    json!({"id": scene.id.to_string(), "title": scene.title,
        "chapter": scene.chapter.to_string(), "begins": begins, "lines": lines,
        "options": options, "next": next.collect::<Vec<Json>>()})
}

/// The items of a list in the data of a component.
fn items<'a>(data: &'a BTreeMap<String, Value>, name: &str) -> Vec<&'a BTreeMap<String, Value>> {
    let Some(Value::List(list)) = data.get(name) else {
        return Vec::new();
    };
    let maps = list.iter().filter_map(|item| match item {
        Value::Map(item) => Some(item),
        _ => None,
    });
    maps.collect()
}

/// Where a scene leads to.
fn ways(scene: &Scene) -> impl Iterator<Item = Id> {
    let parts = scene.objects.iter().flat_map(|object| &object.components);
    let options = parts
        .flat_map(|part| match part.type_name.as_str() {
            "rowl.choice" => items(&part.data, "options"),
            "rowl.hotspot" => vec![&part.data],
            _ => Vec::new(),
        })
        .filter_map(|option| match option.get("to") {
            Some(Value::Text(to)) => to.parse().ok(),
            _ => None,
        });
    options.chain(scene.flow.next.iter().map(|edge| edge.to))
}
