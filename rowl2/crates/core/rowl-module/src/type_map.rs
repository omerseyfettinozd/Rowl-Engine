use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

/// State that modules keep besides the scene, one value per Rust type.
#[derive(Debug, Default)]
pub struct Resources(HashMap<TypeId, Box<dyn Any + Send + Sync>>);

impl Resources {
    /// Puts a value in, replacing the one of the same type.
    pub fn insert<T: Send + Sync + 'static>(&mut self, value: T) {
        self.0.insert(TypeId::of::<T>(), Box::new(value));
    }

    /// The value of this type.
    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.0.get(&TypeId::of::<T>())?.downcast_ref()
    }

    /// The value of this type, to change.
    pub fn get_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.0.get_mut(&TypeId::of::<T>())?.downcast_mut()
    }
}

/// Implementations of traits that one module offers and others use.
#[derive(Debug, Default)]
pub struct Services(HashMap<TypeId, Box<dyn Any + Send + Sync>>);

impl Services {
    /// `false` when the service exists already.
    pub(crate) fn insert<S: ?Sized + Send + Sync + 'static>(&mut self, service: Arc<S>) -> bool {
        let key = TypeId::of::<S>();
        let free = !self.0.contains_key(&key);
        if free {
            self.0.insert(key, Box::new(service));
        }
        free
    }

    pub(crate) fn has(&self, key: TypeId) -> bool {
        self.0.contains_key(&key)
    }

    /// The implementation, such as `get::<dyn TextCatalog>()`.
    pub fn get<S: ?Sized + Send + Sync + 'static>(&self) -> Option<Arc<S>> {
        let service: &Arc<S> = self.0.get(&TypeId::of::<S>())?.downcast_ref()?;
        Some(Arc::clone(service))
    }
}
