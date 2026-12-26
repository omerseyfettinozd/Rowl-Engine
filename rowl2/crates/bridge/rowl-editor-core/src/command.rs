use std::collections::{BTreeMap, BTreeSet};

use rowl_schema::{Object, ProjectFile, kind_of_path};
use rowl_util::{Id, slug};
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

use crate::editor::ready_screen;
use crate::error::EditError;
use crate::find::LAYOUT;
use crate::json_edit::Step;
use crate::links::{Link, Loss};
use crate::model::{Place, key, steps};
use crate::translate::Translation;
use crate::work::{Target, Work, free_name, give_ids, rename_ids};

/// A component that an object is to get.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewComponent {
    /// Such as `rowl.sprite`.
    #[serde(rename = "type")]
    pub type_name: String,
    /// What is not given has its default.
    #[serde(default)]
    pub data: Map<String, Json>,
}

/// Files with an id that stand alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whole {
    Character,
    Style,
    Screen,
}

impl Whole {
    fn place(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Character => ("characters/", ".character.json", "rowl.character/1"),
            Self::Style => ("styles/", ".style.json", "rowl.style/1"),
            Self::Screen => ("ui/", ".screen.json", "rowl.screen/1"),
        }
    }
}

/// Everything that an author can do to a project, as JSON: `{"do": "add_scene", "title": "…"}`.
/// Each of them is one step that can be taken back, and is on the disk when it is done.
///
/// A `target` is an id, or `file:` and the path of a file. A `path` leads from there to a value,
/// such as `/data/lines/0/text` (RFC 6901).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Changes one value; nothing else in the file changes. With `join` it becomes one step with
    /// the change before if that was the same value, as for the letters of a word.
    Set {
        target: String,
        path: String,
        value: Json,
        #[serde(default)]
        join: bool,
    },
    /// Takes away a value, so that it has its default again, or an item of a list.
    Unset {
        target: String,
        path: String,
    },
    /// Puts an item into the list that `path` leads to; behind the last one without `at`.
    Insert {
        target: String,
        path: String,
        value: Json,
        at: Option<usize>,
    },
    /// Moves an item of the list that `path` leads to.
    Reorder {
        target: String,
        path: String,
        from: usize,
        to: usize,
    },
    AddChapter {
        title: String,
    },
    /// Into the chapter of `after` when no chapter is given; `after` then leads to it. `place` is
    /// where it is on the canvas. Whoever wants to do more with what is new in the same step gives
    /// it an `id`, which nothing may have yet.
    AddScene {
        id: Option<Id>,
        title: String,
        chapter: Option<Id>,
        after: Option<Id>,
        place: Option<[f64; 2]>,
        #[serde(default)]
        objects: Vec<Json>,
    },
    AddObject {
        id: Option<Id>,
        scene: Id,
        name: String,
        parent: Option<Id>,
        #[serde(default)]
        components: Vec<NewComponent>,
    },
    /// Together with those that it needs.
    AddComponent {
        object: Id,
        component: NewComponent,
    },
    /// `data` has more fields of the file.
    AddFile {
        id: Option<Id>,
        kind: Whole,
        name: String,
        #[serde(default)]
        data: Map<String, Json>,
    },
    /// A screen of the player that begins as another one: one that comes with the engine by its
    /// name, or one of the project by its id. Without `like` it is empty.
    AddScreen {
        id: Option<Id>,
        name: String,
        like: Option<String>,
    },
    /// `kind` is its type, such as `int` or `list<string>`. Without `default` it begins with
    /// nothing: `false`, 0 or an empty text.
    AddVariable {
        id: Option<Id>,
        name: String,
        #[serde(rename = "type")]
        kind: String,
        default: Option<Json>,
    },
    /// Something that a player can achieve. `like` is another one that it begins as.
    AddAchievement {
        id: Option<Id>,
        name: String,
        like: Option<Id>,
    },
    /// Something that a player can carry; with the first one comes the variable for the bag. `like`
    /// is another one that it begins as.
    AddItem {
        id: Option<Id>,
        name: String,
        like: Option<Id>,
    },
    /// An entry of the gallery. `like` is another one that it begins as.
    AddPicture {
        id: Option<Id>,
        name: String,
        like: Option<Id>,
        #[serde(default)]
        images: Vec<String>,
    },
    /// An entry of the music room. `like` is another one that it begins as.
    AddTrack {
        id: Option<Id>,
        name: String,
        like: Option<Id>,
        track: Option<String>,
    },
    /// An end of the story. `like` is another one that it begins as.
    AddEnding {
        id: Option<Id>,
        name: String,
        like: Option<Id>,
        scene: Option<Id>,
    },
    /// A conversation on the phone of the story. `like` is another one that it begins as.
    AddChat {
        id: Option<Id>,
        name: String,
        like: Option<Id>,
    },
    /// Gives a variable another name; conditions, scripts, texts and translations follow.
    RenameVariable {
        id: Id,
        to: String,
    },
    /// Adds a language, such as `de` or `pt-BR`. The first one is that in which the author writes.
    /// `name` is what it calls itself, if nobody else knows.
    AddLanguage {
        language: String,
        name: Option<String>,
    },
    /// Takes away a language with everything that was translated.
    RemoveLanguage {
        language: String,
    },
    /// Says in which language the author writes.
    WriteIn {
        language: String,
    },
    /// Gives an id to every text that a player reads and that has none; only then it can be
    /// translated.
    NameTexts,
    /// Writes texts in another language. With `join` it becomes one step with the change before
    /// if that was the same text.
    Translate {
        language: String,
        texts: Vec<Translation>,
        #[serde(default)]
        join: bool,
    },
    /// A way from one scene to another.
    Link {
        id: Option<Id>,
        from: Id,
        to: Id,
        when: Option<String>,
    },
    /// Takes away chapters with their scenes, scenes, objects with those that hang on them,
    /// components and files, and all that points to them. With `to` everything that led to one of
    /// the scenes leads there instead, saves of players too.
    Remove {
        ids: Vec<Id>,
        to: Option<Id>,
    },
    /// Where scenes are on the canvas.
    Place {
        scenes: BTreeMap<Id, [f64; 2]>,
    },
    /// Puts a copy beside each of them.
    Duplicate {
        ids: Vec<Id>,
    },
    /// Puts in what the question `copy` gave: scenes into a chapter, objects into a scene or
    /// under an object, components into an object. `at` is where the scenes come on the canvas;
    /// among themselves they stay as they were.
    Paste {
        what: Json,
        into: Option<Id>,
        at: Option<[f64; 2]>,
    },
    /// Moves an object under another one or into a scene, a component into an object, or a scene
    /// into a chapter; without `into` it stays there and only its place `at` changes.
    Move {
        id: Id,
        into: Option<Id>,
        at: Option<usize>,
    },
    /// Takes a file from anywhere on the device into the project. The answer has its name there in
    /// `assets`. Without a `folder` it comes into the one for its kind, such as `images`.
    Import {
        from: String,
        folder: Option<String>,
        name: Option<String>,
    },
    /// Puts another file in the place of an asset.
    ReplaceAsset {
        asset: String,
        from: String,
    },
    /// Gives an asset another name, or all of a folder when both names end with a slash.
    /// Everything that uses it knows the new name.
    MoveAsset {
        from: String,
        to: String,
    },
    /// What used these assets uses `to` then, or nothing.
    RemoveAssets {
        assets: Vec<String>,
        to: Option<String>,
    },
    /// Gives an expression of a character another name, or takes it away without `to`. Lines and
    /// objects that ask for it follow.
    RenameExpression {
        character: Id,
        from: String,
        to: Option<String>,
    },
    /// Gives a layer of a character another name, or takes it away without `to`. The expressions
    /// follow.
    RenameLayer {
        character: Id,
        at: usize,
        to: Option<String>,
    },
    /// Writes a script such as `asset:scripts/shop.luau`, a new one too.
    WriteScript {
        asset: String,
        text: String,
        #[serde(default)]
        join: bool,
    },
    /// Several as one step called `label`. Either all of them are done or none.
    Many {
        label: String,
        commands: Vec<Command>,
        #[serde(default)]
        join: bool,
    },
    /// Takes the last step back.
    Undo,
    /// Does again what was taken back.
    Redo,
    /// Gives the project as it is now a name in the history.
    Point {
        name: String,
    },
    /// Makes the project what it was right after a moment of the history, or only one file of it,
    /// or only the scene or another thing with this `id`, wherever its file was then. This can be
    /// taken back too.
    BackTo {
        moment: u64,
        file: Option<String>,
        id: Option<Id>,
    },
    /// From here on the author tries something out. It is over with `keep_trial` or `drop_trial`.
    Trial,
    /// What was tried stays.
    KeepTrial,
    /// The project becomes what it was before the trial. This can be taken back too.
    DropTrial,
}

