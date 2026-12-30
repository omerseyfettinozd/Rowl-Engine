//! What in a file is known by an id, and what points to something else.
use std::collections::{BTreeMap, BTreeSet};

use rowl_schema::{FieldSchema, FieldType, ProjectFile, Value};
use rowl_util::Id;

use crate::json_edit::Step;
use crate::model::{Model, ids, key};

/// What becomes of a place whose target goes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loss {
    /// It points nowhere from then on.
    Empty,
    /// It goes away too: an item of a list, or a member of an object.
    Gone,
}

/// A place that points to something.
#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub to: Id,
    /// To the id itself.
    pub way: Vec<Step>,
    /// How much of the end of the way is not part of what goes away with [`Loss::Gone`].
    pub inside: usize,
    pub loss: Loss,
}

fn id_of(value: &Value) -> Option<Id> {
    match value {
        Value::Text(text) => text.parse().ok(),
        _ => None,
    }
}

/// Goes through data whose fields are known. `visit` gets the simple type of each value that can
/// be an id, and whether it stands in a list.
fn walk(
    fields: &[FieldSchema],
    data: &BTreeMap<String, Value>,
    way: &[Step],
    visit: &mut impl FnMut(&FieldType, &Value, Vec<Step>, bool),
) {
    for field in fields {
        if let Some(value) = data.get(&field.name) {
            let mut way = way.to_vec();
            way.push(key(&field.name));
            walk_value(field, value, way, false, visit);
        }
    }
}

fn walk_value(
    field: &FieldSchema,
    value: &Value,
    way: Vec<Step>,
    listed: bool,
    visit: &mut impl FnMut(&FieldType, &Value, Vec<Step>, bool),
) {
    match (field.type_name.innermost(), value) {
        // A list may have lists in it.
        (_, Value::List(items)) => {
            for (at, item) in items.iter().enumerate() {
                let mut way = way.clone();
                way.push(Step::Item(at));
                walk_value(field, item, way, true, visit);
            }
        }
        (FieldType::Struct, Value::Map(map)) => walk(&field.fields, map, &way, visit),
        (simple, value) => visit(simple, value, way, listed),
    }
}

/// The canvas of the editor is full of scenes, as names and as values.
fn scattered(value: &Value, way: &[Step], listed: bool, links: &mut Vec<Link>) {
    let link = |to, way: &[Step], loss| Link {
        to,
        way: way.to_vec(),
        inside: 0,
        loss,
    };
    match value {
        Value::Map(map) => {
            for (name, value) in map {
                // Templates stay as they are, whatever becomes of what they were made of.
                if way.is_empty() && name.as_str() == "templates" {
                    continue;
                }
                let mut way = way.to_vec();
                way.push(key(name));
                if let Ok(id) = name.parse() {
                    links.push(link(id, &way, Loss::Gone));
                }
                scattered(value, &way, false, links);
            }
        }
        Value::List(items) => {
            for (at, item) in items.iter().enumerate() {
                let mut way = way.to_vec();
                way.push(Step::Item(at));
                scattered(item, &way, true, links);
            }
        }
        value => {
            if let Some(id) = id_of(value) {
                let loss = if listed { Loss::Gone } else { Loss::Empty };
                links.push(link(id, way, loss));
            }
        }
    }
}

