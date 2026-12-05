//! Aday (c): uniffi + NordSecurity/uniffi-bindgen-cs. Aynı 5 işlev, nesne yönelimli biçimde.

use bridge_core::{BridgeError as CoreError, Scene as CoreScene};
use std::sync::{Arc, Mutex};

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum BridgeError {
    #[error("{message}")]
    Failed { code: i32, message: String },
}

impl From<CoreError> for BridgeError {
    fn from(e: CoreError) -> Self {
        BridgeError::Failed { code: e.code(), message: e.to_string() }
    }
}

#[uniffi::export(with_foreign)]
pub trait FieldListener: Send + Sync {
    fn on_field_changed(&self, object_id: u64, component: String, field: String, json: String);
}

#[derive(uniffi::Object)]
pub struct Scene {
    inner: Mutex<CoreScene>,
}

#[uniffi::export]
pub fn noop(x: u64) -> u64 {
    x.wrapping_add(1)
}

#[uniffi::export]
impl Scene {
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Arc<Self>, BridgeError> {
        Ok(Arc::new(Scene { inner: Mutex::new(CoreScene::open(&path)?) }))
    }

    pub fn set_field(
        &self,
        object_id: u64,
        component: String,
        field: String,
        json: String,
    ) -> Result<(), BridgeError> {
        let listeners = {
            let mut s = self.inner.lock().unwrap();
            s.set_field(object_id, &component, &field, &json)?;
            if s.has_listeners() { s.listeners() } else { Vec::new() }
        };
        for l in listeners {
            l(object_id, &component, &field, &json);
        }
        Ok(())
    }

    pub fn get_field(&self, object_id: u64, component: String, field: String) -> Result<String, BridgeError> {
        Ok(self.inner.lock().unwrap().get_field(object_id, &component, &field)?)
    }

    pub fn subscribe(&self, listener: Arc<dyn FieldListener>) -> u64 {
        self.inner.lock().unwrap().subscribe(Arc::new(move |o, c: &str, f: &str, j: &str| {
            listener.on_field_changed(o, c.to_owned(), f.to_owned(), j.to_owned())
        }))
    }

    pub fn unsubscribe(&self, id: u64) -> bool {
        self.inner.lock().unwrap().unsubscribe(id)
    }
}