/// What a command did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Done {
    /// The ids of what is new, those that were asked for before others.
    pub made: Vec<Id>,
    /// What to show when it is taken back: an id, with the path if it was only a value.
    pub about: String,
    /// What it is about in words, as it is called now.
    pub name: String,
    /// The names of files that were taken in.
    pub assets: Vec<String>,
}

impl Command {
    /// What it is called in the history.
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Set { .. } => "set",
            Self::Unset { .. } => "unset",
            Self::Insert { .. } => "insert",
            Self::Reorder { .. } => "reorder",
            Self::AddChapter { .. } => "add_chapter",
            Self::AddScene { .. } => "add_scene",
            Self::AddObject { .. } => "add_object",
            Self::AddComponent { .. } => "add_component",
            Self::AddFile { .. } => "add_file",
            Self::AddScreen { .. } => "add_screen",
            Self::AddVariable { .. } => "add_variable",
            Self::AddAchievement { .. } => "add_achievement",
            Self::AddItem { .. } => "add_item",
            Self::AddChat { .. } => "add_chat",
            Self::AddPicture { .. } => "add_picture",
            Self::AddTrack { .. } => "add_track",
            Self::AddEnding { .. } => "add_ending",
            Self::RenameVariable { .. } => "rename_variable",
            Self::AddLanguage { .. } => "add_language",
            Self::RemoveLanguage { .. } => "remove_language",
            Self::WriteIn { .. } => "write_in",
            Self::NameTexts => "name_texts",
            Self::Translate { .. } => "translate",
            Self::Link { .. } => "link",
            Self::Remove { .. } => "remove",
            Self::Place { .. } => "place",
            Self::Duplicate { .. } => "duplicate",
            Self::Paste { .. } => "paste",
            Self::Move { .. } => "move",
            Self::Import { .. } => "import",
            Self::ReplaceAsset { .. } => "replace_asset",
            Self::MoveAsset { .. } => "move_asset",
            Self::RemoveAssets { .. } => "remove_assets",
            Self::RenameExpression { .. } => "rename_expression",
            Self::RenameLayer { .. } => "rename_layer",
            Self::WriteScript { .. } => "write_script",
            Self::Many { label, .. } => label,
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Point { .. } => "point",
            Self::BackTo { .. } => "back_to",
            Self::Trial => "trial",
            Self::KeepTrial => "keep_trial",
            Self::DropTrial => "drop_trial",
        }
    }

    pub(crate) fn joins(&self) -> bool {
        matches!(
            self,
            Self::Set { join: true, .. }
                | Self::WriteScript { join: true, .. }
                | Self::Translate { join: true, .. }
                | Self::Many { join: true, .. }
        )
    }
}

/// Things that lie in the same scene or chapter, with that.
type Group = (Option<Id>, Vec<Id>);

fn invalid<T>(why: impl Into<String>) -> Result<T, EditError> {
    Err(EditError::Invalid(why.into()))
}

fn about_asset(asset: String) -> Done {
    Done {
        name: asset.trim_start_matches("asset:").to_owned(),
        about: asset,
        ..Done::default()
    }
}

fn about_language(name: String) -> Done {
    Done {
        about: format!("file:locales/{name}.json"),
        name,
        ..Done::default()
    }
}

fn below(place: &Place, way: &[Step]) -> Place {
    let mut place = place.clone();
    place.way.extend_from_slice(way);
    place
}

/// A value of `target` that may be changed, and where it is. With `new` a file that is not there
/// yet is made for it.
fn value_at(
    work: &mut Work<'_>,
    target: &str,
    path: &str,
    new: bool,
) -> Result<(Place, Target), EditError> {
    let own = steps(path)?;
    let target = Target::of(target)?;
    let Some(last) = own.last() else {
        return invalid("only values inside of it can be changed");
    };
    let is = |step: &Step, name: &str| matches!(step, Step::Key(key) if key == name);
    // What a component or the canvas keeps under this name is a value like any other.
    let free = own.iter().any(|step| is(step, "data"));
    let free = free || matches!(&target, Target::File(file) if file.starts_with(".rowl-editor/"));
    if is(last, "id") && !free || is(&own[0], "id") || is(&own[0], "format") {
        return invalid("an id cannot be changed");
    }
    if let (Target::File(file), false) = (&target, new)
        && !work.model.texts.contains_key(file)
    {
        return Err(EditError::NotFound(file.clone()));
    }
    let place = work.find(&target)?;
    Ok((below(&place, &own), target))
}

fn whole(file: String) -> Place {
    let way = Vec::new();
    Place { file, way }
}

/// The component that says where an object is.
const TRANSFORM: &str = "rowl.transform";

/// Where an object of a scene is.
fn place_of(object: &Object) -> Option<[f64; 2]> {
    let mut parts = object.components.iter();
    let place = parts.find(|part| part.type_name.as_str() == TRANSFORM)?;
    let place = serde_json::to_value(place.data.get("position")?).ok()?;
    Some([place[0].as_f64()?, place[1].as_f64()?])
}

/// The position in an object that is not in a scene yet.
fn position(object: &mut Json) -> Option<&mut Json> {
    let mut parts = object["components"].as_array_mut()?.iter_mut();
    let place = parts.find(|part| part["type"] == TRANSFORM)?;
    place.get_mut("data")?.get_mut("position")
}

/// How far copies go to the side, so that none covers what it was made of.
fn beside(objects: &[Json], taken: &[[f64; 2]]) -> f64 {
    const STEP: f64 = 24.0;
    let mut objects = objects.to_vec();
    let own = objects.iter_mut().filter_map(|object| {
        let place = position(object)?;
        Some([place[0].as_f64()?, place[1].as_f64()?])
    });
    let own: Vec<[f64; 2]> = own.collect();
    let steps = (0..=taken.len() * own.len()).map(|step| STEP * step as f64);
    let mut free = steps.filter(|by| !own.iter().any(|[x, y]| taken.contains(&[x + by, y + by])));
    free.next().unwrap_or(0.0)
}

fn move_by(object: &mut Json, by: f64) {
    if by > 0.0
        && let Some(place) = position(object)
        && let (Some(x), Some(y)) = (place[0].as_f64(), place[1].as_f64())
    {
        *place = json!([x + by, y + by]);
    }
}

