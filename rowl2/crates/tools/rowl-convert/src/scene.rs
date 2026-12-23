//! One node becomes one scene.

use std::collections::BTreeMap;

use rowl_schema::{Component, ComponentType, Edge, Flow, Object, Scene, Value};
use rowl_util::Id;

use crate::components::{self, Context};
use crate::fields::{Fields, Map, number_of, show};
use crate::report::Report;
use crate::story::{Story, node_id};

pub(crate) struct OldComponent {
    pub(crate) kind: String,
    pub(crate) id: String,
    pub(crate) enabled: bool,
    pub(crate) data: Fields,
}

pub(crate) struct OldObject {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) components: Vec<OldComponent>,
}

pub(crate) struct OldEdge {
    pub(crate) to: u64,
    pub(crate) label: String,
    pub(crate) option: String,
    pub(crate) path: String,
    pub(crate) used: bool,
}

/// The new objects made from one old object. A second thing with a position needs its own.
pub(crate) struct Builder {
    node: u64,
    old_id: String,
    name: String,
    active: bool,
    pub(crate) objects: Vec<Object>,
}

pub(crate) fn map<const N: usize>(entries: [(&str, Value); N]) -> Map {
    entries
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

pub(crate) fn text(value: impl Into<String>) -> Value {
    Value::Text(value.into())
}

impl Builder {
    fn add_object(&mut self, story: &mut Story<'_>, label: &str) {
        let (suffix, name) = if self.objects.is_empty() {
            (String::new(), self.name.clone())
        } else {
            (format!(":{label}"), format!("{} ({label})", self.name))
        };
        let id = story.id(&format!("obj:{}:{}{suffix}", self.node, self.old_id));
        self.objects.push(Object {
            id,
            name,
            active: self.active,
            parent: None,
            components: Vec::new(),
            extra: BTreeMap::new(),
        });
    }

    /// Adds a component of type `rowl.<kind>` to the last object, or to a new one if that has
    /// such a component: an object can have only one of each type.
    pub(crate) fn add(
        &mut self,
        story: &mut Story<'_>,
        kind: &str,
        old_id: &str,
        enabled: bool,
        data: Map,
    ) {
        let Ok(type_name) = ComponentType::try_from(format!("rowl.{kind}")) else {
            return;
        };
        let taken = self
            .objects
            .last()
            .is_none_or(|object| object.components.iter().any(|c| c.type_name == type_name));
        if taken {
            self.add_object(story, kind);
        }
        let id = story.id(&format!(
            "comp:{}:{}:{old_id}:{kind}",
            self.node, self.old_id
        ));
        if let Some(object) = self.objects.last_mut() {
            object.components.push(Component {
                id,
                type_name,
                enabled,
                data,
                extra: BTreeMap::new(),
            });
        }
    }

    /// Adds a transform, in a new object if the last one already has a place.
    pub(crate) fn place(
        &mut self,
        story: &mut Story<'_>,
        label: &str,
        old_id: &str,
        enabled: bool,
        data: Map,
    ) {
        let placed = self.objects.last().is_none_or(|object| {
            object
                .components
                .iter()
                .any(|c| c.type_name.as_str() == "rowl.transform")
        });
        if placed {
            self.add_object(story, label);
        }
        self.add(story, "transform", old_id, enabled, data);
    }
}

fn component(value: Value, file: &str, path: String, report: &mut Report) -> Option<OldComponent> {
    let mut fields = Fields::of(value, file, path, report)?;
    let kind = fields.text(report, "type").unwrap_or_default();
    let id = fields.text(report, "id").unwrap_or_default();
    let enabled = fields.boolean(report, "enabled").unwrap_or(true);
    let data_path = fields.at("data");
    let data = match fields.take("data") {
        Some(value) => Fields::of(value, file, data_path, report),
        None => Some(Fields::new(Map::new(), file, data_path)),
    };
    fields.finish(report);
    Some(OldComponent {
        kind,
        id,
        enabled,
        data: data?,
    })
}

fn component_list(node: &mut Fields, key: &str, report: &mut Report) -> Vec<OldComponent> {
    let path = node.at(key);
    let list = node.list(report, key).unwrap_or_default();
    list.into_iter()
        .enumerate()
        .filter_map(|(i, value)| component(value, &node.file, format!("{path}[{i}]"), report))
        .collect()
}

/// Objects of every old shape: v3+ `objects`, v2 `components`, v1 flat fields.
fn objects(node: &mut Fields, report: &mut Report) -> Vec<OldObject> {
    let mut found = Vec::new();
    let path = node.at("objects");
    let list = node.list(report, "objects");
    let shaped = list.is_some();
    for (index, value) in list.unwrap_or_default().into_iter().enumerate() {
        let at = format!("{path}[{index}]");
        let Some(mut fields) = Fields::of(value, &node.file, at, report) else {
            continue;
        };
        let id = fields
            .text(report, "id")
            .unwrap_or_else(|| format!("#{index}"));
        let name = fields
            .text(report, "name")
            .unwrap_or_else(|| "GameObject".to_owned());
        let active = fields.boolean(report, "is_active").unwrap_or(true);
        let components = component_list(&mut fields, "components", report);
        fields.finish(report);
        found.push(OldObject {
            id,
            name,
            active,
            components,
        });
    }
    let loose = component_list(node, "components", report);
    let shaped = shaped || !loose.is_empty();
    for (index, component) in loose.into_iter().enumerate() {
        found.push(OldObject {
            id: format!("components[{index}]"),
            name: component.kind.clone(),
            active: true,
            components: vec![component],
        });
    }
    if !shaped {
        found = flat_objects(node, report);
    }
    found
}

/// A node without objects keeps everything in its own fields, as the first editor wrote them.
fn flat_objects(node: &mut Fields, report: &mut Report) -> Vec<OldObject> {
    type Group = (
        &'static str,
        &'static [&'static str],
        &'static [(&'static str, &'static str)],
    );
    const GROUPS: [Group; 4] = [
        (
            "background",
            &["background"],
            &[
                ("background", "texture"),
                ("background_x", "x"),
                ("background_y", "y"),
                ("background_width", "width"),
                ("background_height", "height"),
                ("background_rotation", "rotation"),
                ("background_parallax_x", "parallax_x"),
                ("background_parallax_y", "parallax_y"),
                ("background_opacity", "opacity"),
            ],
        ),
        (
            "character",
            &["character"],
            &[
                ("character", "sprite"),
                ("character_pos", "position"),
                ("character_x", "x"),
                ("character_y", "y"),
                ("character_width", "width"),
                ("character_height", "height"),
                ("character_scale", "scale"),
                ("character_rotation", "rotation"),
                ("character_scale_x", "scale_x"),
                ("character_scale_y", "scale_y"),
                ("character_voice_blip_sound", "voice_blip_sound"),
                ("character_voice_blip_pitch", "voice_blip_pitch"),
                ("character_voice_blip_variance", "voice_blip_variance"),
                ("character_voice_blip_cadence", "voice_blip_cadence"),
            ],
        ),
        (
            "dialogue",
            &["speaker", "dialogue"],
            &[
                ("speaker", "speaker"),
                ("dialogue", "dialogue"),
                ("dialogue_box_x", "x"),
                ("dialogue_box_y", "y"),
                ("dialogue_box_width", "width"),
                ("dialogue_box_height", "height"),
                ("voice_blip_sound", "voice_blip_sound"),
                ("voice_blip_pitch", "voice_blip_pitch"),
                ("voice_blip_variance", "voice_blip_variance"),
                ("voice_blip_cadence", "voice_blip_cadence"),
                ("voice_blip_skip_punctuation", "voice_blip_skip_punctuation"),
                ("voice_blip_volume", "voice_blip_volume"),
                ("voice_blip_channel", "voice_blip_channel"),
            ],
        ),
        ("audio", &["dsp"], &[("dsp", "dsp_filter")]),
    ];
    let mut found = Vec::new();
    for (kind, needed, keys) in GROUPS {
        let mut data = Map::new();
        for (old, new) in keys {
            if let Some(value) = node.take(old) {
                data.insert((*new).to_owned(), value);
            }
        }
        let present = needed.iter().any(|key| {
            let name = keys.iter().find(|(old, _)| old == key).map(|(_, new)| *new);
            name.and_then(|name| data.get(name))
                .is_some_and(|value| *value != text(""))
        });
        if !present {
            if !data.is_empty() {
                node.info(report, kind, "flat fields of an empty element, dropped");
            }
            continue;
        }
        found.push(OldObject {
            id: kind.to_owned(),
            name: kind.to_owned(),
            active: true,
            components: vec![OldComponent {
                kind: kind.to_owned(),
                id: kind.to_owned(),
                enabled: true,
                data: Fields::new(data, &node.file, node.path.clone()),
            }],
        });
    }
    found
}

