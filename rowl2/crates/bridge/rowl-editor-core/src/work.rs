use std::collections::{BTreeMap, BTreeSet};

use rowl_history::Writes;
use rowl_schema::{
    Achievements, Chats, EditorLayout, Endings, FieldSchema, FieldType, Gallery, Items, Kind,
    Locale, MusicRoom, ProjectFile, Redirects, Theme, Variables, kind_of_path,
};
use rowl_util::Id;
use serde_json::{Map, Value as Json};

use crate::error::EditError;
use crate::json_edit::{self, Refused, Step};
use crate::model::{Model, Place, ids, parse};

/// What a path in a command starts at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Id(Id),
    /// `file:variables.json`, for files that have no id. Files that a project does not have to
    /// have are made when something is put into them.
    File(String),
}

impl Target {
    pub(crate) fn of(text: &str) -> Result<Self, EditError> {
        match text.strip_prefix("file:") {
            Some(file) => Ok(Self::File(file.to_owned())),
            None => text
                .parse()
                .map(Self::Id)
                .map_err(|_| EditError::NotFound(format!("{text:?}"))),
        }
    }
}

/// A change that is being made. Nothing of it is on the disk yet, and all of it can be dropped.
pub(crate) struct Work<'a> {
    pub model: &'a mut Model,
    /// What the changed files were.
    pub before: Writes,
    /// What pictures and other files that nobody reads here become.
    pub assets: Writes,
}

/// What a file is that the project does not have yet.
fn empty(file: &str) -> Option<ProjectFile> {
    let locale = file.strip_prefix("locales/");
    let locale = locale.and_then(|name| name.strip_suffix(".json"));
    Some(match kind_of_path(file)? {
        Kind::Variables => ProjectFile::Variables(Variables::default()),
        Kind::Redirects => ProjectFile::Redirects(Redirects::default()),
        Kind::Theme => ProjectFile::Theme(Theme::default()),
        Kind::Items => ProjectFile::Items(Items::default()),
        Kind::Chats => ProjectFile::Chats(Chats::default()),
        Kind::Achievements => ProjectFile::Achievements(Achievements::default()),
        Kind::Gallery => ProjectFile::Gallery(Gallery::default()),
        Kind::MusicRoom => ProjectFile::MusicRoom(MusicRoom::default()),
        Kind::Endings => ProjectFile::Endings(Endings::default()),
        Kind::EditorLayout => ProjectFile::EditorLayout(EditorLayout::default()),
        Kind::Locale => ProjectFile::Locale(Locale {
            locale: locale?.to_owned(),
            ..Locale::default()
        }),
        _ => return None,
    })
}

/// Gives an id to everything in the data of a component that needs one and has none.
pub(crate) fn give_ids(fields: &[FieldSchema], data: &mut Map<String, Json>) {
    fn items(field: &FieldSchema, value: &mut Json) {
        match value {
            Json::Object(map) => give_ids(&field.fields, map),
            Json::Array(all) => all.iter_mut().for_each(|item| items(field, item)),
            _ => {}
        }
    }
    for field in fields {
        if field.type_name == FieldType::Id {
            let id = data.entry(&field.name).or_insert(Json::Null);
            if id.is_null() {
                *id = Id::new_v7().to_string().into();
            }
        } else if *field.type_name.innermost() == FieldType::Struct
            && let Some(value) = data.get_mut(&field.name)
        {
            items(field, value);
        }
    }
}

impl<'a> Work<'a> {
    pub(crate) fn new(model: &'a mut Model) -> Self {
        Self {
            model,
            before: Writes::new(),
            assets: Writes::new(),
        }
    }

    /// Makes the project what it was.
    pub(crate) fn drop_all(self) {
        for (file, bytes) in self.before {
            self.model.take(&file, bytes);
        }
    }

    /// The files that are not what they were.
    pub(crate) fn changed(&self) -> Writes {
        let files = self.before.iter();
        let now = files.map(|(file, before)| (file, before, self.model.texts.get(file)));
        let changed = now.filter(|(_, before, now)| before.as_ref() != *now);
        changed
            .map(|(file, _, now)| (file.clone(), now.cloned()))
            .chain(self.assets.clone())
            .collect()
    }