impl Work<'_> {
    pub(crate) fn run(&mut self, command: Command) -> Result<Done, EditError> {
        let id_of = |made: &[Id], old: Option<Id>| {
            let id = made.first().copied().or(old);
            id.map_or_else(String::new, |id| id.to_string())
        };
        let done = |made: Vec<Id>, name: String| Done {
            about: id_of(&made, None),
            made,
            name,
            assets: Vec::new(),
        };
        Ok(match command {
            Command::Set {
                target,
                path,
                mut value,
                ..
            } => {
                let (place, from) = value_at(self, &target, &path, true)?;
                self.open_look(&place)?;
                self.complete(&place, &mut value, false);
                let name = self.name_of(&from);
                self.set(&place, &value)?;
                self.fit_default(&place)?;
                Done {
                    made: Vec::new(),
                    about: format!("{target}{path}"),
                    name,
                    ..Done::default()
                }
            }
            Command::Unset { target, path } => {
                let (place, from) = value_at(self, &target, &path, false)?;
                let name = self.name_of(&from);
                self.unset(&place)?;
                Done {
                    made: Vec::new(),
                    about: format!("{target}{path}"),
                    name,
                    ..Done::default()
                }
            }
            Command::Insert {
                target,
                path,
                mut value,
                at,
            } => {
                let (place, from) = value_at(self, &target, &path, true)?;
                self.open_look(&place)?;
                self.complete(&place, &mut value, true);
                let at = match (at, self.json(&place)?) {
                    (Some(at), _) => at,
                    (None, Some(Json::Array(items))) => items.len(),
                    (None, _) => 0,
                };
                self.insert(&place, at, &value)?;
                Done {
                    made: Vec::new(),
                    about: format!("{target}{path}/{at}"),
                    name: self.name_of(&from),
                    ..Done::default()
                }
            }
            Command::Reorder {
                target,
                path,
                from,
                to,
            } => {
                let (place, what) = value_at(self, &target, &path, false)?;
                self.reorder(&place, from, to)?;
                Done {
                    made: Vec::new(),
                    about: format!("{target}{path}/{to}"),
                    name: self.name_of(&what),
                    ..Done::default()
                }
            }
            Command::AddChapter { title } => done(vec![self.add_chapter(&title)?], title),
            Command::AddScene {
                id,
                title,
                chapter,
                after,
                place,
                objects,
            } => {
                let made = {
                    let id = self.new_id(id)?;
                    self.add_scene(id, &title, chapter, after, objects)?
                };
                if let Some([x, y]) = place {
                    self.put_on_canvas([(made, json!({"x": x, "y": y}))])?;
                }
                done(vec![made], title)
            }
            Command::AddObject {
                id,
                scene,
                name,
                parent,
                components,
            } => {
                let id = self.new_id(id)?;
                done(
                    vec![self.add_object(id, scene, &name, parent, components)?],
                    name,
                )
            }
            Command::AddComponent { object, component } => {
                let name = component.type_name.clone();
                done(self.add_components(object, vec![component])?, name)
            }
            Command::AddFile {
                id,
                kind,
                name,
                data,
            } => {
                let id = self.new_id(id)?;
                done(vec![self.add_file(id, kind, &name, data)?], name)
            }
            Command::AddScreen { id, name, like } => {
                let id = self.new_id(id)?;
                let data = match like {
                    Some(like) => self.like_screen(&like)?,
                    None => Map::new(),
                };
                done(vec![self.add_file(id, Whole::Screen, &name, data)?], name)
            }
            Command::AddVariable {
                id,
                name,
                kind,
                default,
            } => {
                let id = self.new_id(id)?;
                self.add_variable(id, name.trim(), &kind, default)?;
                done(vec![id], name)
            }
            Command::AddAchievement { id, name, like } => {
                let id = self.new_id(id)?;
                self.add_achievement(id, name.trim(), like)?;
                done(vec![id], name)
            }
            Command::AddItem { id, name, like } => {
                let id = self.new_id(id)?;
                self.add_item(id, name.trim(), like)?;
                done(vec![id], name)
            }
            Command::AddPicture {
                id,
                name,
                like,
                images,
            } => {
                let id = self.new_id(id)?;
                self.add_picture(id, name.trim(), like, images)?;
                done(vec![id], name)
            }
            Command::AddTrack {
                id,
                name,
                like,
                track,
            } => {
                let id = self.new_id(id)?;
                self.add_track(id, name.trim(), like, track)?;
                done(vec![id], name)
            }
            Command::AddEnding {
                id,
                name,
                like,
                scene,
            } => {
                let id = self.new_id(id)?;
                self.add_ending(id, name.trim(), like, scene)?;
                done(vec![id], name)
            }
            Command::AddChat { id, name, like } => {
                let id = self.new_id(id)?;
                self.add_chat(id, name.trim(), like)?;
                done(vec![id], name)
            }
            Command::RenameVariable { id, to } => {
                self.rename_variable(id, &to)?;
                Done {
                    about: id.to_string(),
                    name: to,
                    ..Done::default()
                }
            }
            Command::AddLanguage { language, name } => {
                about_language(self.add_language(&language, name.as_deref())?)
            }
            Command::RemoveLanguage { language } => {
                about_language(self.remove_language(&language)?)
            }
            Command::WriteIn { language } => about_language(self.write_in(&language)?),
            Command::NameTexts => {
                self.name_texts()?;
                Done::default()
            }
            Command::Translate {
                language, texts, ..
            } => Done {
                about: self.translate(&language, &texts)?,
                name: language,
                ..Done::default()
            },
            Command::Link { id, from, to, when } => {
                let id = self.new_id(id)?;
                self.model.scene(to)?;
                let (file, scene) = self.model.scene(from)?;
                let (file, count) = (file.to_owned(), scene.flow.next.len());
                let name = scene.title.clone();
                let next = below(&whole(file), &[key("flow"), key("next")]);
                let edge = json!({"id": id.to_string(), "to": to.to_string(), "when": when});
                self.insert(&next, count, &edge)?;
                Done {
                    made: vec![id],
                    about: from.to_string(),
                    name,
                    ..Done::default()
                }
            }
            Command::Remove { ids, to } => {
                let about = id_of(&ids, None);
                let first = ids.first().map(|id| Target::Id(*id));
                let name = first.map_or_else(String::new, |first| self.name_of(&first));
                self.remove(&ids, to)?;
                Done {
                    made: Vec::new(),
                    about,
                    name,
                    ..Done::default()
                }
            }
            Command::Place { scenes } => {
                let first = scenes.keys().next().copied();
                for scene in scenes.keys() {
                    self.model.scene(*scene)?;
                }
                let places = scenes.into_iter();
                self.put_on_canvas(places.map(|(id, [x, y])| (id, json!({"x": x, "y": y}))))?;
                Done {
                    about: id_of(&[], first),
                    name: first.map_or_else(String::new, |id| self.name_of(&Target::Id(id))),
                    ..Done::default()
                }
            }
            Command::Duplicate { ids } => {
                let first = ids.first().map(|id| Target::Id(*id));
                let name = first.map_or_else(String::new, |first| self.name_of(&first));
                let mut made = Vec::new();
                for (into, ids) in self.by_owner(&ids)? {
                    let what = self.copy(&ids)?;
                    made.extend(self.paste(what, into, None)?);
                }
                done(made, name)
            }
            Command::Paste { what, into, at } => {
                let made = self.paste(what, into, at)?;
                let first = made.first().map(|id| Target::Id(*id));
                let name = first.map_or_else(String::new, |first| self.name_of(&first));
                done(made, name)
            }
            Command::Move { id, into, at } => {
                let name = self.name_of(&Target::Id(id));
                self.relocate(id, into, at)?;
                Done {
                    made: Vec::new(),
                    about: id.to_string(),
                    name,
                    ..Done::default()
                }
            }
            Command::Import { from, folder, name } => {
                let asset = self.import(&from, folder.as_deref(), name.as_deref())?;
                Done {
                    assets: vec![asset.clone()],
                    ..about_asset(asset)
                }
            }
            Command::ReplaceAsset { asset, from } => {
                self.replace_asset(&asset, &from)?;
                about_asset(asset)
            }
            Command::RenameExpression {
                character,
                from,
                to,
            } => {
                self.rename_expression(character, &from, to.as_deref())?;
                Done {
                    about: character.to_string(),
                    name: to.unwrap_or(from),
                    ..Done::default()
                }
            }
            Command::RenameLayer { character, at, to } => {
                self.rename_layer(character, at, to.as_deref())?;
                Done {
                    about: character.to_string(),
                    name: to.unwrap_or_default(),
                    ..Done::default()
                }
            }
            Command::MoveAsset { from, to } => {
                self.move_asset(&from, &to)?;
                about_asset(to)
            }
            Command::RemoveAssets { assets, to } => {
                self.remove_assets(&assets, to.as_deref())?;
                about_asset(assets.into_iter().next().unwrap_or_default())
            }
            Command::WriteScript { asset, text, .. } => {
                self.write_script(&asset, text)?;
                about_asset(asset)
            }
            Command::Many { commands, .. } => {
                let mut all = Done::default();
                for command in commands {
                    let one = self.run(command)?;
                    let id = |about: &str| about.split('/').next().map(str::to_owned);
                    if all.about.is_empty() {
                        (all.about, all.name) = (one.about, one.name);
                    } else if id(&all.about) != id(&one.about) {
                        // More than one value is another one, so whoever asks is not told of only one.
                        all.about = id(&all.about).unwrap_or_default();
                    }
                    all.made.extend(one.made);
                    all.assets.extend(one.assets);
                }
                all
            }
            Command::Undo
            | Command::Redo
            | Command::Point { .. }
            | Command::BackTo { .. }
            | Command::Trial
            | Command::KeepTrial
            | Command::DropTrial => {
                return invalid("steps of the history cannot be part of another one");
            }
        })
    }

    /// What an author calls something.
    fn name_of(&self, target: &Target) -> String {
        let id = match target {
            Target::Id(id) => *id,
            Target::File(file) => return file.clone(),
        };
        let Ok(place) = self.model.place(id) else {
            return String::new();
        };
        let name = match self.model.read.get(&place.file) {
            Some(ProjectFile::Project(project)) => &project.name,
            Some(ProjectFile::Chapter(chapter)) => &chapter.title,
            Some(ProjectFile::Character(character)) => &character.name,
            Some(ProjectFile::Style(style)) => &style.name,
            Some(ProjectFile::Screen(screen)) => &screen.name,
            Some(ProjectFile::Variables(all)) => {
                let variable = all.variables.iter().find(|variable| variable.id == id);
                return variable.map_or_else(String::new, |variable| variable.name.clone());
            }
            Some(ProjectFile::Achievements(all)) => {
                let own = all.achievements.iter().find(|own| own.id == id);
                return own.map_or_else(String::new, |own| own.name.clone());
            }
            Some(ProjectFile::Gallery(all)) => {
                let own = all.pictures.iter().find(|own| own.id == id);
                return own.map_or_else(String::new, |own| own.name.clone());
            }
            Some(ProjectFile::MusicRoom(all)) => {
                let own = all.tracks.iter().find(|own| own.id == id);
                return own.map_or_else(String::new, |own| own.name.clone());
            }
            Some(ProjectFile::Endings(all)) => {
                let own = all.endings.iter().find(|own| own.id == id);
                return own.map_or_else(String::new, |own| own.name.clone());
            }
            Some(ProjectFile::Chats(all)) => {
                let own = all.chats.iter().find(|own| own.id == id);
                return own.map_or_else(String::new, |own| own.name.clone());
            }
            Some(ProjectFile::Items(all)) => {
                let own = all.items.iter().find(|own| own.id == id);
                return own.map_or_else(String::new, |own| own.name.clone());
            }
            Some(ProjectFile::Scene(scene)) => {
                let has = |part: Id| part == id;
                let object = scene.objects.iter().find(|object| {
                    has(object.id) || object.components.iter().any(|own| has(own.id))
                });
                object.map_or(&scene.title, |object| &object.name)
            }
            _ => return place.file.clone(),
        };
        name.clone()
    }

    fn add_chapter(&mut self, title: &str) -> Result<Id, EditError> {
        let orders = self.model.read.values().filter_map(|file| match file {
            ProjectFile::Chapter(chapter) => Some(chapter.order),
            _ => None,
        });
        let order = orders.max().map_or(0, |last| last.saturating_add(1));
        let id = Id::new_v7();
        let chapter = rowl_schema::Chapter::new(id, title, order);
        let file = self.free("chapters/", &slug(title), "/chapter.json");
        self.write(&file, Some(ProjectFile::Chapter(chapter).to_json()))?;
        Ok(id)
    }

    /// The one that was asked for, if it is free.
    fn new_id(&self, wanted: Option<Id>) -> Result<Id, EditError> {
        match wanted {
            Some(id) if self.model.has(id) => invalid("this id is taken"),
            Some(id) => Ok(id),
            None => Ok(Id::new_v7()),
        }
    }

    fn add_scene(
        &mut self,
        id: Id,
        title: &str,
        chapter: Option<Id>,
        after: Option<Id>,
        objects: Vec<Json>,
    ) -> Result<Id, EditError> {
        let before = after.map(|after| self.model.scene(after)).transpose()?;
        let chapter = chapter.or_else(|| before.map(|(_, scene)| scene.chapter));
        let chapter = chapter.or_else(|| self.first_chapter());
        let Some(chapter) = chapter else {
            return invalid("a scene needs a chapter");
        };
        self.write_scene(id, title, chapter, &json!({}))?;
        if !objects.is_empty() {
            self.paste(json!({"objects": objects}), Some(id), None)?;
        }
        if let Some(after) = after {
            self.run(Command::Link {
                id: None,
                from: after,
                to: id,
                when: None,
            })?;
        }
        Ok(id)
    }

    fn first_chapter(&self) -> Option<Id> {
        let chapters = self.model.read.values().filter_map(|file| match file {
            ProjectFile::Chapter(chapter) => Some(chapter),
            _ => None,
        });
        Some(chapters.min_by_key(|chapter| chapter.order)?.id)
    }

    /// Writes a new scene into the folder of its chapter. It is where a game or a chapter without
    /// a beginning starts.
    fn write_scene(
        &mut self,
        id: Id,
        title: &str,
        chapter: Id,
        more: &Json,
    ) -> Result<(), EditError> {
        let Some((home, ProjectFile::Chapter(own))) = self.model.whole(chapter) else {
            return Err(EditError::NotFound(format!("the chapter {chapter}")));
        };
        let (home, starts) = (home.to_owned(), own.start_scene.is_none());
        let folder = home.trim_end_matches("chapter.json");
        let file = self.free(folder, &slug(title), ".scene.json");
        let mut scene = json!({"format": "rowl.scene/1", "objects": [], "flow": {"next": []}});
        for (name, value) in more.as_object().into_iter().flatten() {
            scene[name] = value.clone();
        }
        scene["id"] = id.to_string().into();
        scene["title"] = title.into();
        scene["chapter"] = chapter.to_string().into();
        self.write(&file, Some(self.canonical(&file, &scene)?))?;
        let start = [key("start_scene")];
        let named = Json::from(id.to_string());
        if starts {
            self.set(&below(&whole(home), &start), &named)?;
        }
        let mut projects = self.model.read.iter();
        let project = projects.find_map(|(file, project)| match project {
            ProjectFile::Project(project) => project.start_scene.is_none().then(|| file.clone()),
            _ => None,
        });
        if let Some(file) = project {
            self.set(&below(&whole(file), &start), &named)?;
        }
        Ok(())
    }

    /// A file as the engine writes it.
    fn canonical(&self, file: &str, value: &Json) -> Result<Vec<u8>, EditError> {
        let kind = kind_of_path(file).ok_or_else(|| EditError::NotFound(file.to_owned()))?;
        let read = ProjectFile::from_json(kind, value.to_string().as_bytes());
        let read = read.map_err(|error| EditError::Invalid(format!("{file}: {error}")))?;
        Ok(read.to_json())
    }

    /// What the canvas has of a scene besides that stays.
    fn put_on_canvas(
        &mut self,
        places: impl IntoIterator<Item = (Id, Json)>,
    ) -> Result<(), EditError> {
        let canvas = self.find(&Target::File(LAYOUT.to_owned()))?;
        let all = below(&canvas, &[key("scenes")]);
        let mut scenes = match self.json(&all)? {
            Some(Json::Object(scenes)) => scenes,
            None | Some(Json::Null) => Map::new(),
            Some(_) => return Err(EditError::Invalid("the canvas has no scenes".to_owned())),
        };
        for (scene, place) in places {
            let own = scenes.entry(scene.to_string()).or_insert(Json::Null);
            match (own, place) {
                (Json::Object(own), Json::Object(new)) => own.extend(new),
                (own, new) => *own = new,
            }
        }
        self.set(&all, &Json::Object(scenes))
    }

    /// Where these scenes are on the canvas, with their colors.
    fn on_canvas(&self, ids: &[Id]) -> Map<String, Json> {
        let canvas = Place {
            file: LAYOUT.to_owned(),
            way: vec![key("scenes")],
        };
        let Ok(Some(Json::Object(mut scenes))) = self.json(&canvas) else {
            return Map::new();
        };
        let ids = ids.iter().map(Id::to_string);
        ids.filter_map(|id| scenes.remove_entry(&id)).collect()
    }

    fn add_object(
        &mut self,
        id: Id,
        scene: Id,
        name: &str,
        parent: Option<Id>,
        components: Vec<NewComponent>,
    ) -> Result<Id, EditError> {
        let (file, own) = self.model.scene(scene)?;
        if let Some(parent) = parent
            && !own.objects.iter().any(|object| object.id == parent)
        {
            return Err(EditError::NotFound(format!("the object {parent}")));
        }
        let (file, count) = (file.to_owned(), own.objects.len());
        let object = json!({"id": id.to_string(), "name": name, "active": true,
            "parent": parent.map(|id| id.to_string()), "components": []});
        self.insert(&below(&whole(file), &[key("objects")]), count, &object)?;
        self.add_components(id, components)?;
        Ok(id)
    }

    /// Where an object is written.
    fn object(&self, id: Id) -> Result<Place, EditError> {
        let place = self.model.place(id)?;
        match (self.model.read.get(&place.file), &*place.way) {
            (Some(ProjectFile::Scene(_)), [Step::Key(list), Step::Item(_)])
                if list == "objects" =>
            {
                Ok(place.clone())
            }
            _ => Err(EditError::NotFound(format!("the object {id}"))),
        }
    }

    /// Gives an object components, and before each of them those that it needs and the object does
    /// not have. The ids of the ones that were asked for come first.
    fn add_components(
        &mut self,
        object: Id,
        components: Vec<NewComponent>,
    ) -> Result<Vec<Id>, EditError> {
        let list = below(&self.object(object)?, &[key("components")]);
        let types = |work: &Self| -> Result<Vec<String>, EditError> {
            let all = work.json(&list)?;
            let all = all
                .iter()
                .flat_map(|all| all.as_array().into_iter().flatten());
            let names = all.filter_map(|own| own["type"].as_str().map(str::to_owned));
            Ok(names.collect())
        };
        let (mut asked, mut needed) = (Vec::new(), Vec::new());
        let known: BTreeSet<String> = components.iter().map(|new| new.type_name.clone()).collect();
        for component in components {
            // From the end: what is needed comes before what needs it.
            let mut open = vec![component];
            let mut at = 0;
            while let Some(last) = open.get(at) {
                let Some(schema) = self.model.schema(&last.type_name) else {
                    let what = format!("the component type {}", last.type_name);
                    return Err(EditError::NotFound(what));
                };
                for need in &schema.requires {
                    let named = |new: &NewComponent| new.type_name == need.as_str();
                    if !open.iter().any(named) && !known.contains(need.as_str()) {
                        open.push(NewComponent {
                            type_name: need.as_str().to_owned(),
                            data: Map::new(),
                        });
                    }
                }
                at += 1;
            }
            for (at, mut new) in open.into_iter().enumerate().rev() {
                let there = types(self)?;
                if there.contains(&new.type_name) {
                    if at > 0 {
                        continue;
                    }
                    return invalid(format!("it has a component {} already", new.type_name));
                }
                if let Some(schema) = self.model.schema(&new.type_name) {
                    give_ids(&schema.fields, &mut new.data);
                }
                let id = Id::new_v7();
                let component = json!({"id": id.to_string(), "type": new.type_name,
                    "enabled": true, "data": new.data});
                self.insert(&list, there.len(), &component)?;
                match at {
                    0 => asked.push(id),
                    _ => needed.push(id),
                }
            }
        }
        asked.append(&mut needed);
        Ok(asked)
    }

    /// What is written in a screen, for a copy: with other ids.
    fn like_screen(&mut self, like: &str) -> Result<Map<String, Json>, EditError> {
        let mut screen = match like.parse::<Id>() {
            Ok(id) => {
                let place = whole(self.model.place(id)?.file.clone());
                self.json(&place)?.unwrap_or_default()
            }
            Err(_) => ready_screen(like)?,
        };
        let mut own = BTreeSet::new();
        find_ids(&screen, &mut own);
        let own = own.into_iter();
        let ids: BTreeMap<String, String> = own.map(|id| (id, Id::new_v7().to_string())).collect();
        rename_ids(&mut screen, &ids);
        match screen {
            Json::Object(screen) if screen["format"] == "rowl.screen/1" => Ok(screen),
            _ => invalid("this is no screen"),
        }
    }

    fn add_file(
        &mut self,
        id: Id,
        kind: Whole,
        name: &str,
        data: Map<String, Json>,
    ) -> Result<Id, EditError> {
        let (folder, ending, format) = kind.place();
        let file = self.free(folder, &slug(name), ending);
        let mut value = Json::Object(data);
        value["format"] = format.into();
        value["id"] = id.to_string().into();
        value["name"] = name.into();
        self.write(&file, Some(self.canonical(&file, &value)?))?;
        Ok(id)
    }

    /// `ids` with all that goes with them: the scenes of a chapter and the objects that hang on
    /// one.
    fn with_parts(&self, ids: &[Id]) -> Result<Vec<Id>, EditError> {
        let mut all: Vec<Id> = Vec::new();
        let mut open: Vec<Id> = ids.iter().rev().copied().collect();
        while let Some(id) = open.pop() {
            if all.contains(&id) {
                continue;
            }
            all.push(id);
            let place = self.model.place(id)?;
            match self.model.read.get(&place.file) {
                Some(ProjectFile::Chapter(_)) => {
                    let files = self.model.read.values();
                    open.extend(files.filter_map(|file| match file {
                        ProjectFile::Scene(scene) if scene.chapter == id => Some(scene.id),
                        _ => None,
                    }));
                }
                Some(ProjectFile::Scene(scene)) => {
                    let below = scene.objects.iter().filter(|own| own.parent == Some(id));
                    open.extend(below.map(|own| own.id));
                }
                _ => {}
            }
        }
        // The later one is drawn above the earlier one, so objects stay in that order.
        let place = |id: &Id| match self.model.place(*id).map(|place| place.way.as_slice()) {
            Ok([_, Step::Item(at)]) => *at,
            _ => 0,
        };
        all.sort_by_cached_key(place);
        Ok(all)
    }

    fn remove(&mut self, ids: &[Id], to: Option<Id>) -> Result<(), EditError> {
        let all = self.with_parts(ids)?;
        let scenes: Vec<Id> = all
            .iter()
            .copied()
            .filter(|id| self.model.scene(*id).is_ok())
            .collect();
        if let Some(to) = to {
            self.model.scene(to)?;
            if scenes.contains(&to) {
                return invalid("what goes away cannot be led to");
            }
        }
        // Everything inside goes too, down to the lines, so that no translation stays behind.
        let mut gone: BTreeSet<Id> = all.iter().copied().collect();
        for id in &all {
            let place = self.model.place(*id)?;
            let Some(file) = self.model.read.get(&place.file) else {
                continue;
            };
            if matches!(file, ProjectFile::Project(_)) {
                return invalid("a project cannot be taken out of itself");
            }
            let own = self.model.owned(file).into_iter();
            gone.extend(
                own.filter(|(_, way)| way.starts_with(&place.way))
                    .map(|(id, _)| id),
            );
        }
        self.cut_links(&gone, &scenes, to)?;
        if let Some(to) = to {
            let redirects = self.find(&Target::File("redirects.json".to_owned()))?;
            for scene in &scenes {
                let place = below(&redirects, &[key("redirects"), key(&scene.to_string())]);
                self.set(&place, &to.to_string().into())?;
            }
        }
        for id in all {
            // It may have gone with something else.
            let Ok(place) = self.model.place(id).cloned() else {
                continue;
            };
            match place.way.is_empty() {
                true => self.write(&place.file, None)?,
                false => self.unset(&place)?,
            }
        }
        Ok(())
    }

    /// Cleans every place that points to something in `gone`.
    fn cut_links(
        &mut self,
        gone: &BTreeSet<Id>,
        scenes: &[Id],
        to: Option<Id>,
    ) -> Result<(), EditError> {
        let files: Vec<String> = self.model.read.keys().cloned().collect();
        for name in files {
            let Some(file) = self.model.read.get(&name) else {
                continue;
            };
            let whole_id = match file {
                ProjectFile::Scene(scene) => Some(scene.id),
                ProjectFile::Chapter(chapter) => Some(chapter.id),
                _ => None,
            };
            if whole_id.is_some_and(|id| gone.contains(&id)) {
                continue;
            }
            // Only the story can be led elsewhere; places on the canvas and words cannot.
            let story = !matches!(file, ProjectFile::EditorLayout(_) | ProjectFile::Locale(_));
            let mut links = self.model.links(file);
            links.retain(|link| gone.contains(&link.to));
            // From the end, so that the places of the others stay right.
            for link in links.into_iter().rev() {
                let instead =
                    to.filter(|to| story && scenes.contains(&link.to) && whole_id != Some(*to));
                let mut place = Place {
                    file: name.clone(),
                    way: link.way,
                };
                match (instead, link.loss) {
                    (Some(to), _) => self.set(&place, &to.to_string().into())?,
                    (None, Loss::Empty) => self.set(&place, &Json::Null)?,
                    (None, Loss::Gone) => {
                        place.way.truncate(place.way.len() - link.inside);
                        self.unset(&place)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// What was asked for in groups that can be pasted at the same place, with that place.
    fn by_owner(&self, ids: &[Id]) -> Result<Vec<Group>, EditError> {
        let mut groups: Vec<Group> = Vec::new();
        for id in ids {
            let place = self.model.place(*id)?;
            let owner = match self.model.read.get(&place.file) {
                Some(ProjectFile::Scene(scene)) if scene.id == *id => Some(scene.chapter),
                Some(ProjectFile::Scene(scene)) => match &*place.way {
                    [_, Step::Item(object), _, _] => scene.objects.get(*object).map(|own| own.id),
                    _ => Some(scene.id),
                },
                _ => None,
            };
            match groups.iter_mut().find(|(known, _)| *known == owner) {
                Some((_, group)) => group.push(*id),
                None => groups.push((owner, vec![*id])),
            }
        }
        Ok(groups)
    }

    /// Everything that is needed to put copies of these elsewhere, also into another project.
    pub(crate) fn copy(&self, ids: &[Id]) -> Result<Json, EditError> {
        let mut clip: BTreeMap<&str, Vec<Json>> = BTreeMap::new();
        let mut content = BTreeSet::new();
        let mut places: Vec<(Id, &Place)> = Vec::new();
        for id in self.with_parts(ids)? {
            places.push((id, self.model.place(id)?));
        }
        for (id, place) in &places {
            // What is inside of something else that is copied comes with that.
            let inside = |(other, around): &(Id, &Place)| {
                other != id && around.file == place.file && place.way.starts_with(&around.way)
            };
            if places.iter().any(inside) {
                continue;
            }
            let Some(file) = self.model.read.get(&place.file) else {
                continue;
            };
            let last = place
                .way
                .len()
                .checked_sub(2)
                .and_then(|at| place.way.get(at));
            let kind = match (file, last) {
                (ProjectFile::Scene(_), None) => "scenes",
                (ProjectFile::Scene(_), Some(Step::Key(list))) if list == "objects" => "objects",
                (ProjectFile::Scene(_), Some(Step::Key(list))) if list == "components" => {
                    "components"
                }
                (
                    ProjectFile::Character(_) | ProjectFile::Style(_) | ProjectFile::Screen(_),
                    None,
                ) => "files",
                _ => return invalid(format!("{id} cannot be copied")),
            };
            let Some(mut json) = self.json(place)? else {
                continue;
            };
            if kind == "files" {
                let folder = place.file.split('/').next().unwrap_or_default();
                json = json!({"folder": folder, "file": json});
            }
            clip.entry(kind).or_default().push(json);
            let own = self.model.owned(file).into_iter();
            let own = own.filter(|(_, way)| way.starts_with(&place.way));
            content.extend(own.map(|(id, _)| id.to_string()));
        }
        let mut words = Map::new();
        for (path, file) in &self.model.read {
            let ProjectFile::Locale(_) = file else {
                continue;
            };
            let entries = self.json(&Place {
                file: path.clone(),
                way: vec![key("entries")],
            })?;
            let Some(Json::Object(mut entries)) = entries else {
                continue;
            };
            entries.retain(|id, _| content.contains(id));
            if !entries.is_empty() {
                words.insert(path.clone(), Json::Object(entries));
            }
        }
        let mut clip = json!(clip);
        let canvas = self.on_canvas(ids);
        if !canvas.is_empty() {
            clip["canvas"] = Json::Object(canvas);
        }
        clip["words"] = Json::Object(words);
        clip["own"] = content.into_iter().collect();
        Ok(clip)
    }

    /// Puts copies in with new ids; gives the ids of what was copied, not of its parts.
    fn paste(
        &mut self,
        mut what: Json,
        into: Option<Id>,
        at: Option<[f64; 2]>,
    ) -> Result<Vec<Id>, EditError> {
        // What was not copied here says nothing about its ids, so they are looked for.
        let mut own: BTreeSet<String> = BTreeSet::new();
        if let Some(Json::Array(known)) = what.as_object_mut().and_then(|map| map.remove("own")) {
            own.extend(known.iter().filter_map(|id| id.as_str().map(str::to_owned)));
        }
        find_ids(&what, &mut own);
        let own = own.into_iter();
        let ids: BTreeMap<String, String> = own.map(|id| (id, Id::new_v7().to_string())).collect();
        rename_ids(&mut what, &ids);

        let mut take = |name: &str| match what.get_mut(name).map(Json::take) {
            Some(Json::Array(items)) => items,
            _ => Vec::new(),
        };
        let (scenes, objects) = (take("scenes"), take("objects"));
        let (components, files) = (take("components"), take("files"));
        let mut made = Vec::new();
        if !scenes.is_empty() {
            made.extend(self.paste_scenes(scenes, into)?);
            self.place_copies(&made, &what["canvas"], at)?;
        }
        if !objects.is_empty() {
            made.extend(self.paste_objects(objects, into)?);
        }
        if !components.is_empty() {
            let Some(into) = into else {
                return invalid("components need an object");
            };
            let list = below(&self.object(into)?, &[key("components")]);
            for component in components {
                self.push(&list, &component)?;
                made.extend(id_in(&component));
            }
            self.no_twins(into)?;
        }
        for file in files {
            made.push(self.paste_file(file)?);
        }
        for (path, entries) in what["words"].as_object().into_iter().flatten() {
            // Another project may not have that language.
            if !self.model.texts.contains_key(path) {
                continue;
            }
            for (id, entry) in entries.as_object().into_iter().flatten() {
                let way = vec![key("entries"), key(id)];
                let file = path.clone();
                self.set(&Place { file, way }, entry)?;
            }
        }
        if made.is_empty() {
            return invalid("there is nothing to paste");
        }
        Ok(made)
    }

    /// Copies stand to each other as what they were made of does, and a little beside it if
    /// nobody says where.
    fn place_copies(
        &mut self,
        made: &[Id],
        canvas: &Json,
        at: Option<[f64; 2]>,
    ) -> Result<(), EditError> {
        const BESIDE: f64 = 40.0;
        const ROOM: f64 = 200.0;
        let of = |scene: &Id| -> Option<(Id, f64, f64)> {
            let own = &canvas[scene.to_string()];
            Some((*scene, own["x"].as_f64()?, own["y"].as_f64()?))
        };
        let known: Vec<(Id, f64, f64)> = made.iter().filter_map(of).collect();
        let left = known.iter().map(|(_, x, _)| *x).reduce(f64::min);
        let top = known.iter().map(|(_, _, y)| *y).reduce(f64::min);
        let mut places = BTreeMap::new();
        if let (Some(left), Some(top)) = (left, top) {
            let [right, down] = at.map_or([BESIDE, BESIDE], |[x, y]| [x - left, y - top]);
            places.extend(known.iter().map(|(id, x, y)| (*id, [x + right, y + down])));
        }
        if let Some([x, y]) = at {
            // One under the other: nobody knows where these were.
            let bottom = places.values().map(|[_, y]| *y).reduce(f64::max);
            let mut next = bottom.map_or(y, |bottom| bottom + ROOM);
            for id in made {
                places.entry(*id).or_insert_with(|| {
                    let place = [x, next];
                    next += ROOM;
                    place
                });
            }
        }
        let places = made.iter().filter_map(|id| {
            let mut own = match &canvas[id.to_string()] {
                Json::Object(own) => own.clone(),
                _ => Map::new(),
            };
            if let Some([x, y]) = places.get(id) {
                own.insert("x".to_owned(), (*x).into());
                own.insert("y".to_owned(), (*y).into());
            }
            (!own.is_empty()).then_some((*id, Json::Object(own)))
        });
        let places: Vec<_> = places.collect();
        match places.is_empty() {
            true => Ok(()),
            false => self.put_on_canvas(places),
        }
    }

    fn push(&mut self, list: &Place, value: &Json) -> Result<(), EditError> {
        let count = self.json(list)?;
        let count = count.and_then(|all| all.as_array().map(Vec::len));
        self.insert(list, count.unwrap_or(0), value)
    }

    /// Two components of one type on an object are a mistake.
    fn no_twins(&self, object: Id) -> Result<(), EditError> {
        let place = self.model.place(object)?;
        let Some(ProjectFile::Scene(scene)) = self.model.read.get(&place.file) else {
            return Err(EditError::NotFound(format!("the object {object}")));
        };
        let own = scene.objects.iter().find(|own| own.id == object);
        let own = own.ok_or_else(|| EditError::NotFound(format!("the object {object}")))?;
        let mut types = BTreeSet::new();
        let mut components = own.components.iter();
        match components.find(|own| !types.insert(own.type_name.as_str())) {
            Some(twin) => invalid(format!(
                "it has a component {} already",
                twin.type_name.as_str()
            )),
            None => Ok(()),
        }
    }

    fn paste_scenes(&mut self, scenes: Vec<Json>, into: Option<Id>) -> Result<Vec<Id>, EditError> {
        // Into the chapter of a scene when one is shown.
        let chapter = match into {
            Some(into) => match self.model.scene(into) {
                Ok((_, scene)) => Some(scene.chapter),
                Err(_) => Some(into),
            },
            None => self.first_chapter(),
        };
        let Some(chapter) = chapter else {
            return invalid("a scene needs a chapter");
        };
        let new: BTreeSet<Id> = scenes.iter().filter_map(id_in).collect();
        let mut made = Vec::new();
        for mut scene in scenes {
            let titles = self.model.read.values().filter_map(|file| match file {
                ProjectFile::Scene(scene) => Some(&*scene.title),
                _ => None,
            });
            let title = scene["title"].as_str().unwrap_or_default();
            let title = free_name(title, &titles.collect());
            let id = id_in(&scene).ok_or_else(|| EditError::Invalid("a scene has no id".into()))?;
            // Another project does not have the scenes it leads to.
            if let Some(Json::Array(next)) = scene.pointer_mut("/flow/next") {
                next.retain(|edge| {
                    let to = edge["to"].as_str().and_then(|to| to.parse().ok());
                    to.is_some_and(|to: Id| new.contains(&to) || self.model.has(to))
                });
            }
            self.write_scene(id, &title, chapter, &scene)?;
            made.push(id);
        }
        Ok(made)
    }

    fn paste_objects(
        &mut self,
        objects: Vec<Json>,
        into: Option<Id>,
    ) -> Result<Vec<Id>, EditError> {
        let Some(into) = into else {
            return invalid("objects need a scene");
        };
        let place = self.model.place(into)?;
        let Some(ProjectFile::Scene(scene)) = self.model.read.get(&place.file) else {
            return Err(EditError::NotFound(format!("the scene {into}")));
        };
        let under = (scene.id != into).then_some(into);
        if under.is_some_and(|under| scene.objects.iter().all(|own| own.id != under)) {
            return Err(EditError::NotFound(format!("the object {into}")));
        }
        let list = below(&whole(place.file.clone()), &[key("objects")]);
        let there: BTreeSet<String> = scene.objects.iter().map(|own| own.id.to_string()).collect();
        let names: Vec<String> = scene.objects.iter().map(|own| own.name.clone()).collect();
        let mut names: BTreeSet<String> = names.into_iter().collect();
        let new: BTreeSet<Id> = objects.iter().filter_map(id_in).collect();
        let taken: Vec<[f64; 2]> = scene.objects.iter().filter_map(place_of).collect();
        let beside = beside(&objects, &taken);
        let mut made = Vec::new();
        for mut object in objects {
            move_by(&mut object, beside);
            let parent = object["parent"].as_str().and_then(|id| id.parse().ok());
            if !parent.is_some_and(|parent| new.contains(&parent)) {
                // Not one of its own parts, so it is one of those that were asked for.
                made.extend(id_in(&object));
                let stays = object["parent"]
                    .as_str()
                    .is_some_and(|id| there.contains(id));
                let parent = under.map(|id| id.to_string());
                if parent.is_some() || !stays {
                    object["parent"] = parent.into();
                }
                let taken = names.iter().map(String::as_str).collect();
                let name = free_name(object["name"].as_str().unwrap_or_default(), &taken);
                names.insert(name.clone());
                object["name"] = name.into();
            }
            self.push(&list, &object)?;
        }
        Ok(made)
    }

    fn paste_file(&mut self, mut what: Json) -> Result<Id, EditError> {
        let kind = match what["folder"].as_str() {
            Some("characters") => Whole::Character,
            Some("styles") => Whole::Style,
            Some("ui") => Whole::Screen,
            _ => return invalid("a file of this kind cannot be pasted"),
        };
        let mut file = what["file"].take();
        let name = file["name"].as_str().unwrap_or_default();
        let names = self
            .model
            .read
            .values()
            .filter_map(|file| match (kind, file) {
                (Whole::Character, ProjectFile::Character(own)) => Some(&*own.name),
                (Whole::Style, ProjectFile::Style(own)) => Some(&*own.name),
                (Whole::Screen, ProjectFile::Screen(own)) => Some(&*own.name),
                _ => None,
            });
        let name = free_name(name, &names.collect());
        let id = id_in(&file).ok_or_else(|| EditError::Invalid("a file has no id".into()))?;
        file["name"] = name.clone().into();
        let (folder, ending, _) = kind.place();
        let path = self.free(folder, &slug(&name), ending);
        self.write(&path, Some(self.canonical(&path, &file)?))?;
        Ok(id)
    }

    fn relocate(&mut self, id: Id, into: Option<Id>, at: Option<usize>) -> Result<(), EditError> {
        let place = self.model.place(id)?.clone();
        match self.model.read.get(&place.file) {
            Some(ProjectFile::Chapter(_)) if into.is_none() => {
                self.order_chapter(id, at.unwrap_or(usize::MAX))
            }
            Some(ProjectFile::Scene(_)) if place.way.is_empty() => match into {
                Some(chapter) => self.move_scene(&place, chapter),
                None => Ok(()),
            },
            Some(ProjectFile::Scene(scene)) if scene.objects.iter().any(|own| own.id == id) => {
                self.move_object(id, into, at)
            }
            Some(ProjectFile::Scene(_)) if place.way.len() == 4 => {
                self.move_component(id, into, at)
            }
            _ => invalid(format!("{id} cannot be moved there")),
        }
    }

    fn order_chapter(&mut self, id: Id, at: usize) -> Result<(), EditError> {
        let chapters = self
            .model
            .read
            .iter()
            .filter_map(|(path, file)| match file {
                ProjectFile::Chapter(own) => Some((own.order, path.clone(), own.id)),
                _ => None,
            });
        let mut chapters: Vec<(i64, String, Id)> = chapters.collect();
        chapters.sort();
        let Some(from) = chapters.iter().position(|(_, _, own)| *own == id) else {
            return Ok(());
        };
        let moved = chapters.remove(from);
        chapters.insert(at.min(chapters.len()), moved);
        for (order, (old, path, _)) in (0_i64..).zip(chapters) {
            if old != order {
                self.set(&below(&whole(path), &[key("order")]), &order.into())?;
            }
        }
        Ok(())
    }

    fn move_scene(&mut self, place: &Place, chapter: Id) -> Result<(), EditError> {
        let Some((home, ProjectFile::Chapter(_))) = self.model.whole(chapter) else {
            return Err(EditError::NotFound(format!("the chapter {chapter}")));
        };
        let folder = home.trim_end_matches("chapter.json").to_owned();
        if place.file.starts_with(&folder) {
            return Ok(());
        }
        let home = home.to_owned();
        let scene = match self.model.read.get(&place.file) {
            Some(ProjectFile::Scene(scene)) => (scene.id, scene.chapter),
            _ => return Err(EditError::NotFound(place.file.clone())),
        };
        self.new_start(scene.1, scene.0)?;
        if let Some(ProjectFile::Chapter(own)) = self.model.read.get(&home)
            && own.start_scene.is_none()
        {
            let start = below(&whole(home), &[key("start_scene")]);
            self.set(&start, &scene.0.to_string().into())?;
        }
        let moved = [key("chapter")];
        self.set(&below(place, &moved), &chapter.to_string().into())?;
        let name = place.file.rsplit('/').next().unwrap_or_default();
        let name = name.trim_end_matches(".scene.json").to_owned();
        let file = self.free(&folder, &name, ".scene.json");
        let bytes = self.model.texts.get(&place.file).cloned();
        self.write(&place.file, None)?;
        self.write(&file, bytes)
    }

    /// A chapter that begins with a scene that leaves it begins with another one of its own.
    fn new_start(&mut self, chapter: Id, leaves: Id) -> Result<(), EditError> {
        let Some((home, ProjectFile::Chapter(own))) = self.model.whole(chapter) else {
            return Ok(());
        };
        if own.start_scene != Some(leaves) {
            return Ok(());
        }
        let start = below(&whole(home.to_owned()), &[key("start_scene")]);
        let mut others = self.model.read.values();
        let other = others.find_map(|file| match file {
            ProjectFile::Scene(own) if own.chapter == chapter && own.id != leaves => Some(own.id),
            _ => None,
        });
        self.set(&start, &json!(other.map(|id| id.to_string())))
    }

    fn move_object(
        &mut self,
        id: Id,
        into: Option<Id>,
        at: Option<usize>,
    ) -> Result<(), EditError> {
        let place = self.model.place(id)?.clone();
        let target = match into {
            Some(into) => self.model.place(into)?.clone(),
            None => place.clone(),
        };
        let Some(ProjectFile::Scene(scene)) = self.model.read.get(&target.file) else {
            return invalid("an object can only be in a scene");
        };
        let into_scene = scene.id;
        if let Some(into) = into.filter(|into| *into != into_scene)
            && scene.objects.iter().all(|own| own.id != into)
        {
            return Err(EditError::NotFound(format!("the object {into}")));
        }
        let parts = self.with_parts(&[id])?;
        if into.is_some_and(|into| parts.contains(&into)) {
            return invalid("an object cannot hang on itself");
        }
        if target.file != place.file {
            let into = (&*target.file, into.filter(|into| *into != into_scene));
            return self.move_to_scene(id, &parts, into, at);
        }
        if let Some(into) = into {
            let parent = Some(into).filter(|into| *into != into_scene);
            let parent = parent.map(|id| id.to_string());
            self.set(&below(&place, &[key("parent")]), &parent.into())?;
        }
        if let (Some(at), Some(Step::Item(from))) = (at, place.way.last()) {
            let last = scene_len(self, &target.file).saturating_sub(1);
            let list = below(&whole(place.file.clone()), &[key("objects")]);
            self.reorder(&list, *from, at.min(last))?;
        }
        Ok(())
    }

    /// Takes an object with its parts out of one scene and puts it into another as it is.
    fn move_to_scene(
        &mut self,
        root: Id,
        parts: &[Id],
        (to, parent): (&str, Option<Id>),
        at: Option<usize>,
    ) -> Result<(), EditError> {
        let from = self.model.place(root)?.file.clone();
        let own = self
            .model
            .read
            .get(&from)
            .map(|file| self.model.owned(file));
        let own = own.unwrap_or_default();
        let mut gone: BTreeSet<Id> = BTreeSet::new();
        for id in parts {
            let way = &self.model.place(*id)?.way;
            let inside = own.iter().filter(|(_, own)| own.starts_with(way));
            gone.extend(inside.map(|(id, _)| *id));
        }
        let mut objects = Vec::new();
        for id in parts {
            let place = self.model.place(*id)?.clone();
            objects.extend(self.json(&place)?);
            self.unset(&place)?;
        }
        // What stayed there cannot point to them any more.
        self.cut(&from, |link| gone.contains(&link.to))?;
        // The parents of the others came along.
        let mut moved = objects.iter_mut();
        if let Some(first) = moved.find(|object| id_in(object) == Some(root)) {
            first["parent"] = parent.map(|id| id.to_string()).into();
        }
        let list = below(&whole(to.to_owned()), &[key("objects")]);
        let count = scene_len(self, to);
        let first = at.unwrap_or(count).min(count);
        let last = first + objects.len();
        for (at, object) in (first..).zip(objects) {
            self.insert(&list, at, &object)?;
        }
        // And they cannot point to what stayed.
        let stayed: BTreeSet<Id> = own.into_iter().map(|(id, _)| id).collect();
        self.cut(to, |link| {
            let moved = matches!(&*link.way, [_, Step::Item(at), ..] if (first..last).contains(at));
            moved && stayed.contains(&link.to) && !gone.contains(&link.to)
        })
    }

    /// Makes these links of a file lead nowhere.
    fn cut(&mut self, file: &str, these: impl Fn(&Link) -> bool) -> Result<(), EditError> {
        let links = self.model.read.get(file).map(|read| self.model.links(read));
        let links = links.unwrap_or_default().into_iter().rev();
        for mut link in links.filter(|link| these(link)) {
            if link.loss == Loss::Gone {
                link.way.truncate(link.way.len() - link.inside);
            }
            let place = Place {
                file: file.to_owned(),
                way: link.way,
            };
            match link.loss {
                Loss::Empty => self.set(&place, &Json::Null)?,
                Loss::Gone => self.unset(&place)?,
            }
        }
        Ok(())
    }

    fn move_component(
        &mut self,
        id: Id,
        into: Option<Id>,
        at: Option<usize>,
    ) -> Result<(), EditError> {
        let place = self.model.place(id)?.clone();
        let list = |place: &Place| below(place, &[key("components")]);
        let owner = Place {
            file: place.file.clone(),
            way: place.way[..2].to_vec(),
        };
        let target = match into {
            Some(into) => self.object(into)?,
            None => owner.clone(),
        };
        if target.file == owner.file && target.way == owner.way {
            let count = self.json(&list(&owner))?;
            let last = count
                .and_then(|all| all.as_array().map(Vec::len))
                .unwrap_or(1)
                - 1;
            if let (Some(at), Some(Step::Item(from))) = (at, place.way.last()) {
                self.reorder(&list(&owner), *from, at.min(last))?;
            }
            return Ok(());
        }
        let Some(value) = self.json(&place)? else {
            return Ok(());
        };
        self.unset(&place)?;
        let there = self.json(&list(&target))?;
        let count = there.and_then(|all| all.as_array().map(Vec::len));
        let count = count.unwrap_or(0);
        self.insert(&list(&target), at.unwrap_or(count).min(count), &value)?;
        into.map_or(Ok(()), |into| self.no_twins(into))
    }
}

fn scene_len(work: &Work<'_>, file: &str) -> usize {
    match work.model.read.get(file) {
        Some(ProjectFile::Scene(scene)) => scene.objects.len(),
        _ => 0,
    }
}

fn id_in(value: &Json) -> Option<Id> {
    value["id"].as_str()?.parse().ok()
}

/// Everything that is called an id.
fn find_ids(value: &Json, ids: &mut BTreeSet<String>) {
    match value {
        Json::Array(items) => items.iter().for_each(|item| find_ids(item, ids)),
        Json::Object(map) => {
            for (name, value) in map {
                let id = value.as_str().filter(|text| text.parse::<Id>().is_ok());
                if let (true, Some(id)) = (name == "id" || name.ends_with("content_id"), id) {
                    ids.insert(id.to_owned());
                }
                find_ids(value, ids);
            }
        }
        _ => {}
    }
}