/// The editor writes a copy of the first component of each type into the node itself.
fn drop_copies(node: &mut Fields, objects: &[OldObject], report: &mut Report) {
    const COPIES: [(&str, &str, &str); 30] = [
        ("speaker", "dialogue", "speaker"),
        ("dialogue", "dialogue", "dialogue"),
        ("background", "background", "texture"),
        ("background_x", "background", "x"),
        ("background_y", "background", "y"),
        ("background_width", "background", "width"),
        ("background_height", "background", "height"),
        ("background_rotation", "background", "rotation"),
        ("background_parallax_x", "background", "parallax_x"),
        ("background_parallax_y", "background", "parallax_y"),
        ("background_opacity", "background", "opacity"),
        ("character", "character", "sprite"),
        ("character_pos", "character", "position"),
        ("character_x", "character", "x"),
        ("character_y", "character", "y"),
        ("character_width", "character", "width"),
        ("character_height", "character", "height"),
        ("character_scale", "character", "scale"),
        ("character_rotation", "character", "rotation"),
        ("character_scale_x", "character", "scale_x"),
        ("character_scale_y", "character", "scale_y"),
        ("dialogue_box_x", "dialogue", "x"),
        ("dialogue_box_y", "dialogue", "y"),
        ("dialogue_box_width", "dialogue", "width"),
        ("dialogue_box_height", "dialogue", "height"),
        ("voice_blip_sound", "dialogue", "voice_blip_sound"),
        ("voice_blip_pitch", "dialogue", "voice_blip_pitch"),
        ("voice_blip_variance", "dialogue", "voice_blip_variance"),
        ("voice_blip_cadence", "dialogue", "voice_blip_cadence"),
        ("dsp", "audio", "dsp_filter"),
    ];
    let components: Vec<&OldComponent> = objects.iter().flat_map(|o| &o.components).collect();
    for (copy, kind, key) in COPIES {
        let Some(value) = node.take(copy) else {
            continue;
        };
        let mut originals = components.iter().filter(|c| c.kind == kind).peekable();
        let is_content = matches!(copy, "speaker" | "dialogue" | "background" | "character");
        let lost = if originals.peek().is_none() {
            is_content && value != text("")
        } else {
            !originals.any(|c| {
                c.data.get(key).is_none_or(|original| {
                    original == &value
                        || number_of(original).is_some_and(|n| number_of(&value) == Some(n))
                })
            })
        };
        if lost {
            let message = format!(
                "copy differs from the components and was never used by them, dropped: {}",
                show(&value)
            );
            node.warn(report, copy, message);
        } else {
            node.ignored(copy);
        }
    }
}

