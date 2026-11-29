use std::collections::HashMap;

use crate::common::*;
use crate::model::*;

/// hecs çalışırken yeni bileşen *türü* kaydedemez (TypeId gerekir). Mod bileşenleri
/// nesne başına tek bir torbada (`DynBag`) tutulur; sorgu tür bazında değil, torba taranarak yapılır.
struct DynBag(Vec<(u16, serde_json::Value)>);

pub struct HecsBackend {
    world: hecs::World,
    kinds: HashMap<String, u16>,
}

impl HecsBackend {
    pub fn new() -> Self {
        Self { world: hecs::World::new(), kinds: HashMap::new() }
    }
}

impl Backend for HecsBackend {
    fn name(&self) -> &'static str {
        "hecs 0.11.2"
    }

    fn register_dynamic(&mut self, schema: &DynSchema) {
        let n = self.kinds.len() as u16;
        self.kinds.insert(schema.kind.clone(), n);
    }

    fn load(&mut self, scene: &Scene) {
        for (order, o) in scene.objects.iter().enumerate() {
            let mut b = hecs::EntityBuilder::new();
            b.add(ObjMeta { order: order as u32, id: o.id.clone(), name: o.name.clone(), active: o.active, slots: slots_of(&o.components) });
            let mut bag = Vec::new();
            for c in &o.components {
                match c.kind.as_str() {
                    "rowl.transform" => {
                        b.add(serde_json::from_value::<Transform>(c.data.clone()).unwrap());
                    }
                    "rowl.sprite" => {
                        b.add(serde_json::from_value::<Sprite>(c.data.clone()).unwrap());
                    }
                    "rowl.dialogue" => {
                        b.add(serde_json::from_value::<Dialogue>(c.data.clone()).unwrap());
                    }
                    "rowl.choice" => {
                        b.add(Choice(c.data.clone()));
                    }
                    other => bag.push((*self.kinds.get(other).expect("kayıtsız tür"), c.data.clone())),
                }
            }
            if !bag.is_empty() {
                b.add(DynBag(bag));
            }
            self.world.spawn(b.build());
        }
    }

    fn save(&mut self, title: &str, id: &str) -> Scene {
        let mut metas: Vec<(hecs::Entity, ObjMeta)> = self.world.query::<(hecs::Entity, &ObjMeta)>().iter().map(|(e, m)| (e, m.clone())).collect();
        metas.sort_by_key(|(_, m)| m.order);
        let mut objects = Vec::with_capacity(metas.len());
        for (e, m) in metas {
            let er = self.world.entity(e).unwrap();
            let comps = m
                .slots
                .iter()
                .map(|s| {
                    let data = match s.kind.as_str() {
                        "rowl.transform" => serde_json::to_value(&*er.get::<&Transform>().unwrap()).unwrap(),
                        "rowl.sprite" => serde_json::to_value(&*er.get::<&Sprite>().unwrap()).unwrap(),
                        "rowl.dialogue" => serde_json::to_value(&*er.get::<&Dialogue>().unwrap()).unwrap(),
                        "rowl.choice" => er.get::<&Choice>().unwrap().0.clone(),
                        other => {
                            let k = self.kinds[other];
                            er.get::<&DynBag>().unwrap().0.iter().find(|(kk, _)| *kk == k).unwrap().1.clone()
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
        self.world.clear();
    }

    fn spawn_movers(&mut self, n: usize) {
        self.world.spawn_batch((0..n).map(|i| {
            (Transform { position: [i as f32, 0.0], size: [1.0, 1.0], scale: 1.0, rotation: 0.0, layer: 0 }, Velocity([1.0, 0.5]))
        }));
    }

    fn tick_movers(&mut self) {
        for (t, v) in self.world.query_mut::<(&mut Transform, &Velocity)>() {
            t.position[0] += v.0[0];
            t.position[1] += v.0[1];
        }
    }

    fn bump_dynamic(&mut self, kind: &str) -> usize {
        let k = self.kinds[kind];
        let mut n = 0;
        for bag in self.world.query_mut::<&mut DynBag>() {
            for (kk, v) in bag.0.iter_mut() {
                if *kk == k {
                    if let Some(x) = v.get_mut("intensity") {
                        *x = serde_json::json!(x.as_f64().unwrap_or(0.0) + 0.1);
                    }
                    n += 1;
                }
            }
        }
        n
    }

    fn safety_note(&self) -> &'static str {
        "unsafe yok; ama mod bileşenleri gerçek tür değil (torba) — tür bazlı sorgu/değişiklik takibi yok"
    }
}
