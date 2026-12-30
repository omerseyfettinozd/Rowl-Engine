//! Small projects for the tests.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rowl_audio::{Order, Playhead, Silence, Speaker, Speakers};
use rowl_game::{Files, GameError};
use rowl_platform::{MemoryStorage, Storage};
use rowl_render::{Gpu, GpuWish, RenderError};
use rowl_stage::{Canvas, Play, Setup, Sheet, Surface};
use rowl_util::Id;
use serde_json::{Value as Json, json};

pub fn id(name: &str) -> Id {
    let space: Id = "3f9c2e8a-5d41-4b7e-9a60-1c2d3e4f5a6b".parse().unwrap();
    Id::v5(space, name)
}

pub fn object(scene: &str, name: &str, components: &[(&str, Json)]) -> Json {
    let components: Vec<Json> = components
        .iter()
        .map(|(kind, data)| {
            let id = id(&format!("{scene}/{name}/{kind}")).to_string();
            json!({"id": id, "type": format!("rowl.{kind}"), "data": data})
        })
        .collect();
    json!({"id": id(&format!("{scene}/{name}")).to_string(), "name": name, "components": components})
}

#[allow(dead_code)]
pub fn line(scene: &str) -> Json {
    let id = id(&format!("{scene}/line")).to_string();
    let lines = json!({"lines": [{"content_id": id, "text": "."}]});
    object(scene, "dialogue", &[("dialogue", lines)])
}

pub fn scene(name: &str, objects: &[Json], next: &[&str]) -> (String, Json) {
    let next: Vec<Json> = next
        .iter()
        .map(|to| json!({"id": id(&format!("{name}>{to}")).to_string(), "to": id(to).to_string()}))
        .collect();
    let scene = json!({"format": "rowl.scene/1", "id": id(name).to_string(), "title": name,
        "chapter": id("chapter").to_string(), "objects": objects, "flow": {"next": next}});
    (format!("chapters/c/{name}.scene.json"), scene)
}

/// A folder that goes away with the test.
pub struct Folder(pub PathBuf);

impl Folder {
    /// Adds a file.
    #[allow(dead_code)]
    pub fn write(&self, path: &str, json: Json) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, json.to_string()).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn project(test: &str, scenes: Vec<(String, Json)>) -> Folder {
    let name = format!("rowl-player-{test}-{}", Id::new_v7());
    let folder = Folder(std::env::temp_dir().join(name));
    let start = id("a").to_string();
    let mut files = scenes;
    files.push((
        "project.rowl.json".into(),
        json!({"format": "rowl.project/1", "id": id("game").to_string(), "name": "Two words",
            "version": "1", "start_scene": start, "resolution": [1280, 720], "revision": 0}),
    ));
    files.push((
        "chapters/c/chapter.json".into(),
        json!({"format": "rowl.chapter/1", "id": id("chapter").to_string(), "title": "c",
            "start_scene": start, "order": 0}),
    ));
    for (path, json) in files {
        folder.write(&path, json);
    }
    folder
}

/// Writes down what should be heard, and is as far in the music as the test wants.
#[derive(Clone, Debug, Default)]
pub struct Notes(Arc<Mutex<Page>>);

type Page = (Vec<Order>, Option<Playhead>, Option<Speakers>, bool);

#[allow(dead_code)]
impl Notes {
    /// What was ordered since the last call.
    pub fn take(&self) -> Vec<Order> {
        std::mem::take(&mut self.0.lock().unwrap().0)
    }

    pub fn put(&self, playhead: Option<Playhead>) {
        self.0.lock().unwrap().1 = playhead;
    }

    pub fn speak(&self, speaks: bool) {
        self.0.lock().unwrap().3 = speaks;
    }

    pub fn plug(&self, speakers: Option<Speakers>) {
        self.0.lock().unwrap().2 = speakers;
    }
}

impl Speaker for Notes {
    fn order(&mut self, order: Order) {
        self.0.lock().unwrap().0.push(order);
    }

    fn playhead(&self) -> Option<Playhead> {
        self.0.lock().unwrap().1.clone()
    }

    fn speakers(&self) -> Option<Speakers> {
        self.0.lock().unwrap().2.clone()
    }

    fn speaks(&self) -> bool {
        self.0.lock().unwrap().3
    }
}

#[allow(dead_code)]
pub fn start(
    folder: &Folder,
    saves: &Arc<MemoryStorage>,
    scene: Option<Id>,
) -> Result<Play, GameError> {
    start_with(folder, saves, scene, Box::new(Silence))
}

pub fn start_with(
    folder: &Folder,
    saves: &Arc<MemoryStorage>,
    scene: Option<Id>,
    speaker: Box<dyn Speaker>,
) -> Result<Play, GameError> {
    let saves: Arc<dyn Storage> = Arc::clone(saves) as _;
    Play::start(Setup {
        languages: Vec::new(),
        files: Files::open(&folder.0)?.with_own_mods()?,
        saves,
        store: None,
        mods: None,
        device: Id::new_v7(),
        scene,
        speaker: Box::new(|_| speaker),
    })
}

/// A window without a screen.
#[derive(Default)]
#[allow(dead_code)]
pub struct Wall(pub Sheet);

impl Surface for Wall {
    fn size(&self) -> [u32; 2] {
        [320, 180]
    }
    fn scale(&self) -> f64 {
        1.0
    }
    fn held(&self) -> bool {
        false
    }
    fn redraw(&self) {}
    fn fullscreen(&self) -> bool {
        false
    }
    fn set_fullscreen(&self, _: bool) {}
    fn open(&self, _: &GpuWish) -> Result<(Gpu, Canvas), RenderError> {
        Canvas::open_memory(self.size(), self.0.clone())
    }
    fn again(&self, _: &Gpu) -> Result<Canvas, RenderError> {
        Ok(Canvas::memory(self.size(), self.0.clone()))
    }
}
