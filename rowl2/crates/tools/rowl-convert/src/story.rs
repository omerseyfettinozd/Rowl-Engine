//! The story graph: chapters, variables, editor data and one scene per node.

use std::collections::{BTreeMap, BTreeSet};

use rowl_schema::{Chapter, Document, EditorLayout, Scope, Value, VarType, Variable, Variables};
use rowl_util::Id;

use crate::assets::Assets;
use crate::error::ConvertError;
use crate::fields::{Fields, Map, number_of, show};
use crate::report::Report;
use crate::scene;

const MAX_NODES: usize = 100_000;
const DEFAULT_CHAPTER: &str = "default";

/// Everything the scenes share.
pub(crate) struct Story<'a> {
    pub(crate) project: Id,
    pub(crate) file: String,
    pub(crate) assets: &'a Assets,
    pub(crate) nodes: BTreeSet<u64>,
    /// Old variable name to declaration.
    pub(crate) variables: BTreeMap<String, Variable>,
    /// Style documents by their content.
    pub(crate) styles: BTreeMap<(&'static str, String), Id>,
    pub(crate) lines: BTreeMap<Id, String>,
    used: BTreeSet<Id>,
    pub(crate) out: &'a mut BTreeMap<String, Vec<u8>>,
}

impl Story<'_> {
    /// The id derived from `name`; a repeated name gets a number, so ids stay unique.
    pub(crate) fn id(&mut self, name: &str) -> Id {
        let mut id = Id::v5(self.project, name);
        let mut number = 1u64;
        while !self.used.insert(id) {
            number += 1;
            id = Id::v5(self.project, &format!("{name}#{number}"));
        }
        id
    }

    /// The scene of a node; this is the formula old saves are matched with.
    pub(crate) fn scene_id(&self, node: u64) -> Id {
        Id::v5(self.project, &format!("node:{node}"))
    }
}

pub(crate) struct Start {
    pub(crate) node: u64,
    pub(crate) scene: Id,
}

struct OldChapter {
    title: String,
    summary: Option<String>,
    order: i64,
    start: Option<u64>,
}

struct Node {
    id: u64,
    chapter: String,
    fields: Fields,
}

pub(crate) fn node_id(value: &Value) -> Option<u64> {
    match value {
        Value::Int(n) => u64::try_from(*n).ok().filter(|n| *n > 0),
        Value::UInt(n) => Some(*n),
        _ => None,
    }
}

/// A file name part: ASCII, so that it is the same on every file system.
fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        let c = match c {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' => 'i',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' => 'u',
            other => other.to_ascii_lowercase(),
        };
        if out.len() == 40 {
            break;
        }
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() { "untitled" } else { out }.to_owned()
}

