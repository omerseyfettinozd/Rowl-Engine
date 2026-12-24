use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use rowl_audio::Silence;
use rowl_game::{Files, GameError};
use rowl_platform::{DirStorage, FileError, FileErrorKind, MemoryStorage, RelPath, Storage};
use rowl_schema::{Kind, ProjectFile, ProjectSet, SchemaRegistry, kind_of_path};
use rowl_stage::{Play, Setup, Shot, Studio, component_types};
use rowl_util::Id;
use serde_json::{Value as Json, json};

use crate::json_edit::{Refused, Step, remove, set};

/// No project file comes near this.
const MAX_FILE: u64 = 64 << 20;
/// So many changes can be taken back, as long as they are not larger than this together.
const MAX_CHANGES: usize = 1000;
const MAX_CHANGES_BYTES: usize = 128 << 20;

/// Why something cannot be done. Nothing was changed then.
#[derive(Debug)]
pub enum EditError {
    /// The project cannot be opened.
    Project(GameError),
    /// A file cannot be read or written.
    File(FileError),
    /// Nothing has this id, or the path leads nowhere.
    NotFound(String),
    /// Several things have this id, so it is not clear which one is meant.
    Unclear(Id),
    /// The project would not be right any more.
    Invalid(String),
    /// Another program changed the file since, so a change cannot be taken back.
    Changed(String),
    /// There is nothing to take back or to do again.
    Nothing,
    /// The picture cannot be made.
    Picture(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::Project(error) => write!(f, "{error}"),
            EditError::File(error) => write!(f, "{error}"),
            EditError::NotFound(what) => write!(f, "{what} does not exist"),
            EditError::Unclear(id) => write!(f, "{id} is there more than once"),
            EditError::Invalid(why) => f.write_str(why),
            EditError::Changed(path) => write!(f, "another program changed {path}"),
            EditError::Nothing => f.write_str("there is nothing to undo or redo"),
            EditError::Picture(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for EditError {}

/// Where something with an id is written.
#[derive(Clone, Debug)]
struct Place {
    file: String,
    way: Vec<Step>,
}

/// A change of one file.
#[derive(Debug)]
struct Change {
    file: String,
    before: Vec<u8>,
    after: Vec<u8>,
    /// What was changed, to join what belongs together.
    what: (Id, String),
}

impl Change {
    fn bytes(&self) -> usize {
        self.before.len() + self.after.len()
    }
}

/// How many of the oldest changes have to go, so that at most so many with so many bytes stay. The
/// last one always stays.
fn too_old(sizes: &[usize], most: usize, most_bytes: usize) -> usize {
    let mut bytes = 0;
    let stay = sizes.iter().rev().enumerate().take_while(|(at, size)| {
        bytes += **size;
        *at == 0 || *at < most && bytes <= most_bytes
    });
    sizes.len() - stay.count()
}

/// An open project. Every change is on the disk when the call returns.
pub struct Editor {
    storage: DirStorage,
    files: Files,
    /// The content of the files, as [`Files::story`] gives it.
    texts: BTreeMap<String, Vec<u8>>,
    read: BTreeMap<String, ProjectFile>,
    /// More than one place for an id that is there more than once.
    places: BTreeMap<Id, Vec<Place>>,
    types: Arc<SchemaRegistry>,
    undo: Vec<Change>,
    redo: Vec<Change>,
    /// Opened with the first picture.
    studio: Option<Studio>,
}

impl fmt::Debug for Editor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Editor")
            .field("files", &self.texts.len())
            .field("undo", &self.undo.len())
            .field("redo", &self.redo.len())
            .finish_non_exhaustive()
    }
}

fn parse(path: &str, bytes: &[u8]) -> Option<Result<ProjectFile, String>> {
    let kind = kind_of_path(path)?;
    Some(ProjectFile::from_json(kind, bytes).map_err(|error| error.to_string()))
}

fn steps(path: &str) -> Result<Vec<Step>, EditError> {
    let bad = || EditError::NotFound(format!("the path {path:?}"));
    let mut parts = path.split('/');
    if parts.next() != Some("") {
        return Err(bad());
    }
    let steps = parts.map(|part| {
        // `01` is no number there.
        let number =
            part == "0" || !part.starts_with('0') && part.bytes().all(|byte| byte.is_ascii_digit());
        match part.parse() {
            Ok(item) if number => Step::Item(item),
            // `~1` stands for a slash and `~0` for a tilde (RFC 6901).
            _ => Step::Key(part.replace("~1", "/").replace("~0", "~")),
        }
    });
    Ok(steps.collect())
}

/// The ids of a file with the way to them.
fn ids(file: &ProjectFile) -> Vec<(Id, Vec<Step>)> {
    let key = |name: &str| Step::Key(name.to_owned());
    let mut ids = Vec::new();
    match file {
        ProjectFile::Project(project) => ids.push((project.id, Vec::new())),
        ProjectFile::Chapter(chapter) => ids.push((chapter.id, Vec::new())),
        ProjectFile::Character(character) => ids.push((character.id, Vec::new())),
        ProjectFile::Style(style) => ids.push((style.id, Vec::new())),
        ProjectFile::Screen(screen) => ids.push((screen.id, Vec::new())),
        ProjectFile::Scene(scene) => {
            ids.push((scene.id, Vec::new()));
            for (at, object) in scene.objects.iter().enumerate() {
                let way = vec![key("objects"), Step::Item(at)];
                for (at, component) in object.components.iter().enumerate() {
                    let mut way = way.clone();
                    way.extend([key("components"), Step::Item(at)]);
                    ids.push((component.id, way));
                }
                ids.push((object.id, way));
            }
        }
        _ => {}
    }
    ids
}

fn add_places(places: &mut BTreeMap<Id, Vec<Place>>, path: &str, file: &ProjectFile) {
    for (id, way) in ids(file) {
        let file = path.to_owned();
        places.entry(id).or_default().push(Place { file, way });
    }
}

impl Editor {
    /// Opens the folder of a project.
    pub fn open(folder: &Path) -> Result<Self, EditError> {
        let storage = DirStorage::open(folder).map_err(EditError::File)?;
        let files = Files::open(folder).map_err(EditError::Project)?;
        let texts = files.story().map_err(EditError::Project)?;
        files.project().map_err(EditError::Project)?;
        let types = component_types(&texts, &files).map_err(EditError::Project)?;
        let mut editor = Self {
            storage,
            files,
            texts,
            read: BTreeMap::new(),
            places: BTreeMap::new(),
            types,
            undo: Vec::new(),
            redo: Vec::new(),
            studio: None,
        };
        editor.read_all();
        Ok(editor)
    }

