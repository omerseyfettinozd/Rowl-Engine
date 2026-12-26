//! The game in the page.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use rowl_platform::reader::Told;
use rowl_platform::window::{Next, Window, WindowApp, WindowInput};
use rowl_render::{Gpu, GpuWish, RenderError};
use rowl_stage::{Canvas, Player, Surface};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    type Answer;
    #[wasm_bindgen(js_namespace = globalThis, js_name = matchMedia)]
    fn ask(query: &str) -> Answer;
    #[wasm_bindgen(method, getter)]
    fn matches(this: &Answer) -> bool;
}

type Over = Box<dyn FnOnce(bool)>;
type Opened = Result<(Gpu, Canvas), RenderError>;

/// What the page wants from the game, and when it is over.
#[derive(Default)]
pub(crate) struct Wishes {
    /// Whether somebody can see the page.
    pub(crate) hidden: Cell<bool>,
    /// Gets `true` when the game has to start anew, as after the graphics card was lost.
    pub(crate) over: RefCell<Option<Over>>,
}

/// A browser opens the graphics card only later, so that is there before the game asks.
struct Place<'a> {
    window: &'a Window,
    card: Cell<Option<(Gpu, Canvas)>>,
}

impl<'a> Place<'a> {
    fn new(window: &'a Window) -> Self {
        let card = Cell::new(None);
        Self { window, card }
    }
}

impl Surface for Place<'_> {
    fn size(&self) -> [u32; 2] {
        self.window.size()
    }

    fn scale(&self) -> f64 {
        self.window.scale()
    }

    fn held(&self) -> bool {
        ask("(hover: none) and (pointer: coarse)").matches()
    }

    fn redraw(&self) {
        self.window.redraw();
    }

    fn fullscreen(&self) -> bool {
        self.window.fullscreen()
    }

    fn set_fullscreen(&self, on: bool) {
        self.window.set_fullscreen(on);
    }

    fn before_show(&self) {
        self.window.before_show();
    }

    fn open(&self, _: &GpuWish) -> Opened {
        let gone = || RenderError::NoGpu("the graphics card is gone".to_owned());
        self.card.take().ok_or_else(gone)
    }

    fn again(&self, gpu: &Gpu) -> Result<Canvas, RenderError> {
        gpu.screen(self.window.handle(), self.window.size())
            .map(Canvas::Screen)
    }
}

pub(crate) struct Page {
    player: Rc<RefCell<Player>>,
    wishes: Rc<Wishes>,
    /// The graphics card as soon as it is there.
    card: Rc<Cell<Option<Opened>>>,
    /// The player has it.
    open: bool,
    held: bool,
}

impl Page {
    pub(crate) fn new(player: Rc<RefCell<Player>>, wishes: Rc<Wishes>) -> Self {
        Self {
            player,
            wishes,
            card: Rc::default(),
            open: false,
            held: false,
        }
    }
}

impl WindowApp for Page {
    fn opened(&mut self, window: &Window) {
        let (handle, size) = (window.handle(), window.size());
        let card = Rc::clone(&self.card);
        wasm_bindgen_futures::spawn_local(async move {
            let opened = Gpu::for_window(handle.clone(), size, &GpuWish::default()).await;
            card.set(Some(
                opened.map(|(gpu, screen)| (gpu, Canvas::Screen(screen))),
            ));
            handle.redraw();
        });
    }

    fn closed(&mut self) {
        self.open = false;
        self.player.borrow_mut().closed();
    }

    fn input(&mut self, window: &Window, now: Duration, input: WindowInput) {
        if self.open {
            let place = Place::new(window);
            self.player.borrow_mut().input(&place, now, input);
        }
    }

    fn update(&mut self, window: &Window, now: Duration) -> Next {
        let mut player = self.player.borrow_mut();
        let place = Place::new(window);
        if let Some(card) = self.card.take() {
            match card {
                Ok(card) => {
                    place.card.set(Some(card));
                    player.opened(&place);
                    // The page may have got its size while the card was opened.
                    player.input(&place, now, WindowInput::Resized);
                    self.open = true;
                }
                Err(error) => {
                    tracing::error!("{error}");
                    if let Some(over) = self.wishes.over.take() {
                        over(true);
                    }
                    return Next::End;
                }
            }
        }
        if !self.open {
            return Next::Wait;
        }
        let hidden = self.wishes.hidden.get();
        if hidden != self.held {
            self.held = hidden;
            player.hold(&place, hidden, now);
        }
        let next = player.update(&place, now);
        if next == Next::End
            && let Some(over) = self.wishes.over.take()
        {
            over(player.gave_up());
        }
        next
    }

    fn draw(&mut self, window: &Window) {
        if self.open {
            self.player.borrow_mut().draw(&Place::new(window));
        }
    }

    fn told(&mut self, window: &Window) -> Told {
        match self.open {
            true => self.player.borrow_mut().told(&Place::new(window)),
            false => Told::default(),
        }
    }
}
