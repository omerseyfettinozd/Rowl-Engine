/// A kind of file, identified by its format text; project files also by their path.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Kind {
    /// The root project document.
    Project,
    /// A chapter document.
    Chapter,
    /// A scene document.
    Scene,
    /// A locale document.
    Locale,
    /// The redirects document.
    Redirects,
    /// The variables document.
    Variables,
    /// A character document.
    Character,
    /// A style document.
    Style,
    /// A screen document.
    Screen,
    /// The theme document.
    Theme,
    /// The achievements document.
    Achievements,
    /// The document of what a player can carry.
    Items,
    /// The document of the conversations on a phone.
    Chats,
    /// The gallery document.
    Gallery,
    /// The music room document.
    MusicRoom,
    /// The document of the ends of the story.
    Endings,
    /// The editor layout document.
    EditorLayout,
    /// `schemas/<name>.json`
    ComponentSchema,
    /// `save-<n>.json`, written by the player's game and not part of the project
    Save,
    /// `player-profile.json`, likewise
    Profile,
}

impl Kind {
    /// Every kind of file.
    pub const ALL: &'static [Kind] = &[
        Kind::Project,
        Kind::Chapter,
        Kind::Scene,
        Kind::Locale,
        Kind::Redirects,
        Kind::Variables,
        Kind::Character,
        Kind::Style,
        Kind::Screen,
        Kind::Theme,
        Kind::Achievements,
        Kind::Items,
        Kind::Chats,
        Kind::Gallery,
        Kind::MusicRoom,
        Kind::Endings,
        Kind::EditorLayout,
        Kind::ComponentSchema,
        Kind::Save,
        Kind::Profile,
    ];

    /// Returns the kind name used in the format text.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Project => "project",
            Kind::Chapter => "chapter",
            Kind::Scene => "scene",
            Kind::Locale => "locale",
            Kind::Redirects => "redirects",
            Kind::Variables => "variables",
            Kind::Character => "character",
            Kind::Style => "style",
            Kind::Screen => "screen",
            Kind::Theme => "theme",
            Kind::Achievements => "achievements",
            Kind::Items => "items",
            Kind::Chats => "chats",
            Kind::Gallery => "gallery",
            Kind::MusicRoom => "music-room",
            Kind::Endings => "endings",
            Kind::EditorLayout => "editor-layout",
            Kind::ComponentSchema => "component-schema",
            Kind::Save => "save",
            Kind::Profile => "player-profile",
        }
    }

    /// Returns the supported format version for this kind.
    pub fn version(self) -> u32 {
        1
    }

    /// Starts every format text.
    pub(crate) const PREFIX: &'static str = "rowl.";

    /// The text of the `format` field.
    pub(crate) fn format_text(self) -> String {
        format!("{}{}/{}", Self::PREFIX, self.name(), self.version())
    }
}

/// Returns whether one path segment can name a project directory or file stem.
fn valid_segment(segment: &str) -> bool {
    !segment.is_empty() && segment != "." && segment != ".."
}

/// Returns the nonempty stem before a required suffix in one path segment.
fn suffix_stem<'a>(segment: &'a str, suffix: &str) -> Option<&'a str> {
    segment
        .strip_suffix(suffix)
        .filter(|stem| valid_segment(stem))
}

/// Returns the kind of the project file at a project-relative path.
///
/// Everything else is `None`, also `.rowl/sync/`, where a future online service keeps its state:
/// it must never end up in the content files.
pub fn kind_of_path(path: &str) -> Option<Kind> {
    match path {
        "project.rowl.json" => return Some(Kind::Project),
        "redirects.json" => return Some(Kind::Redirects),
        "variables.json" => return Some(Kind::Variables),
        ".rowl-editor/layout.json" => return Some(Kind::EditorLayout),
        _ => {}
    }
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["chapters", chapter, "chapter.json"] if valid_segment(chapter) => Some(Kind::Chapter),
        ["chapters", chapter, file] if valid_segment(chapter) => {
            suffix_stem(file, ".scene.json").map(|_| Kind::Scene)
        }
        ["characters", file] => suffix_stem(file, ".character.json").map(|_| Kind::Character),
        ["styles", file] => suffix_stem(file, ".style.json").map(|_| Kind::Style),
        ["ui", "theme.json"] => Some(Kind::Theme),
        ["ui", file] => suffix_stem(file, ".screen.json").map(|_| Kind::Screen),
        ["locales", file] => suffix_stem(file, ".json").map(|_| Kind::Locale),
        ["schemas", file] => suffix_stem(file, ".json").map(|_| Kind::ComponentSchema),
        ["extras", "achievements.json"] => Some(Kind::Achievements),
        ["extras", "items.json"] => Some(Kind::Items),
        ["extras", "chats.json"] => Some(Kind::Chats),
        ["extras", "gallery.json"] => Some(Kind::Gallery),
        ["extras", "music-room.json"] => Some(Kind::MusicRoom),
        ["extras", "endings.json"] => Some(Kind::Endings),
        _ => None,
    }
}
