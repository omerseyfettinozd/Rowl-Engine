use std::collections::BTreeMap;
use std::sync::Arc;

use rowl_platform::DirStorage;
use rowl_schema::{ProjectFile, Scene, SchemaRegistry, Screen, ScreenNode, kind_of_path};
use rowl_util::Id;

use crate::error::EditError;
use crate::json_edit::Step;

/// Where something with an id is written.
#[derive(Clone, Debug)]
pub(crate) struct Place {
    pub file: String,
    pub way: Vec<Step>,
}

/// All that is written in a project, as it is and as it is understood.
pub(crate) struct Model {
    /// Where pictures and sounds are.
    pub disk: Arc<DirStorage>,
    /// The content of the files, as [`rowl_game::Files::story`] gives it.
    pub texts: BTreeMap<String, Vec<u8>>,
    pub read: BTreeMap<String, ProjectFile>,
    /// More than one place for an id that is there more than once.
    places: BTreeMap<Id, Vec<Place>>,
    pub types: Arc<SchemaRegistry>,
}

pub(crate) fn key(name: &str) -> Step {
    Step::Key(name.to_owned())
}

/// The way of a path such as `/data/lines/0/text` (RFC 6901).
pub(crate) fn steps(path: &str) -> Result<Vec<Step>, EditError> {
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
            // `~1` stands for a slash and `~0` for a tilde.
            _ => Step::Key(part.replace("~1", "/").replace("~0", "~")),
        }
    });
    Ok(steps.collect())
}

pub(crate) fn parse(path: &str, bytes: &[u8]) -> Option<Result<ProjectFile, String>> {
    let kind = kind_of_path(path)?;
    Some(ProjectFile::from_json(kind, bytes).map_err(|error| error.to_string()))
}

/// The ids of a file with the way to them.
pub(crate) fn ids(file: &ProjectFile) -> Vec<(Id, Vec<Step>)> {
    fn parts(node: &ScreenNode, way: Vec<Step>, ids: &mut Vec<(Id, Vec<Step>)>) {
        for (at, child) in node.children.iter().enumerate() {
            let mut way = way.clone();
            way.extend([key("children"), Step::Item(at)]);
            parts(child, way, ids);
        }
        ids.push((node.id, way));
    }
    let mut ids = Vec::new();
    match file {
        ProjectFile::Project(project) => ids.push((project.id, Vec::new())),
        ProjectFile::Chapter(chapter) => ids.push((chapter.id, Vec::new())),
        ProjectFile::Character(character) => ids.push((character.id, Vec::new())),
        ProjectFile::Style(style) => ids.push((style.id, Vec::new())),
        ProjectFile::Screen(screen) => {
            ids.push((screen.id, Vec::new()));
            if let Some(root) = &screen.root {
                parts(root, vec![key("root")], &mut ids);
            }
        }
        ProjectFile::Variables(variables) => {
            for (at, variable) in variables.variables.iter().enumerate() {
                ids.push((variable.id, vec![key("variables"), Step::Item(at)]));
            }
        }
        ProjectFile::Achievements(all) => {
            for (at, own) in all.achievements.iter().enumerate() {
                ids.push((own.id, vec![key("achievements"), Step::Item(at)]));
            }
        }
        ProjectFile::Items(all) => {
            for (at, own) in all.items.iter().enumerate() {
                ids.push((own.id, vec![key("items"), Step::Item(at)]));
            }
        }
        ProjectFile::Gallery(all) => {
            for (at, own) in all.pictures.iter().enumerate() {
                ids.push((own.id, vec![key("pictures"), Step::Item(at)]));
            }
        }
        ProjectFile::MusicRoom(all) => {
            for (at, own) in all.tracks.iter().enumerate() {
                ids.push((own.id, vec![key("tracks"), Step::Item(at)]));
            }
        }
        ProjectFile::Endings(all) => {
            for (at, own) in all.endings.iter().enumerate() {
                ids.push((own.id, vec![key("endings"), Step::Item(at)]));
            }
        }
        ProjectFile::Chats(all) => {
            for (at, own) in all.chats.iter().enumerate() {
                ids.push((own.id, vec![key("chats"), Step::Item(at)]));
            }
        }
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
            for (at, edge) in scene.flow.next.iter().enumerate() {
                ids.push((edge.id, vec![key("flow"), key("next"), Step::Item(at)]));
            }
        }
        _ => {}
    }
    ids
}