    pub(crate) fn write(&mut self, file: &str, bytes: Option<Vec<u8>>) -> Result<(), EditError> {
        if let Some(bytes) = &bytes {
            self.model.check(file, bytes)?;
        }
        let old = self.model.texts.get(file);
        self.before
            .entry(file.to_owned())
            .or_insert_with(|| old.cloned());
        self.model.take(file, bytes);
        Ok(())
    }

    /// Where a target is written; its file is there afterwards.
    pub(crate) fn find(&mut self, target: &Target) -> Result<Place, EditError> {
        let file = match target {
            Target::Id(id) => return self.model.place(*id).cloned(),
            Target::File(file) => file.clone(),
        };
        if !self.model.texts.contains_key(&file) {
            let new = empty(&file).ok_or_else(|| EditError::NotFound(file.clone()))?;
            self.write(&file, Some(new.to_json()))?;
        }
        let way = Vec::new();
        Ok(Place { file, way })
    }

    fn edit(
        &mut self,
        file: &str,
        change: impl FnOnce(&str) -> Result<String, Refused>,
    ) -> Result<(), EditError> {
        let bytes = self.model.texts.get(file);
        let bytes = bytes.ok_or_else(|| EditError::NotFound(file.to_owned()))?;
        let text = std::str::from_utf8(bytes);
        let text = text.map_err(|_| EditError::Invalid(format!("{file} is not UTF-8")))?;
        let after = change(text).map_err(|refused| match refused {
            Refused::NotJson => EditError::Invalid(format!("{file} is not JSON")),
            Refused::NoPlace => EditError::NotFound(format!("the path in {file}")),
        })?;
        match after == text {
            true => Ok(()),
            false => self.write(file, Some(after.into_bytes())),
        }
    }

    pub(crate) fn set(&mut self, at: &Place, value: &Json) -> Result<(), EditError> {
        self.edit(&at.file, |text| json_edit::set(text, &at.way, value))
    }

    pub(crate) fn unset(&mut self, at: &Place) -> Result<(), EditError> {
        self.edit(&at.file, |text| json_edit::remove(text, &at.way))
    }

    pub(crate) fn insert(
        &mut self,
        list: &Place,
        place: usize,
        value: &Json,
    ) -> Result<(), EditError> {
        self.edit(&list.file, |text| {
            json_edit::insert(text, &list.way, place, value)
        })
    }

    pub(crate) fn reorder(
        &mut self,
        list: &Place,
        from: usize,
        to: usize,
    ) -> Result<(), EditError> {
        self.edit(&list.file, |text| {
            json_edit::reorder(text, &list.way, from, to)
        })
    }

    /// What is written at a place, `None` when nothing is.
    pub(crate) fn json(&self, at: &Place) -> Result<Option<Json>, EditError> {
        let bytes = self.model.texts.get(&at.file);
        let bytes = bytes.ok_or_else(|| EditError::NotFound(at.file.clone()))?;
        let whole: Json = serde_json::from_slice(bytes)
            .map_err(|error| EditError::Invalid(format!("{}: {error}", at.file)))?;
        let found = at
            .way
            .iter()
            .try_fold(whole, |value, step| match (step, value) {
                (Step::Key(key), Json::Object(mut map)) => map.remove(key),
                (Step::Item(item), Json::Array(mut items)) if *item < items.len() => {
                    Some(items.swap_remove(*item))
                }
                (Step::Item(item), Json::Object(mut map)) => map.remove(&item.to_string()),
                _ => None,
            });
        Ok(found)
    }

    /// An id that is there twice belongs to nobody. What was wrong before may stay.
    pub(crate) fn no_doubles(&self) -> Result<(), EditError> {
        let mut before: BTreeMap<Id, usize> = BTreeMap::new();
        let mut after = before.clone();
        for (file, old) in &self.before {
            let old = old.as_ref().and_then(|bytes| parse(file, bytes));
            for (id, _) in old.and_then(Result::ok).iter().flat_map(ids) {
                *before.entry(id).or_default() += 1;
            }
            for (id, _) in self.model.read.get(file).into_iter().flat_map(ids) {
                *after.entry(id).or_default() += 1;
            }
        }
        for file in self.before.keys() {
            let old = self.before[file].as_ref();
            let old = old.and_then(|bytes| parse(file, bytes)?.ok());
            let count = |read: Option<&ProjectFile>| {
                let mut counts: BTreeMap<Id, usize> = BTreeMap::new();
                for (id, _) in read.map(|read| self.model.owned(read)).unwrap_or_default() {
                    *counts.entry(id).or_default() += 1;
                }
                counts
            };
            let old = count(old.as_ref());
            for (id, count) in count(self.model.read.get(file)) {
                if count > 1 && count > old.get(&id).copied().unwrap_or(0) {
                    return Err(EditError::Invalid(format!("{id} is there already")));
                }
            }
        }
        for (id, count) in after {
            let more = count > before.get(&id).copied().unwrap_or(0);
            if more && matches!(self.model.place(id), Err(EditError::Unclear(_))) {
                return Err(EditError::Invalid(format!("{id} is there already")));
            }
        }
        Ok(())
    }

