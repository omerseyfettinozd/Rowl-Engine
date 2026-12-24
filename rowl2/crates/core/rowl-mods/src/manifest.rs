use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use rowl_schema::ComponentType;
use rowl_util::Id;
use semver::{Version, VersionReq};
use serde::Deserialize;
use serde_json::{Map, Value};

/// The file of a mod that says what it is.
pub const MANIFEST: &str = "mod.rowl.json";

/// No name or id needs more.
const MAX_ID: usize = 100;
/// More than this nobody has, and it would only take time.
const MAX_LIST: usize = 1_000;

/// Something that a mod may do only when the player knows about it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Permission {
    /// `persistent_vars`: changes variables that stay from one new game to the next.
    PersistentVars,
}

impl Permission {
    /// All of them.
    pub const ALL: [Self; 1] = [Self::PersistentVars];

    /// As it stands in the file.
    pub const fn name(self) -> &'static str {
        match self {
            Self::PersistentVars => "persistent_vars",
        }
    }
}

/// Another mod, and which versions of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    /// Its id.
    pub id: String,
    /// The versions that are meant.
    pub version: VersionReq,
    /// Only the version matters, when the mod is there at all.
    pub optional: bool,
}

/// What a mod says about itself: `mod.rowl.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    /// Its name for the engine and for other mods, such as `author.mod`.
    pub id: String,
    /// Its version. The first number changes when saves or other mods have to care.
    pub version: Version,
    /// The versions of [`API`](crate::API) that it was made for.
    pub rowl_api: VersionReq,
    /// The game it belongs to. Without it, it fits any.
    pub game: Option<Id>,
    /// Its name for the player, by language.
    pub name: BTreeMap<String, String>,
    /// A sentence or two, by language.
    pub about: BTreeMap<String, String>,
    /// Who made it.
    pub author: String,
    /// Mods that it needs. They are loaded first.
    pub depends: Vec<Need>,
    /// Mods that cannot be there at the same time.
    pub conflicts: Vec<Need>,
    /// Mods that are loaded first if they are there.
    pub load_after: Vec<String>,
    /// Mods that are loaded later if they are there.
    pub load_before: Vec<String>,
    /// What it wants to be allowed.
    pub permissions: BTreeSet<Permission>,
    /// A script file below `assets/` that runs in every scene of the game.
    pub script: Option<String>,
    /// A WebAssembly file below `assets/` with functions for the scripts of the mod.
    pub plugin: Option<String>,
}

/// Why a file is no manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Mistake {
    /// It is not JSON, or no object.
    Json(String),
    /// A field is missing, or something else stands there than is expected.
    Field(&'static str),
    /// It wants to be allowed something that does not exist, maybe in a newer engine.
    Permission(String),
}

impl Mistake {
    /// Stable name for texts and reports.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Json(_) => "mod.json",
            Self::Field(_) => "mod.field",
            Self::Permission(_) => "mod.permission",
        }
    }
}

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(why) => write!(f, "`{MANIFEST}` cannot be read: {why}"),
            Self::Field(name) => write!(f, "`{MANIFEST}`: `{name}` is missing or wrong"),
            Self::Permission(name) => {
                write!(f, "`{MANIFEST}`: there is no permission `{name}`")
            }
        }
    }
}

impl std::error::Error for Mistake {}

/// Reads fields and goes on after a mistake, so that the author sees all of them at once.
struct Fields {
    all: Map<String, Value>,
    wrong: Vec<Mistake>,
}

impl Fields {
    /// Missing and `null` are the same.
    fn take<T: for<'a> Deserialize<'a>>(&mut self, name: &'static str) -> Option<T> {
        let value = self.all.remove(name).filter(|value| !value.is_null())?;
        let read = serde_json::from_value(value).ok();
        if read.is_none() {
            self.wrong.push(Mistake::Field(name));
        }
        read
    }

    fn list<T: for<'a> Deserialize<'a>>(&mut self, name: &'static str) -> Vec<T> {
        let list: Vec<T> = self.take(name).unwrap_or_default();
        if list.len() > MAX_LIST {
            self.wrong.push(Mistake::Field(name));
            return Vec::new();
        }
        list
    }

    fn must<T>(&mut self, name: &'static str, read: impl FnOnce(&str) -> Option<T>) -> Option<T> {
        // A wrong kind of value has been told of by `take`.
        let known = self.wrong.len();
        let text: Option<String> = self.take(name);
        let value = text.and_then(|text| read(&text));
        if value.is_none() && self.wrong.len() == known {
            self.wrong.push(Mistake::Field(name));
        }
        value
    }