impl Model {
    /// Whether the game shows what is said with this screen.
    pub(crate) fn talks(&self, screen: &Screen) -> bool {
        ["talk", "phone"].into_iter().any(|name| {
            let chosen = self.read.values().find_map(|file| match file {
                ProjectFile::Project(info) => info.screens.get(name),
                _ => None,
            });
            chosen.map_or(screen.name == name, |chosen| *chosen == Some(screen.id))
        })
    }

    pub(crate) fn new(
        disk: Arc<DirStorage>,
        texts: BTreeMap<String, Vec<u8>>,
        types: Arc<SchemaRegistry>,
    ) -> Self {
        let mut model = Self {
            disk,
            texts: BTreeMap::new(),
            read: BTreeMap::new(),
            places: BTreeMap::new(),
            types,
        };
        for (path, bytes) in texts {
            model.take(&path, Some(bytes));
        }
        model
    }

    /// Takes over what a file is now.
    pub(crate) fn take(&mut self, file: &str, bytes: Option<Vec<u8>>) {
        if let Some(old) = self.read.remove(file) {
            for (id, _) in ids(&old) {
                if let Some(places) = self.places.get_mut(&id) {
                    places.retain(|place| place.file != file);
                }
            }
        }
        if let Some(Ok(new)) = bytes.as_ref().and_then(|bytes| parse(file, bytes)) {
            for (id, way) in ids(&new) {
                let file = file.to_owned();
                self.places.entry(id).or_default().push(Place { file, way });
            }
            self.read.insert(file.to_owned(), new);
        }
        match bytes {
            Some(bytes) => self.texts.insert(file.to_owned(), bytes),
            None => self.texts.remove(file),
        };
    }

    pub(crate) fn place(&self, id: Id) -> Result<&Place, EditError> {
        match self.places.get(&id).map(Vec::as_slice) {
            Some([place]) => Ok(place),
            Some([_, _, ..]) => Err(EditError::Unclear(id)),
            Some([]) | None => Err(EditError::NotFound(id.to_string())),
        }
    }

    pub(crate) fn has(&self, id: Id) -> bool {
        self.places
            .get(&id)
            .is_some_and(|places| !places.is_empty())
    }

    /// The file with this id, when the id is that of the whole file.
    pub(crate) fn whole(&self, id: Id) -> Option<(&str, &ProjectFile)> {
        let place = self.place(id).ok().filter(|place| place.way.is_empty())?;
        Some((&place.file, self.read.get(&place.file)?))
    }

    pub(crate) fn scene(&self, id: Id) -> Result<(&str, &Scene), EditError> {
        match self.whole(id) {
            Some((path, ProjectFile::Scene(scene))) => Ok((path, scene)),
            _ => {
                self.place(id)?;
                Err(EditError::NotFound(format!("the scene {id}")))
            }
        }
    }

    /// What in the components of a scene does not fit their types.
    pub(crate) fn wrong_data(&self, file: &ProjectFile) -> Vec<(Id, String)> {
        let ProjectFile::Scene(scene) = file else {
            return Vec::new();
        };
        let components = scene.objects.iter().flat_map(|object| &object.components);
        let wrong = components.flat_map(|component| {
            let schema = self.schema(component.type_name.as_str());
            let wrong = schema.map(|schema| schema.check_data(&component.data));
            let wrong = wrong.unwrap_or_default().into_iter();
            wrong.map(|text| (component.id, text))
        });
        wrong.collect()
    }

    pub(crate) fn schema(&self, name: &str) -> Option<&rowl_schema::ComponentSchema> {
        self.types.get(self.types.lookup(name).ok()?)
    }

    /// Whether a file would still be right. What was wrong before may stay.
    pub(crate) fn check(&self, file: &str, bytes: &[u8]) -> Result<(), EditError> {
        let new = match parse(file, bytes) {
            Some(Ok(new)) => new,
            Some(Err(why)) => return Err(EditError::Invalid(why)),
            None => return Ok(()),
        };
        let old = self.read.get(file).map(|old| self.wrong_data(old));
        let old = old.unwrap_or_default();
        let wrong = self.wrong_data(&new).into_iter();
        match wrong.into_iter().find(|wrong| !old.contains(wrong)) {
            Some((id, why)) => Err(EditError::Invalid(format!("{id}: {why}"))),
            None => Ok(()),
        }
    }
}
