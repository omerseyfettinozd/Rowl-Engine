use std::collections::BTreeMap;
use std::fmt;

use rowl_util::Id;
use serde::de::{Error, IgnoredAny, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::component::ComponentSchema;
use crate::doc::{Document, FORMAT_KEY, read_document, write_document};
use crate::docs::Variables;
use crate::error::DocError;
use crate::kinds::Kind;
use crate::object::object;
use crate::project_set::ProjectSet;
use crate::types::Scope;
use crate::value::{UniqueKeys, Value, read_unique};

object! {
    /// `save-<n>.json`: one saved game.
    Save = Save {
        /// Identity of the save itself; slot numbers collide between devices.
        save_id "save_id": Id = required,
        /// The device that wrote it: a random id, never derived from the hardware.
        device_id "device_id": Id = required,
        /// [`crate::Project::id`] of the game; a save of another game is refused.
        game_id "game_id": Id = required,
        /// The author's version text at the time.
        game_version "game_version": String = or(String::new()),
        /// UTC time as `2026-11-29T18:04:11Z`.
        saved_at "saved_at": String = required,
        /// Seconds played.
        playtime_s "playtime_s": f64 = or(0.0),
        /// What the load screen shows, so that it need not open the story.
        label "label": SaveLabel = or(SaveLabel::default()),
        /// The mods it was played with, the first loaded one first.
        mods "mods": Vec<SavedMod> = omit(Vec::new()),
        /// Where the story stands.
        position "position": Position = required,
        /// Values of the `game` scope by variable id.
        variables "variables": BTreeMap<Id, Value> = map,
        /// Changed `saved` fields by component id.
        state "state": BTreeMap<Id, BTreeMap<String, Value>> = map,
        /// What was playing, by channel.
        audio "audio": BTreeMap<String, Playing> = map,
        /// Scenes visited, oldest first.
        trail "trail": Vec<Id> = or(Vec::new()),
        /// Lines shown, oldest first.
        history "history": Vec<HistoryEntry> = or(Vec::new()),
        /// Steps for going back, oldest first.
        rollback "rollback": Vec<RollbackStep> = or(Vec::new()),
        /// The game was loaded from a save that someone had edited; stays set in later saves.
        modified "modified": bool = omit(false),
        /// Keyed hash of everything else, when the game signs its saves.
        signature "signature": Option<String> = omit(None),
    }
}

object! {
    /// Texts of the load screen, in the language of the time.
    #[derive(Default)]
    SaveLabel {
        /// Chapter title.
        chapter "chapter": String = or(String::new()),
        /// Scene title.
        scene "scene": String = or(String::new()),
        /// The line on the screen.
        line "line": String = or(String::new()),
    }
}

object! {
    /// A place in the story.
    Position {
        /// Chapter of the scene; finds a way on when the scene is gone.
        chapter "chapter": Option<Id> = or(None),
        /// The scene.
        scene "scene": Id = required,
        /// Content id of the line; `None` in a scene without lines.
        line "line": Option<Id> = or(None),
        /// Position of the line, for when the line itself is gone.
        line_index "line_index": u32 = or(0),
    }
}

object! {
    /// Sound that goes on after loading.
    Playing {
        /// Such as `asset:audio/dawn.ogg`.
        asset "asset": String = required,
        /// Seconds from its start.
        position_s "position_s": f64 = or(0.0),
        /// How loud, from 0 to 1, as the scene wants it.
        gain "gain": f64 = omit(1.0),
        /// Whether it begins again at its end.
        looped "loop": bool = omit(true),
        /// Name of the filter it goes through.
        filter "filter": String = omit(String::new()),
    }
}

object! {
    /// A mod that was there when a game was saved.
    SavedMod {
        /// Its id, such as `author.mod`.
        id "id": String = required,
        /// Its version at the time.
        version "version": String = required,
    }
}

object! {
    /// A line the player has seen in this game.
    HistoryEntry {
        /// Scene of the line.
        scene "scene": Id = required,
        /// Content id of the line.
        line "line": Id = required,
    }
}

object! {
    /// `player-profile.json`: what one player keeps between saves.
    Profile = Profile {
        /// Identity of the player's profile; never an account id.
        profile_id "profile_id": Id = required,
        /// [`crate::Project::id`] of the game.
        game_id "game_id": Id = required,
        /// The player's preferences; games may add their own.
        settings "settings": BTreeMap<String, Value> = map,
        /// Content ids of the lines read in any save.
        read_lines "read_lines": Vec<Id> = or(Vec::new()),
        /// Values of the `persistent` scope by variable id.
        persistent_vars "persistent_vars": BTreeMap<Id, Value> = map,
        /// Unlocked extras by id.
        unlocked_extras "unlocked_extras": BTreeMap<Id, Unlock> = map,
        /// Achievements the store has not confirmed yet.
        pending_platform_sync "pending_platform_sync": Vec<Id> = or(Vec::new()),
    }
}

object! {
    /// When an extra was unlocked.
    Unlock {
        /// UTC time as in [`Save::saved_at`].
        unlocked_at "unlocked_at": String = required,
        /// The images of an entry of the gallery that the player has seen, if they open one by one.
        images "images": Vec<String> = omit(Vec::<String>::new()),
    }
}

object! {
    /// What one step back changes.
    RollbackStep {
        /// Where the story stood before the step.
        position "position": Position = required,
        /// Older values of the variables that changed; `null` for one that did not exist.
        variables "variables": BTreeMap<Id, Value> = omit_map,
        /// Older [`Save::state`] of the components that changed; empty for one without any.
        state "state": BTreeMap<Id, BTreeMap<String, Value>> = omit_map,
        /// What played before, by channel that changed; `null` for silence.
        audio "audio": BTreeMap<String, Option<Playing>> = omit_map,
        /// Entries that the step added to [`Save::trail`].
        trail_added "trail_added": u32 = omit(0),
        /// Entries that the step added to [`Save::history`].
        history_added "history_added": u32 = omit(0),
    }
}

/// How the scene to continue in was found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResumeVia {
    /// It is the scene of the save.
    Exact,
    /// The author named a replacement in `redirects.json`.
    Redirect,
    /// The latest scene of the trail that still exists.
    Trail,
    /// The start of the chapter.
    ChapterStart,
    /// The start of the game.
    GameStart,
}