impl Model {
    /// Every place in a file that points to something with an id, in the order of the file.
    pub(crate) fn links(&self, file: &ProjectFile) -> Vec<Link> {
        let mut links = Vec::new();
        let mut add = |to: Option<Id>, way: Vec<Step>, inside: usize, loss: Loss| {
            links.extend(to.map(|to| Link {
                to,
                way,
                inside,
                loss,
            }));
        };
        match file {
            ProjectFile::Project(project) => {
                add(
                    project.start_scene,
                    vec![key("start_scene")],
                    0,
                    Loss::Empty,
                );
                for (name, screen) in &project.screens {
                    add(*screen, vec![key("screens"), key(name)], 0, Loss::Gone);
                }
            }
            ProjectFile::Chapter(chapter) => {
                add(
                    chapter.start_scene,
                    vec![key("start_scene")],
                    0,
                    Loss::Empty,
                );
                for (at, own) in chapter.values.iter().enumerate() {
                    let way = vec![key("values"), Step::Item(at), key("var")];
                    add(own.var, way, 1, Loss::Gone);
                }
            }
            ProjectFile::Endings(all) => {
                for (at, own) in all.endings.iter().enumerate() {
                    let way = vec![key("endings"), Step::Item(at), key("scene")];
                    add(own.scene, way, 0, Loss::Empty);
                }
            }
            ProjectFile::Scene(scene) => {
                add(Some(scene.chapter), vec![key("chapter")], 0, Loss::Empty);
                for (at, object) in scene.objects.iter().enumerate() {
                    let way = vec![key("objects"), Step::Item(at)];
                    let mut parent = way.clone();
                    parent.push(key("parent"));
                    add(object.parent, parent, 0, Loss::Empty);
                    for (at, component) in object.components.iter().enumerate() {
                        let Some(schema) = self.schema(component.type_name.as_str()) else {
                            continue;
                        };
                        let mut way = way.clone();
                        way.extend([key("components"), Step::Item(at), key("data")]);
                        let mut visit = |kind: &FieldType, value: &Value, way, listed| {
                            let loss = if listed { Loss::Gone } else { Loss::Empty };
                            if matches!(kind, FieldType::Ref(_)) {
                                add(id_of(value), way, 0, loss);
                            }
                        };
                        walk(&schema.fields, &component.data, &way, &mut visit);
                    }
                }
                for (at, edge) in scene.flow.next.iter().enumerate() {
                    let way = vec![key("flow"), key("next"), Step::Item(at), key("to")];
                    add(Some(edge.to), way, 1, Loss::Gone);
                }
            }
            ProjectFile::Redirects(redirects) => {
                for (from, to) in &redirects.redirects {
                    let way = vec![key("redirects"), key(&from.to_string())];
                    add(Some(*to), way, 0, Loss::Gone);
                }
            }
            ProjectFile::Locale(locale) => {
                for id in locale.entries.keys() {
                    let way = vec![key("entries"), key(&id.to_string())];
                    add(Some(*id), way, 0, Loss::Gone);
                }
            }
            ProjectFile::EditorLayout(layout) => {
                scattered(&Value::Map(layout.extra.clone()), &[], false, &mut links);
            }
            _ => {}
        }
        links
    }

    /// The other scenes that something in a scene leads to, also through redirects.
    pub(crate) fn reached(&self, file: &str) -> BTreeSet<Id> {
        let links = self.read.get(file).map(|scene| self.links(scene));
        let mut open: Vec<Id> = links.into_iter().flatten().map(|link| link.to).collect();
        let (mut seen, mut scenes) = (BTreeSet::new(), BTreeSet::new());
        while let Some(id) = open.pop() {
            if !seen.insert(id) {
                continue;
            }
            match self.scene(id) {
                Ok((path, _)) if path == file => {}
                Ok(_) => {
                    scenes.insert(id);
                }
                Err(_) => open.extend(self.read.values().filter_map(|file| match file {
                    ProjectFile::Redirects(all) => all.redirects.get(&id).copied(),
                    _ => None,
                })),
            }
        }
        scenes
    }

    /// Every id that belongs to a file, those of its lines and options among them.
    pub(crate) fn owned(&self, file: &ProjectFile) -> Vec<(Id, Vec<Step>)> {
        let mut own = ids(file);
        let ProjectFile::Scene(scene) = file else {
            return own;
        };
        for (at, object) in scene.objects.iter().enumerate() {
            for (part, component) in object.components.iter().enumerate() {
                let Some(schema) = self.schema(component.type_name.as_str()) else {
                    continue;
                };
                let way = [
                    key("objects"),
                    Step::Item(at),
                    key("components"),
                    Step::Item(part),
                    key("data"),
                ];
                walk(
                    &schema.fields,
                    &component.data,
                    &way,
                    &mut |kind, value, way, _| {
                        if let (FieldType::Id, Some(id)) = (kind, id_of(value)) {
                            own.push((id, way));
                        }
                    },
                );
            }
        }
        own
    }
}
