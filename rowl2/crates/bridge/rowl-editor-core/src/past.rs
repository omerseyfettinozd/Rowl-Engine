//! What happened to a project, and the way back to it.
use std::collections::{BTreeMap, BTreeSet};

use rowl_history::{Kind, Moment, Past};
use rowl_schema::ProjectFile;
use rowl_util::Id;
use serde_json::{Map, Value as Json, json};

use crate::ask::moment as in_json;
use crate::command::Done;
use crate::editor::Editor;
use crate::error::EditError;
use crate::find::pointer;
use crate::json_edit::Step;
use crate::model::{key, parse};
use crate::work::Work;

/// Nobody reads more of one file than this.
const MOST: usize = 200;
/// Nor more of one text.
const LONG: usize = 300;

/// The id of a whole file.
fn id_of(file: &ProjectFile) -> Option<Id> {
    Some(match file {
        ProjectFile::Project(own) => own.id,
        ProjectFile::Chapter(own) => own.id,
        ProjectFile::Scene(own) => own.id,
        ProjectFile::Character(own) => own.id,
        ProjectFile::Style(own) => own.id,
        ProjectFile::Screen(own) => own.id,
        _ => return None,
    })
}

fn kind_of(file: &ProjectFile) -> &'static str {
    match file {
        ProjectFile::Project(_) => "project",
        ProjectFile::Chapter(_) => "chapter",
        ProjectFile::Scene(_) => "scene",
        ProjectFile::Character(_) => "character",
        ProjectFile::Style(_) => "style",
        ProjectFile::Screen(_) => "screen",
        ProjectFile::Variables(_) => "variables",
        ProjectFile::Items(_) => "items",
        ProjectFile::Chats(_) => "chats",
        ProjectFile::Gallery(_) => "gallery",
        ProjectFile::MusicRoom(_) => "music_room",
        ProjectFile::Endings(_) => "endings",
        ProjectFile::Achievements(_) => "achievements",
        ProjectFile::Locale(_) => "locale",
        _ => "other",
    }
}

/// What an author calls it.
fn name_of(file: &ProjectFile) -> &str {
    match file {
        ProjectFile::Project(own) => &own.name,
        ProjectFile::Chapter(own) => &own.title,
        ProjectFile::Scene(own) => &own.title,
        ProjectFile::Character(own) => &own.name,
        ProjectFile::Style(own) => &own.name,
        ProjectFile::Screen(own) => &own.name,
        ProjectFile::Locale(own) => &own.locale,
        _ => "",
    }
}

/// What an item of a list is known by, so that it is found again at another place.
fn known_by(value: &Json) -> Option<&str> {
    let map = value.as_object()?;
    let names = ["id", "content_id"].iter();
    names.filter_map(|name| map.get(*name)?.as_str()).next()
}

/// What people see of a value in one line.
fn in_short(value: &Json) -> Json {
    let text = match value {
        Json::String(text) => text,
        Json::Object(map) => {
            let names = ["text", "name", "title", "type"].iter();
            let own = names.filter_map(|name| map.get(*name)?.as_str());
            match own.into_iter().find(|text| !text.is_empty()) {
                Some(text) => text,
                None => return Json::Null,
            }
        }
        Json::Array(items) if items.iter().any(|item| item.is_object() || item.is_array()) => {
            return Json::Null;
        }
        simple => return simple.clone(),
    };
    match text.char_indices().nth(LONG) {
        Some((end, _)) => format!("{}…", &text[..end]).into(),
        None => text.into(),
    }
}

/// Finds what is different between a file then and now.
#[derive(Default)]
struct Comparing {
    way: Vec<Step>,
    /// The name of the object it is in.
    object: String,
    /// The type of the component it is in.
    part: String,
    found: Vec<Json>,
    count: usize,
}

impl Comparing {
    fn tell(&mut self, state: &str, then: &Json, now: &Json) {
        self.count += 1;
        if self.found.len() < MOST {
            self.found.push(
                json!({"object": self.object, "type": self.part, "at": pointer(&self.way),
                "state": state, "then": in_short(then), "now": in_short(now)}),
            );
        }
    }

    fn inside(&mut self, step: Step, then: Option<&Json>, now: Option<&Json>) {
        self.way.push(step);
        match (then, now) {
            (Some(then), Some(now)) => self.look(then, now),
            (None, Some(now)) => self.tell("new", &Json::Null, now),
            (Some(then), None) => self.tell("gone", then, &Json::Null),
            (None, None) => {}
        }
        self.way.pop();
    }

    fn look(&mut self, then: &Json, now: &Json) {
        if then == now {
            return;
        }
        match (then, now) {
            (Json::Object(old), Json::Object(new)) => self.members(old, new),
            (Json::Array(old), Json::Array(new)) if Self::are_known(old, new) => {
                self.items(old, new);
            }
            _ => self.tell("changed", then, now),
        }
    }