    fn read_all(&mut self) {
        self.read.clear();
        self.places.clear();
        for (path, bytes) in &self.texts {
            if let Some(Ok(file)) = parse(path, bytes) {
                add_places(&mut self.places, path, &file);
                self.read.insert(path.clone(), file);
            }
        }
    }

    fn place(&self, id: Id) -> Result<&Place, EditError> {
        match self.places.get(&id).map(Vec::as_slice) {
            Some([place]) => Ok(place),
            Some([_, _, ..]) => Err(EditError::Unclear(id)),
            Some([]) | None => Err(EditError::NotFound(id.to_string())),
        }
    }

    /// Looks at the disk again; tells whether something was changed there. Pictures and other
    /// assets are read anew for the next picture in any case.
    pub fn refresh(&mut self) -> Result<bool, EditError> {
        if let Some(studio) = &mut self.studio {
            studio.forget_images();
        }
        let texts = self.files.story().map_err(EditError::Project)?;
        if texts == self.texts {
            return Ok(false);
        }
        self.texts = texts;
        // Without its types a project can still be looked at.
        if let Ok(types) = component_types(&self.texts, &self.files) {
            self.types = types;
        }
        self.read_all();
        Ok(true)
    }

    /// The project with its chapters and scenes, for a list of them.
    pub fn outline(&self) -> Json {
        let mut project = Json::Null;
        let (mut chapters, mut scenes) = (Vec::new(), Vec::new());
        for (path, file) in &self.read {
            match file {
                ProjectFile::Project(info) => {
                    project = json!({"id": info.id.to_string(), "name": info.name,
                        "start_scene": info.start_scene.map(|id| id.to_string()),
                        "resolution": info.resolution});
                }
                ProjectFile::Chapter(chapter) => chapters.push((
                    chapter.order,
                    json!({"id": chapter.id.to_string(), "title": chapter.title, "path": path}),
                )),
                ProjectFile::Scene(scene) => scenes.push(
                    json!({"id": scene.id.to_string(), "title": scene.title, "path": path,
                        "chapter": scene.chapter.to_string()}),
                ),
                _ => {}
            }
        }
        chapters.sort_by_key(|(order, _)| *order);
        let chapters: Vec<Json> = chapters.into_iter().map(|(_, chapter)| chapter).collect();
        json!({"project": project, "chapters": chapters, "scenes": scenes})
    }

