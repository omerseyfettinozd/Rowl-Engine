//! What is not right in a project, looked for while an author works.
use std::collections::{BTreeMap, BTreeSet};

use rowl_game::{MANIFEST, Manifest, Mistake as Wrong};
use rowl_schema::{ProjectFile, ProjectSet, kind_of_path};
use rowl_stage::{Mistake, TextProblem};
use rowl_story::{EvalError, Extras, GoalProblem, Goals, StoryBook, StoryError, StoryScene};
use rowl_text::Problem;
use rowl_util::{Coded, Id, Severity};
use serde_json::Value as Json;

use crate::find::{Spot, each_text, name_of};
use crate::json_edit::Step;
use crate::model::{Model, key};
use crate::variables::{IN_SCREENS, is_code, names_in};

pub(crate) fn severity(severity: Severity) -> String {
    format!("{severity:?}").to_lowercase()
}

/// `what` is the name that is wrong, for those who say it in their own words.
pub(crate) fn problem(
    spot: &Spot,
    code: &str,
    what: Option<&str>,
    message: &str,
    how_bad: Severity,
) -> Json {
    let mut problem = spot.json();
    problem["what"] = what.into();
    problem["code"] = code.into();
    problem["message"] = message.into();
    problem["severity"] = severity(how_bad).into();
    problem
}

/// The way of a value as a component names it, such as `lines[0].text`.
fn steps(path: &str) -> impl Iterator<Item = Step> {
    path.split(['.', '[']).map(|part| {
        let item = part.strip_suffix(']').and_then(|at| at.parse().ok());
        item.map_or_else(|| Step::Key(part.to_owned()), Step::Item)
    })
}

