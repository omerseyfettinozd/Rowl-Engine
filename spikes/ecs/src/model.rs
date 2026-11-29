//! K1 sahne modeli (docs/design/veri-modeli.md §5) — denemede kullanılan alt küme.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub format: String,
    pub id: String,
    pub title: String,
    pub objects: Vec<Object>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub components: Vec<ComponentData>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentData {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub enabled: bool,
    pub data: Value,
}

/// Çalışırken (mod tarafından) kaydedilen bileşen türü: şemadan gelir.
#[derive(Clone, Debug)]
pub struct DynSchema {
    pub kind: String,
    pub fields: Vec<String>,
}

fn uuidish(seed: u64) -> String {
    // Deterministik, UUID biçimli kimlik (deneme için yeterli).
    let h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    format!(
        "{:08x}-{:04x}-7{:03x}-8{:03x}-{:012x}",
        (h >> 32) as u32,
        (h >> 16) as u16,
        (h >> 4) as u16 & 0xfff,
        h as u16 & 0xfff,
        h & 0xffff_ffff_ffff
    )
}

/// `objects` nesneli bir sahne üretir. Karışım: arka plan, karakterler, diyalog+seçim,
/// ve her 4 nesneden birinde bir mod bileşeni (`acme.weather`).
pub fn generate_scene(seed: u64, objects: usize) -> Scene {
    let mut objs = Vec::with_capacity(objects);
    let mut n = seed * 1_000_000;
    let mut next = || {
        n += 1;
        uuidish(n)
    };
    for i in 0..objects {
        let mut comps = vec![ComponentData {
            id: next(),
            kind: "rowl.transform".into(),
            enabled: true,
            data: json!({"position": [i as f32 * 3.0, 340.0], "size": [360.0, 540.0], "scale": 1.0, "rotation": 0.0, "layer": i % 8}),
        }];
        match i % 4 {
            0 | 1 => comps.push(ComponentData {
                id: next(),
                kind: "rowl.sprite".into(),
                enabled: true,
                data: json!({"image": format!("asset:images/char_{i}.png"), "fit": "contain"}),
            }),
            2 => {
                comps.push(ComponentData {
                    id: next(),
                    kind: "rowl.dialogue".into(),
                    enabled: true,
                    data: json!({"speaker": "Evelyn", "lines": [{"content_id": next(), "text": "Şafak vadinin üstünde sökerken iki yol uzanıyor önünde."}], "typewriter_enabled": true, "text_speed": 30, "auto_advance": false}),
                });
                comps.push(ComponentData {
                    id: next(),
                    kind: "rowl.choice".into(),
                    enabled: true,
                    data: json!({"options": [{"id": next(), "label": "go_meadow", "text": "Çayıra git", "to": next()}, {"id": next(), "label": "go_ridge", "text": "Sırta tırman", "to": next()}]}),
                });
            }
            _ => comps.push(ComponentData {
                id: next(),
                kind: "acme.weather".into(),
                enabled: true,
                data: json!({"kind": "rain", "intensity": 0.5, "wind": [1.0, 0.2]}),
            }),
        }
        objs.push(Object { id: next(), name: format!("Nesne {i}"), active: i % 17 != 0, components: comps });
    }
    Scene { format: "rowl.scene/1".into(), id: uuidish(seed), title: format!("Sahne {seed}"), objects: objs }
}

pub fn weather_schema() -> DynSchema {
    DynSchema { kind: "acme.weather".into(), fields: vec!["kind".into(), "intensity".into(), "wind".into()] }
}