    /// The objects of a scene with the names of their components.
    pub fn scene(&self, id: Id) -> Result<Json, EditError> {
        let place = self.place(id)?;
        let Some(ProjectFile::Scene(scene)) = self.read.get(&place.file) else {
            return Err(EditError::NotFound(format!("the scene {id}")));
        };
        if scene.id != id {
            return Err(EditError::NotFound(format!("the scene {id}")));
        }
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

    /// A component with its data and the description of its fields, for the inspector.
    pub fn component(&self, id: Id) -> Result<Json, EditError> {
        let missing = || EditError::NotFound(format!("the component {id}"));
        let place = self.place(id)?;
        let Some(ProjectFile::Scene(scene)) = self.read.get(&place.file) else {
            return Err(missing());
        };
        let objects = scene.objects.iter();
        let all = objects.flat_map(|object| object.components.iter().map(move |own| (object, own)));
        let mut found = all.filter(|(_, component)| component.id == id);
        let (object, component) = found.next().ok_or_else(missing)?;
        let as_json = |value: Result<Json, serde_json::Error>| {
            value.map_err(|error| EditError::Invalid(error.to_string()))
        };
        let type_id = self.types.lookup(component.type_name.as_str()).ok();
        let schema = type_id.and_then(|id| self.types.get(id));
        let fields = schema.map(|schema| serde_json::to_value(&schema.fields));
        Ok(
            json!({"id": id.to_string(), "type": component.type_name.as_str(),
            "enabled": component.enabled, "object": object.id.to_string(),
            "data": as_json(serde_json::to_value(&component.data))?,
            "label": schema.map(|schema| schema.label.as_str()),
            "fields": fields.map(as_json).transpose()?}),
        )
    }

    /// Everything that is not right in the project.
    pub fn problems(&self) -> Json {
        let files = self.texts.iter();
        let files = files.map(|(path, bytes)| (path.as_str(), bytes.as_slice()));
        let set = ProjectSet::load(files.filter(|(path, _)| kind_of_path(path).is_some()));
        let mut problems: Vec<Json> = set
            .problems()
            .iter()
            .map(|problem| {
                json!({"path": problem.path(), "code": problem.code().to_string(),
                    "message": problem.message(),
                    "severity": format!("{:?}", problem.severity()).to_lowercase()})
            })
            .collect();
        for (path, file) in &self.read {
            for message in self.wrong_data(file) {
                problems.push(json!({"path": path, "code": "schema.wrong_type",
                    "message": message, "severity": "error"}));
            }
        }
        Json::Array(problems)
    }

    /// What in the components of a scene does not fit their types.
    fn wrong_data(&self, file: &ProjectFile) -> Vec<String> {
        let ProjectFile::Scene(scene) = file else {
            return Vec::new();
        };
        let components = scene.objects.iter().flat_map(|object| &object.components);
        let wrong = components.flat_map(|component| {
            let type_id = self.types.lookup(component.type_name.as_str()).ok();
            let schema = type_id.and_then(|id| self.types.get(id));
            let wrong = schema.map(|schema| schema.check_data(&component.data));
            let wrong = wrong.unwrap_or_default().into_iter();
            wrong.map(|text| format!("{}: {text}", component.id))
        });
        wrong.collect()
    }

    /// Changes one value. `id` names a scene, an object, a component or another thing with an
    /// id, and `path` leads from there to the value, such as `/data/lines/0/text` (RFC 6901).
    /// Without a value the field goes away and has its default again. Nothing else in the file
    /// changes. With `join` it becomes one step with the change before if that was the same
    /// value, as for the letters of a word.
    pub fn set(
        &mut self,
        id: Id,
        path: &str,
        value: Option<&Json>,
        join: bool,
    ) -> Result<(), EditError> {
        let own = steps(path)?;
        let Some(last) = own.last() else {
            let whole = "only values inside of it can be changed";
            return Err(EditError::Invalid(whole.to_owned()));
        };
        let is = |step: &Step, name: &str| matches!(step, Step::Key(key) if key == name);
        // What a component keeps under this name is a value like any other.
        if is(last, "id") && !is(&own[0], "data") || is(&own[0], "id") || is(&own[0], "format") {
            return Err(EditError::Invalid("an id cannot be changed".to_owned()));
        }
        let file = self.place(id)?.file.clone();
        self.look_at(&file)?;
        // It may have moved when another program changed the file.
        let place = self.place(id)?.clone();
        let (Some(before), true) = (self.texts.get(&place.file), place.file == file) else {
            return Err(EditError::NotFound(id.to_string()));
        };
        let text = std::str::from_utf8(before);
        let text = text.map_err(|_| EditError::Invalid(format!("{file} is not UTF-8")))?;
        let way: Vec<Step> = place.way.into_iter().chain(own).collect();
        let after = match value {
            Some(value) => set(text, &way, value),
            None => remove(text, &way),
        };
        let after = after.map_err(|refused| match refused {
            Refused::NotJson => EditError::Invalid(format!("{file} is not JSON")),
            Refused::NoPlace => EditError::NotFound(format!("the path {path:?}")),
        })?;
        if after == text {
            return Ok(());
        }
        let (before, after) = (before.clone(), after.into_bytes());
        self.check(&file, &after)?;
        self.write(&file, after.clone())?;
        self.redo.clear();
        let what = (id, path.to_owned());
        match self.undo.last_mut() {
            Some(last) if join && last.what == what && last.after == before => last.after = after,
            _ => self.undo.push(Change {
                file,
                before,
                after,
                what,
            }),
        }
        let sizes: Vec<usize> = self.undo.iter().map(Change::bytes).collect();
        let old = too_old(&sizes, MAX_CHANGES, MAX_CHANGES_BYTES);
        self.undo.drain(..old);
        Ok(())
    }

    /// Takes the last change back; tells what was changed.
    pub fn undo(&mut self) -> Result<Id, EditError> {
        let change = self.undo.pop().ok_or(EditError::Nothing)?;
        let done = self.swap(&change.file, &change.after, &change.before);
        self.finish(change, done, false)
    }

    /// Does again what was taken back.
    pub fn redo(&mut self) -> Result<Id, EditError> {
        let change = self.redo.pop().ok_or(EditError::Nothing)?;
        let done = self.swap(&change.file, &change.before, &change.after);
        self.finish(change, done, true)
    }

    /// How many changes can be taken back, and how many done again.
    pub fn history(&self) -> [usize; 2] {
        [self.undo.len(), self.redo.len()]
    }

    fn finish(
        &mut self,
        change: Change,
        done: Result<(), EditError>,
        again: bool,
    ) -> Result<Id, EditError> {
        let id = change.what.0;
        // What did not work can be tried once more.
        let list = match again == done.is_ok() {
            true => &mut self.undo,
            false => &mut self.redo,
        };
        list.push(change);
        done.map(|()| id)
    }

    fn swap(&mut self, file: &str, from: &[u8], to: &[u8]) -> Result<(), EditError> {
        self.look_at(file)?;
        if self.texts.get(file).map(Vec::as_slice) != Some(from) {
            return Err(EditError::Changed(file.to_owned()));
        }
        self.write(file, to.to_vec())
    }

    /// Takes in what another program may have done to a file.
    fn look_at(&mut self, file: &str) -> Result<(), EditError> {
        let path = RelPath::new(file).map_err(|_| EditError::NotFound(file.to_owned()))?;
        let bytes = match self.storage.read(&path, MAX_FILE) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == FileErrorKind::NotFound => None,
            Err(error) => return Err(EditError::File(error)),
        };
        if bytes.as_ref() != self.texts.get(file) {
            self.take(file, bytes);
        }
        Ok(())
    }

