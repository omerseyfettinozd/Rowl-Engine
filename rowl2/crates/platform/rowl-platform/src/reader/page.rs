//! The way to the program that reads the screen, in a browser: what is on the canvas is there once
//! more as parts of the page, which nobody sees.

use std::collections::BTreeMap;

use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlInputElement};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};

use super::{Ask, Part, PartKind, Told, Wanted};
use crate::window::Sent;

/// Not seen and not in the way of a finger, but there for who asks the page.
const UNSEEN: &str = "position:fixed;margin:0;padding:0;border:0;opacity:0;overflow:hidden;\
    pointer-events:none;";
/// Sliders tell and take whole parts of a hundred.
const WHOLE: f64 = 100.0;

/// A part of the page and what was last written into it.
struct Shown {
    part: Part,
    element: Element,
    /// It lives as long as the element can call it.
    _press: Closure<dyn FnMut()>,
}

pub(crate) struct Reader {
    document: Document,
    /// Holds the parts.
    home: Element,
    /// What is read by itself is written here.
    voice: Element,
    door: EventLoopProxy<Sent>,
    parts: BTreeMap<u64, Shown>,
    order: Vec<u64>,
    said: BTreeMap<u64, String>,
    at: Option<u64>,
}

fn element(document: &Document, name: &str, style: &str) -> Result<Element, JsValue> {
    let element = document.create_element(name)?;
    element.set_attribute("style", &format!("{UNSEEN}{style}"))?;
    Ok(element)
}

impl Reader {
    pub(crate) fn open(
        _: &ActiveEventLoop,
        _: &winit::window::Window,
        door: &EventLoopProxy<Sent>,
    ) -> Option<Self> {
        let made = || {
            let document = web_sys::window().and_then(|window| window.document());
            let document = document.ok_or(JsValue::NULL)?;
            let home = element(&document, "div", "inset:0")?;
            let voice = element(&document, "div", "left:0;top:0;width:1px;height:1px")?;
            voice.set_attribute("aria-live", "polite")?;
            let body = document.body().ok_or(JsValue::NULL)?;
            body.append_child(&home)?;
            body.append_child(&voice)?;
            Ok::<_, JsValue>((document, home, voice))
        };
        let (document, home, voice) = made()
            .inspect_err(|error| tracing::warn!("the screen cannot be read aloud: {error:?}"))
            .ok()?;
        Some(Self {
            document,
            home,
            voice,
            door: door.clone(),
            parts: BTreeMap::new(),
            order: Vec::new(),
            said: BTreeMap::new(),
            at: None,
        })
    }

    pub(crate) fn see(&mut self, _: &winit::window::Window, _: &WindowEvent) {}

    /// Tells what there is. A page is never told whether somebody listens.
    pub(crate) fn tell(&mut self, told: impl FnOnce() -> Told) {
        if let Err(error) = self.write(told()) {
            tracing::warn!("the screen cannot be read aloud: {error:?}");
        }
    }

    fn write(&mut self, told: Told) -> Result<(), JsValue> {
        self.speak(&told)?;
        // Two parts with one number would leave one behind that nobody takes away.
        let mut order: Vec<u64> = Vec::with_capacity(told.parts.len());
        let mut new = false;
        let mut before = std::mem::take(&mut self.parts);
        for part in told.parts {
            let id = part.id;
            if order.contains(&id) {
                continue;
            }
            order.push(id);
            let shown = match before.remove(&id) {
                Some(own) if own.part == part => own,
                Some(own) if same_element(own.part.kind, part.kind) => {
                    dress(&own.element, &part)?;
                    Shown { part, ..own }
                }
                old => {
                    if let Some(old) = old {
                        old.element.remove();
                    }
                    new = true;
                    self.make(part)?
                }
            };
            self.parts.insert(id, shown);
        }
        // Whoever reads loses the place when a part is taken out and put in again.
        if new || order != self.order {
            for own in before.values() {
                own.element.remove();
            }
            let mut last = None;
            for id in &order {
                let Some(own) = self.parts.get(id) else {
                    continue;
                };
                let next = match &last {
                    None => self.home.first_child(),
                    Some(last) => web_sys::Node::next_sibling(last),
                };
                let node: &web_sys::Node = own.element.as_ref();
                if next.as_ref() != Some(node) {
                    self.home.insert_before(node, next.as_ref())?;
                }
                last = Some(node.clone());
            }
            self.order = order;
        }
        Ok(())
    }