fn edges(node: &mut Fields, story: &Story<'_>, report: &mut Report) -> Vec<OldEdge> {
    let path = node.at("next_nodes");
    let list = node.list(report, "next_nodes");
    let next = node.take("next_id");
    let mut found = Vec::new();
    match (list, next) {
        (Some(list), next) => {
            if next.is_some() {
                node.info(
                    report,
                    "next_id",
                    "ignored by the old engine next to next_nodes",
                );
            }
            for (index, value) in list.into_iter().enumerate() {
                let at = format!("{path}[{index}]");
                let Some(mut fields) = Fields::of(value, &story.file, at.clone(), report) else {
                    continue;
                };
                let to = fields.take("id").as_ref().and_then(node_id);
                let label = fields.text(report, "label").unwrap_or_default();
                let option = fields.text(report, "option_id").unwrap_or_default();
                fields.finish(report);
                match to.filter(|to| story.nodes.contains(to)) {
                    Some(to) => found.push(OldEdge {
                        to,
                        label,
                        option,
                        path: at,
                        used: false,
                    }),
                    None => report.warn(&story.file, &at, "target node is missing, edge dropped"),
                }
            }
        }
        (None, Some(value)) if value != Value::Int(0) => {
            match node_id(&value).filter(|to| story.nodes.contains(to)) {
                Some(to) => found.push(OldEdge {
                    to,
                    label: String::new(),
                    option: String::new(),
                    path: node.at("next_id"),
                    used: false,
                }),
                None => node.warn(report, "next_id", "target node is missing, edge dropped"),
            }
        }
        _ => {}
    }
    found
}

