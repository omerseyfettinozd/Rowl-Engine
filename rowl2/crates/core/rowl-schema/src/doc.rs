use rowl_util::Id;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::error::Category;

use crate::component::ComponentSchema;
use crate::docs::{
    Achievements, Chapter, Character, Chats, EditorLayout, Endings, Gallery, Items, Locale,
    MusicRoom, Project, Redirects, Scene, Screen, Style, Theme, Variables,
};
use crate::error::DocError;
use crate::kinds::Kind;

pub(crate) const FORMAT_KEY: &str = "format";

/// The content of one project file.
pub trait Document: Sized {
    /// The kind this type reads and writes.
    const KIND: Kind;

    /// Reads a file of this kind; unknown fields are kept.
    fn from_json(bytes: &[u8]) -> Result<Self, DocError>;

    /// Writes the canonical form: equal documents give equal bytes.
    ///
    /// NaN and infinite numbers, which only code can create, are written as `null`.
    fn to_json(&self) -> Vec<u8>;
}

macro_rules! project_file {
    ($($kind:ident)*) => {
        /// The content of a project file of any kind.
        #[derive(Clone, Debug, PartialEq)]
        #[allow(missing_docs, reason = "each variant is named after its document")]
        pub enum ProjectFile {
            $( $kind($kind), )*
        }

        impl ProjectFile {
            /// Returns the kind of this file.
            pub fn kind(&self) -> Kind {
                match self {
                    $( ProjectFile::$kind(_) => Kind::$kind, )*
                }
            }

            /// Reads a file of the given kind.
            pub fn from_json(kind: Kind, bytes: &[u8]) -> Result<Self, DocError> {
                match kind {
                    $( Kind::$kind => $kind::from_json(bytes).map(ProjectFile::$kind), )*
                    Kind::Save | Kind::Profile => Err(DocError::BadFormat {
                        message: format!("`{}` is not a project file", kind.name()),
                    }),
                }
            }

            /// Writes the canonical form, see [`Document::to_json`].
            pub fn to_json(&self) -> Vec<u8> {
                match self {
                    $( ProjectFile::$kind(document) => document.to_json(), )*
                }
            }
        }
    };
}

project_file! {
    Project Chapter Scene Locale Redirects Variables Character Style Screen Theme Achievements
    Items Chats Gallery MusicRoom Endings EditorLayout ComponentSchema
}

impl ProjectFile {
    /// The id of the thing the whole file describes, if it has one.
    pub(crate) fn own_id(&self) -> Option<Id> {
        match self {
            ProjectFile::Chapter(file) => Some(file.id),
            ProjectFile::Scene(file) => Some(file.id),
            ProjectFile::Character(file) => Some(file.id),
            ProjectFile::Style(file) => Some(file.id),
            ProjectFile::Screen(file) => Some(file.id),
            _ => None,
        }
    }

    /// Puts this file of a mod over the one at the same path. Files that are collections are
    /// merged entry by entry, so that a mod need not repeat the whole game.
    pub(crate) fn put_over(self, below: &mut ProjectFile) {
        match (self, below) {
            (ProjectFile::Variables(above), ProjectFile::Variables(below)) => {
                put_entries(above.variables, &mut below.variables, |own| own.id);
            }
            (ProjectFile::Achievements(above), ProjectFile::Achievements(below)) => {
                put_entries(above.achievements, &mut below.achievements, |own| own.id);
            }
            (ProjectFile::Items(above), ProjectFile::Items(below)) => {
                put_entries(above.items, &mut below.items, |own| own.id);
                if !above.variable.is_empty() {
                    below.variable = above.variable;
                }
            }
            (ProjectFile::Chats(above), ProjectFile::Chats(below)) => {
                put_entries(above.chats, &mut below.chats, |own| own.id);
            }
            (ProjectFile::Gallery(above), ProjectFile::Gallery(below)) => {
                put_entries(above.pictures, &mut below.pictures, |own| own.id);
            }
            (ProjectFile::MusicRoom(above), ProjectFile::MusicRoom(below)) => {
                put_entries(above.tracks, &mut below.tracks, |own| own.id);
            }
            (ProjectFile::Endings(above), ProjectFile::Endings(below)) => {
                put_entries(above.endings, &mut below.endings, |own| own.id);
            }
            (ProjectFile::Locale(above), ProjectFile::Locale(below)) => {
                below.entries.extend(above.entries);
                below.words.extend(above.words);
                if !above.name.is_empty() {
                    below.name = above.name;
                }
            }
            (ProjectFile::Redirects(above), ProjectFile::Redirects(below)) => {
                below.redirects.extend(above.redirects);
            }
            (above, below) => *below = above,
        }
    }

