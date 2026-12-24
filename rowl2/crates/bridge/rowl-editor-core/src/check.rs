//! What is not right in a project, looked for while an author works.
use std::collections::{BTreeMap, BTreeSet};

use rowl_schema::{ProjectFile, ProjectSet, kind_of_path};
use rowl_story::{StoryBook, StoryError, StoryScene};
use rowl_util::{Coded, Id, Severity};
use serde_json::Value as Json;

use crate::find::Spot;
use crate::json_edit::Step;
use crate::model::Model;

pub(crate) fn severity(severity: Severity) -> String {
    format!("{severity:?}").to_lowercase()
}

pub(crate) fn problem(spot: &Spot, code: &str, message: &str, how_bad: Severity) -> Json {
    let mut problem = spot.json();
    problem["code"] = code.into();
    problem["message"] = message.into();
    problem["severity"] = severity(how_bad).into();
    problem
}

/// The scenes that a scene can lead to.
fn ways_on(scene: &StoryScene) -> impl Iterator<Item = Id> {
    let options = scene.choice.iter().flat_map(|choice| &choice.options);
    let options = options.filter_map(|option| option.to);
    options.chain(scene.exits.iter().map(|exit| exit.to))
}

impl Model {
    /// Everything that is not right. `assets` has the paths of all files in `assets/`; without
    /// them nobody can say which are missing.
    pub(crate) fn problems(&self, assets: Option<&BTreeSet<String>>) -> Json {
        let files = self.texts.iter();
        let files = files.map(|(path, bytes)| (path.as_str(), bytes.as_slice()));
        let set = ProjectSet::load(files.filter(|(path, _)| kind_of_path(path).is_some()));
        let mut problems: Vec<Json> = set
            .problems()
            .iter()
            .map(|wrong| {
                let spot = self.spot(wrong.path(), &[]);
                let code = wrong.code().to_string();
                problem(&spot, &code, wrong.message(), wrong.severity())
            })
            .collect();
        for (file, read) in &self.read {
            for (id, message) in self.wrong_data(read) {
                let spot = self.spot_of(file, id);
                let code = "schema.wrong_type";
                problems.push(problem(&spot, code, &message, Severity::Recoverable));
            }
            if matches!(read, ProjectFile::Scene(_)) {
                self.dead_links(file, read, &set, &mut problems);
            }
        }
        if let Some(assets) = assets {
            self.missing_assets(assets, &mut problems);
        }
        self.wrong_scripts(&mut problems);
        let book = StoryBook::new(&set, &self.types);
        self.story_problems(&book, &mut problems);
        self.never_seen(&book, &mut problems);
        Json::Array(problems)
    }

    fn spot_of(&self, file: &str, id: Id) -> Spot {
        let place = self.place(id).ok().filter(|place| place.file == file);
        self.spot(file, place.map_or(&[], |place| &place.way))
    }

    /// Components that point to what is not there.
    fn dead_links(
        &self,
        file: &str,
        read: &ProjectFile,
        set: &ProjectSet,
        problems: &mut Vec<Json>,
    ) {
        let in_component = |way: &[Step]| {
            let inside = way.get(2);
            matches!(inside, Some(Step::Key(name)) if name == "components")
        };
        for link in self.links(read) {
            let there = self.has(link.to) || set.resolve_scene(link.to).is_some();
            if in_component(&link.way) && !there {
                let spot = self.spot(file, &link.way);
                let message = format!("{} does not exist", link.to);
                let code = "editor.missing_target";
                problems.push(problem(&spot, code, &message, Severity::Recoverable));
            }
        }
    }

    fn missing_assets(&self, assets: &BTreeSet<String>, problems: &mut Vec<Json>) {
        // Another language may have its own.
        let spoken = assets.iter().filter_map(|path| {
            let path = path.strip_prefix("locales/")?;
            Some(path.split_once('/')?.1)
        });
        let spoken: BTreeSet<&str> = spoken.collect();
        let there = |asset: &str| assets.contains(asset) || spoken.contains(asset);
        for (file, bytes) in &self.texts {
            // To read all files anew takes far longer than to look at the names in them.
            let whole = String::from_utf8_lossy(bytes);
            let mut named = whole.split("\"asset:").skip(1);
            // An escaped letter could be anything.
            let named = !whole.contains('\\')
                && named.all(|name| {
                    let name = name.split('"').next().unwrap_or_default();
                    there(name)
                });
            if named {
                continue;
            }
            self.texts_in(file, |way, text| {
                let Some(asset) = text.strip_prefix("asset:").filter(|name| !there(name)) else {
                    return;
                };
                let spot = self.spot(file, way);
                // It works on Windows, and then not on a phone.
                let near = assets.iter().find(|path| path.eq_ignore_ascii_case(asset));
                let (code, message) = match near {
                    Some(near) => (
                        "editor.asset_case",
                        format!("the file is called assets/{near}, not assets/{asset}"),
                    ),
                    None => (
                        "editor.missing_asset",
                        format!("there is no file assets/{asset}"),
                    ),
                };
                problems.push(problem(&spot, code, &message, Severity::Recoverable));
            });
        }
    }

    fn story_problems(&self, book: &StoryBook, problems: &mut Vec<Json>) {
        // Options have an id of their own that nobody else knows.
        let mut options: BTreeMap<Id, Spot> = BTreeMap::new();
        for wrong in book.problems() {
            if matches!(wrong.error, StoryError::DeadLink(_)) {
                continue;
            }
            let Ok(scene) = self.place(wrong.scene) else {
                continue;
            };
            let file = scene.file.as_str();
            let spot = match self.has(wrong.place) {
                true => self.spot_of(file, wrong.place),
                false => options
                    .entry(wrong.place)
                    .or_insert_with(|| {
                        let own = self.read.get(file).map(|read| self.owned(read));
                        let own = own.unwrap_or_default();
                        let place = own.iter().find(|(id, _)| *id == wrong.place);
                        // What is wrong is beside its id.
                        let way = place.and_then(|(_, way)| way.split_last());
                        self.spot(file, way.map_or(&[], |(_, way)| way))
                    })
                    .clone(),
            };
            let error = &wrong.error;
            let code = error.code().to_string();
            problems.push(problem(&spot, &code, &error.to_string(), error.severity()));
        }
    }

    /// Scenes that no way leads to.
    fn never_seen(&self, book: &StoryBook, problems: &mut Vec<Json>) {
        let mut seen: BTreeSet<Id> = book.start().into_iter().collect();
        let mut next: Vec<Id> = seen.iter().copied().collect();
        if next.is_empty() {
            return;
        }
        while let Some(id) = next.pop() {
            // One that is not there leads nowhere, but the others may.
            let Some(scene) = book.scene(id) else {
                continue;
            };
            next.extend(ways_on(scene).filter(|to| seen.insert(*to)));
        }
        for scene in book.scenes().filter(|scene| !seen.contains(&scene.id)) {
            if let Ok(place) = self.place(scene.id) {
                let spot = self.spot(&place.file, &[]);
                let message = format!("no way leads to {}", scene.doc().title);
                let code = "editor.never_seen";
                problems.push(problem(&spot, code, &message, Severity::Warn));
            }
        }
    }
}