/// The name in a mistake of the story.
fn what_of(error: &StoryError) -> Option<&str> {
    match error {
        StoryError::Eval(EvalError::UnknownVariable(name)) | StoryError::NoBag(name) => Some(name),
        _ => None,
    }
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
            .map(|wrong| self.unread(wrong))
            .collect();
        for (file, read) in &self.read {
            for (id, message) in self.wrong_data(read) {
                let path = message.split_once(':').map(|(path, _)| path);
                let way = self.place(id).ok().filter(|place| place.file == *file);
                let way = way.map(|place| {
                    let data = Step::Key("data".to_owned());
                    let inside = std::iter::once(data).chain(path.into_iter().flat_map(steps));
                    place.way.iter().cloned().chain(inside).collect()
                });
                let way: Vec<Step> = way.unwrap_or_default();
                let (spot, bad) = (self.spot(file, &way), Severity::Recoverable);
                let code = "schema.wrong_type";
                problems.push(problem(&spot, code, path, &message, bad));
            }
            self.dead_links(file, read, &set, &mut problems);
        }
        if let Some(assets) = assets {
            self.missing_assets(assets, &mut problems);
        }
        self.wrong_scripts(&mut problems);
        self.wrong_manifest(&mut problems);
        let book = StoryBook::new(&set, &self.types);
        self.story_problems(&book, &mut problems);
        let goals = Goals::new(&set, &book);
        let names = goals.all().map(|own| (own.id, own.name.as_str()));
        self.never_there(goals.problems(), &names.collect(), &mut problems);
        let extras = Extras::new(&set, &book);
        let names = extras.all().iter().map(|own| (own.id, own.name.as_str()));
        self.never_there(extras.problems(), &names.collect(), &mut problems);
        self.same_items(&mut problems);
        self.nothing_to_show(&mut problems);
        self.never_seen(&book, &mut problems);
        self.ends_by_a_click(&book, &mut problems);
        self.untranslated(&mut problems);
        Json::Array(problems)
    }

    /// What is wrong with what a mod says about itself.
    fn wrong_manifest(&self, problems: &mut Vec<Json>) {
        let Some(bytes) = self.texts.get(MANIFEST) else {
            return;
        };
        let wrong = Manifest::from_json(bytes).err().unwrap_or_default();
        for wrong in wrong {
            let what = match &wrong {
                Wrong::Field(name) => Some(*name),
                Wrong::Permission(name) => Some(&**name),
                Wrong::Json(_) => None,
            };
            let spot = self.spot(MANIFEST, &[]);
            let (code, text) = (wrong.code(), wrong.to_string());
            problems.push(problem(&spot, code, what, &text, Severity::Recoverable));
        }
    }

    /// What is wrong with the files themselves, as near to its place as can be told.
    fn unread(&self, wrong: &rowl_schema::Problem) -> Json {
        let (file, what) = (wrong.path(), wrong.what());
        let mut way = Vec::new();
        if let (Some(read), Some(what)) = (self.read.get(file), what) {
            let id = what.parse::<Id>().ok();
            // Something that is not there is where somebody points to it.
            let mut links = self.links(read).into_iter();
            let link = links.find(|link| Some(link.to) == id && self.place(link.to).is_err());
            let place = || {
                let place = self.place(id?).ok()?;
                (place.file == file).then(|| place.way.clone())
            };
            let named = || {
                let ProjectFile::Variables(all) = read else {
                    return None;
                };
                // Of two with one name it is the later one.
                let at = all.variables.iter().rposition(|one| one.name == what)?;
                Some(vec![Step::Key("variables".to_owned()), Step::Item(at)])
            };
            let found = link.map(|link| link.way).or_else(place).or_else(named);
            way = found.unwrap_or_default();
        }
        let mut spot = self.spot(file, &way);
        spot.line = wrong.line();
        // Nobody but the engine knows an id.
        let what = what.filter(|what| !what.is_empty() && what.parse::<Id>().is_err());
        let code = wrong.code().to_string();
        problem(&spot, &code, what, wrong.message(), wrong.severity())
    }

    /// Languages that a player can choose although not all of them is there.
    fn untranslated(&self, problems: &mut Vec<Json>) {
        let Ok(all) = self.languages() else {
            return;
        };
        for one in all["languages"].as_array().into_iter().flatten() {
            let count = |name: &str| one[name].as_u64().unwrap_or_default();
            let open = count("missing") + count("old");
            if one["is_first"] == true || one["is_shown"] == false || open == 0 {
                continue;
            }
            let language = one["language"].as_str().unwrap_or_default();
            let own = self.locale(language).map(|(file, _)| file.to_owned());
            // It may be nothing but a name so far.
            let file = own.unwrap_or_else(|| "project.rowl.json".to_owned());
            let name = one["name"].as_str().unwrap_or_default();
            let message = format!("{open} texts are not translated into {name}");
            let (spot, code) = (self.spot(&file, &[]), "editor.untranslated");
            let mut told = problem(&spot, code, Some(name), &message, Severity::Warn);
            told["language"] = language.into();
            told["count"] = open.into();
            problems.push(told);
        }
    }

    fn spot_of(&self, file: &str, id: Id) -> Spot {
        let place = self.place(id).ok().filter(|place| place.file == file);
        self.spot(file, place.map_or(&[], |place| &place.way))
    }

    /// Whatever points to what is not there. [`ProjectSet`] knows what the story itself needs.
    fn dead_links(
        &self,
        file: &str,
        read: &ProjectFile,
        set: &ProjectSet,
        problems: &mut Vec<Json>,
    ) {
        let ours = |way: &[Step]| match read {
            ProjectFile::Scene(_) => {
                matches!(way.get(2), Some(Step::Key(name)) if name == "components")
            }
            ProjectFile::Project(_) => {
                matches!(way.first(), Some(Step::Key(name)) if name == "screens")
            }
            _ => false,
        };
        for link in self.links(read) {
            let there = self.has(link.to) || set.resolve_scene(link.to).is_some();
            if ours(&link.way) && !there {
                let spot = self.spot(file, &link.way);
                let message = format!("{} does not exist", link.to);
                let code = "editor.missing_target";
                problems.push(problem(&spot, code, None, &message, Severity::Recoverable));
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
                let (code, what, message) = match near {
                    Some(near) => (
                        "editor.asset_case",
                        near.as_str(),
                        format!("the file is called assets/{near}, not assets/{asset}"),
                    ),
                    None => (
                        "editor.missing_asset",
                        asset,
                        format!("there is no file assets/{asset}"),
                    ),
                };
                let bad = Severity::Recoverable;
                problems.push(problem(&spot, code, Some(what), &message, bad));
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
            let (what, bad) = (what_of(error), error.severity());
            problems.push(problem(&spot, &code, what, &error.to_string(), bad));
        }
    }

    /// Items that nothing can tell from others.
    fn same_items(&self, problems: &mut Vec<Json>) {
        let mut known = BTreeSet::new();
        for (path, file) in &self.read {
            let ProjectFile::Items(all) = file else {
                continue;
            };
            for (at, own) in all.items.iter().enumerate() {
                if !known.insert(own.key.as_str()) {
                    let spot = self.spot(path, &[key("items"), Step::Item(at), key("key")]);
                    let message = format!("another item is called `{}` in conditions too", own.key);
                    let what = Some(own.key.as_str());
                    let code = "editor.same_item";
                    problems.push(problem(&spot, code, what, &message, Severity::Warn));
                }
            }
        }
    }

    /// Places that lead nowhere in a scene that goes nowhere either: who looks there, or finds
    /// something, has come to the end of the game.
    fn ends_by_a_click(&self, book: &StoryBook, problems: &mut Vec<Json>) {
        for scene in book.scenes().filter(|scene| scene.exits.is_empty()) {
            let options = scene.choice.iter().flat_map(|choice| &choice.options);
            for own in options.filter(|own| own.is_spot && own.to.is_none() && !own.stays) {
                if let Ok(place) = self.place(own.id) {
                    let spot = self.spot_of(&place.file, own.id);
                    let message = "the story ends when a player clicks here";
                    let code = "editor.ends_by_a_click";
                    problems.push(problem(&spot, code, None, message, Severity::Warn));
                }
            }
        }
    }

    /// Variables that a screen shows or asks for although there is none with that name, or that it
    /// calls as the story does: the place stays empty, and nobody would know why.
    fn nothing_to_show(&self, problems: &mut Vec<Json>) {
        let variables = self.variables();
        // A variable can be called like something that screens know themselves.
        let known: BTreeSet<String> = rowl_stage::ready_screens()
            .filter_map(|(_, screen)| serde_json::from_str::<Json>(screen).ok())
            .flat_map(|screen| {
                let mut names = Vec::new();
                each_text(&screen, &mut Vec::new(), &mut |way, text| {
                    let names_there = names_in(text, is_code(name_of(way)));
                    names.extend(names_there.into_iter().map(str::to_owned));
                });
                names
            })
            .collect();
        for (path, file) in &self.read {
            let ProjectFile::Screen(screen) = file else {
                continue;
            };
            self.texts_in(path, |way, text| {
                let Some(Step::Key(name)) = way.last() else {
                    return;
                };
                for name in names_in(text, is_code(name)) {
                    let (code, name, message) = match name.strip_prefix(IN_SCREENS) {
                        Some(name) if !variables.contains(name) => (
                            "editor.nothing_to_show",
                            name,
                            format!("no variable is named `{name}`"),
                        ),
                        None if variables.contains(name)
                            && !known.contains(name)
                            && !screen.values.contains_key(name) =>
                        {
                            let message = format!("screens call it `{IN_SCREENS}{name}`");
                            ("editor.story_name", name, message)
                        }
                        _ => continue,
                    };
                    let spot = self.spot(path, way);
                    problems.push(problem(&spot, code, Some(name), &message, Severity::Warn));
                }
            });
        }
    }

    /// Achievements that nobody gets, and what never opens in the gallery and the music room.
    fn never_there(
        &self,
        wrong: &[GoalProblem],
        names: &BTreeMap<Id, &str>,
        problems: &mut Vec<Json>,
    ) {
        for wrong in wrong {
            let Ok(place) = self.place(wrong.id) else {
                continue;
            };
            let way: Vec<Step> = place
                .way
                .iter()
                .cloned()
                .chain([key(wrong.field)])
                .collect();
            let spot = self.spot(&place.file, &way);
            problems.push(match &wrong.error {
                Some(error) => {
                    let code = error.code().to_string();
                    let (what, bad) = (what_of(error), error.severity());
                    problem(&spot, &code, what, &error.to_string(), bad)
                }
                None => {
                    let name = names.get(&wrong.id).copied().unwrap_or_default();
                    let (code, message) = match wrong.field {
                        "images" => (
                            "editor.no_picture",
                            format!("the entry {name} of the gallery has no picture"),
                        ),
                        "track" => (
                            "editor.no_track",
                            format!("the entry {name} of the music room has no music"),
                        ),
                        "scene" => (
                            "editor.no_ending",
                            format!("nothing leads to the end {name}"),
                        ),
                        "start_scene" => (
                            "editor.no_beginning",
                            format!("the chapter {name} has no first scene to begin with"),
                        ),
                        _ => (
                            "editor.never_achieved",
                            format!("nothing leads to the achievement {name}"),
                        ),
                    };
                    problem(&spot, code, Some(name), &message, Severity::Warn)
                }
            });
        }
    }

    /// What is wrong with texts as players would see them. The language is only told where it is
    /// not the one that the story is written in.
    pub(crate) fn text_problems(&self, wrong: &[TextProblem]) -> Vec<Json> {
        let first = self.languages().ok().and_then(|all| {
            let all = all["languages"].as_array()?;
            let first = all.iter().find(|one| one["is_first"] == true)?;
            first["language"].as_str().map(str::to_owned)
        });
        let tell = |wrong: &TextProblem| {
            let place = |id: Option<Id>| self.place(id?).ok();
            // An option has another id than what is written on it.
            let inside = || {
                let scene = place(wrong.scene)?;
                let own = self.owned(self.read.get(&scene.file)?);
                let (_, way) = own.into_iter().find(|(id, _)| Some(*id) == wrong.text)?;
                Some(self.spot(&scene.file, way.split_last()?.1))
            };
            let spot = place(wrong.text).map(|place| self.spot(&place.file, &place.way));
            let spot = spot.or_else(inside);
            let whole = || place(wrong.scene).map(|place| self.spot(&place.file, &[]));
            let spot = spot
                .or_else(whole)
                .unwrap_or_else(|| self.spot("project.rowl.json", &[]));
            let (code, what) = match &wrong.what {
                Mistake::Tag(why, piece) => {
                    let code = match why {
                        Problem::Unknown => "editor.tag_unknown",
                        Problem::Unterminated => "editor.tag_unterminated",
                        Problem::Malformed => "editor.tag_malformed",
                        Problem::Value => "editor.tag_value",
                        Problem::Stray => "editor.tag_stray",
                        Problem::Unclosed => "editor.tag_unclosed",
                        Problem::Variable => "editor.text_variable",
                        Problem::TooLong => "editor.text_too_long",
                    };
                    (code, piece.clone())
                }
                Mistake::Letters(letters) => {
                    let letters: Vec<_> = letters.iter().take(20).map(char::to_string).collect();
                    ("editor.letters", letters.join(" "))
                }
            };
            let message = wrong.to_string();
            let mut told = problem(&spot, code, Some(&what), &message, Severity::Warn);
            if !wrong.language.is_empty() && Some(&wrong.language) != first.as_ref() {
                told["language"] = wrong.language.as_str().into();
            }
            told
        };
        wrong.iter().map(tell).collect()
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
                let title = Some(scene.doc().title.as_str());
                problems.push(problem(&spot, code, title, &message, Severity::Warn));
            }
        }
    }
}