    /// What is new and read by itself, and where the keys are now.
    fn speak(&mut self, told: &Told) -> Result<(), JsValue> {
        let live = told.parts.iter().filter(|part| part.live);
        let now: BTreeMap<u64, String> = live.map(|part| (part.id, part.name.clone())).collect();
        let mut new: Vec<&str> = Vec::new();
        for part in &told.parts {
            let is_new = part.live && self.said.get(&part.id) != Some(&part.name);
            let is_there = told.at == Some(part.id) && self.at != told.at;
            if is_new || is_there {
                new.push(&part.name);
            }
        }
        if !new.is_empty() {
            if !told.language.is_empty() {
                self.voice.set_attribute("lang", &told.language)?;
                self.home.set_attribute("lang", &told.language)?;
            }
            // The same words once more are read only when they are in something new.
            let words = self.document.create_element("p")?;
            words.set_text_content(Some(&new.join("\n")));
            while let Some(old) = self.voice.first_child() {
                self.voice.remove_child(&old)?;
            }
            self.voice.append_child(&words)?;
        }
        (self.said, self.at) = (now, told.at);
        Ok(())
    }

    fn make(&self, part: Part) -> Result<Shown, JsValue> {
        let name = match part.kind {
            PartKind::Slider(_) => "input",
            PartKind::Text | PartKind::Image | PartKind::Meter(_) => "div",
            PartKind::Page | PartKind::Button | PartKind::Check(_) => "button",
        };
        let element = self.document.create_element(name)?;
        // The keys belong to the game.
        element.set_attribute("tabindex", "-1")?;
        if let Some(slider) = element.dyn_ref::<HtmlInputElement>() {
            slider.set_type("range");
            slider.set_max("100");
        }
        let (door, own, id) = (self.door.clone(), element.clone(), part.id);
        let press = Closure::new(move || {
            let what = match own.dyn_ref::<HtmlInputElement>() {
                Some(slider) => Wanted::Put((slider.value_as_number() / WHOLE) as f32),
                None => Wanted::Press,
            };
            door.send_event(Sent::Ask(Ask { part: id, what })).ok();
        });
        let event = if name == "input" { "change" } else { "click" };
        let does = !matches!(
            part.kind,
            PartKind::Text | PartKind::Image | PartKind::Meter(_)
        );
        if does {
            element.add_event_listener_with_callback(event, press.as_ref().unchecked_ref())?;
        }
        dress(&element, &part)?;
        Ok(Shown {
            part,
            element,
            _press: press,
        })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.home.remove();
        self.voice.remove();
    }
}

fn same_element(one: PartKind, other: PartKind) -> bool {
    std::mem::discriminant(&one) == std::mem::discriminant(&other)
}

/// Writes down what a part is now.
fn dress(element: &Element, part: &Part) -> Result<(), JsValue> {
    let density = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
    let [x, y, w, h] = part.area.map(|side| f64::from(side) / density);
    let place = format!("{UNSEEN}left:{x}px;top:{y}px;width:{w}px;height:{h}px");
    element.set_attribute("style", &place)?;
    let whole = |at: f32| (f64::from(at) * WHOLE).round().to_string();
    match part.kind {
        PartKind::Text | PartKind::Page => element.set_text_content(Some(&part.name)),
        _ => element.set_attribute("aria-label", &part.name)?,
    }
    match part.kind {
        PartKind::Image => element.set_attribute("role", "img")?,
        PartKind::Check(on) => {
            element.set_attribute("role", "checkbox")?;
            element.set_attribute("aria-checked", if on { "true" } else { "false" })?;
        }
        PartKind::Meter(at) => {
            element.set_attribute("role", "meter")?;
            element.set_attribute("aria-valuenow", &whole(at))?;
        }
        PartKind::Slider(at) => {
            if let Some(slider) = element.dyn_ref::<HtmlInputElement>() {
                slider.set_value(&whole(at));
            }
        }
        PartKind::Text | PartKind::Page | PartKind::Button => {}
    }
    element.set_attribute("aria-description", &part.about)?;
    let shut = if part.enabled { "false" } else { "true" };
    element.set_attribute("aria-disabled", shut)
}
