//! Üç ECS'te ortak olan, türü derleme anında bilinen yerleşik bileşenler.
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{ComponentData, DynSchema, Scene};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, bevy_ecs::component::Component)]
pub struct Transform {
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    pub layer: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, bevy_ecs::component::Component)]
pub struct Sprite {
    pub image: String,
    pub fit: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub content_id: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, bevy_ecs::component::Component)]
pub struct Dialogue {
    pub speaker: String,
    pub lines: Vec<Line>,
    pub typewriter_enabled: bool,
    pub text_speed: u32,
    pub auto_advance: bool,
}

/// Yerleşik ama denemede ayrıca türlenmeyen bileşen (ör. `rowl.choice`).
#[derive(Clone, Debug, PartialEq, bevy_ecs::component::Component)]
pub struct Choice(pub Value);

/// Hız ölçümü için hareket.
#[derive(Clone, Copy, Debug, bevy_ecs::component::Component)]
pub struct Velocity(pub [f32; 2]);

/// Nesne kimliği ve bileşen sırası: kaydederken dosyayı aynı sırayla geri yazmak için.
#[derive(Clone, Debug, bevy_ecs::component::Component)]
pub struct ObjMeta {
    pub order: u32,
    pub id: String,
    pub name: String,
    pub active: bool,
    pub slots: Vec<Slot>,
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub kind: String,
    pub id: String,
    pub enabled: bool,
}

/// Mod bileşeninin değeri (şemaya göre doğrulanmış JSON).
#[derive(Clone, Debug, PartialEq, bevy_ecs::component::Component)]
pub struct DynData(pub Value);

pub fn slots_of(comps: &[ComponentData]) -> Vec<Slot> {
    comps.iter().map(|c| Slot { kind: c.kind.clone(), id: c.id.clone(), enabled: c.enabled }).collect()
}

pub trait Backend {
    fn name(&self) -> &'static str;
    /// Mod şemasını çalışırken kaydeder.
    fn register_dynamic(&mut self, schema: &DynSchema);
    fn load(&mut self, scene: &Scene);
    fn save(&mut self, title: &str, id: &str) -> Scene;
    fn clear(&mut self);
    /// 10k nesne testi: `n` hareketli nesne oluştur.
    fn spawn_movers(&mut self, n: usize);
    /// Hareketli nesnelerin konumunu bir kez güncelle.
    fn tick_movers(&mut self);
    /// Mod bileşeni sorgusu: `kind` türlü bileşenlerin `intensity` alanını artırır, sayısını döner.
    fn bump_dynamic(&mut self, kind: &str) -> usize;
    /// Güvenli Rust dışında kalan (unsafe veya C) kod notu.
    fn safety_note(&self) -> &'static str;
}
