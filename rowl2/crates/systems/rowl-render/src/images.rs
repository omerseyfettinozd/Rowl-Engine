use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use image::{ImageDecoder, ImageReader};
use rowl_frame::TextureId;

use crate::error::RenderError;
use crate::gpu::Gpu;
use crate::painter::Painter;

/// Longest side of a picture; more is a mistake or an attack.
const MAX_SIDE: u32 = 16_384;
/// Bytes one picture may take while it is unpacked.
const MAX_ALLOC: u64 = 1 << 30;

/// The pictures of a game on the graphics card: read when they are first shown, and dropped,
/// those not shown for the longest time first, when they take too much memory.
#[derive(Debug)]
pub struct Images {
    known: BTreeMap<String, Known>,
    /// Bytes that may stay on the card for pictures that are not shown.
    budget: u64,
    next: u64,
    time: u64,
}

#[derive(Debug)]
struct Known {
    /// `None` for one that cannot be read; it is not tried again and again.
    image: Option<Image>,
    seen: u64,
}

#[derive(Clone, Copy, Debug)]
struct Image {
    texture: TextureId,
    size: [u32; 2],
}

impl Image {
    fn bytes(&self) -> u64 {
        // The smaller copies take a third.
        u64::from(self.size[0]) * u64::from(self.size[1]) * 4 * 4 / 3
    }
}

/// The pixels of a picture file, turned the way a photo says.
struct Pixels {
    size: [u32; 2],
    rgba: Vec<u8>,
}

fn unpack(file: &[u8]) -> Result<Pixels, String> {
    let read = || {
        let mut reader = ImageReader::new(Cursor::new(file)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(MAX_ALLOC);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        // A photo without this knowledge is as it should be.
        let turn = decoder.orientation();
        let mut picture = image::DynamicImage::from_decoder(decoder)?;
        if let Ok(turn) = turn {
            picture.apply_orientation(turn);
        }
        image::ImageResult::Ok(picture.into_rgba8())
    };
    let picture = read().map_err(|error| error.to_string())?;
    Ok(Pixels {
        size: [picture.width(), picture.height()],
        rgba: picture.into_raw(),
    })
}

impl Images {
    /// Keeps up to `budget` bytes on the graphics card.
    pub fn new(budget: u64) -> Self {
        Self {
            known: BTreeMap::new(),
            budget,
            next: 0,
            time: 0,
        }
    }

    /// The number and size of a picture that is there.
    pub fn get(&self, name: &str) -> Option<(TextureId, [u32; 2])> {
        let image = self.known.get(name)?.image?;
        Some((image.texture, image.size))
    }

    /// Makes sure that the pictures that are shown now are there. `read` gets the content of a
    /// file, from several threads. What cannot be read is told once, by name.
    pub fn prepare<'a>(
        &mut self,
        gpu: &Gpu,
        painter: &mut Painter,
        shown: impl IntoIterator<Item = &'a str>,
        read: impl Fn(&str) -> Result<Vec<u8>, String> + Sync,
    ) -> Vec<(String, String)> {
        self.time += 1;
        let mut new = BTreeSet::new();
        for name in shown {
            match self.known.get_mut(name) {
                Some(known) => known.seen = self.time,
                None => {
                    new.insert(name);
                }
            }
        }
        let new = Vec::from_iter(new);
        let read = |name: &&str| read(name).and_then(|file| unpack(&file));
        let mut failed = Vec::new();
        for (name, pixels) in new.iter().zip(in_parallel(&new, read)) {
            let texture = TextureId(self.next);
            self.next += 1;
            let image = pixels.and_then(|Pixels { size, rgba }| {
                let done = painter.set_image(gpu, texture, size, &rgba);
                done.map_err(|error: RenderError| error.to_string())?;
                Ok(Image { texture, size })
            });
            let image = image.map_err(|error| failed.push(((*name).to_owned(), error)));
            let known = Known {
                image: image.ok(),
                seen: self.time,
            };
            self.known.insert((*name).to_owned(), known);
        }
        self.make_room(painter);
        failed
    }

    /// Forgets everything, as when files changed or the graphics card was lost.
    pub fn clear(&mut self, painter: &mut Painter) {
        for image in self.known.values().filter_map(|known| known.image) {
            painter.remove_image(image.texture);
        }
        self.known.clear();
    }

    fn make_room(&mut self, painter: &mut Painter) {
        let all = self.known.values().filter_map(|known| known.image);
        let mut bytes: u64 = all.map(|image| image.bytes()).sum();
        while bytes > self.budget {
            let old = self
                .known
                .iter()
                .filter(|(_, known)| known.image.is_some() && known.seen < self.time)
                .min_by_key(|(_, known)| known.seen)
                .map(|(name, _)| name.clone());
            // What is shown now stays, however large it is.
            let Some(old) = old else { break };
            if let Some(image) = self.known.remove(&old).and_then(|known| known.image) {
                painter.remove_image(image.texture);
                bytes -= image.bytes();
            }
        }
    }
}

/// Unpacking takes most of the time, and a new scene often brings several pictures at once.
#[cfg(not(target_arch = "wasm32"))]
fn in_parallel<T: Sync, R: Send>(all: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut done = Vec::with_capacity(all.len());
    for part in all.chunks(threads) {
        if let [one] = part {
            done.push(work(one));
            continue;
        }
        std::thread::scope(|scope| {
            let running: Vec<_> = part.iter().map(|one| scope.spawn(|| work(one))).collect();
            for thread in running {
                match thread.join() {
                    Ok(result) => done.push(result),
                    Err(panic) => std::panic::resume_unwind(panic),
                }
            }
        });
    }
    done
}

#[cfg(target_arch = "wasm32")]
fn in_parallel<T, R>(all: &[T], work: impl Fn(&T) -> R) -> Vec<R> {
    all.iter().map(work).collect()
}
