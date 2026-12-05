//! Köprü denemesinin ortak sahne modeli. Üç aday (csbindgen, cbindgen+elle, uniffi)
//! aynı çekirdeği çağırır; ölçülen fark yalnız sınır katmanıdır.

use serde_json::Value;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeError {
    NotFound(String),
    InvalidJson(String),
    ObjectNotFound(u64),
    FieldNotFound(String),
    InvalidHandle,
    InvalidUtf8,
}

impl BridgeError {
    pub fn code(&self) -> i32 {
        match self {
            BridgeError::NotFound(_) => 1,
            BridgeError::InvalidJson(_) => 2,
            BridgeError::ObjectNotFound(_) => 3,
            BridgeError::FieldNotFound(_) => 4,
            BridgeError::InvalidHandle => 5,
            BridgeError::InvalidUtf8 => 6,
        }
    }
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BridgeError::NotFound(p) => write!(f, "sahne bulunamadı: {p}"),
            BridgeError::InvalidJson(e) => write!(f, "geçersiz JSON: {e}"),
            BridgeError::ObjectNotFound(id) => write!(f, "nesne yok: {id}"),
            BridgeError::FieldNotFound(n) => write!(f, "alan yok: {n}"),
            BridgeError::InvalidHandle => write!(f, "geçersiz tutamak"),
            BridgeError::InvalidUtf8 => write!(f, "geçersiz UTF-8"),
        }
    }
}

impl std::error::Error for BridgeError {}

/// "Alan değişti" olayı dinleyicisi: (nesne, bileşen, alan, json).
pub type Listener = Arc<dyn Fn(u64, &str, &str, &str) + Send + Sync>;

type Fields = HashMap<String, Value>;
type Components = HashMap<String, Fields>;

pub struct Scene {
    pub path: String,
    objects: HashMap<u64, Components>,
    listeners: Vec<(u64, Listener)>,
    next_sub: u64,
}

impl Scene {
    pub fn open(path: &str) -> Result<Scene, BridgeError> {
        let text =
            std::fs::read_to_string(path).map_err(|_| BridgeError::NotFound(path.to_owned()))?;
        let root: Value =
            serde_json::from_str(&text).map_err(|e| BridgeError::InvalidJson(e.to_string()))?;
        let mut objects = HashMap::new();
        for obj in root["objects"].as_array().into_iter().flatten() {
            let id = obj["id"].as_u64().ok_or_else(|| BridgeError::InvalidJson("id".into()))?;
            let mut comps = Components::new();
            if let Some(map) = obj["components"].as_object() {
                for (cname, cval) in map {
                    let fields = cval
                        .as_object()
                        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                        .unwrap_or_default();
                    comps.insert(cname.clone(), fields);
                }
            }
            objects.insert(id, comps);
        }
        Ok(Scene { path: path.to_owned(), objects, listeners: Vec::new(), next_sub: 1 })
    }

    pub fn set_field(
        &mut self,
        object_id: u64,
        component: &str,
        field: &str,
        json: &str,
    ) -> Result<(), BridgeError> {
        let value: Value =
            serde_json::from_str(json).map_err(|e| BridgeError::InvalidJson(e.to_string()))?;
        let comps = self.objects.get_mut(&object_id).ok_or(BridgeError::ObjectNotFound(object_id))?;
        // Bileşen yoksa açılır; alan anahtarı yalnız ilk yazımda ayrılır.
        let fields = match comps.get_mut(component) {
            Some(f) => f,
            None => comps.entry(component.to_owned()).or_default(),
        };
        match fields.get_mut(field) {
            Some(slot) => *slot = value,
            None => {
                fields.insert(field.to_owned(), value);
            }
        }
        Ok(())
    }

    /// Alanı JSON olarak `out` içine yazar (çağıran tamponu yeniden kullanabilsin diye).
    pub fn get_field_into(
        &self,
        object_id: u64,
        component: &str,
        field: &str,
        out: &mut Vec<u8>,
    ) -> Result<(), BridgeError> {
        let comps = self.objects.get(&object_id).ok_or(BridgeError::ObjectNotFound(object_id))?;
        let value = comps
            .get(component)
            .and_then(|f| f.get(field))
            .ok_or_else(|| BridgeError::FieldNotFound(format!("{component}.{field}")))?;
        out.clear();
        serde_json::to_writer(&mut *out, value).expect("Value her zaman yazılır");
        Ok(())
    }

    pub fn get_field(&self, object_id: u64, component: &str, field: &str) -> Result<String, BridgeError> {
        let mut buf = Vec::new();
        self.get_field_into(object_id, component, field, &mut buf)?;
        Ok(String::from_utf8(buf).expect("serde_json UTF-8 yazar"))
    }

    pub fn subscribe(&mut self, listener: Listener) -> u64 {
        let id = self.next_sub;
        self.next_sub += 1;
        self.listeners.push((id, listener));
        id
    }

    pub fn unsubscribe(&mut self, id: u64) -> bool {
        let before = self.listeners.len();
        self.listeners.retain(|(i, _)| *i != id);
        before != self.listeners.len()
    }

    /// Dinleyicilerin kopyası: kilit bırakıldıktan sonra çağrılsın diye
    /// (dinleyici köprüye geri çağırırsa kilitlenme olmasın).
    pub fn listeners(&self) -> Vec<Listener> {
        self.listeners.iter().map(|(_, l)| l.clone()).collect()
    }

    pub fn has_listeners(&self) -> bool {
        !self.listeners.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        Scene::open(concat!(env!("CARGO_MANIFEST_DIR"), "/../testdata/scene.json")).unwrap()
    }

    #[test]
    fn set_get_roundtrip() {
        let mut s = scene();
        s.set_field(1, "Transform", "x", "42").unwrap();
        assert_eq!(s.get_field(1, "Transform", "x").unwrap(), "42");
        assert_eq!(s.get_field(2, "Text", "value").unwrap(), "\"Merhaba\"");
    }

    #[test]
    fn errors() {
        let mut s = scene();
        assert_eq!(s.set_field(9, "T", "x", "1"), Err(BridgeError::ObjectNotFound(9)));
        assert!(matches!(s.set_field(1, "T", "x", "{"), Err(BridgeError::InvalidJson(_))));
        assert!(matches!(Scene::open("/yok"), Err(BridgeError::NotFound(_))));
    }
}
