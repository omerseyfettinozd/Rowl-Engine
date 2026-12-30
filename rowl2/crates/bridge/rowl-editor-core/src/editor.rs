use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rowl_audio::{Order, Silence, Speaker};
use rowl_game::{Files, is_story};
use rowl_history::{Act, Found, History, HistoryError, Turned, Writes};
use rowl_platform::{DirStorage, FileErrorKind, MemoryStorage, RelPath, Storage};
use rowl_schema::{Document, Kind, ProjectFile, Screen, Value, kind_of_path};
use rowl_stage::{Area, Play, Setup, Shot, Studio, component_types, preview, proofread_play};
use rowl_story::Story;
use rowl_util::Id;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::ask::{Ask, as_json, label};
use crate::command::{Command, Done};
use crate::ear::{Ear, Notes};
use crate::error::EditError;
use crate::find::Spot;
use crate::model::{Model, steps};
use crate::work::{Target, Work};

/// No project file comes near this.
const MAX_FILE: u64 = 64 << 20;

/// What somebody wants to see of a scene.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    /// The scene.
    pub scene: Id,
    /// The id of a line, or that of the component with the options. Without one it is the
    /// beginning.
    #[serde(default)]
    pub line: Option<Id>,
    /// Values that are other ones only in this picture, such as while something is dragged.
    #[serde(default)]
    pub set: Vec<Trial>,
    /// So many seconds after the scene began, with everything that moves. Without it everything is
    /// at rest.
    #[serde(default)]
    pub at: Option<f32>,
    /// For that: the scene whose place it takes. Without it that was an empty picture.
    #[serde(default)]
    pub before: Option<Id>,
    /// In this language, such as `de`; without it as the author wrote it.
    #[serde(default)]
    pub language: Option<String>,
}

/// What somebody wants to see of a style.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleLook {
    pub style: Id,
    /// The scene behind it.
    #[serde(default)]
    pub scene: Option<Id>,
    /// See [`View::set`].
    #[serde(default)]
    pub set: Vec<Trial>,
    #[serde(default)]
    pub speaker: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub options: Vec<String>,
    /// The first option looks as if a player was at it.
    #[serde(default)]
    pub touches: bool,
}

/// What somebody wants to see of a screen of the player.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenLook {
    /// The id of a screen of the project, or the name of one that comes with the engine.
    pub screen: String,
    /// The scene behind it. Without one the story has not begun.
    #[serde(default)]
    pub scene: Option<Id>,
    /// See [`View::line`].
    #[serde(default)]
    pub line: Option<Id>,
    /// See [`View::language`].
    #[serde(default)]
    pub language: Option<String>,
    /// See [`View::set`].
    #[serde(default)]
    pub set: Vec<Trial>,
    /// Values for what the game has nothing for yet, such as saves.
    #[serde(default)]
    pub usual: BTreeMap<String, Value>,
    /// Values that are these in any case.
    #[serde(default)]
    pub values: BTreeMap<String, Value>,
    /// The part that a player has chosen, and in lists the number of each entry it is in.
    #[serde(default)]
    pub chosen: Option<(Id, Vec<usize>)>,
}

/// A picture of a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenShot {
    /// The picture, with the scene behind.
    pub shot: Shot,
    /// Where the parts are in the pixels of the game, the last one on top.
    pub parts: Vec<Area>,
    /// The values that the screen can use, as they are in this picture.
    pub values: BTreeMap<String, Value>,
}

/// A value that is only tried.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trial {
    /// What it belongs to.
    pub id: Id,
    /// Such as `/data/position`.
    pub path: String,
    /// The value.
    pub value: Json,
}

fn no_picture(error: &dyn fmt::Display) -> EditError {
    EditError::Picture(error.to_string())
}