    /// Gives ids to what is about to be written at a place in the data of a component.
    pub(crate) fn complete(&self, at: &Place, value: &mut Json, item: bool) {
        let Some(ProjectFile::Scene(scene)) = self.model.read.get(&at.file) else {
            return;
        };
        let [
            Step::Key(_),
            Step::Item(object),
            Step::Key(_),
            Step::Item(component),
            Step::Key(data),
            way @ ..,
        ] = &*at.way
        else {
            return;
        };
        let object = scene.objects.get(*object);
        let component = object.and_then(|own| own.components.get(*component));
        let schema = component.and_then(|own| self.model.schema(own.type_name.as_str()));
        let (Some(schema), "data") = (schema, data.as_str()) else {
            return;
        };
        let mut fields = &schema.fields;
        let mut last = None;
        for step in way {
            match step {
                Step::Key(name) => {
                    last = fields.iter().find(|field| field.name == *name);
                    match last {
                        Some(field) => fields = &field.fields,
                        None => return,
                    }
                }
                Step::Item(_) => {}
            }
        }
        let in_list = item || matches!(way.last(), Some(Step::Item(_)));
        match (last, value) {
            (None, Json::Object(map)) => give_ids(fields, map),
            (Some(field), value) if *field.type_name.innermost() == FieldType::Struct => {
                match value {
                    Json::Object(map) => give_ids(fields, map),
                    Json::Array(items) if !in_list => {
                        for item in items.iter_mut().filter_map(Json::as_object_mut) {
                            give_ids(fields, item);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A name for a new file that nothing has yet: `<start><name><end>`, or with a number.
    pub(crate) fn free(&self, start: &str, name: &str, end: &str) -> String {
        let taken = |file: &String| {
            // A folder is taken when anything is in it.
            let folder = file
                .strip_suffix("/chapter.json")
                .map(|name| format!("{name}/"));
            let mut later = self
                .model
                .texts
                .range(folder.clone().unwrap_or(file.clone())..);
            let there = later.next().is_some_and(|(there, _)| match &folder {
                Some(folder) => there.starts_with(folder),
                None => there == file,
            });
            // What was there and has just been moved away may still be on the disk.
            there || self.before.contains_key(file)
        };
        let first = format!("{start}{name}{end}");
        let others = (2..).map(|number| format!("{start}{name}-{number}{end}"));
        let mut names = std::iter::once(first).chain(others);
        names.find(|file| !taken(file)).unwrap_or_default()
    }
}

/// A name that is not taken: `Garden`, then `Garden 2`.
pub(crate) fn free_name(name: &str, taken: &BTreeSet<&str>) -> String {
    if !taken.contains(name) {
        return name.to_owned();
    }
    let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let plain = name.rsplit_once(' ').filter(|(_, end)| number(end));
    let plain = plain.map_or(name, |(plain, _)| plain);
    let mut names = (2..).map(|number| format!("{plain} {number}"));
    names
        .find(|name| !taken.contains(&**name))
        .unwrap_or_default()
}

/// Puts other ids in the place of these, wherever they are written.
pub(crate) fn rename_ids(value: &mut Json, ids: &BTreeMap<String, String>) {
    match value {
        Json::String(text) => {
            if let Some(new) = ids.get(text) {
                new.clone_into(text);
            }
        }
        Json::Array(items) => items.iter_mut().for_each(|item| rename_ids(item, ids)),
        Json::Object(map) => {
            for value in map.values_mut() {
                rename_ids(value, ids);
            }
            let old: Vec<String> = map
                .keys()
                .filter(|key| ids.contains_key(*key))
                .cloned()
                .collect();
            for key in old {
                if let Some(value) = map.remove(&key) {
                    map.insert(ids[&key].clone(), value);
                }
            }
        }
        _ => {}
    }
}