pub(crate) fn convert(
    mut graph: Fields,
    project: Id,
    assets: &Assets,
    out: &mut BTreeMap<String, Vec<u8>>,
    report: &mut Report,
) -> Result<Start, ConvertError> {
    let file = graph.file.clone();
    let invalid = |reason: String| ConvertError::invalid(&file, reason);
    if let Some(version) = graph.float(report, "format_version")
        && version > 5.0
    {
        return Err(invalid(format!("story format {version} is newer than 5")));
    }
    let list = graph
        .list(report, "nodes")
        .ok_or_else(|| invalid("no nodes".to_owned()))?;
    if list.is_empty() || list.len() > MAX_NODES {
        return Err(invalid(format!("{} nodes", list.len())));
    }

    let mut nodes = Vec::new();
    let mut ids = BTreeSet::new();
    for (index, value) in list.into_iter().enumerate() {
        let path = format!("nodes[{index}]");
        let Value::Map(map) = value else {
            return Err(invalid(format!("{path} is not an object")));
        };
        let mut fields = Fields::new(map, &file, path.clone());
        let id = fields
            .take("id")
            .as_ref()
            .and_then(node_id)
            .ok_or_else(|| invalid(format!("{path} has no positive id")))?;
        if !ids.insert(id) {
            return Err(invalid(format!("node id {id} is used twice")));
        }
        let chapter = fields
            .text(report, "chapter_id")
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| DEFAULT_CHAPTER.to_owned());
        nodes.push(Node {
            id,
            chapter,
            fields,
        });
    }

    // The old engine's rule: 101 when unnamed, else the lowest node.
    let named = graph.take("start_node_id");
    let start = match named.as_ref().and_then(node_id) {
        Some(id) if ids.contains(&id) => id,
        _ => {
            let fallback = if named.is_none() && ids.contains(&101) {
                101
            } else {
                ids.first().copied().unwrap_or(101)
            };
            let message = format!("no such start node, node {fallback} used");
            graph.warn(report, "start_node_id", message);
            fallback
        }
    };

    let mut story = Story {
        project,
        file: file.clone(),
        assets,
        nodes: ids,
        variables: BTreeMap::new(),
        styles: BTreeMap::new(),
        lines: BTreeMap::new(),
        used: BTreeSet::from([project]),
        out,
    };
    declare_variables(&mut story, nodes.iter().map(|node| &node.fields), report);
    // Scene ids come first: they are fixed, everything else gives way to them.
    for node in &nodes {
        let id = story.scene_id(node.id);
        story.used.insert(id);
    }

    let chapters = chapters(&mut graph, &nodes, report);
    let mut order: Vec<(&String, &OldChapter)> = chapters.iter().collect();
    order.sort_by_key(|(name, chapter)| (chapter.order, *name));
    let mut folders = BTreeMap::new();
    for (position, (name, old)) in order.into_iter().enumerate() {
        let id = story.id(&format!("chapter:{name}"));
        let folder = format!("chapters/{:02}-{}", position + 1, slug(&old.title));
        let members: Vec<u64> = nodes
            .iter()
            .filter(|node| node.chapter == *name)
            .map(|node| node.id)
            .collect();
        let first = old
            .start
            .filter(|n| members.contains(n))
            .or_else(|| members.contains(&start).then_some(start))
            .or_else(|| members.iter().min().copied());
        if old.start.is_some() && old.start != first {
            let message = format!("start node of chapter `{name}` is not in it, replaced");
            graph.warn(report, "chapters", message);
        }
        let mut extra = BTreeMap::new();
        if let Some(summary) = &old.summary {
            extra.insert("summary".to_owned(), Value::Text(summary.clone()));
        }
        let chapter = Chapter {
            id,
            title: old.title.clone(),
            start_scene: first.map(|node| story.scene_id(node)),
            order: old.order,
            extra,
        };
        story
            .out
            .insert(format!("{folder}/chapter.json"), chapter.to_json());
        folders.insert(name.clone(), (id, folder));
    }

    let mut positions = BTreeMap::new();
    for mut node in nodes {
        if let Some(place) = editor_data(&mut node.fields, report) {
            positions.insert(story.scene_id(node.id).to_string(), place);
        }
        let Some((chapter, folder)) = folders.get(&node.chapter) else {
            continue;
        };
        let scene = scene::convert(&mut story, node.id, *chapter, node.fields, report);
        let path = format!("{folder}/{:04}-{}.scene.json", node.id, slug(&scene.title));
        story.out.insert(path, scene.to_json());
    }

    layout(&mut story, &mut graph, positions, report);
    graph.finish(report);

    if !story.variables.is_empty() {
        let variables = Variables {
            variables: story.variables.into_values().collect(),
            extra: BTreeMap::new(),
        };
        story
            .out
            .insert("variables.json".to_owned(), variables.to_json());
    }
    Ok(Start {
        node: start,
        scene: Id::v5(project, &format!("node:{start}")),
    })
}

fn chapters(
    graph: &mut Fields,
    nodes: &[Node],
    report: &mut Report,
) -> BTreeMap<String, OldChapter> {
    let mut chapters = BTreeMap::new();
    let list = graph.list(report, "chapters").unwrap_or_default();
    for (index, value) in list.into_iter().enumerate() {
        let path = format!("chapters[{index}]");
        let Some(mut fields) = Fields::of(value, &graph.file, path, report) else {
            continue;
        };
        let Some(id) = fields.text(report, "id") else {
            fields.warn(report, "id", "chapter without id, dropped");
            continue;
        };
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a whole number from a file"
        )]
        let chapter = OldChapter {
            title: fields.text(report, "title").unwrap_or_else(|| id.clone()),
            summary: fields.text(report, "summary").filter(|s| !s.is_empty()),
            order: fields.float(report, "order").unwrap_or(0.0) as i64,
            start: fields
                .number(report, "start_node_id")
                .as_ref()
                .and_then(node_id),
        };
        fields.finish(report);
        if chapters.insert(id.clone(), chapter).is_some() {
            graph.warn(report, "chapters", format!("chapter `{id}` declared twice"));
        }
    }
    let declared = !chapters.is_empty();
    for node in nodes {
        if !chapters.contains_key(&node.chapter) {
            if declared || node.chapter != DEFAULT_CHAPTER {
                let message = format!("chapter `{}` is not declared, created", node.chapter);
                node.fields.warn(report, "chapter_id", message);
            }
            let title = match node.chapter.as_str() {
                DEFAULT_CHAPTER => "Story".to_owned(),
                other => other.to_owned(),
            };
            let order = i64::try_from(chapters.len()).unwrap_or(i64::MAX);
            chapters.insert(
                node.chapter.clone(),
                OldChapter {
                    title,
                    summary: None,
                    order,
                    start: None,
                },
            );
        }
    }
    chapters
}