/// Where a loaded game continues.
///
/// Enter effects never run on loading, not even in a fallback scene: the saved variables hold
/// them already. Unless `via` is `Exact`, continue at the first line and tell the player.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Resume {
    /// An existing scene.
    pub scene: Id,
    /// How it was found.
    pub via: ResumeVia,
}

impl ProjectSet {
    /// Finds the scene to continue in after the story may have changed.
    ///
    /// `None` when not even the game has a start scene.
    pub fn resume(&self, save: &Save) -> Option<Resume> {
        let at = &save.position;
        let live = |id: &Id| self.scene(*id).is_some();
        let start = |scene: Option<Id>| scene.and_then(|scene| self.resolve_scene(scene));
        let found = |scene, via| Some(Resume { scene, via });
        if live(&at.scene) {
            return found(at.scene, ResumeVia::Exact);
        }
        if let Some(scene) = self.resolve_scene(at.scene) {
            return found(scene, ResumeVia::Redirect);
        }
        if let Some(scene) = save.trail.iter().rev().copied().find(live) {
            return found(scene, ResumeVia::Trail);
        }
        let chapter = at.chapter.and_then(|id| self.chapter(id));
        if let Some(scene) = start(chapter.and_then(|chapter| chapter.start_scene)) {
            return found(scene, ResumeVia::ChapterStart);
        }
        let scene = start(self.project().and_then(|project| project.start_scene))?;
        found(scene, ResumeVia::GameStart)
    }
}

impl Position {
    /// The index to continue at among the scene's `lines` now, given by content id.
    ///
    /// Only for the scene of the save itself; 0 when there are no lines.
    pub fn line_in(&self, lines: &[Id]) -> usize {
        let same = |line: Id| lines.iter().position(|other| *other == line);
        self.line.and_then(same).unwrap_or_else(|| {
            let old = usize::try_from(self.line_index).unwrap_or(usize::MAX);
            old.min(lines.len().saturating_sub(1))
        })
    }
}

impl Variables {
    /// The values a scope starts with after loading: saved ones where they still fit or can be
    /// converted, defaults otherwise. Values of deleted variables are left out.
    pub fn restore(&self, scope: Scope, saved: &BTreeMap<Id, Value>) -> BTreeMap<Id, Value> {
        let declared = self.variables.iter().filter(|v| v.scope == scope);
        declared
            .map(|variable| {
                let old = saved.get(&variable.id);
                let kept = old.and_then(|value| variable.type_name.convert(value));
                let start = || variable.type_name.convert(&variable.default);
                let value = kept.or_else(start);
                (
                    variable.id,
                    value.unwrap_or_else(|| variable.default.clone()),
                )
            })
            .collect()
    }
}

impl ComponentSchema {
    /// The part of `data` that belongs in a save: top-level `saved` fields whose value fits.
    ///
    /// Used when saving and again when loading, because the schema may have changed in between.
    pub fn saved_part(&self, data: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
        let saved = self.fields.iter().filter(|field| field.saved);
        saved
            .filter_map(|field| Some((field, data.get(&field.name)?)))
            .filter(|(field, value)| field.accepts(value))
            .map(|(field, value)| (field.name.clone(), value.clone()))
            .collect()
    }
}