    fn members(&mut self, old: &Map<String, Json>, new: &Map<String, Json>) {
        let before = (self.object.clone(), self.part.clone());
        let text = |name: &str| new.get(name).and_then(Json::as_str).unwrap_or_default();
        match self.way.as_slice() {
            [.., Step::Key(list), Step::Item(_)] if list == "objects" => {
                text("name").clone_into(&mut self.object);
            }
            [.., Step::Key(list), Step::Item(_)] if list == "components" => {
                text("type").clone_into(&mut self.part);
            }
            _ => {}
        }
        let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        for name in names {
            self.inside(key(name), old.get(name), new.get(name));
        }
        (self.object, self.part) = before;
    }

    /// Whether all items can be told apart wherever they are.
    fn are_known(old: &[Json], new: &[Json]) -> bool {
        [old, new].iter().all(|items| {
            let ids: BTreeSet<&str> = items.iter().filter_map(known_by).collect();
            ids.len() == items.len()
        })
    }

    fn items(&mut self, old: &[Json], new: &[Json]) {
        let find = |items: &[Json], id| items.iter().position(|item| known_by(item) == Some(id));
        for (at, then) in old.iter().enumerate() {
            if known_by(then).and_then(|id| find(new, id)).is_none() {
                self.inside(Step::Item(at), Some(then), None);
            }
        }
        let mut order = Vec::new();
        for (at, now) in new.iter().enumerate() {
            let place = known_by(now).and_then(|id| find(old, id));
            order.extend(place);
            self.inside(Step::Item(at), place.map(|at| &old[at]), Some(now));
        }
        if !order.is_sorted() {
            self.tell("order", &Json::Null, &Json::Null);
        }
    }
}

/// A file as it was and is.
struct Pair<'a> {
    then: Option<(&'a str, &'a [u8])>,
    now: Option<(&'a str, &'a [u8])>,
}

impl Pair<'_> {
    fn json(&self) -> Json {
        let read =
            |side: Option<(&str, &[u8])>| side.and_then(|(path, text)| parse(path, text)?.ok());
        let (then, now) = (read(self.then), read(self.now));
        let last = now.as_ref().or(then.as_ref());
        let mut found = Comparing::default();
        if let (Some((_, then)), Some((_, now))) = (self.then, self.now)
            && let (Ok(then), Ok(now)) = (serde_json::from_slice(then), serde_json::from_slice(now))
        {
            found.look(&then, &now);
        }
        let state = match (self.then, self.now) {
            (None, _) => "new",
            (_, None) => "gone",
            (Some((then, _)), Some((now, _))) if then != now => "moved",
            _ => "changed",
        };
        let path = |side: Option<(&str, &[u8])>| side.map(|(path, _)| path.to_owned());
        json!({"file": path(self.now.or(self.then)), "then_file": path(self.then),
            "kind": last.map(kind_of),
            "id": last.and_then(id_of).map(|id| id.to_string()),
            "name": last.map(name_of).unwrap_or_default(), "state": state,
            "changes": found.found, "count": found.count})
    }
}

impl Editor {
    /// What happened, the newest first. The letters of a word are one moment. With `scene` it is
    /// only what changed that scene, wherever its file was.
    pub(crate) fn happened(
        &self,
        before: Option<u64>,
        count: usize,
        scene: Option<Id>,
        named: bool,
    ) -> Result<Json, EditError> {
        let mut path = match scene {
            Some(id) => Some(self.model.scene(id)?.0.to_owned()),
            None => None,
        };
        let mut all: Vec<Json> = Vec::new();
        let mut last: Option<Moment> = None;
        for own in self.history.moments() {
            let concerns = path.as_ref().is_none_or(|path| own.files.contains(path));
            if let Some(path) = path.as_mut().filter(|path| own.came.contains(path)) {
                // It was somewhere else before.
                let same = |file: &&String| {
                    let text = self.history.text_before(own.number, file);
                    let read = text.and_then(|text| parse(file, text.as_bytes())?.ok());
                    read.as_ref().and_then(id_of) == scene
                };
                if let Some(old) = own.went.iter().find(same) {
                    path.clone_from(old);
                }
            }
            let is_named = own.kind == Kind::Point && own.label.starts_with("point\t");
            if !concerns || (named && !is_named) || before.is_some_and(|end| own.number >= end) {
                continue;
            }
            let joins = last.as_ref().is_some_and(|last| {
                [last.kind, own.kind] == [Kind::Change; 2] && last.step == own.step
            });
            if joins {
                if let Some(one) = all.last_mut() {
                    // It is called as it was when it began.
                    let mut first = in_json(&own);
                    for name in ["first", "command", "name"] {
                        one[name] = first[name].take();
                    }
                }
                continue;
            }
            if all.len() == count {
                break;
            }
            all.push(in_json(&own));
            last = Some(own);
        }
        Ok(all.into())
    }