/// Lets the game speak a language, also one that players cannot choose yet.
fn speak(
    language: Option<&str>,
    texts: &mut BTreeMap<String, Vec<u8>>,
    setup: &mut Setup,
) -> Result<(), EditError> {
    let Some(language) = language else {
        return Ok(());
    };
    setup.languages = vec![language.to_owned()];
    if let Some(own) = texts.get_mut("project.rowl.json") {
        let mut project: Json = as_json(serde_json::from_slice(own))?;
        if let Some(Json::Array(listed)) = project.get_mut("languages")
            && !listed.is_empty()
            && listed.iter().all(|one| one != language)
        {
            listed.push(language.into());
            *own = project.to_string().into_bytes();
        }
    }
    Ok(())
}

/// What is written in a screen that comes with the engine.
pub(crate) fn ready_screen(name: &str) -> Result<Json, EditError> {
    let mut ready = rowl_stage::ready_screens();
    let (_, text) = ready
        .find(|(ready, _)| *ready == name)
        .ok_or_else(|| EditError::NotFound(format!("the screen {name:?}")))?;
    as_json(serde_json::from_str(text))
}

impl View {
    /// The beginning of a scene.
    pub fn of(scene: Id) -> Self {
        Self {
            scene,
            line: None,
            set: Vec::new(),
            at: None,
            before: None,
            language: None,
        }
    }
}

/// An open project. Every change is on the disk when the call returns.
pub struct Editor {
    storage: Arc<DirStorage>,
    files: Files,
    pub(crate) model: Model,
    pub(crate) history: History,
    found: Found,
    /// Opened with the first picture.
    studio: Option<Studio>,
}

impl fmt::Debug for Editor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Editor")
            .field("files", &self.model.texts.len())
            .field("history", &self.history)
            .finish_non_exhaustive()
    }
}

/// Nobody looks at a scene for longer than so many seconds.
const LATEST: f32 = 86_400.0;

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| u64::try_from(now.as_millis()).unwrap_or(u64::MAX))
}

impl Editor {
    /// Opens the folder of a project.
    pub fn open(folder: &Path) -> Result<Self, EditError> {
        let storage = Arc::new(DirStorage::open(folder).map_err(EditError::File)?);
        let files = Files::open(folder).map_err(EditError::Project)?;
        let mut texts = files.story().map_err(EditError::Project)?;
        files.project().map_err(EditError::Project)?;
        let kept = Arc::clone(&storage) as Arc<dyn Storage>;
        let (mut history, found) = History::open(kept, &texts, Box::new(now))?;
        if !found.finished.is_empty() {
            texts = files.story().map_err(EditError::Project)?;
        }
        // A history that cannot be made smaller is still one.
        let _ = history.thin();
        let types = component_types(&texts, &files).map_err(EditError::Project)?;
        Ok(Self {
            model: Model::new(Arc::clone(&storage), texts, types),
            storage,
            files,
            history,
            found,
            studio: None,
        })
    }

    /// What was found out about the history when the project was opened.
    pub fn found(&self) -> &Found {
        &self.found
    }

    /// Looks at the disk again; tells whether something was changed there. Pictures and other
    /// assets are read anew for the next picture in any case.
    pub fn refresh(&mut self) -> Result<bool, EditError> {
        if let Some(studio) = &mut self.studio {
            studio.forget_images();
        }
        let texts = self.files.story().map_err(EditError::Project)?;
        if texts == self.model.texts {
            return Ok(false);
        }
        let mut changed: Writes = Writes::new();
        for (path, bytes) in &texts {
            if self.model.texts.get(path) != Some(bytes) {
                changed.insert(path.clone(), Some(bytes.clone()));
            }
        }
        let gone = self.model.texts.keys();
        let gone = gone.filter(|path| !texts.contains_key(*path));
        changed.extend(gone.map(|path| (path.clone(), None)));
        self.history.outside(&changed)?;
        self.take(changed);
        Ok(true)
    }

    fn take(&mut self, files: Writes) {
        let types = files.keys().any(|path| path.starts_with("schemas/"));
        for (path, bytes) in files {
            self.model.take(&path, bytes);
        }
        // Without its types a project can still be looked at.
        if types && let Ok(types) = component_types(&self.model.texts, &self.files) {
            self.model.types = types;
        }
    }