    fn take(&mut self, file: &str, bytes: Option<Vec<u8>>) {
        if let Some(old) = self.read.remove(file) {
            for (id, _) in ids(&old) {
                if let Some(places) = self.places.get_mut(&id) {
                    places.retain(|place| place.file != file);
                }
            }
        }
        if let Some(Ok(new)) = bytes.as_ref().and_then(|bytes| parse(file, bytes)) {
            add_places(&mut self.places, file, &new);
            self.read.insert(file.to_owned(), new);
        }
        match bytes {
            Some(bytes) => self.texts.insert(file.to_owned(), bytes),
            None => self.texts.remove(file),
        };
    }

    fn write(&mut self, file: &str, bytes: Vec<u8>) -> Result<(), EditError> {
        let path = RelPath::new(file).map_err(|_| EditError::NotFound(file.to_owned()))?;
        self.storage.write(&path, &bytes).map_err(EditError::File)?;
        self.take(file, Some(bytes));
        Ok(())
    }

    /// Whether a file would still be right. What was wrong before may stay.
    fn check(&self, file: &str, bytes: &[u8]) -> Result<(), EditError> {
        let new = match parse(file, bytes) {
            Some(Ok(new)) => new,
            Some(Err(why)) => return Err(EditError::Invalid(why)),
            None => return Ok(()),
        };
        let old = self.read.get(file).map(|old| self.wrong_data(old));
        let old = old.unwrap_or_default();
        let wrong = self.wrong_data(&new).into_iter();
        match wrong.into_iter().find(|wrong| !old.contains(wrong)) {
            Some(why) => Err(EditError::Invalid(why)),
            None => Ok(()),
        }
    }