    fn ids(&mut self, name: &'static str) -> Vec<String> {
        let ids: Vec<String> = self.list(name);
        if !ids.iter().all(|id| is_id(id)) {
            self.wrong.push(Mistake::Field(name));
        }
        ids
    }

    fn needs(&mut self, name: &'static str) -> Vec<Need> {
        #[derive(Deserialize)]
        struct Raw {
            id: String,
            version: String,
            #[serde(default)]
            optional: bool,
        }
        let raw = self.list(name).into_iter();
        let needs: Option<Vec<_>> = raw
            .map(
                |Raw {
                     id,
                     version,
                     optional,
                 }| {
                    let version = VersionReq::parse(&version).ok()?;
                    is_id(&id).then_some(Need {
                        id,
                        version,
                        optional,
                    })
                },
            )
            .collect();
        needs.unwrap_or_else(|| {
            self.wrong.push(Mistake::Field(name));
            Vec::new()
        })
    }
}

/// `author.mod`, and nothing of the engine or of the game itself.
fn is_id(id: &str) -> bool {
    let first = id.split('.').next();
    id.len() <= MAX_ID
        && !matches!(first, Some("rowl" | "game"))
        && id.parse::<ComponentType>().is_ok()
}

/// A path below `assets/` that cannot lead out of it.
fn is_path(path: &str) -> bool {
    path.split('/').all(|part| !["", ".", ".."].contains(&part))
        && !path.contains(['\\', ':', '\0'])
}

impl Manifest {
    /// Reads the file. What it does not know is left alone: `rowl_api` says what has to be known.
    pub fn from_json(bytes: &[u8]) -> Result<Self, Vec<Mistake>> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let all = match serde_json::from_slice(bytes) {
            Ok(Value::Object(all)) => all,
            Ok(_) => return Err(vec![Mistake::Json("it is no object".to_owned())]),
            Err(error) => return Err(vec![Mistake::Json(error.to_string())]),
        };
        let mut fields = Fields {
            all,
            wrong: Vec::new(),
        };
        let id = fields.must("id", |id| is_id(id).then(|| id.to_owned()));
        let version = fields.must("version", |text| Version::parse(text).ok());
        let rowl_api = fields.must("rowl_api", |text| VersionReq::parse(text).ok());
        let game = fields.take("game");
        let name = fields.take("name").unwrap_or_default();
        let about = fields.take("about").unwrap_or_default();
        let author = fields.take("author").unwrap_or_default();
        let depends = fields.needs("depends");
        let conflicts = fields.needs("conflicts");
        let load_after = fields.ids("load_after");
        let load_before = fields.ids("load_before");
        let script: Option<String> = fields.take("script");
        if !script.as_deref().is_none_or(is_path) {
            fields.wrong.push(Mistake::Field("script"));
        }
        let plugin: Option<String> = fields.take("plugin");
        if !plugin.as_deref().is_none_or(is_path) {
            fields.wrong.push(Mistake::Field("plugin"));
        }
        let mut permissions = BTreeSet::new();
        for wanted in fields.list::<String>("permissions") {
            match Permission::ALL.into_iter().find(|one| one.name() == wanted) {
                Some(known) => drop(permissions.insert(known)),
                None => fields.wrong.push(Mistake::Permission(wanted)),
            }
        }
        match (id, version, rowl_api) {
            (Some(id), Some(version), Some(rowl_api)) if fields.wrong.is_empty() => Ok(Self {
                id,
                version,
                rowl_api,
                game,
                name,
                about,
                author,
                depends,
                conflicts,
                load_after,
                load_before,
                permissions,
                script,
                plugin,
            }),
            _ => Err(fields.wrong),
        }
    }

    /// Its name in the first of these languages that it has, or in any, or else its id.
    pub fn title(&self, languages: &[String]) -> &str {
        said(&self.name, languages).unwrap_or(&self.id)
    }

    /// What it says about itself, in the same way.
    pub fn text(&self, languages: &[String]) -> &str {
        said(&self.about, languages).unwrap_or_default()
    }
}

fn said<'a>(texts: &'a BTreeMap<String, String>, languages: &[String]) -> Option<&'a str> {
    let filled = |text: &&String| !text.trim().is_empty();
    // `tr` is good for `tr-TR`.
    let short = |language: &str| language.split(['-', '_']).next().map(str::to_owned);
    let own = |language: &String| {
        let short = short(language).and_then(|short| texts.get(&short));
        texts.get(language).filter(filled).or(short.filter(filled))
    };
    let first = languages.iter().find_map(own);
    let english = || texts.get("en").filter(filled);
    let any = || texts.values().find(filled);
    first.or_else(english).or_else(any).map(String::as_str)
}