    /// Does what an author wants. The answer has what is new in `made`, and in `about` what to
    /// show; that is an id with a path if it was only a value.
    pub fn run(&mut self, command: Command) -> Result<Json, EditError> {
        match command {
            Command::Undo => return self.turned(true),
            Command::Redo => return self.turned(false),
            Command::Point { name } => {
                let moment = self.history.point(&label("point", &name))?;
                return Ok(json!({"made": [], "about": "", "moment": moment}));
            }
            Command::BackTo {
                moment,
                id: Some(id),
                ..
            } => return self.thing_back(moment, id),
            Command::BackTo { moment, file, .. } => {
                return self.back_to("back_to", moment, file.as_deref());
            }
            Command::Trial | Command::KeepTrial | Command::DropTrial => {
                return self.try_out(&command);
            }
            _ => {}
        }
        let first = self.attempt(command.clone());
        if let Err(EditError::Changed(file)) = &first {
            self.look_at(file)?;
        }
        let old = match &first {
            Err(EditError::Changed(_)) => true,
            // What is not there now may be there on the disk.
            Err(EditError::NotFound(_) | EditError::Unclear(_) | EditError::Invalid(_)) => true,
            _ => false,
        };
        let old = old && (self.refresh()? || matches!(first, Err(EditError::Changed(_))));
        let done = match old {
            true => self.attempt(command)?,
            false => first?,
        };
        let made = done.made.iter().map(Id::to_string);
        Ok(
            json!({"made": made.collect::<Vec<String>>(), "about": done.about,
            "assets": done.assets}),
        )
    }

