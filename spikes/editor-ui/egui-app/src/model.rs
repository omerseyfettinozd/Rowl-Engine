//! Arayüzden bağımsız model: 1000 nesne, şema, alan değerleri, geri al/yinele.

use serde::Deserialize;
use serde_json::{Map, Value};

pub const SCENES: usize = 20;
pub const PER_SCENE: usize = 50;

#[derive(Deserialize)]
pub struct Schema {
    pub groups: Vec<Group>,
}

#[derive(Deserialize)]
pub struct Group {
    pub title: String,
    pub fields: Vec<Field>,
}

#[derive(Deserialize)]
pub struct Field {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
    #[serde(default)]
    pub options: Vec<String>,
    pub default: Value,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Number,
    Bool,
    Color,
    Enum,
    Slider,
    List,
}

pub struct Object {
    pub name: String,
    pub values: Map<String, Value>,
}

struct Edit {
    object: usize,
    key: String,
    old: Value,
    new: Value,
}

pub struct Doc {
    pub schema: Schema,
    pub objects: Vec<Object>,
    pub selected: usize,
    /// Her değişiklikte artar; sahne görünümü bununla yeniden çizilir.
    pub revision: u64,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
}

impl Doc {
    pub fn new() -> Self {
        let schema: Schema = serde_json::from_str(include_str!("../../shared/schema.json")).expect("şema");
        let mut dialog = include_str!("../../shared/dialog.txt");
        // Tanı: metin uzunluğunun etkisi (setprop debug.k41.chars / K41_CHARS).
        if let Some(n) = crate::cfg("chars").and_then(|s| s.parse::<usize>().ok()) {
            dialog = &dialog[..dialog.char_indices().nth(n).map_or(dialog.len(), |(i, _)| i)];
        }
        let names = ["Karakter", "Işık", "Kapı", "Ağaç", "Müzik", "Seçim", "Metin"];
        let objects = (0..SCENES * PER_SCENE)
            .map(|i| {
                let mut values: Map<String, Value> = schema
                    .groups
                    .iter()
                    .flat_map(|g| &g.fields)
                    .map(|f| (f.key.clone(), f.default.clone()))
                    .collect();
                values.insert("dialog".into(), format!("Nesne {i}\n{dialog}").into());
                values.insert("char_x".into(), ((i * 137) % 1500).into());
                Object { name: format!("{} {}", names[i % names.len()], i + 1), values }
            })
            .collect();
        Doc { schema, objects, selected: 0, revision: 1, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn current(&self) -> &Map<String, Value> {
        &self.objects[self.selected].values
    }

    pub fn select(&mut self, i: usize) {
        if i != self.selected {
            self.selected = i;
            self.revision += 1;
            tracing::info!(target: "rowl.editor", object = i, "selection.changed");
        }
    }

    pub fn set(&mut self, key: &str, new: Value) {
        let object = self.selected;
        let old = self.objects[object].values.get(key).cloned().unwrap_or(Value::Null);
        if old == new {
            return;
        }
        self.objects[object].values.insert(key.into(), new.clone());
        self.revision += 1;
        tracing::debug!(target: "rowl.editor", object, key, "field.changed");
        // Aynı alana art arda yazma tek geri alma adımıdır.
        match self.undo.last_mut() {
            Some(e) if e.object == object && e.key == key => e.new = new,
            _ => self.undo.push(Edit { object, key: key.into(), old, new }),
        }
        self.redo.clear();
    }

    pub fn undo(&mut self) {
        if let Some(e) = self.undo.pop() {
            self.objects[e.object].values.insert(e.key.clone(), e.old.clone());
            self.selected = e.object;
            self.revision += 1;
            self.redo.push(e);
        }
    }

    pub fn redo(&mut self) {
        if let Some(e) = self.redo.pop() {
            self.objects[e.object].values.insert(e.key.clone(), e.new.clone());
            self.selected = e.object;
            self.revision += 1;
            self.undo.push(e);
        }
    }

    pub fn params(&self) -> scene::Params {
        serde_json::from_value(Value::Object(self.current().clone())).unwrap_or_default()
    }
}