    /// What the player would show first in a scene, with all letters of its line. Only what the
    /// scene needs is read, so it takes as long in a large project as in a small one.
    pub fn picture(&mut self, scene: Id, size: [u32; 2]) -> Result<Shot, EditError> {
        let place = self.place(scene)?;
        let Some(ProjectFile::Scene(shown)) = self.read.get(&place.file) else {
            return Err(EditError::NotFound(format!("the scene {scene}")));
        };
        let chapter = self.place(shown.chapter).ok();
        let needed = |path: &str| match kind_of_path(path) {
            Some(Kind::Scene) => path == place.file,
            Some(Kind::Chapter) => chapter.is_some_and(|chapter| chapter.file == path),
            Some(Kind::EditorLayout | Kind::Locale) => false,
            _ => true,
        };
        let texts = self.texts.iter().filter(|(path, _)| needed(path));
        let texts = texts.map(|(path, bytes)| (path.clone(), bytes.clone()));
        let failed = |error: &dyn fmt::Display| EditError::Picture(error.to_string());
        let play = Play::with_story(
            &texts.collect(),
            Setup {
                languages: Vec::new(),
                files: self.files.clone(),
                saves: Arc::new(MemoryStorage::default()),
                device: Id::new_v7(),
                scene: Some(scene),
                speaker: Box::new(|_| Box::new(Silence)),
            },
        );
        let play = play.map_err(|error| failed(&error))?;
        if self.studio.as_ref().is_some_and(Studio::lost) {
            self.studio = None;
        }
        let studio = match &mut self.studio {
            Some(studio) => studio,
            none => none.insert(Studio::open().map_err(|error| failed(&error))?),
        };
        studio.shot(&play, size).map_err(|error| failed(&error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_oldest_changes_are_forgotten() {
        assert_eq!(too_old(&[], 3, 10), 0);
        assert_eq!(too_old(&[1, 1, 1], 3, 10), 0);
        assert_eq!(too_old(&[1, 1, 1, 1, 1], 3, 10), 2);
        assert_eq!(too_old(&[4, 5, 5], 3, 10), 1);
        assert_eq!(too_old(&[1, 5, 5], 3, 11), 0);
        // One that is too large alone can still be taken back.
        assert_eq!(too_old(&[1, 50], 3, 10), 1);
        assert_eq!(too_old(&[50, 1], 3, 10), 1);
    }

    #[test]
    fn a_change_is_as_large_as_both_of_its_texts() {
        let change = Change {
            file: "a".to_owned(),
            before: vec![0; 3],
            after: vec![0; 4],
            what: (Id::new_v7(), String::new()),
        };
        assert_eq!(change.bytes(), 7);
    }
}