/// Canvas position and tags of a node, which only the editor needs.
fn editor_data(node: &mut Fields, report: &mut Report) -> Option<Value> {
    let mut place = Map::new();
    for (old, new) in [("editor_x", "x"), ("editor_y", "y")] {
        if let Some(value) = node.number(report, old) {
            place.insert(new.to_owned(), value);
            node.info(report, old, "moved to .rowl-editor/layout.json");
        }
    }
    if let Some(value) = node.take("metadata") {
        node.info(report, "metadata", "moved to .rowl-editor/layout.json");
        place.insert("metadata".to_owned(), value);
    }
    (!place.is_empty()).then_some(Value::Map(place))
}

/// Groups and subgraphs, with node ids turned into scene ids.
fn layout(story: &mut Story<'_>, graph: &mut Fields, positions: Map, report: &mut Report) {
    let mut extra = Map::new();
    if !positions.is_empty() {
        extra.insert("scenes".to_owned(), Value::Map(positions));
    }
    for key in ["groups", "subgraphs"] {
        let Some(list) = graph.list(report, key) else {
            continue;
        };
        graph.info(report, key, "moved to .rowl-editor/layout.json");
        let mut kept = Vec::new();
        for (index, value) in list.into_iter().enumerate() {
            let path = format!("{key}[{index}]");
            let Some(mut fields) = Fields::of(value, &story.file, path.clone(), report) else {
                continue;
            };
            let mut entry = Map::new();
            for name in ["id", "title", "color", "x", "y", "width", "height"] {
                if let Some(value) = fields.take(name) {
                    entry.insert(name.to_owned(), value);
                }
            }
            let scene = |value: &Value, report: &mut Report| {
                let node = node_id(value).filter(|n| story.nodes.contains(n));
                if node.is_none() {
                    let message = format!("no such node, dropped: {}", show(value));
                    report.warn(&story.file, &path, message);
                }
                node.map(|n| Value::Text(story.scene_id(n).to_string()))
            };
            if let Some(value) = fields.take("entry_node_id")
                && let Some(id) = scene(&value, report)
            {
                entry.insert("entry_scene".to_owned(), id);
            }
            for (old, new) in [("node_ids", "scenes"), ("exit_node_ids", "exit_scenes")] {
                if let Some(members) = fields.list(report, old) {
                    let members = members.iter().filter_map(|m| scene(m, report)).collect();
                    entry.insert(new.to_owned(), Value::List(members));
                }
            }
            fields.finish(report);
            kept.push(Value::Map(entry));
        }
        extra.insert(key.to_owned(), Value::List(kept));
    }
    if !extra.is_empty() {
        let layout = EditorLayout { extra };
        story
            .out
            .insert(".rowl-editor/layout.json".to_owned(), layout.to_json());
    }
}

/// Every `data` of a `variable` component anywhere below `value`.
fn variable_uses<'a>(value: &'a Value, found: &mut Vec<&'a Map>) {
    match value {
        Value::List(items) => items.iter().for_each(|v| variable_uses(v, found)),
        Value::Map(map) => {
            if map.get("type") == Some(&Value::Text("variable".to_owned()))
                && let Some(Value::Map(data)) = map.get("data")
            {
                found.push(data);
            }
            map.values().for_each(|v| variable_uses(v, found));
        }
        _ => {}
    }
}

/// The code of every `script` component anywhere below `value`.
fn script_code<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::List(items) => items.iter().for_each(|v| script_code(v, found)),
        Value::Map(map) => {
            if map.get("type") == Some(&Value::Text("script".to_owned()))
                && let Some(Value::Map(data)) = map.get("data")
                && let Some(Value::Text(code)) = data.get("code")
            {
                found.push(code);
            }
            map.values().for_each(|v| script_code(v, found));
        }
        _ => {}
    }
}

