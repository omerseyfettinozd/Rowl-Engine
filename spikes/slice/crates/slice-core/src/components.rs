//! ECS components and the story-state resource (ADR 0002, oyun-dongusu.md).
//!
//! Scene objects become entities on scene entry; these components live on them.
//! Story progress lives in the `StoryState` resource inside the same `World`.

use crate::expr;
use crate::project::{ChoiceOptionDef, DialogueLine, VarOp};
use std::collections::HashSet;

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct Transform {
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub layer: u32,
}

impl Default for Transform {
    fn default() -> Self {
        Self { position: [0.0, 0.0], size: [0.0, 0.0], scale: 1.0, rotation: 0.0, layer: 0 }
    }
}

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct Sprite {
    pub image: String,
    pub fit: String,
    pub flip_x: bool,
    pub tint: [f32; 4],
}

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct Dialogue {
    pub speaker: Option<String>,
    pub lines: Vec<DialogueLine>,
}

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct Choice {
    pub options: Vec<ChoiceOptionDef>,
}

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct Music {
    pub asset: String,
    pub looped: bool,
    pub volume: f32,
}

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct SetVariables {
    pub ops: Vec<VarOp>,
}

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct ScriptRef {
    pub file: String,
}

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct CharacterRef {
    pub definition: String,
}

#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct ObjMeta {
    pub order: u32,
    pub id: String,
    pub name: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    pub scene: String,
    pub line: String,
}

/// Story progress resource: current scene, line index, variables (aligned with
/// `Project.vars`), trail, read-line set, playtime and visited history.
#[derive(bevy_ecs::resource::Resource)]
pub struct StoryState {
    pub scene_id: String,
    pub line_index: usize,
    pub vars: Vec<expr::Value>,
    pub trail: Vec<String>,
    pub read_lines: HashSet<String>,
    pub history: Vec<HistoryEntry>,
    pub playtime_s: f64,
    pub ended: bool,
}