    /// Whether [`ProjectFile::put_over`] merges it entry by entry.
    pub(crate) fn merges(&self) -> bool {
        matches!(
            self,
            ProjectFile::Variables(_)
                | ProjectFile::Locale(_)
                | ProjectFile::Redirects(_)
                | ProjectFile::Achievements(_)
                | ProjectFile::Items(_)
                | ProjectFile::Chats(_)
                | ProjectFile::Gallery(_)
                | ProjectFile::MusicRoom(_)
                | ProjectFile::Endings(_)
        )
    }

    /// Every id the file declares, in file order.
    pub(crate) fn declared_ids(&self) -> Vec<Id> {
        match self {
            ProjectFile::Project(file) => vec![file.id],
            ProjectFile::Chapter(file) => vec![file.id],
            ProjectFile::Character(file) => vec![file.id],
            ProjectFile::Style(file) => vec![file.id],
            ProjectFile::Screen(file) => {
                let mut ids = vec![file.id];
                let mut open: Vec<_> = file.root.iter().collect();
                while let Some(node) = open.pop() {
                    ids.push(node.id);
                    open.extend(node.children.iter().rev());
                }
                ids
            }
            ProjectFile::Variables(file) => file.variables.iter().map(|v| v.id).collect(),
            ProjectFile::Scene(file) => {
                let mut ids = vec![file.id];
                for object in &file.objects {
                    ids.push(object.id);
                    ids.extend(object.components.iter().map(|component| component.id));
                }
                ids.extend(file.flow.next.iter().map(|edge| edge.id));
                ids
            }
            ProjectFile::Locale(_)
            | ProjectFile::Redirects(_)
            | ProjectFile::Theme(_)
            | ProjectFile::Achievements(_)
            | ProjectFile::Items(_)
            | ProjectFile::Chats(_)
            | ProjectFile::Gallery(_)
            | ProjectFile::MusicRoom(_)
            | ProjectFile::Endings(_)
            | ProjectFile::EditorLayout(_)
            | ProjectFile::ComponentSchema(_) => Vec::new(),
        }
    }
}

/// Entries with an id that is there take its place, and the others come after all.
fn put_entries<T>(above: Vec<T>, below: &mut Vec<T>, id: impl Fn(&T) -> Id) {
    for own in above {
        match below.iter_mut().find(|old| id(old) == id(&own)) {
            Some(old) => *old = own,
            None => below.push(own),
        }
    }
}

pub(crate) fn read_document<T: DeserializeOwned>(kind: Kind, bytes: &[u8]) -> Result<T, DocError> {
    // Some Windows editors put a byte order mark in front of UTF-8.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    check_format(kind, bytes)?;
    serde_json::from_slice(bytes).map_err(|error| match error.classify() {
        Category::Data => DocError::Invalid {
            message: message(&error),
            line: error.line(),
            column: error.column(),
        },
        _ => syntax(&error),
    })
}

pub(crate) fn write_document<T: Serialize>(document: &T) -> Vec<u8> {
    // Fails only for maps whose keys are not text, and no document has one.
    let mut text = serde_json::to_vec_pretty(document).unwrap_or_default();
    text.push(b'\n');
    text
}

/// A newer version may have changed any field, so the format is judged before the rest is read.
fn check_format(kind: Kind, bytes: &[u8]) -> Result<(), DocError> {
    #[derive(Deserialize)]
    struct Head {
        format: String,
    }
    let head: Head = serde_json::from_slice(bytes).map_err(|error| {
        // The rest of the file may still be broken JSON, and that is the better message.
        match serde_json::from_slice::<IgnoredAny>(bytes) {
            Err(broken) => syntax(&broken),
            Ok(_) => DocError::BadFormat {
                message: message(&error),
            },
        }
    })?;
    let bad = || DocError::BadFormat {
        message: format!("`{}` is not a file format", head.format),
    };
    let (name, version) = head
        .format
        .strip_prefix(Kind::PREFIX)
        .and_then(|rest| rest.rsplit_once('/'))
        .ok_or_else(bad)?;
    let found: u32 = version.parse().map_err(|_| bad())?;
    // Also refuses `0`, `01` and `+1`: one version has one spelling.
    if found == 0 || found.to_string() != version {
        return Err(bad());
    }
    if name != kind.name() {
        return Err(DocError::WrongKind {
            expected: kind,
            found: name.to_owned(),
        });
    }
    if found > kind.version() {
        return Err(DocError::NewerVersion {
            found,
            supported: kind.version(),
        });
    }
    Ok(())
}

fn syntax(error: &serde_json::Error) -> DocError {
    DocError::Syntax {
        message: message(error),
        line: error.line(),
        column: error.column(),
    }
}

/// The text without the position, which `DocError` keeps as numbers.
fn message(error: &serde_json::Error) -> String {
    let text = error.to_string();
    match text.rfind(" at line ") {
        Some(end) => text[..end].to_owned(),
        None => text,
    }
}