/// The names in calls such as `rowl.var_set("gold", 1)`; names that are computed are not found.
fn script_variables(code: &str) -> impl Iterator<Item = &str> {
    let calls = ["rowl.var_get", "rowl.var_set"].map(|call| code.split(call).skip(1));
    calls.into_iter().flatten().filter_map(|rest| {
        let rest = rest.trim_start();
        // Lua may leave the parenthesis out.
        let rest = rest.strip_prefix('(').unwrap_or(rest).trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (name, _) = rest[1..].split_once(quote)?;
        (!name.is_empty() && !name.contains(['\\', '\n'])).then_some(name)
    })
}

/// The old engine turned numeric text into numbers, so conditions compared numbers.
pub(crate) fn old_number(value: &Value) -> Option<f64> {
    match value {
        Value::Text(text) => text.parse().ok().filter(|n: &f64| n.is_finite()),
        other => number_of(other),
    }
}

fn is_identifier(name: &str) -> bool {
    const KEYWORDS: [&str; 25] = [
        "and", "break", "continue", "do", "else", "elseif", "end", "export", "false", "for",
        "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then",
        "true", "type", "until", "while",
    ];
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !KEYWORDS.contains(&name)
}

fn declare_variables<'a>(
    story: &mut Story<'_>,
    nodes: impl Iterator<Item = &'a Fields>,
    report: &mut Report,
) {
    let mut kinds: BTreeMap<String, VarType> = BTreeMap::new();
    let mut scripts: Vec<&str> = story.assets.scripts.iter().map(String::as_str).collect();
    for node in nodes {
        node.values().for_each(|v| script_code(v, &mut scripts));
        let mut uses = Vec::new();
        node.values().for_each(|v| variable_uses(v, &mut uses));
        for data in uses {
            let Some(Value::Text(key)) = data.get("key") else {
                continue;
            };
            let value = data.get("value").and_then(old_number);
            let kind = match value {
                Some(n) if n.fract() == 0.0 && n.abs() < 9e15 => VarType::Int,
                Some(_) => VarType::Float,
                None => VarType::Text,
            };
            if key.is_empty() {
                continue;
            }
            let known = kinds.entry(key.clone()).or_insert_with(|| kind.clone());
            if *known != kind {
                if *known == VarType::Text || kind == VarType::Text {
                    if *known != VarType::Text {
                        report.warn(
                            &story.file,
                            "",
                            format!("variable `{key}` holds numbers and text, declared as string"),
                        );
                    }
                    *known = VarType::Text;
                } else {
                    *known = VarType::Float;
                }
            }
        }
    }
    if scripts.iter().any(|code| code.contains("on_update")) {
        let message = "scripts use `on_update`, which is not called any more; \
                       `rowl.set` with a time changes something bit by bit";
        report.warn(&story.file, "", message);
    }
    for name in scripts.into_iter().flat_map(script_variables) {
        if !kinds.contains_key(name) {
            // For scripts every variable was a text; numbers still fit.
            kinds.insert(name.to_owned(), VarType::Text);
            let message = format!("variable `{name}` is used by scripts only, declared as string");
            report.info(&story.file, "", message);
        }
    }
    let mut names = BTreeSet::new();
    for (key, kind) in kinds {
        let mut name = key.clone();
        if !is_identifier(&name) {
            name = name
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            if !is_identifier(&name) {
                name = format!("v_{name}");
            }
        }
        let base = name.clone();
        let mut number = 1u64;
        while !names.insert(name.clone()) {
            number += 1;
            name = format!("{base}_{number}");
        }
        if name != key {
            let message = format!(
                "variable `{key}` renamed to `{name}`; conditions and scripts that use the old \
                 name must be changed"
            );
            report.warn(&story.file, "", message);
        }
        let default = match kind {
            VarType::Int => Value::Int(0),
            VarType::Float => Value::Float(0.0),
            _ => Value::Text(String::new()),
        };
        let message = format!(
            "variable `{name}` declared as {kind}; before it is first set it is now {}, \
             not missing as before",
            show(&default)
        );
        report.info(&story.file, "", message);
        let id = story.id(&format!("var:{key}"));
        story.variables.insert(
            key,
            Variable {
                id,
                name,
                type_name: kind,
                default,
                scope: Scope::Game,
                extra: BTreeMap::new(),
            },
        );
    }
}
