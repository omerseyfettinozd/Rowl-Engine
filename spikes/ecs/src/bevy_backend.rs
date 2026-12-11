use std::collections::HashMap;

use bevy_ecs::component::{ComponentDescriptor, ComponentId};
use bevy_ecs::prelude::*;
use bevy_ecs::ptr::OwningPtr;
use bevy_ecs::world::FilteredEntityMut;

use crate::common::*;
use crate::model::*;

pub struct BevyBackend {
    world: World,
    dyn_ids: HashMap<String, ComponentId>,
}

impl BevyBackend {
    pub fn new() -> Self {
        Self { world: World::new(), dyn_ids: HashMap::new() }
    }

    /// Tek güvenlik sınırı: kaydedilen tanımlayıcı `DynData` düzenine sahip olduğundan
    /// `DynData` değeri bu kimlikle eklenebilir.
    fn insert_dyn(&mut self, e: Entity, id: ComponentId, v: DynData) {
        let mut ent = self.world.entity_mut(e);
        OwningPtr::make(v, |ptr| {
            // SAFETY: `id`, `ComponentDescriptor::new::<DynData>()` ile kaydedildi (register_dynamic).
            unsafe {
                ent.insert_by_id(id, ptr);
            }
        });
    }

    fn get_dyn(&self, e: Entity, id: ComponentId) -> Option<&DynData> {
        let r = self.world.get_entity(e).ok()?;
        let ptr = r.get_by_id(id).ok()?;
        // SAFETY: aynı gerekçe — `id` yalnız `DynData` düzeniyle kaydedilir.
        Some(unsafe { ptr.deref::<DynData>() })
    }
}

impl Backend for BevyBackend {
    fn name(&self) -> &'static str {
        "bevy_ecs 0.20.1"
    }

    fn register_dynamic(&mut self, schema: &DynSchema) {
        let id = self.world.register_component_with_descriptor(ComponentDescriptor::new::<DynData>());
        self.dyn_ids.insert(schema.kind.clone(), id);
    }

    fn load(&mut self, scene: &Scene) {
        for (order, o) in scene.objects.iter().enumerate() {
            let e = self
                .world
                .spawn(ObjMeta { order: order as u32, id: o.id.clone(), name: o.name.clone(), active: o.active, slots: slots_of(&o.components) })
                .id();
            for c in &o.components {
                match c.kind.as_str() {
                    "rowl.transform" => {
                        self.world.entity_mut(e).insert(serde_json::from_value::<Transform>(c.data.clone()).unwrap());
                    }
                    "rowl.sprite" => {
                        self.world.entity_mut(e).insert(serde_json::from_value::<Sprite>(c.data.clone()).unwrap());
                    }
                    "rowl.dialogue" => {
                        self.world.entity_mut(e).insert(serde_json::from_value::<Dialogue>(c.data.clone()).unwrap());
                    }
                    "rowl.choice" => {
                        self.world.entity_mut(e).insert(Choice(c.data.clone()));
                    }
                    other => {
                        let id = *self.dyn_ids.get(other).expect("kayıtsız bileşen türü");
                        self.insert_dyn(e, id, DynData(c.data.clone()));
                    }
                }
            }
        }
    }

    fn save(&mut self, title: &str, id: &str) -> Scene {
        let mut q = self.world.query::<(Entity, &ObjMeta)>();
        let mut metas: Vec<(Entity, ObjMeta)> = q.iter(&self.world).map(|(e, m)| (e, m.clone())).collect();
        metas.sort_by_key(|(_, m)| m.order);
        let mut objects = Vec::with_capacity(metas.len());
        for (e, m) in metas {
            let er = self.world.entity(e);
            let comps = m
                .slots
                .iter()
                .map(|s| {
                    let data = match s.kind.as_str() {
                        "rowl.transform" => serde_json::to_value(er.get::<Transform>().unwrap()).unwrap(),
                        "rowl.sprite" => serde_json::to_value(er.get::<Sprite>().unwrap()).unwrap(),
                        "rowl.dialogue" => serde_json::to_value(er.get::<Dialogue>().unwrap()).unwrap(),
                        "rowl.choice" => er.get::<Choice>().unwrap().0.clone(),
                        other => self.get_dyn(e, self.dyn_ids[other]).unwrap().0.clone(),
                    };
                    ComponentData { id: s.id.clone(), kind: s.kind.clone(), enabled: s.enabled, data }
                })
                .collect();
            objects.push(Object { id: m.id, name: m.name, active: m.active, components: comps });
        }
        Scene { format: "rowl.scene/1".into(), id: id.into(), title: title.into(), objects }
    }

    fn clear(&mut self) {
        self.world.clear_entities();
    }

    fn spawn_movers(&mut self, n: usize) {
        self.world.spawn_batch((0..n).map(|i| {
            (
                Transform { position: [i as f32, 0.0], size: [1.0, 1.0], scale: 1.0, rotation: 0.0, layer: 0 },
                Velocity([1.0, 0.5]),
            )
        }));
    }

    fn tick_movers(&mut self) {
        let mut q = self.world.query::<(&mut Transform, &Velocity)>();
        for (mut t, v) in q.iter_mut(&mut self.world) {
            t.position[0] += v.0[0];
            t.position[1] += v.0[1];
        }
    }

    fn bump_dynamic(&mut self, kind: &str) -> usize {
        let id = self.dyn_ids[kind];
        let mut q = QueryBuilder::<FilteredEntityMut>::new(&mut self.world).mut_id(id).build();
        let mut n = 0;
        for mut fe in q.iter_mut(&mut self.world) {
            let p = fe.get_mut_by_id(id).unwrap();
            // SAFETY: `id` yalnız `DynData` düzeniyle kaydedilir.
            let d = unsafe { p.into_inner().deref_mut::<DynData>() };
            if let Some(x) = d.0.get_mut("intensity") {
                *x = serde_json::json!(x.as_f64().unwrap_or(0.0) + 0.1);
            }
            n += 1;
        }
        n
    }

    fn safety_note(&self) -> &'static str {
        "3 unsafe blok, tek modülde (insert_by_id / Ptr::deref / deref_mut); geri kalanı güvenli Rust"
    }
}
