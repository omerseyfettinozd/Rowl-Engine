use std::collections::{BTreeMap, BTreeSet};

use rowl_schema::{Document, Locale, LocaleEntry, Project, ProjectSet, Value, kind_of_path};
use rowl_util::Id;

use crate::assets::{Assets, asset_name, claim, safe_path};
use crate::error::ConvertError;
use crate::fields::{Fields, show};
use crate::report::{Report, ReportLine};
use crate::story;

pub(crate) const MANIFEST: &str = "project.rowlproj";
const GRAPH: &str = "Assets/json/full_story_graph.json";
const OLD_GRAPH: &str = "Assets/full_story_graph.json";
const PREVIEW: &str = "Assets/json/active_story.json";
/// Larger story files are refused before they are parsed.
const MAX_JSON: usize = 64 << 20;

/// A converted project.
#[derive(Debug)]
pub struct Conversion {
    /// Files of the new project by project-relative path.
    pub files: BTreeMap<String, Vec<u8>>,
    /// What the author should know.
    pub report: Vec<ReportLine>,
}

/// Parses JSON and refuses repeated keys, of which the old loaders silently kept one.
pub(crate) fn parse(file: &str, bytes: &[u8]) -> Result<Value, ConvertError> {
    if bytes.len() > MAX_JSON {
        return Err(ConvertError::invalid(file, "the file is too large"));
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    serde_json::from_slice(bytes).map_err(|error| ConvertError::invalid(file, error.to_string()))
}

fn object(file: &str, bytes: &[u8]) -> Result<Fields, ConvertError> {
    match parse(file, bytes)? {
        Value::Map(map) => Ok(Fields::new(map, file, "")),
        _ => Err(ConvertError::invalid(file, "not a JSON object")),
    }
}

/// Whether a file of the old project may keep its path without being read as part of the new one.
fn free_path(path: &str) -> bool {
    kind_of_path(path).is_none()
        && !["assets/", "chapters/", ".rowl-editor/"]
            .iter()
            .any(|taken| path.to_lowercase().starts_with(taken))
}

/// How the music changes where a component does not say it: what the old player did, and in how
/// many seconds.
fn music_default(manifest: &mut Fields, report: &mut Report) -> (&'static str, f64) {
    let way = match manifest.text(report, "default_bgm_transition").as_deref() {
        Some("fade") => "fade",
        Some("crossfade") => "crossfade",
        _ => "none",
    };
    let seconds = manifest.float(report, "default_bgm_transition_duration_seconds");
    (way, seconds.unwrap_or(1.0).clamp(0.0, 60.0))
}

/// Converts an old project held in memory, as `path -> bytes` with `/` between folders.
pub fn convert(files: &BTreeMap<String, Vec<u8>>) -> Result<Conversion, ConvertError> {
    let mut report = Report::default();
    let manifest = files.get(MANIFEST).ok_or(ConvertError::Missing(MANIFEST))?;
    let graph_path = if files.contains_key(GRAPH) {
        GRAPH
    } else {
        OLD_GRAPH
    };
    let graph = files.get(graph_path).ok_or(ConvertError::Missing(GRAPH))?;

    let mut out = BTreeMap::new();
    let mut assets = Assets::default();
    let mut locales = Vec::new();
    let mut taken = BTreeSet::new();
    for (path, bytes) in files {
        if path == MANIFEST || path == graph_path {
            continue;
        }
        if !safe_path(path) {
            report.warn(path, "", "unsafe file name, not copied");
            continue;
        }
        if path == PREVIEW {
            report.info(
                path,
                "",
                "editor preview of one scene, not needed, not copied",
            );
            continue;
        }
        let new = match path.strip_prefix("Assets/") {
            Some(rest) => {
                let locale = rest
                    .strip_prefix("locales/")
                    .and_then(|name| name.strip_suffix(".json"))
                    .filter(|name| !name.contains('/'));
                if let Some(name) = locale {
                    locales.push((path.as_str(), name, bytes));
                    continue;
                }
                if path == OLD_GRAPH || rest.starts_with("json/") {
                    report.warn(path, "", "not read as story data, copied unchanged");
                }
                assets.add(rest, bytes);
                format!("assets/{}", asset_name(rest))
            }
            None if free_path(path) => {
                report.info(path, "", "not part of the game data, copied unchanged");
                path.clone()
            }
            None => {
                report.warn(path, "", "path is used by the new format, not copied");
                continue;
            }
        };
        if !claim(&mut taken, &new) {
            return Err(ConvertError::PathClash(new));
        }
        out.insert(new, bytes.clone());
    }

    let mut languages = Vec::new();
    for (path, name, bytes) in locales {
        match locale(path, name, bytes, &mut report) {
            Ok(document) => {
                languages.push(name.to_owned());
                out.insert(format!("locales/{name}.json"), document.to_json());
            }
            Err(error) => {
                report.warn(
                    path,
                    "",
                    format!("{error}; copied unchanged, not converted"),
                );
                out.insert(format!("assets/locales/{name}.json"), bytes.clone());
            }
        }
    }

    let mut manifest = object(MANIFEST, manifest)?;
    let name = manifest.text(&mut report, "name").unwrap_or_default();
    let project_id = identity(&mut manifest, &name, &mut report)?;
    let mut project = Project::new(name);
    project.id = project_id;
    project.languages = languages_of(&mut manifest, languages, &mut report);
    project.resolution = resolution(&mut manifest, &mut report);
    match manifest.text(&mut report, "version") {
        Some(version) => project.version = version,
        None => manifest.warn(&mut report, "version", "no version, 0.1.0 used"),
    }
    let manifest_start = manifest.number(&mut report, "startNodeId");
    manifest.ignore(&["engineVersion", "nodeCount", "createdAt", "savedAt"]);
    if let Some(count) = manifest.take("save_slot_count") {
        let message = format!(
            "the old player never used it, dropped: {}; the `saves` screen says how many there are",
            show(&count)
        );
        manifest.info(&mut report, "save_slot_count", message);
    }
    let music = music_default(&mut manifest, &mut report);

    let graph = object(graph_path, graph)?;
    let start = story::convert(graph, project_id, &assets, music, &mut out, &mut report)?;
    if let Some(named) = manifest_start
        && named != Value::Int(start.node.try_into().unwrap_or(i64::MAX))
    {
        let message = format!(
            "{} differs from the story's start node {}, which is used",
            show(&named),
            start.node
        );
        manifest.warn(&mut report, "startNodeId", message);
    }
    manifest.finish(&mut report);
    project.start_scene = Some(start.scene);
    out.insert("project.rowl.json".to_owned(), project.to_json());

    let loaded = ProjectSet::load(
        out.iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
    );
    for problem in loaded.problems() {
        report.warn(
            problem.path(),
            "",
            format!("converted file: {}", problem.message()),
        );
    }
    Ok(Conversion {
        files: out,
        report: report.0,
    })
}

fn identity(manifest: &mut Fields, name: &str, report: &mut Report) -> Result<Id, ConvertError> {
    if let Some(text) = manifest.text(report, "project_uuid")
        && let Ok(id) = text.to_lowercase().parse()
    {
        return Ok(id);
    }
    // The namespace must never change: it decides every id of such a project.
    let namespace = "6f1d2c58-9a0b-4e57-8c3a-2b7d5e90a114".parse();
    let namespace = namespace.map_err(|_| ConvertError::invalid(MANIFEST, "no namespace"))?;
    let id = Id::v5(namespace, &format!("project:{name}"));
    let message = "no usable project uuid; one was derived from the project name, \
                   so two projects with this name would share it";
    manifest.warn(report, "project_uuid", message);
    Ok(id)
}

fn languages_of(manifest: &mut Fields, found: Vec<String>, report: &mut Report) -> Vec<String> {
    let mut languages: Vec<String> = Vec::new();
    let default = manifest.text(report, "defaultLocale");
    let listed = manifest
        .list(report, "supportedLocales")
        .unwrap_or_default();
    let listed = listed.into_iter().filter_map(|value| match value {
        Value::Text(text) => Some(text),
        other => {
            let message = format!("not a language code, dropped: {}", show(&other));
            report.warn(MANIFEST, "supportedLocales", message);
            None
        }
    });
    for language in default.into_iter().chain(listed).chain(found) {
        if !languages.contains(&language) {
            languages.push(language);
        }
    }
    languages
}

fn resolution(manifest: &mut Fields, report: &mut Report) -> [u32; 2] {
    let mut size = [1920, 1080];
    let Some(value) = manifest.take("virtualResolution") else {
        manifest.info(report, "virtualResolution", "missing, 1920x1080 used");
        return size;
    };
    let path = manifest.at("virtualResolution");
    let Some(mut fields) = Fields::of(value, &manifest.file, path, report) else {
        return size;
    };
    for (slot, key) in size.iter_mut().zip(["width", "height"]) {
        match fields.take(key) {
            Some(Value::Int(n)) if u32::try_from(n).is_ok_and(|n| n > 0) => {
                *slot = u32::try_from(n).unwrap_or(*slot);
            }
            _ => fields.warn(report, key, format!("not a positive size, {slot} used")),
        }
    }
    fields.finish(report);
    size
}

/// A text, or a table of texts for numbers, `{"one": …, "other": …}`, in the message format.
fn counted(entry: &mut Fields, key: &str, report: &mut Report) -> Option<String> {
    let table = match entry.take(key)? {
        Value::Map(table) => table,
        Value::Text(text) => return Some(text),
        _ => {
            entry.warn(report, key, "not a text, dropped");
            return None;
        }
    };
    let mut lines = String::new();
    for (category, text) in &table {
        let Value::Text(text) = text else {
            continue;
        };
        let usual = if category == "other" { "*" } else { "" };
        lines += &format!("\n{usual}[{category}] {}", text.replace('\n', "\n    "));
    }
    if !table.contains_key("other") {
        entry.warn(report, key, "no text for `other`, dropped");
        return None;
    }
    entry.warn(report, key, "depends on the variable `count` now");
    Some(format!("{{ $count ->{lines}\n}}"))
}

fn locale(
    path: &str,
    name: &str,
    bytes: &[u8],
    report: &mut Report,
) -> Result<Locale, ConvertError> {
    let mut file = object(path, bytes)?;
    let mut locale = Locale {
        locale: name.to_owned(),
        ..Locale::default()
    };
    if let Some(named) = file.text(report, "locale")
        && named != name
    {
        let message = format!("`{named}` does not match the file name, `{name}` used");
        file.warn(report, "locale", message);
    }
    file.ignore(&["schema_version"]);
    let entries = match file.take("entries") {
        Some(Value::Map(entries)) => entries,
        _ => return Err(ConvertError::invalid(path, "no entries")),
    };
    for (key, value) in entries {
        let at = format!("entries.{key}");
        let Some(mut entry) = Fields::of(value, path, at.clone(), report) else {
            continue;
        };
        let mut text = |key: &str| counted(&mut entry, key, report);
        let [text, speaker, alt_text] = ["text", "speaker", "alt_text"].map(&mut text);
        let text = text.unwrap_or_default();
        let speaker = speaker.filter(|text| !text.is_empty());
        let alt_text = alt_text.filter(|text| !text.is_empty());
        entry.finish(report);
        match key.parse::<Id>() {
            Ok(id) => {
                let entry = LocaleEntry {
                    source: None,
                    text,
                    speaker,
                    alt_text,
                    extra: BTreeMap::new(),
                };
                if locale.entries.insert(id, entry).is_some() {
                    report.warn(path, &at, "same content id twice, one kept");
                }
            }
            Err(_) => report.warn(path, &at, format!("not a content id, dropped: {text}")),
        }
    }
    file.finish(report);
    Ok(locale)
}
