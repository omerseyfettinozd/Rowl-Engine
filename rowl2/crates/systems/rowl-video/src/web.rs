//! A video that plays in a browser, which unpacks it itself: a `<video>` that nobody sees is drawn
//! on a canvas, and its pixels are read.

use std::fmt;
use std::time::Duration;

use js_sys::{Array, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, BlobPropertyBag, CanvasRenderingContext2d, HtmlCanvasElement};
use web_sys::{HtmlVideoElement, Url};

use crate::Frame;
use crate::file::Film;

/// Seconds that it may be somewhere else before it is told to go there.
const APART: f64 = 0.15;
/// Seconds until somebody looks again whether there is another picture.
const SOON: f64 = 1.0 / 60.0;
/// `HAVE_CURRENT_DATA`: there is a picture.
const THERE: u16 = 2;

/// A video that plays.
pub struct Reel {
    film: Film,
    again: bool,
    video: HtmlVideoElement,
    canvas: HtmlCanvasElement,
    pen: CanvasRenderingContext2d,
    address: String,
    frame: Frame,
    /// The time in the video of the picture that was read last.
    read: Option<f64>,
    time: f64,
    /// Where it is on its way to.
    asked: Option<f64>,
    told: bool,
}

impl fmt::Debug for Reel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reel")
            .field("film", &self.film)
            .field("time", &self.time)
            .finish_non_exhaustive()
    }
}

fn why(error: JsValue) -> String {
    let error = error.dyn_into::<js_sys::Error>().map(|own| own.message());
    error.map_or_else(|_| "the browser refuses it".to_owned(), String::from)
}

impl Reel {
    /// Begins to unpack, from a time on. With `again` the video begins anew at its end.
    pub fn new(film: Film, again: bool, from: f64) -> Result<Self, String> {
        let window = web_sys::window().ok_or("there is no window")?;
        let document = window.document().ok_or("there is no document")?;
        let make = |name: &str| document.create_element(name).map_err(why);
        let video: HtmlVideoElement = make("video")?.unchecked_into();
        let canvas: HtmlCanvasElement = make("canvas")?.unchecked_into();
        if video
            .can_play_type("video/webm; codecs=\"av01.0.08M.08\"")
            .is_empty()
        {
            return Err("this browser cannot show AV1".to_owned());
        }
        // The pixels are always read, so the card has nothing to do with it.
        let options = Object::new();
        Reflect::set(&options, &"willReadFrequently".into(), &true.into()).map_err(why)?;
        let pen = canvas.get_context_with_context_options("2d", &options);
        let pen = pen.map_err(why)?.ok_or("there is no canvas")?;

        let kind = BlobPropertyBag::new();
        kind.set_type("video/webm");
        let parts = Array::of1(&Uint8Array::from(film.file.as_slice()));
        let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &kind).map_err(why)?;
        let address = Url::create_object_url_with_blob(&blob).map_err(why)?;
        // Its sound comes from elsewhere, and a silent one may begin by itself.
        video.set_muted(true);
        video.set_loop(again);
        let _ = video.set_attribute("playsinline", "");
        video.set_src(&address);
        let [wide, high] = film.size;
        canvas.set_width(wide);
        canvas.set_height(high * if film.clear { 2 } else { 1 });
        let mut reel = Self {
            film,
            again,
            video,
            canvas,
            pen: pen.unchecked_into(),
            address,
            frame: Frame::default(),
            read: None,
            time: from,
            asked: None,
            told: false,
        };
        // The browser has a copy.
        reel.film.file = Vec::new();
        reel.go(from);
        Ok(reel)
    }

    /// What is played.
    pub fn film(&self) -> &Film {
        &self.film
    }

    /// Whether the video begins anew at its end from now on.
    pub fn set_again(&mut self, again: bool) {
        self.again = again;
        self.video.set_loop(again);
    }

    fn go(&mut self, time: f64) {
        let within = match self.again {
            true => time.rem_euclid(self.film.seconds),
            false => time.clamp(0.0, self.film.seconds - 1e-3),
        };
        self.video.set_current_time(within);
        self.asked = Some(within);
    }

    /// Goes to a time and gives the picture that is seen then, if it is another one than before.
    /// Nobody can wait in a browser, so the one before stays until the next is ready.
    pub fn show(&mut self, time: f64, _: Duration) -> Option<&mut Frame> {
        let moves = time > self.time;
        self.time = time;
        let within = match self.again {
            true => time.rem_euclid(self.film.seconds),
            false => time.clamp(0.0, self.film.seconds - 1e-3),
        };
        if self.video.ready_state() < THERE {
            return None;
        }
        let ends = !self.again && time >= self.film.seconds;
        if !self.video.seeking() {
            let apart = (self.video.current_time() - within).abs();
            // One side may have begun again already.
            let apart = match self.again {
                true => apart.min(self.film.seconds - apart),
                false => apart,
            };
            if apart > APART && self.asked != Some(within) {
                self.go(within);
            } else if apart <= APART {
                self.asked = None;
            }
        }
        if moves && !ends && self.video.paused() {
            // A page that was never touched may refuse; then it goes on by jumps.
            if let Ok(begun) = self.video.play() {
                let nothing = wasm_bindgen::closure::Closure::<dyn FnMut(JsValue)>::new(|_| {});
                let _ = begun.catch(&nothing);
                nothing.forget();
            }
        } else if (!moves || ends) && !self.video.paused() {
            let _ = self.video.pause();
        }
        let now = self.video.current_time();
        if self.read == Some(now) || self.video.seeking() {
            return None;
        }
        self.look()?;
        self.read = Some(now);
        Some(&mut self.frame)
    }

    fn look(&mut self) -> Option<()> {
        let (wide, high) = (self.canvas.width(), self.canvas.height());
        let (x, y) = (f64::from(wide), f64::from(high));
        self.pen
            .draw_image_with_html_video_element_and_dw_and_dh(&self.video, 0.0, 0.0, x, y)
            .ok()?;
        let pixels = self.pen.get_image_data(0.0, 0.0, x, y).ok()?.data();
        let half = pixels.len() / 2;
        self.frame.size = self.film.size;
        self.frame.rgba.clear();
        if self.film.clear {
            let (color, solid) = pixels.split_at(half);
            let both = color
                .as_chunks::<4>()
                .0
                .iter()
                .zip(solid.as_chunks::<4>().0);
            self.frame.rgba.extend(both.flat_map(|(color, solid)| {
                let solid = u32::from(solid[1]);
                let part = |part: u8| ((u32::from(part) * solid + 127) / 255) as u8;
                [part(color[0]), part(color[1]), part(color[2]), solid as u8]
            }));
        } else {
            self.frame.rgba.extend_from_slice(&pixels);
        }
        Some(())
    }

    /// In how many seconds there may be another picture. `None` if this one stays.
    pub fn next(&self) -> Option<f64> {
        let ends = !self.again && self.time >= self.film.seconds && self.read.is_some();
        (!ends && self.video.error().is_none()).then_some(SOON)
    }

    /// Why nothing more can be seen, told once.
    pub fn problem(&mut self) -> Option<String> {
        if self.told {
            return None;
        }
        let error = self.video.error()?;
        self.told = true;
        Some(format!("the browser cannot show it: {}", error.message()))
    }
}

impl Drop for Reel {
    fn drop(&mut self) {
        let _ = self.video.pause();
        let _ = self.video.remove_attribute("src");
        self.video.load();
        let _ = Url::revoke_object_url(&self.address);
    }
}
