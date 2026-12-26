use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Deserialize;

use rowl_util::{Coded, ErrorCode, Id, Severity};

use crate::doc::{Document, ProjectFile};
use crate::docs::{Chapter, Locale, LocaleEntry, Project, Scene};
use crate::kinds::{Kind, kind_of_path};
use crate::problem::Problem;

/// Keywords that cannot be used as variable names.
const LUA_KEYWORDS: &[&str] = &[
    "and", "break", "continue", "do", "else", "elseif", "end", "export", "false", "for",
    "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then",
    "true", "type", "until", "while",
];

/// What has to be known about a mod while the game runs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ModInfo {
    /// Its id, such as `author.mod`.
    pub id: String,
    /// A script file below `assets/` that runs in every scene of the game.
    pub script: Option<String>,
    /// Whether it may change variables that stay from one new game to the next.
    pub persistent: bool,
}

/// A parsed set of project files plus every problem found while loading it.
#[derive(Debug, Default)]
pub struct ProjectSet {
    /// Parsed files keyed by project-relative path.
    files: BTreeMap<String, ProjectFile>,
    /// The mods in load order.
    mods: Vec<Arc<ModInfo>>,
    /// The mod of each file that is not the project's own.
    owners: BTreeMap<String, Arc<ModInfo>>,
    /// Loading and cross-file problems sorted by path and code.
    problems: Vec<Problem>,
    /// The first path declaring each shared identifier.
    path_by_id: BTreeMap<Id, String>,
    /// The first path declaring each scene identifier.
    scene_paths: BTreeMap<Id, String>,
    /// The first path declaring each chapter identifier.
    chapter_paths: BTreeMap<Id, String>,
    /// The path of the parsed project file, when present.
    project_path: Option<String>,
    /// Scene redirects collected from redirects documents.
    redirects: BTreeMap<Id, Id>,
}

/// Adds one recoverable problem about something to a collection.
fn add_problem(
    problems: &mut Vec<Problem>,
    path: &str,
    code: &'static str,
    what: impl ToString,
    message: String,
) {
    let code = ErrorCode::new(code);
    let problem = Problem::new(path.to_owned(), code, message, Severity::Recoverable);
    problems.push(problem.about(what));
}

/// Records one shared identifier, reporting its first repetition once.
fn record_id(
    by_id: &mut BTreeMap<Id, String>,
    reported: &mut BTreeSet<Id>,
    problems: &mut Vec<Problem>,
    id: Id,
    path: &str,
) {
    match by_id.entry(id) {
        Entry::Vacant(entry) => {
            entry.insert(path.to_owned());
        }
        Entry::Occupied(_) => {
            if reported.insert(id) {
                add_problem(
                    problems,
                    path,
                    "schema.duplicate_id",
                    id,
                    format!("duplicate id {id}"),
                );
            }
        }
    }
}

/// Returns whether a scene object parent chain contains a cycle.
fn scene_has_parent_cycle(scene: &Scene) -> bool {
    let mut index: BTreeMap<Id, usize> = BTreeMap::new();
    for (position, object) in scene.objects.iter().enumerate() {
        index.entry(object.id).or_insert(position);
    }
    let mut finished: BTreeSet<usize> = BTreeSet::new();
    for start in 0..scene.objects.len() {
        if finished.contains(&start) {
            continue;
        }
        let mut path: BTreeSet<usize> = BTreeSet::new();
        let mut current = start;
        loop {
            if finished.contains(&current) {
                break;
            }
            if !path.insert(current) {
                return true;
            }
            let Some(object) = scene.objects.get(current) else {
                break;
            };
            let Some(parent) = object.parent else {
                break;
            };
            let Some(&next) = index.get(&parent) else {
                break;
            };
            current = next;
        }
        finished.extend(path);
    }
    false
}

/// Returns whether a scene redirect chain contains a cycle.
fn redirects_have_cycle(redirects: &BTreeMap<Id, Id>) -> bool {
    let mut finished: BTreeSet<Id> = BTreeSet::new();
    for &start in redirects.keys() {
        if finished.contains(&start) {
            continue;
        }
        let mut path: BTreeSet<Id> = BTreeSet::new();
        let mut current = start;
        loop {
            if finished.contains(&current) {
                break;
            }
            if !path.insert(current) {
                return true;
            }
            let Some(&next) = redirects.get(&current) else {
                break;
            };
            current = next;
        }
        finished.extend(path);
    }
    false
}