pub(crate) fn convert(
    story: &mut Story<'_>,
    node: u64,
    chapter: Id,
    mut fields: Fields,
    report: &mut Report,
) -> Scene {
    let title = fields
        .text(report, "title")
        .unwrap_or_else(|| format!("Node #{node}"));
    let mut edges = edges(&mut fields, story, report);
    let objects = objects(&mut fields, report);
    drop_copies(&mut fields, &objects, report);
    fields.finish(report);

    let mut context = Context::new(node, &objects, &mut edges);
    let mut made = Vec::new();
    for object in objects {
        let mut builder = Builder {
            node,
            old_id: object.id,
            name: object.name,
            active: object.active,
            objects: Vec::new(),
        };
        builder.add_object(story, "");
        for component in object.components {
            components::convert(story, &mut context, &mut builder, component, report);
        }
        made.append(&mut builder.objects);
    }
    components::finish(story, &mut context, report);
    let flow = flow(story, node, context.condition.take(), edges, report);
    Scene {
        id: story.scene_id(node),
        title,
        chapter,
        objects: made,
        flow,
        extra: BTreeMap::new(),
    }
}

/// A `condition` component: the expression, and the node to go to when it fails.
pub(crate) struct Condition {
    pub(crate) when: Option<String>,
    pub(crate) fail: Option<u64>,
    pub(crate) path: String,
}

fn flow(
    story: &mut Story<'_>,
    node: u64,
    condition: Option<Condition>,
    edges: Vec<OldEdge>,
    report: &mut Report,
) -> Flow {
    let has_options = edges.iter().any(|edge| edge.used);
    let mut rest: Vec<OldEdge> = edges.into_iter().filter(|edge| !edge.used).collect();
    for edge in &rest {
        if !edge.label.is_empty() {
            let message = format!(
                "edge label has no place without a choice, dropped: {}",
                edge.label
            );
            report.info(&story.file, &edge.path, message);
        }
        if !edge.option.is_empty() {
            let message = format!("no option `{}`, kept as a plain edge", edge.option);
            report.warn(&story.file, &edge.path, message);
        }
    }
    let mut next: Vec<(u64, Option<String>)> = Vec::new();
    match condition {
        Some(condition) => {
            let success = rest
                .iter()
                .position(|edge| Some(edge.to) != condition.fail)
                .map(|index| rest.remove(index));
            match success {
                Some(edge) => next.push((edge.to, condition.when)),
                None => report.warn(
                    &story.file,
                    &condition.path,
                    "no edge for the case that the condition holds",
                ),
            }
            match condition.fail {
                Some(fail) => {
                    next.push((fail, None));
                    rest.retain(|edge| edge.to != fail);
                }
                None => report.warn(&story.file, &condition.path, "no usable fail target"),
            }
        }
        None if rest.len() > 1 && !has_options => report.info(
            &story.file,
            &rest.first().map(|e| e.path.clone()).unwrap_or_default(),
            "several edges without a choice: only the first is ever taken, as before",
        ),
        None => {}
    }
    next.extend(rest.into_iter().map(|edge| (edge.to, None)));
    let next = next
        .into_iter()
        .enumerate()
        .map(|(index, (to, when))| Edge {
            id: story.id(&format!("edge:{node}:{index}")),
            to: story.scene_id(to),
            when,
            extra: BTreeMap::new(),
        })
        .collect();
    Flow {
        next,
        extra: BTreeMap::new(),
    }
}