    /// The files that are not as they were right after a moment, each with what is different.
    pub(crate) fn compare(&self, moment: u64) -> Result<Json, EditError> {
        let past = self.history.files_at(moment)?;
        let mut then: BTreeMap<&str, &[u8]> = BTreeMap::new();
        let mut now: BTreeMap<&str, &[u8]> = BTreeMap::new();
        let mut assets = Vec::new();
        for (path, was) in &past {
            let is = self.model.texts.get(path);
            if let Past::Text(text) = was
                && (is.is_some() || rowl_schema::kind_of_path(path).is_some())
            {
                then.insert(path, text);
            }
            match is {
                Some(text) => drop(now.insert(path, text)),
                None if then.contains_key(path.as_str()) => {}
                None => {
                    let is_there = self.history.has(path);
                    let state = match (was, is_there) {
                        (Past::Nothing, _) => "new",
                        (_, false) => "gone",
                        _ => "changed",
                    };
                    let name = path.rsplit('/').next().unwrap_or_default();
                    assets.push(
                        json!({"file": path, "then_file": (state != "new").then_some(path),
                        "kind": "asset", "id": null, "name": name, "state": state,
                        "changes": [], "count": 0}),
                    );
                }
            }
        }
        let ids = |side: &BTreeMap<&str, &[u8]>| -> BTreeMap<String, Id> {
            let read = side.iter().filter_map(|(path, text)| {
                let read = parse(path, text)?.ok()?;
                Some(((*path).to_owned(), id_of(&read)?))
            });
            read.collect()
        };
        let (ids_then, ids_now) = (ids(&then), ids(&now));
        let mut all = Vec::new();
        let mut done = BTreeSet::new();
        for (path, text) in &now {
            // The same thing, also when its file had another name.
            let id = ids_now.get(*path);
            let old = then.keys().find(|old| match (id, ids_then.get(**old)) {
                (Some(id), Some(own)) => id == own,
                (None, _) => *old == path,
                _ => false,
            });
            done.extend(old.copied());
            let then = old.map(|old| (*old, then[old]));
            all.push(
                Pair {
                    then,
                    now: Some((path, text)),
                }
                .json(),
            );
        }
        for (path, text) in then.iter().filter(|(path, _)| !done.contains(*path)) {
            all.push(
                Pair {
                    then: Some((path, text)),
                    now: None,
                }
                .json(),
            );
        }
        all.extend(assets);
        Ok(all.into())
    }

    /// Makes one thing that has a file of its own, such as a scene, what it was right after a
    /// moment, wherever its file was. A chapter that is not there any more comes with its scene.
    pub(crate) fn thing_back(&mut self, moment: u64, id: Id) -> Result<Json, EditError> {
        self.refresh()?;
        let past = self.history.files_at(moment)?;
        let old = |id: Id| {
            past.iter().find_map(|(path, was)| {
                let Past::Text(text) = was else { return None };
                let read = parse(path, text)?.ok()?;
                (id_of(&read) == Some(id)).then_some((path, text, read))
            })
        };
        let now = self.model.whole(id).map(|(path, _)| path.to_owned());
        let answer = json!({"made": [], "about": id.to_string(), "assets": []});
        let Some((path, text, read)) = old(id) else {
            return match now {
                Some(path) if !past.contains_key(&path) => Ok(answer),
                _ => Err(EditError::NotFound(format!("{id} at that moment"))),
            };
        };
        let chapter = match &read {
            ProjectFile::Scene(scene) if !self.model.has(scene.chapter) => old(scene.chapter),
            _ => None,
        };
        let done = Done {
            about: id.to_string(),
            name: name_of(&read).to_owned(),
            ..Done::default()
        };
        self.change("back_to", false, |work| {
            if let Some((own, text, _)) = &chapter {
                bring(work, own, text, None)?;
            }
            // The folder of its chapter may have another name now.
            let folder = match &read {
                ProjectFile::Scene(scene) => work.model.whole(scene.chapter),
                _ => None,
            };
            let folder = folder.and_then(|(own, _)| own.strip_suffix("chapter.json"));
            let place = match (folder, path.rsplit_once('/')) {
                (Some(folder), Some((_, name))) => format!("{folder}{name}"),
                _ => path.clone(),
            };
            bring(work, &place, text, now)?;
            Ok(done)
        })?;
        Ok(answer)
    }
}

/// Writes something to its old place, or beside it when another thing is there now.
fn bring(
    work: &mut Work<'_>,
    path: &str,
    text: &[u8],
    now: Option<String>,
) -> Result<(), EditError> {
    let is_taken = now.as_deref() != Some(path) && work.model.texts.contains_key(path);
    let place = match (is_taken, &now) {
        (false, _) => path.to_owned(),
        (true, Some(now)) => now.clone(),
        (true, None) => {
            // The folder of a chapter is its own.
            let own = path.strip_suffix("/chapter.json").unwrap_or(path);
            let start = own.rfind('/').map_or(0, |at| at + 1);
            let end = own[start..].find('.').map_or(own.len(), |at| start + at);
            work.free(&path[..start], &path[start..end], &path[end..])
        }
    };
    if let Some(now) = now.filter(|now| *now != place) {
        work.write(&now, None)?;
    }
    work.write(&place, Some(text.to_vec()))
}