/// Returns whether a text identifier is a valid script variable name.
/// Whether conditions and scripts can use a variable with this name.
pub fn valid_variable_name(name: &str) -> bool {
    if name.is_empty() || LUA_KEYWORDS.contains(&name) {
        return false;
    }
    let mut bytes = name.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_alphabetic() || first == b'_' => {}
        _ => return false,
    }
    bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// What can be read of a translation in which some entries cannot, and what is wrong with those.
/// One slip of a translator must not take the whole language away.
fn good_entries(bytes: &[u8]) -> Option<(Locale, Vec<String>)> {
    let mut file: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(bytes).ok()?;
    let mut wrong = Vec::new();
    if let Some(entries) = file.get_mut("entries").and_then(|it| it.as_object_mut()) {
        entries.retain(|key, entry| {
            let error = match key.parse::<Id>() {
                Ok(_) => LocaleEntry::deserialize(&*entry)
                    .err()
                    .map(|it| it.to_string()),
                Err(_) => Some("the key is no id".to_owned()),
            };
            wrong.extend(
                error
                    .iter()
                    .map(|error| format!("entry {key} is left out: {error}")),
            );
            error.is_none()
        });
    }
    if let Some(words) = file.get_mut("words").and_then(|it| it.as_object_mut()) {
        words.retain(|key, word| {
            if !word.is_string() {
                wrong.push(format!("word {key} is left out: it is no text"));
            }
            word.is_string()
        });
    }
    let bytes = serde_json::to_vec(&file).ok()?;
    let locale = Locale::from_json(&bytes).ok()?;
    Some((locale, wrong))
}

/// Whether a file of a mod is taken. Of variables only those are left that are.
fn stays_in_bounds(
    owner: &ModInfo,
    below: &BTreeMap<String, ProjectFile>,
    file: &mut ProjectFile,
    place: &str,
    problems: &mut Vec<Problem>,
) -> bool {
    match file {
        ProjectFile::ComponentSchema(schema) => {
            let name = schema.type_name.as_str();
            let own = name.strip_prefix(owner.id.as_str());
            let fits = own.is_some_and(|rest| rest.starts_with('.'));
            if !fits {
                let text = format!(
                    "the mod may only bring types that begin with `{}.`",
                    owner.id
                );
                add_problem(problems, place, "schema.foreign_type", name, text);
            }
            fits
        }
        ProjectFile::Variables(file) => {
            let known = below.values().find_map(|file| match file {
                ProjectFile::Variables(file) => Some(&file.variables),
                _ => None,
            });
            file.variables.retain(|variable| {
                let mut known = known.into_iter().flatten();
                // It may begin with another value, but stays what it is for everybody else.
                let taken = known.any(|other| {
                    let (same_name, same_id) =
                        (other.name == variable.name, other.id == variable.id);
                    let same = same_name && other.type_name == variable.type_name;
                    (same_name || same_id) && !(same_id && same && other.scope == variable.scope)
                });
                if taken {
                    let text = format!("there is already a variable named {}", variable.name);
                    add_problem(problems, place, "schema.taken_name", &variable.name, text);
                }
                !taken
            });
            true
        }
        _ => true,
    }
}

/// Returns the file stem of a locale document path.
fn locale_stem(path: &str) -> &str {
    let segment = path.rsplit('/').next().unwrap_or(path);
    segment.strip_suffix(".json").unwrap_or(segment)
}

