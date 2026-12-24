//! The speakers of a browser, and what it has instead of threads.
//!
//! The mixer runs between everything else that the page does, and hands blocks to the part of the
//! browser that plays them. How many are ready before they are heard is up to `speaker.js`.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::time::Duration;

use js_sys::{Float32Array, Function, Promise, Reflect, global};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::desk::Desk;
use crate::output::{Message, Report, Speakers};

/// Left and right.
const CHANNELS: usize = 2;

#[wasm_bindgen(module = "/src/speaker.js")]
extern "C" {
    type Speaker;
    /// `fill` gives so many frames, and `told` gets the seconds until a sound is heard and how
    /// often there was none in time.
    #[wasm_bindgen(constructor, catch)]
    fn new(
        fill: &Closure<dyn FnMut(u32) -> Float32Array>,
        told: &Closure<dyn FnMut(f64, f64)>,
    ) -> Result<Speaker, JsValue>;
    #[wasm_bindgen(method, getter)]
    fn rate(this: &Speaker) -> f64;
    #[wasm_bindgen(method)]
    fn rest(this: &Speaker, rest: bool);
    #[wasm_bindgen(method)]
    fn close(this: &Speaker);
}

pub(crate) struct Stream {
    speaker: Speaker,
    _fill: Closure<dyn FnMut(u32) -> Float32Array>,
    _told: Closure<dyn FnMut(f64, f64)>,
}

impl Stream {
    pub(crate) fn rest(&self, rest: bool) -> Result<(), String> {
        self.speaker.rest(rest);
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.speaker.close();
    }
}

/// The page tells when it has other speakers by going on with them, so nothing is ever lost.
pub(crate) fn open(
    desk: &mut Desk,
    report: &Arc<Report>,
    _: (&Sender<Message>, u64),
) -> Result<Stream, String> {
    let mixer = Rc::new(Cell::new(None));
    let mut sound = Vec::new();
    let fill = {
        let mixer = Rc::clone(&mixer);
        move |frames: u32| {
            sound.clear();
            sound.resize(frames as usize * CHANNELS, 0.0);
            if let Some(mut found) = mixer.take() {
                crate::mixer::Mixer::render(&mut found, &mut sound, CHANNELS);
                mixer.set(Some(found));
            }
            Float32Array::from(sound.as_slice())
        }
    };
    let fill = Closure::<dyn FnMut(u32) -> Float32Array>::new(fill);
    let told = {
        let report = Arc::clone(report);
        move |latency: f64, late: f64| {
            let latency = Duration::try_from_secs_f64(latency).unwrap_or_default();
            let latency = latency.as_nanos() as u64;
            report.latency_ns.store(latency, Ordering::Relaxed);
            report.late.store(late as u64, Ordering::Relaxed);
        }
    };
    let told = Closure::<dyn FnMut(f64, f64)>::new(told);
    let speaker = Speaker::new(&fill, &told).map_err(|error| format!("{error:?}"))?;
    let rate = speaker.rate() as u32;
    mixer.set(Some(desk.connect(rate, Arc::clone(&report.numbers))));
    report.set(Some(Speakers {
        name: String::new(),
        rate,
        latency: Duration::ZERO,
        bluetooth: None,
    }));
    Ok(Stream {
        speaker,
        _fill: fill,
        _told: told,
    })
}

/// Lets the browser do other things for a while.
pub(crate) async fn sleep(time: Duration) -> Result<(), JsValue> {
    let set = Reflect::get(&global(), &"setTimeout".into())?;
    let set: Function = set.dyn_into()?;
    let wait = JsValue::from_f64(time.as_secs_f64() * 1000.0);
    let done = Promise::new(&mut |done, _| {
        let _ = set.call2(&global(), &done, &wait);
    });
    JsFuture::from(done).await.map(drop)
}
