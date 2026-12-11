use std::collections::HashMap;

use flecs_ecs::prelude::*;

use crate::common;
use crate::model::*;

// flecs kendi derive makrosunu ister; ortak türler bevy için türetildiğinden burada sarmalanır.
#[derive(Component, Clone)]
struct FTransform(common::Transform);
#[derive(Component, Clone)]
struct FSprite(common::Sprite);
#[derive(Component, Clone)]
struct FDialogue(common::Dialogue);
#[derive(Component, Clone)]
struct FChoice(serde_json::Value);
#[derive(Component, Clone, Copy)]
struct FVelocity([f32; 2]);
#[derive(Component, Clone)]
struct FMeta(common::ObjMeta);
/// Mod bileşeni: (FDyn, <tür varlığı>) çifti. Tür, çalışırken oluşturulan bir varlıktır.
#[derive(Component, Clone)]
struct FDyn(serde_json::Value);

pub struct FlecsBackend {
    world: World,
    kinds: HashMap<String, Entity>,
}

impl FlecsBackend {
    pub fn new() -> Self {
        let world = World::new();
        world.component::<FTransform>();
        world.component::<FSprite>();
        world.component::<FDialogue>();
        world.component::<FChoice>();
        world.component::<FVelocity>();
        world.component::<FMeta>();
        world.component::<FDyn>();
        Self { world, kinds: HashMap::new() }
    }
}

impl common::Backend for FlecsBackend {
    fn name(&self) -> &'static str {
        "flecs_ecs 0.2.2 (flecs C çekirdeği)"
    }

    fn register_dynamic(&mut self, schema: &DynSchema) {
        let e = self.world.entity_named(&schema.kind.replace('.', "_")).id();
        self.kinds.insert(schema.kind.clone(), e);
    }

    fn load(&mut self, scene: &Scene) {
        for (order, o) in scene.objects.iter().enumerate() {
            let mut e = self.world.entity().set(FMeta(common::ObjMeta {
                order: order as u32,
                id: o.id.clone(),
                name: o.name.clone(),
                active: o.active,
                slots: common::slots_of(&o.components),
            }));
            for c in &o.components {
                e = match c.kind.as_str() {
                    "rowl.transform" => e.set(FTransform(serde_json::from_value(c.data.clone()).unwrap())),
                    "rowl.sprite" => e.set(FSprite(serde_json::from_value(c.data.clone()).unwrap())),
                    "rowl.dialogue" => e.set(FDialogue(serde_json::from_value(c.data.clone()).unwrap())),
                    "rowl.choice" => e.set(FChoice(c.data.clone())),
                    other => e.set_first(FDyn(c.data.clone()), *self.kinds.get(other).expect("kayıtsız tür")),
                };
            }
        }
    }

    fn save(&mut self, title: &str, id: &str) -> Scene {
        let mut metas: Vec<(Entity, common::ObjMeta)> = Vec::new();
        self.world.each_entity::<&FMeta>(|e, m| metas.push((e.id(), m.0.clone())));
        metas.sort_by_key(|(_, m)| m.order);
        let mut objects = Vec::with_capacity(metas.len());
        for (eid, m) in metas {
            let e = self.world.entity_from_id(eid);
            let comps = m
                .slots
                .iter()
                .map(|s| {
                    let data = match s.kind.as_str() {
                        "rowl.transform" => e.get::<&FTransform>(|t| serde_json::to_value(&t.0).unwrap()),
                        "rowl.sprite" => e.get::<&FSprite>(|t| serde_json::to_value(&t.0).unwrap()),
                        "rowl.dialogue" => e.get::<&FDialogue>(|t| serde_json::to_value(&t.0).unwrap()),
                        "rowl.choice" => e.get::<&FChoice>(|t| t.0.clone()),
                        other => {
                            let k = self.kinds[other];
                            let p = e.get_first_untyped::<FDyn>(k) as *const FDyn;
                            // SAFETY: (FDyn, k) çifti yalnız `set_first(FDyn(..), k)` ile yazılır.
                            unsafe { (*p).0.clone() }
                        }
                    };
                    ComponentData { id: s.id.clone(), kind: s.kind.clone(), enabled: s.enabled, data }
                })
                .collect();
            objects.push(Object { id: m.id, name: m.name, active: m.active, components: comps });
        }
        Scene { format: "rowl.scene/1".into(), id: id.into(), title: title.into(), objects }
    }

    fn clear(&mut self) {
        let mut ids = Vec::new();
        self.world.each_entity::<&FMeta>(|e, _| ids.push(e.id()));
        self.world.each_entity::<&FVelocity>(|e, _| ids.push(e.id()));
        for id in ids {
            self.world.entity_from_id(id).destruct();
        }
    }

    fn spawn_movers(&mut self, n: usize) {
        for i in 0..n {
            self.world
                .entity()
                .set(FTransform(common::Transform { position: [i as f32, 0.0], size: [1.0, 1.0], scale: 1.0, rotation: 0.0, layer: 0 }))
                .set(FVelocity([1.0, 0.5]));
        }
    }

    fn tick_movers(&mut self) {
        self.world.each::<(&mut FTransform, &FVelocity)>(|(t, v)| {
            t.0.position[0] += v.0[0];
            t.0.position[1] += v.0[1];
        });
    }

    fn bump_dynamic(&mut self, kind: &str) -> usize {
        let k = self.kinds[kind];
        let q = self.world.query::<()>().with((FDyn::id(), k)).build();
        let mut n = 0;
        q.each_entity(|e, _| {
            let p = e.get_first_untyped_mut::<FDyn>(k) as *mut FDyn;
            // SAFETY: (FDyn, k) çifti yalnız `set_first(FDyn(..), k)` ile yazılır.
            let d = unsafe { &mut *p };
            if let Some(x) = d.0.get_mut("intensity") {
                *x = serde_json::json!(x.as_f64().unwrap_or(0.0) + 0.1);
            }
            n += 1;
        });
        n
    }

    fn safety_note(&self) -> &'static str {
        "çekirdek C (~40k satır) güvenli Rust dışında; bağlayıcıda 2 ek unsafe (çift verisini okuma)"
    }
}