impl ProjectSet {
    /// Loads every recognizable project file and collects all problems found.
    pub fn load<'a>(files: impl Iterator<Item = (&'a str, &'a [u8])>) -> Self {
        Self::load_with_mods(files, Vec::<(_, std::iter::Empty<_>)>::new())
    }

    /// Loads a project with its mods, the project first and then the mods in load order.
    ///
    /// A file of a mod replaces the one with the same path, and a scene, chapter, character, style
    /// or screen also the one with the same id at another path. Variables, translations and
    /// redirects are merged entry by entry. A mod has no `project.rowl.json`, it brings types of
    /// components only under its own name, and cannot take the name of a variable away. The paths
    /// of problems with files of a mod begin with `mods/` and its id.
    pub fn load_with_mods<'a, L>(
        project: impl Iterator<Item = (&'a str, &'a [u8])>,
        mods: Vec<(Arc<ModInfo>, L)>,
    ) -> Self
    where
        L: Iterator<Item = (&'a str, &'a [u8])>,
    {
        let mut entries: Vec<(usize, &str, &[u8])> = Vec::new();
        entries.extend(project.map(|(path, bytes)| (0, path, bytes)));
        let mut infos: Vec<Arc<ModInfo>> = Vec::new();
        for (info, files) in mods {
            infos.push(info);
            entries.extend(files.map(|(path, bytes)| (infos.len(), path, bytes)));
        }
        entries.sort_by_key(|(layer, path, _)| (*layer, *path));

        let mut parsed: BTreeMap<String, ProjectFile> = BTreeMap::new();
        let mut problems: Vec<Problem> = Vec::new();
        let mut scene_unreadable = false;
        let mut chapter_unreadable = false;
        let mut has_project = false;

        let mut by_own_id: BTreeMap<(Kind, Id), Vec<(usize, String)>> = BTreeMap::new();
        let mut owners: BTreeMap<String, Arc<ModInfo>> = BTreeMap::new();

        for (layer, path, bytes) in entries {
            let owner = layer.checked_sub(1).and_then(|at| infos.get(at));
            let place = owner.map_or_else(
                || path.to_owned(),
                |owner| format!("mods/{}/{path}", owner.id),
            );
            let Some(kind) = kind_of_path(path) else {
                continue;
            };
            if kind == Kind::Project {
                if layer > 0 {
                    continue;
                }
                has_project = true;
            }
            let mut file = ProjectFile::from_json(kind, bytes);
            if kind == Kind::Locale
                && file.is_err()
                && let Some((locale, wrong)) = good_entries(bytes)
            {
                problems.extend(wrong.into_iter().map(|wrong| {
                    let code = ErrorCode::new("schema.bad_translation");
                    Problem::new(place.clone(), code, wrong, Severity::Warn)
                }));
                file = Ok(ProjectFile::Locale(locale));
            }
            if let (Some(owner), Ok(file)) = (owner, &mut file)
                && !stays_in_bounds(owner, &parsed, file, &place, &mut problems)
            {
                continue;
            }
            match file {
                Ok(file) => {
                    if let Some(id) = file.own_id() {
                        let own = by_own_id.entry((kind, id)).or_default();
                        // Two files of one layer with the same id are its own mistake; keep both
                        // to report it.
                        for (_, other) in own.iter().filter(|(l, p)| *l < layer && p != path) {
                            // Its path may have gone to another file since.
                            if parsed.get(other).and_then(ProjectFile::own_id) == Some(id) {
                                parsed.remove(other);
                            }
                        }
                        own.push((layer, path.to_owned()));
                    }
                    let merges = matches!(
                        file,
                        ProjectFile::Variables(_)
                            | ProjectFile::Locale(_)
                            | ProjectFile::Redirects(_)
                    );
                    if let Some(owner) = owner.filter(|_| !merges) {
                        owners.insert(path.to_owned(), Arc::clone(owner));
                    }
                    match parsed.entry(path.to_owned()) {
                        Entry::Occupied(mut below) => file.put_over(below.get_mut()),
                        Entry::Vacant(free) => {
                            free.insert(file);
                        }
                    }
                }
                Err(error) => {
                    if kind == Kind::Scene {
                        scene_unreadable = true;
                    }
                    if kind == Kind::Chapter {
                        chapter_unreadable = true;
                    }
                    let (code, severity) = (error.code(), error.severity());
                    let problem = Problem::new(place, code, error.to_string(), severity);
                    problems.push(problem.at_line(error.line()));
                }
            }
        }

        let mut by_id: BTreeMap<Id, String> = BTreeMap::new();
        let mut scene_paths: BTreeMap<Id, String> = BTreeMap::new();
        let mut chapter_paths: BTreeMap<Id, String> = BTreeMap::new();
        let mut project_path: Option<String> = None;
        let mut redirects: BTreeMap<Id, Id> = BTreeMap::new();
        let mut reported_ids: BTreeSet<Id> = BTreeSet::new();

        for (path, file) in &parsed {
            for id in file.declared_ids() {
                record_id(&mut by_id, &mut reported_ids, &mut problems, id, path);
            }
            match file {
                ProjectFile::Project(_) => project_path = Some(path.clone()),
                ProjectFile::Chapter(chapter) => {
                    chapter_paths
                        .entry(chapter.id)
                        .or_insert_with(|| path.clone());
                }
                ProjectFile::Scene(scene) => {
                    scene_paths.entry(scene.id).or_insert_with(|| path.clone());
                }
                ProjectFile::Redirects(file) => redirects.clone_from(&file.redirects),
                _ => {}
            }
        }

        let mut set = Self {
            files: parsed,
            mods: infos,
            owners,
            problems,
            path_by_id: by_id,
            scene_paths,
            chapter_paths,
            project_path,
            redirects,
        };
        set.check_files(scene_unreadable, chapter_unreadable);
        if !has_project {
            set.problems.push(Problem::new(
                "project.rowl.json".to_owned(),
                ErrorCode::new("schema.missing_file"),
                "missing project file".to_owned(),
                Severity::Fatal,
            ));
        }
        set.problems.sort_by(|left, right| {
            left.path()
                .cmp(right.path())
                .then_with(|| left.code().as_str().cmp(right.code().as_str()))
        });
        set
    }

    /// Checks links and document-local rules across every parsed file.
    fn check_files(&mut self, scene_unreadable: bool, chapter_unreadable: bool) {
        let mut problems: Vec<Problem> = Vec::new();
        let mut seen_variable_names: BTreeSet<String> = BTreeSet::new();

        for (path, file) in &self.files {
            match file {
                ProjectFile::Project(document) => {
                    if let Some(start_scene) = document.start_scene
                        && !scene_unreadable
                        && !self.scene_paths.contains_key(&start_scene)
                    {
                        add_problem(
                            &mut problems,
                            path,
                            "schema.missing_target",
                            start_scene,
                            format!("start scene {start_scene} does not exist"),
                        );
                    }
                }
                ProjectFile::Chapter(document) => {
                    if let Some(start_scene) = document.start_scene
                        && !scene_unreadable
                        && !self.scene_paths.contains_key(&start_scene)
                    {
                        add_problem(
                            &mut problems,
                            path,
                            "schema.missing_target",
                            start_scene,
                            format!("start scene {start_scene} does not exist"),
                        );
                    }
                }
                ProjectFile::Scene(document) => {
                    if !chapter_unreadable && !self.chapter_paths.contains_key(&document.chapter) {
                        add_problem(
                            &mut problems,
                            path,
                            "schema.missing_target",
                            document.chapter,
                            format!("chapter {} does not exist", document.chapter),
                        );
                    }
                    let object_ids: BTreeSet<Id> =
                        document.objects.iter().map(|object| object.id).collect();
                    for object in &document.objects {
                        if let Some(parent) = object.parent
                            && !object_ids.contains(&parent)
                        {
                            add_problem(
                                &mut problems,
                                path,
                                "schema.missing_target",
                                parent,
                                format!("parent object {parent} does not exist in this scene"),
                            );
                        }
                        let mut types = BTreeSet::new();
                        for component in &object.components {
                            if !types.insert(component.type_name.as_str()) {
                                add_problem(
                                    &mut problems,
                                    path,
                                    "schema.duplicate_component",
                                    object.id,
                                    format!(
                                        "object {} has two components `{}`",
                                        object.id, component.type_name
                                    ),
                                );
                            }
                        }
                    }
                    for edge in &document.flow.next {
                        if !scene_unreadable && !self.scene_paths.contains_key(&edge.to) {
                            add_problem(
                                &mut problems,
                                path,
                                "schema.missing_target",
                                edge.to,
                                format!("scene {} does not exist", edge.to),
                            );
                        }
                    }
                    if scene_has_parent_cycle(document) {
                        add_problem(
                            &mut problems,
                            path,
                            "schema.parent_cycle",
                            document.id,
                            format!("scene {} has a parent cycle", document.id),
                        );
                    }
                }
                ProjectFile::Locale(document) => {
                    if locale_stem(path) != document.locale {
                        add_problem(
                            &mut problems,
                            path,
                            "schema.locale_mismatch",
                            &document.locale,
                            format!("locale {} does not match file name", document.locale),
                        );
                    }
                }
                ProjectFile::Redirects(document) => {
                    for (from, to) in &document.redirects {
                        if self.scene_paths.contains_key(from) {
                            add_problem(
                                &mut problems,
                                path,
                                "schema.redirect_shadows_scene",
                                from,
                                format!("redirect {from} shadows a scene"),
                            );
                        }
                        if !scene_unreadable
                            && !self.scene_paths.contains_key(to)
                            && !document.redirects.contains_key(to)
                        {
                            add_problem(
                                &mut problems,
                                path,
                                "schema.missing_target",
                                to,
                                format!("redirect target {to} does not exist"),
                            );
                        }
                    }
                    if redirects_have_cycle(&document.redirects) {
                        add_problem(
                            &mut problems,
                            path,
                            "schema.redirect_cycle",
                            "",
                            "redirects contain a cycle".to_owned(),
                        );
                    }
                }
                ProjectFile::Variables(document) => {
                    for variable in &document.variables {
                        if !seen_variable_names.insert(variable.name.clone()) {
                            add_problem(
                                &mut problems,
                                path,
                                "schema.duplicate_name",
                                &variable.name,
                                format!("duplicate variable name {}", variable.name),
                            );
                        }
                        if !valid_variable_name(&variable.name) {
                            add_problem(
                                &mut problems,
                                path,
                                "schema.bad_name",
                                &variable.name,
                                format!("invalid variable name {}", variable.name),
                            );
                        }
                        if !variable.type_name.accepts(&variable.default) {
                            add_problem(
                                &mut problems,
                                path,
                                "schema.wrong_type",
                                &variable.name,
                                format!(
                                    "default value for variable {} has the wrong type",
                                    variable.name
                                ),
                            );
                        }
                    }
                }
                ProjectFile::Character(_)
                | ProjectFile::Style(_)
                | ProjectFile::Screen(_)
                | ProjectFile::Theme(_)
                | ProjectFile::Achievements(_)
                | ProjectFile::Items(_)
                | ProjectFile::Chats(_)
                | ProjectFile::Gallery(_)
                | ProjectFile::MusicRoom(_)
                | ProjectFile::EditorLayout(_)
                | ProjectFile::ComponentSchema(_) => {}
            }
        }

        self.problems.extend(problems);
    }

    /// Returns every problem found while loading the file set.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Iterates parsed files in project-relative path order.
    pub fn files(&self) -> impl Iterator<Item = (&str, &ProjectFile)> {
        self.files.iter().map(|(path, file)| (path.as_str(), file))
    }

    /// Returns the parsed file at one project-relative path.
    pub fn file(&self, path: &str) -> Option<&ProjectFile> {
        self.files.get(path)
    }

    /// The mods in load order.
    pub fn mods(&self) -> &[Arc<ModInfo>] {
        &self.mods
    }

    /// The mod that a file comes from; `None` for those of the project itself. What several can
    /// add to, such as variables, belongs to the project.
    pub fn owner_of(&self, path: &str) -> Option<&Arc<ModInfo>> {
        self.owners.get(path)
    }

    /// Returns the parsed project document, when present.
    pub fn project(&self) -> Option<&Project> {
        let path = self.project_path.as_ref()?;
        match self.files.get(path) {
            Some(ProjectFile::Project(document)) => Some(document),
            _ => None,
        }
    }

    /// Returns the parsed scene with the given identifier, when present.
    pub fn scene(&self, id: Id) -> Option<&Scene> {
        let path = self.scene_paths.get(&id)?;
        match self.files.get(path) {
            Some(ProjectFile::Scene(document)) => Some(document),
            _ => None,
        }
    }

    /// Returns the parsed chapter with the given identifier, when present.
    pub fn chapter(&self, id: Id) -> Option<&Chapter> {
        let path = self.chapter_paths.get(&id)?;
        match self.files.get(path) {
            Some(ProjectFile::Chapter(document)) => Some(document),
            _ => None,
        }
    }

    /// Returns the first path declaring the given shared identifier.
    pub fn path_of(&self, id: Id) -> Option<&str> {
        self.path_by_id.get(&id).map(String::as_str)
    }

    /// Resolves a live scene identifier or follows scene redirects to one.
    pub fn resolve_scene(&self, id: Id) -> Option<Id> {
        if self.scene_paths.contains_key(&id) {
            return Some(id);
        }
        let mut visited: BTreeSet<Id> = BTreeSet::new();
        visited.insert(id);
        let mut current = id;
        loop {
            let next = *self.redirects.get(&current)?;
            if self.scene_paths.contains_key(&next) {
                return Some(next);
            }
            if !visited.insert(next) {
                return None;
            }
            current = next;
        }
    }
}
