//! Serde types faithful to docs/design/veri-modeli.md (scene -> object ->
//! component -> fields, save file with variables/state/trail/history).
//!
//! Representation note: postcard is not self-describing and explicitly does
//! not support internally tagged enums (see postcard de/deserializer.rs), nor
//! untagged enums / deserialize_any. The same types must round-trip in all
//! five formats, so component payloads use one flat struct whose optional
//! fields are only populated for the matching component "type", and variable
//! values use the default externally tagged enum representation. Field names
//! and meanings are exactly those of the design document.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub format: String,
    pub id: String,
    pub title: String,
    pub chapter: String,
    pub objects: Vec<SceneObject>,
    pub flow: Flow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneObject {
    pub id: String,
    pub name: String,
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub components: Vec<Component>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub enabled: bool,
    pub data: ComponentData,
}

/// Flat union of all builtin component payloads from veri-modeli.md section 6.
/// Only the fields belonging to the component "type" are Some; the rest stay
/// None and are skipped in text formats and encoded as None in binary ones.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ComponentData {
    // rowl.transform
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[i32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[i32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<i64>,
    // rowl.sprite
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
    // rowl.dialogue (scalars first so TOML tables stay valid)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typewriter_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_advance: Option<bool>,
    // rowl.character
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    // rowl.music and rowl.sound
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looping: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    // nested tables last: dialogue style, then arrays of tables
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<DialogueStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<DialogueLine>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<ChoiceOption>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ops: Option<Vec<VarOp>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DialogueStyle {
    pub font_size: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DialogueLine {
    pub content_id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceOption {
    pub id: String,
    pub content_id: String,
    pub text: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_false: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_hint: Option<String>,
    #[serde(default)]
    pub always: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarOp {
    pub var: String,
    pub op: String,
    pub value: VariableValue,
}

/// Typed variable value (veri-modeli.md section 8). External tagging is the
/// only representation postcard can read back; see the module note above.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VariableValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    List(Vec<String>),
    Map(BTreeMap<String, i64>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    pub next: Vec<FlowEdge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowEdge {
    pub id: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

/// variables.json (veri-modeli.md section 8). Generated so that save-file
/// variable ids come from the same declarations; not benchmarked on its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariablesFile {
    pub format: String,
    pub variables: Vec<VariableDecl>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariableDecl {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(rename = "default")]
    pub default_value: VariableValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
}

/// Save file (veri-modeli.md section 9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFile {
    pub format: String,
    pub game_id: String,
    pub game_version: String,
    pub saved_at: String,
    pub playtime_s: f64,
    pub label: SaveLabel,
    pub position: SavePosition,
    pub variables: BTreeMap<String, VariableValue>,
    pub state: BTreeMap<String, ComponentState>,
    pub audio: SaveAudio,
    pub trail: Vec<String>,
    pub history: Vec<HistoryEntry>,
    pub rollback: Vec<RollbackStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveLabel {
    pub chapter: String,
    pub scene: String,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavePosition {
    pub scene: String,
    pub line: String,
    pub line_index: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveAudio {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<SaveMusic>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveMusic {
    pub asset: String,
    pub position_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub scene: String,
    pub line: String,
}

/// One rollback step: only the changed variables and component states
/// (veri-modeli.md section 9, rollback paragraph).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollbackStep {
    pub variables: BTreeMap<String, VariableValue>,
    pub state: BTreeMap<String, ComponentState>,
}