    /// Pictures are not looked at all the time, so the history is told of a changed one only when
    /// it matters.
    fn look_at(&mut self, file: &str) -> Result<(), EditError> {
        if is_story(file) {
            return Ok(());
        }
        let path = RelPath::new(file).map_err(|_| EditError::NotFound(file.to_owned()))?;
        let bytes = match self.storage.read(&path, u64::MAX) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == FileErrorKind::NotFound => None,
            Err(error) => return Err(EditError::File(error)),
        };
        let changed = Writes::from([(file.to_owned(), bytes)]);
        Ok(self.history.outside(&changed)?)
    }

    fn attempt(&mut self, command: Command) -> Result<Done, EditError> {
        let (name, join) = (command.label().to_owned(), command.joins());
        self.change(&name, join, |work| work.run(command))
    }

    /// Does something as one step, or nothing of it.
    pub(crate) fn change(
        &mut self,
        name: &str,
        join: bool,
        make: impl FnOnce(&mut Work<'_>) -> Result<Done, EditError>,
    ) -> Result<Done, EditError> {
        let mut work = Work::new(&mut self.model);
        let done = make(&mut work);
        let done = match done.and_then(|done| work.no_doubles().map(|()| done)) {
            Ok(done) => done,
            Err(error) => {
                work.drop_all();
                return Err(error);
            }
        };
        let changed = work.changed();
        let label = label(name, &done.name);
        let act = Act {
            label: &label,
            about: &done.about,
            join,
        };
        if let Err(error) = self.history.run(act, &changed) {
            work.drop_all();
            return Err(error.into());
        }
        self.new_images(changed.keys());
        Ok(done)
    }

    /// Pictures are kept for the next scene until one of them changes.
    fn new_images<'a>(&mut self, mut changed: impl Iterator<Item = &'a String>) {
        if let Some(studio) = &mut self.studio
            && changed.any(|file| !is_story(file))
        {
            studio.forget_images();
        }
    }

    /// Changes one value; see [`Command::Set`] and [`Command::Unset`].
    pub fn set(
        &mut self,
        id: Id,
        path: &str,
        value: Option<&Json>,
        join: bool,
    ) -> Result<(), EditError> {
        let (target, path) = (id.to_string(), path.to_owned());
        let command = match value.cloned() {
            Some(value) => Command::Set {
                target,
                path,
                value,
                join,
            },
            None => Command::Unset { target, path },
        };
        self.run(command).map(|_| ())
    }

    fn turned(&mut self, back: bool) -> Result<Json, EditError> {
        let turned = match back {
            true => self.history.undo(),
            false => self.history.redo(),
        };
        let turned = match turned {
            // The next step back is that change then.
            Err(HistoryError::Changed(path)) => {
                self.look_at(&path)?;
                self.refresh()?;
                return Err(EditError::Changed(path));
            }
            turned => turned?,
        };
        let Some(Turned {
            label,
            about,
            files,
        }) = turned
        else {
            return Err(EditError::Nothing);
        };
        self.read_again(files)?;
        let (command, name) = label.split_once('\t').unwrap_or((&label, ""));
        Ok(json!({"made": [], "about": about, "command": command, "name": name}))
    }

    /// Takes over what the history wrote.
    fn read_again(&mut self, files: Vec<String>) -> Result<(), EditError> {
        self.new_images(files.iter());
        let mut now = Writes::new();
        let mut failed = None;
        for file in files.into_iter().filter(|file| is_story(file)) {
            let path = RelPath::new(&file).map_err(|_| EditError::NotFound(file.clone()))?;
            let bytes = match self.storage.read(&path, MAX_FILE) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == FileErrorKind::NotFound => None,
                Err(error) => {
                    failed = Some(EditError::File(error));
                    continue;
                }
            };
            now.insert(file, bytes);
        }
        self.take(now);
        failed.map_or(Ok(()), Err)
    }

    /// When the trial began that is not over.
    fn trial(&self) -> Option<u64> {
        use rowl_history::Kind::{Change, Point};
        let mut moments = self.history.moments();
        let last = moments.find_map(|moment| match (moment.kind, moment.label.trim_end()) {
            (Point, "trial") => Some(Some(moment.number)),
            (Point, "keep_trial") | (Point | Change, "drop_trial") => Some(None),
            _ => None,
        });
        last.flatten()
    }

    fn try_out(&mut self, command: &Command) -> Result<Json, EditError> {
        let since = match (self.trial(), command) {
            (None, Command::Trial) => None,
            (Some(_), Command::Trial) | (None, _) => return Err(EditError::Nothing),
            (since, _) => since,
        };
        if let (Some(since), Command::DropTrial) = (since, command) {
            self.back_to("drop_trial", since, None)?;
        }
        let moment = self.history.point(&label(command.label(), ""))?;
        Ok(json!({"made": [], "about": "", "moment": moment}))
    }

    fn back_to(&mut self, name: &str, moment: u64, file: Option<&str>) -> Result<Json, EditError> {
        self.refresh()?;
        let label = label(name, file.unwrap_or_default());
        let act = Act {
            label: &label,
            ..Act::default()
        };
        let changed = self.history.back_to(moment, file, act)?;
        if changed {
            let last = self.history.moments().next();
            self.read_again(last.map(|last| last.files).unwrap_or_default())?;
        }
        Ok(json!({"made": [], "about": ""}))
    }

    /// Writes what others did as one step; `None` takes a file away.
    pub(crate) fn bring(&mut self, files: &Writes) -> Result<(), EditError> {
        self.refresh()?;
        for file in files.keys() {
            self.look_at(file)?;
        }
        let act = Act {
            label: &label("bring", ""),
            ..Act::default()
        };
        if self.history.run(act, files)? {
            self.read_again(files.keys().cloned().collect())?;
        }
        Ok(())
    }

    /// How many steps can be taken back, and how many done again.
    pub fn steps(&self) -> [usize; 2] {
        self.history.steps()
    }

    /// Answers a question.
    pub fn ask(&mut self, ask: Ask) -> Result<Json, EditError> {
        Ok(match ask {
            Ask::Outline => self.model.outline(),
            Ask::Flow => self.model.flow(),
            Ask::Scene { id } => self.model.objects(id)?,
            Ask::Component { id } => self.model.component(id)?,
            Ask::Problems => {
                let assets = self.model.assets().ok();
                let assets = assets.map(|assets| assets.into_keys().collect());
                self.model.problems(assets.as_ref())
            }
            Ask::TextProblems => Json::Array(self.text_problems()),
            Ask::Search { text, field, count } => self.model.search(&text, field.as_deref(), count),
            Ask::Uses { what, expression } => {
                let spots = match expression {
                    Some(name) => {
                        let id = what.parse();
                        let id = id.map_err(|_| EditError::NotFound(format!("{what:?}")))?;
                        self.model.uses_of_expression(id, &name)?
                    }
                    None => self.model.uses(&what)?,
                };
                spots.iter().map(Spot::json).collect()
            }
            Ask::Assets => self.model.asset_list()?,
            Ask::Types => self.model.types()?,
            Ask::Screens => self.model.screens(),
            Ask::ReadyScreen { name } => ready_screen(&name)?,
            Ask::StyleParts => as_json(serde_json::from_str(rowl_stage::STYLE_PARTS))?,
            Ask::ScreenParts => as_json(serde_json::from_str(rowl_stage::SCREEN_PARTS))?,
            Ask::Languages => self.model.languages()?,
            Ask::Translations { language } => Json::Array(self.model.translations(&language)?),
            Ask::Scripts => self.model.scripts(),
            Ask::Script { about } => json!({"text": self.model.script_text(&about)?}),
            Ask::CheckScript { text } => self.model.check_script(&text),
            Ask::Blocks { text, condition } => self.model.blocks(&text, condition)?,
            Ask::FromBlocks { blocks, before } => self.model.text_of_blocks(blocks, &before)?,
            Ask::FromCondition { value } => self.model.text_of_condition(value)?,
            Ask::ScriptNames => json!(rowl_script::names().map_err(EditError::Invalid)?),
            Ask::File { target } => self.model.written(&target)?,
            Ask::Copy { ids } => self.model.copy(&ids)?,
            Ask::Steps => {
                let [undo, redo] = self.steps();
                json!({"undo": undo, "redo": redo, "trial": self.trial()})
            }
            Ask::History {
                before,
                count,
                scene,
                named,
            } => self.happened(before, count, scene, named)?,
            Ask::Compare { moment } => self.compare(moment)?,
            Ask::Moment { moment, file } => {
                let is_asked = |path: &str| file.as_deref().is_none_or(|file| file == path);
                let mut then = self.history.texts_at(moment)?;
                then.retain(|path, _| is_asked(path));
                let now = &self.model.texts;
                let text = |bytes: &Vec<u8>| String::from_utf8_lossy(bytes).into_owned();
                let mut files = serde_json::Map::new();
                for (path, bytes) in &then {
                    if now.get(path) != Some(bytes) {
                        files.insert(path.clone(), text(bytes).into());
                    }
                }
                let new = now.keys().filter(|path| !then.contains_key(*path));
                for path in new.filter(|path| is_asked(path)) {
                    files.insert(path.clone(), Json::Null);
                }
                Json::Object(files)
            }
        })
    }

    /// Tries values for as long as somebody looks.
    fn with_trials<T>(
        &mut self,
        trials: &[Trial],
        look: impl FnOnce(&Model, &Files) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        let mut work = Work::new(&mut self.model);
        let tried = trials.iter().try_for_each(|trial| {
            let mut place = work.find(&Target::Id(trial.id))?;
            place.way.extend(steps(&trial.path)?);
            work.set(&place, &trial.value)
        });
        let seen = tried.and_then(|()| look(work.model, &self.files));
        // It was only to be seen.
        work.drop_all();
        seen
    }

    fn studio(&mut self) -> Result<&mut Studio, EditError> {
        if self.studio.as_ref().is_some_and(Studio::lost) {
            self.studio = None;
        }
        Ok(match &mut self.studio {
            Some(studio) => studio,
            none => none.insert(Studio::open().map_err(|error| no_picture(&error))?),
        })
    }

    /// What the player would show, with all letters of the line. Only what the scene needs is read,
    /// so it takes as long in a large project as in a small one.
    pub fn picture(&mut self, view: &View, size: [u32; 2]) -> Result<Shot, EditError> {
        let (play, before) = self.with_trials(&view.set, |model, files| {
            let play = Self::play(model, files, view, Box::new(Silence))?;
            let before = view.before.filter(|_| view.at.is_some()).map(|scene| {
                let language = view.language.clone();
                let view = View {
                    language,
                    ..View::of(scene)
                };
                Self::play(model, files, &view, Box::new(Silence))
            });
            Ok((play, before.transpose()?))
        })?;
        let studio = self.studio()?;
        let shot = match view.at {
            Some(at) => {
                let at = if at.is_nan() {
                    0.0
                } else {
                    at.clamp(0.0, LATEST)
                };
                let time = Duration::from_secs_f32(at);
                studio.at(&play, before.as_ref(), time, size)
            }
            None => studio.shot(&play, size),
        };
        shot.map_err(|error| no_picture(&error))
    }

    /// What is said and asked in a style, over a scene without its own lines.
    pub fn style(&mut self, look: &StyleLook, size: [u32; 2]) -> Result<Shot, EditError> {
        let play = self.with_trials(&look.set, |model, files| {
            let place = model.place(look.style)?;
            if !matches!(model.read.get(&place.file), Some(ProjectFile::Style(_))) {
                return Err(EditError::NotFound(format!("the style {}", look.style)));
            }
            Self::play_of_style(model, files, look)
        })?;
        let studio = self.studio()?;
        studio.mark(look.touches.then_some(0));
        let shot = studio.shot(&play, size);
        studio.mark(None);
        shot.map_err(|error| no_picture(&error))
    }

    /// A story of one scene in which somebody says something in a style and asks something.
    fn play_of_style(model: &Model, files: &Files, look: &StyleLook) -> Result<Play, EditError> {
        let [chapter, id, object, says, asks, line] = [(); 6].map(|()| Id::new_v7().to_string());
        let style = look.style.to_string();
        let texts = model.texts.iter().filter(|(path, _)| {
            !matches!(
                kind_of_path(path),
                Some(Kind::Scene | Kind::Chapter | Kind::EditorLayout | Kind::Locale)
            )
        });
        let texts = texts.map(|(path, bytes)| (path.clone(), bytes.clone()));
        let mut texts: BTreeMap<String, Vec<u8>> = texts.collect();
        let mut objects = Vec::new();
        if let Some(scene) = look.scene {
            let read = model.texts.get(&model.place(scene)?.file);
            let read = read.map(Vec::as_slice).unwrap_or_default();
            let scene: Json = as_json(serde_json::from_slice(read))?;
            objects.extend(scene["objects"].as_array().into_iter().flatten().cloned());
        }
        for object in &mut objects {
            if let Some(Json::Array(parts)) = object.get_mut("components") {
                // Nothing of its own story happens here.
                parts.retain(|part| {
                    let kind = part["type"].as_str().unwrap_or_default();
                    let story = ["dialogue", "choice", "script", "set_variables"];
                    let kind = kind.strip_prefix("rowl.");
                    kind.is_some_and(|kind| !story.contains(&kind))
                });
            }
        }
        let options = look.options.iter();
        let options =
            options.map(|text| json!({"content_id": Id::new_v7().to_string(), "text": text}));
        let options: Vec<Json> = options.collect();
        let mut parts = vec![json!({"id": says, "type": "rowl.dialogue", "data": {
            "box_style": style, "speaker": look.speaker,
            "lines": [{"content_id": line, "text": look.text}]}})];
        if !options.is_empty() {
            parts.push(json!({"id": asks, "type": "rowl.choice", "data": {
                "box_style": style, "options": options}}));
        }
        objects.push(json!({"id": object, "name": "", "components": parts}));
        let scene = json!({"format": "rowl.scene/1", "id": id, "title": "", "chapter": chapter,
            "objects": objects, "flow": {"next": []}});
        let chapter = json!({"format": "rowl.chapter/1", "id": chapter, "title": "", "order": 0});
        for (file, own) in [
            ("chapters/style/style.scene.json", scene),
            ("chapters/style/chapter.json", chapter),
        ] {
            texts.insert(file.to_owned(), own.to_string().into_bytes());
        }
        if let Some(own) = texts.get_mut("project.rowl.json") {
            // Its own beginning is not there.
            let mut project: Json = as_json(serde_json::from_slice(own))?;
            project["start_scene"] = id.as_str().into();
            *own = project.to_string().into_bytes();
        }
        let id = id.parse().ok();
        let play = Play::with_story(&texts, Self::setup(files, id, Box::new(Silence)));
        let mut play = play.map_err(|error| EditError::Picture(error.to_string()))?;
        if let (Some(scene), Ok(asks), false) = (id, asks.parse(), options.is_empty()) {
            Self::go_to(&mut play, scene, asks);
        }
        Ok(play)
    }

    /// A screen as players see it, over a scene.
    pub fn screen(&mut self, look: &ScreenLook, size: [u32; 2]) -> Result<ScreenShot, EditError> {
        let (screen, talks, play) = self.with_trials(&look.set, |model, files| {
            let missing = || EditError::NotFound(format!("the screen {:?}", look.screen));
            let (screen, talks) = match look.screen.parse::<Id>() {
                Ok(id) => match model.read.get(&model.place(id)?.file) {
                    Some(ProjectFile::Screen(screen)) => (screen.clone(), model.talks(screen)),
                    _ => return Err(missing()),
                },
                Err(_) => {
                    let ready = ready_screen(&look.screen)?;
                    let ready = Screen::from_json(ready.to_string().as_bytes());
                    (
                        ready.map_err(|_| missing())?,
                        matches!(look.screen.as_str(), "talk" | "phone"),
                    )
                }
            };
            let play = match look.scene {
                Some(scene) => {
                    let line = look.line;
                    let view = View {
                        line,
                        language: look.language.clone(),
                        ..View::of(scene)
                    };
                    Self::play(model, files, &view, Box::new(Silence))?
                }
                None => {
                    let texts = model.texts.iter();
                    let texts = texts.filter(|(path, _)| {
                        !matches!(kind_of_path(path), Some(Kind::Scene | Kind::EditorLayout))
                    });
                    let texts = texts.map(|(path, bytes)| (path.clone(), bytes.clone()));
                    let mut texts = texts.collect();
                    let mut setup = Self::setup(files, None, Box::new(Silence));
                    speak(look.language.as_deref(), &mut texts, &mut setup)?;
                    Play::with_story_at_rest(&texts, setup).map_err(|error| no_picture(&error))?
                }
            };
            Ok((screen, talks, play))
        })?;
        let (mut view, complaints, values) = preview(&play, &screen, &look.usual, &look.values);
        if let Some((part, rows)) = &look.chosen {
            view.choose_part(*part, rows.clone());
        }
        let studio = self.studio()?;
        let shot = match talks {
            true => studio.shot_of_talk(&play, &mut view, size),
            false => studio.shot_of(&play, &mut view, size),
        };
        let mut shot = shot.map_err(|error| no_picture(&error))?;
        let complaints = complaints.into_iter().map(|complaint| complaint.what);
        shot.problems.extend(complaints);
        let parts = view.areas();
        Ok(ScreenShot {
            shot,
            parts,
            values,
        })
    }

    /// The files of the project.
    pub fn files(&self) -> &Files {
        &self.files
    }

    /// Its texts as they are now, by their paths.
    pub fn texts(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.model.texts
    }

    /// Hears the files of the project, apart from everything else.
    pub fn ear(&self) -> Ear {
        Ear::new(self.files.clone())
    }

    /// What is heard when a scene begins, with the volumes that the author has set.
    pub fn sounds(&self, scene: Id) -> Result<Vec<Order>, EditError> {
        let notes = Notes::default();
        let speaker = Box::new(notes.clone());
        Self::play(&self.model, &self.files, &View::of(scene), speaker)?;
        Ok(notes.take())
    }

    /// Texts that a player would not see as they were meant, in any language. While the story
    /// cannot be opened at all the other problems tell why.
    fn text_problems(&self) -> Vec<Json> {
        let texts = self.model.texts.iter();
        let texts = texts.filter(|(path, _)| kind_of_path(path) != Some(Kind::EditorLayout));
        let texts = texts.map(|(path, bytes)| (path.clone(), bytes.clone()));
        let play = Play::with_story(
            &texts.collect(),
            Self::setup(&self.files, None, Box::new(Silence)),
        );
        let Ok(play) = play else {
            return Vec::new();
        };
        let wrong = proofread_play(&play);
        self.model.text_problems(&wrong)
    }

    /// A game that is where somebody wants to see it.
    fn setup(files: &Files, scene: Option<Id>, speaker: Box<dyn Speaker>) -> Setup {
        Setup {
            languages: Vec::new(),
            files: files.clone(),
            saves: Arc::new(MemoryStorage::default()),
            store: None,
            mods: None,
            device: Id::new_v7(),
            scene,
            speaker: Box::new(|_| speaker),
        }
    }

    fn play(
        model: &Model,
        files: &Files,
        view: &View,
        speaker: Box<dyn Speaker>,
    ) -> Result<Play, EditError> {
        let scene = view.scene;
        let place = model.place(scene)?;
        let Some(ProjectFile::Scene(shown)) = model.read.get(&place.file) else {
            return Err(EditError::NotFound(format!("the scene {scene}")));
        };
        let chapter = model.place(shown.chapter).ok();
        let needed = |path: &str| match kind_of_path(path) {
            Some(Kind::Scene) => path == place.file,
            Some(Kind::Chapter) => chapter.is_some_and(|chapter| chapter.file == path),
            Some(Kind::Locale) => view.language.is_some(),
            Some(Kind::EditorLayout) => false,
            _ => true,
        };
        let texts = model.texts.iter().filter(|(path, _)| needed(path));
        let texts = texts.map(|(path, bytes)| (path.clone(), bytes.clone()));
        let mut texts: BTreeMap<_, _> = texts.collect();
        if !shown.flow.next.is_empty() {
            // The picture never leaves the scene.
            let mut alone = shown.clone();
            alone.flow.next.clear();
            texts.insert(place.file.clone(), alone.to_json());
        }
        // An option whose scene is nowhere cannot be chosen, so these scenes are there by name.
        for to in model.reached(&place.file) {
            let other =
                json!({"format": "rowl.scene/1", "id": to, "title": "", "chapter": shown.chapter});
            let path = format!("chapters/{to}/{to}.scene.json");
            texts.insert(path, other.to_string().into_bytes());
        }
        let mut setup = Self::setup(files, Some(scene), speaker);
        speak(view.language.as_deref(), &mut texts, &mut setup)?;
        let play = Play::with_story(&texts, setup);
        let mut play = play.map_err(|error| EditError::Picture(error.to_string()))?;
        if let Some(line) = view.line {
            Self::go_to(&mut play, scene, line);
        }
        Ok(play)
    }

    /// Goes on to a line of a scene, or to the component with the options.
    fn go_to(play: &mut Play, scene: Id, line: Id) {
        let there = |play: &Play| {
            let story = play.story()?;
            let now = story.scene().filter(|now| now.id == scene)?;
            let asks = now
                .choice
                .as_ref()
                .is_some_and(|choice| choice.component == line);
            Some(match story.menu().is_some() {
                true => asks,
                false => !asks && story.line().is_some_and(|now| now.id == Some(line)),
            })
        };
        let lines = |play: &Play| Some(play.story()?.scene()?.lines.len());
        // Lines may be left out here; then it stays at the last one that can be seen.
        for _ in 0..=lines(play).unwrap_or(0) {
            if there(play).unwrap_or(true) || play.story().is_some_and(Story::is_over) {
                break;
            }
            play.advance();
            play.step(0.0);
        }
    }
}
