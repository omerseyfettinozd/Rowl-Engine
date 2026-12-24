//! What the page calls.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use js_sys::{Array, Function};
use rowl_audio::{Audio, Read, Speaker};
use rowl_game::{Files, Shelf, ShelfRules};
use rowl_platform::Storage;
use rowl_platform::window::{WindowSettings, run};
use rowl_render::GpuWish;
use rowl_stage::{Play, Player, Setup};
use wasm_bindgen::prelude::*;

use crate::kept::Kept;
use crate::page::{Page, Wishes};
use crate::{console, native};

#[wasm_bindgen]
extern "C" {
    /// C++ asks for the time when it starts, and the answer goes into the memory.
    #[wasm_bindgen(js_namespace = globalThis, js_name = __rowlMemory)]
    fn give_memory(memory: JsValue);
}

#[wasm_bindgen(start)]
fn start() {
    give_memory(wasm_bindgen::memory());
    native::start();
    console::open();
}

fn told(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

/// A package that was read.
#[wasm_bindgen]
pub struct Game {
    files: Files,
    id: String,
    name: String,
}

#[wasm_bindgen]
impl Game {
    /// Reads a package.
    #[wasm_bindgen(constructor)]
    pub fn new(package: Vec<u8>) -> Result<Game, JsError> {
        let files = Files::package(package);
        let files = files.map_err(told)?;
        let project = files.project().map_err(told)?;
        let (id, name) = (project.id.to_string(), project.name);
        Ok(Self { files, id, name })
    }

    /// Belongs to this game alone, whatever it is called.
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.id.clone()
    }

    /// What the author calls it.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// Plays it, in a canvas at the end of the page.
    ///
    /// `kept` has the files of the last times as pairs of a path and a content, `keep` gets every
    /// change, and `over` is told when the player left, with `true` when the game has to start
    /// anew instead.
    pub fn play(
        self,
        languages: Vec<String>,
        kept: &Array,
        keep: Function,
        over: Function,
    ) -> Result<Running, JsError> {
        let (saves, device) = Kept::open(kept, keep);
        let saves: Arc<dyn Storage> = Arc::new(saves);
        let files = self.files;
        // Only those that came with the game: a page gets no others.
        let shelf = Shelf::open(Arc::clone(&saves), &files, ShelfRules::default());
        let shelf = Arc::new(shelf.map_err(told)?);
        let setup = move || Setup {
            languages: languages.clone(),
            files: files.clone(),
            saves: Arc::clone(&saves),
            store: None,
            mods: Some(Arc::clone(&shelf)),
            device,
            scene: None,
            speaker: Box::new(|read: Read| Box::new(Audio::open(read)) as Box<dyn Speaker>),
        };
        let reopen = Box::new(move || Play::open(setup()));
        let player = Player::with_title(reopen, GpuWish::default()).map_err(told)?;
        let settings = WindowSettings {
            title: player.title().to_owned(),
            size: [1280.0, 720.0],
            fullscreen: false,
            ..WindowSettings::default()
        };
        let player = Rc::new(RefCell::new(player));
        let wishes = Rc::new(Wishes::default());
        *wishes.over.borrow_mut() = Some(Box::new(move |again| {
            let _ = over.call1(&JsValue::UNDEFINED, &again.into());
        }));
        let page = Page::new(Rc::clone(&player), Rc::clone(&wishes));
        run(settings, page).map_err(told)?;
        Ok(Running { player, wishes })
    }
}

/// A game that is played.
#[wasm_bindgen]
pub struct Running {
    player: Rc<RefCell<Player>>,
    wishes: Rc<Wishes>,
}

#[wasm_bindgen]
impl Running {
    /// Whether somebody can see the page. What was reached is kept when nobody can: a phone may
    /// end the page without a word.
    pub fn seen(&self, now: bool) {
        self.wishes.hidden.set(!now);
        // The game is busy when this comes out of itself; then it goes on anyway.
        if let Ok(mut player) = self.player.try_borrow_mut() {
            // A page that nobody sees is not drawn, so it would hear of this too late.
            player.rest(!now);
            if !now {
                player.save_for_later();
            }
        }
    }
}
