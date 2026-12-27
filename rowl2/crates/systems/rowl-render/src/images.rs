use std::collections::{BTreeMap, BTreeSet};

use rowl_basis::{Level, Reader, Target};
use rowl_frame::TextureId;

use crate::error::RenderError;
use crate::gpu::Gpu;
use crate::painter::Painter;

/// The pictures of a game on the graphics card: read when they are first shown, and dropped,
/// those not shown for the longest time first, when they take too much memory.
#[derive(Debug)]
pub struct Images {
    known: BTreeMap<String, Known>,
    /// Bytes that may stay on the card for pictures that are not shown.
    budget: u64,
    next: u64,
    time: u64,
    /// The language whose pictures they are.
    language: String,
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
    /// Memory on the card.
    bytes: u64,
}

/// A picture file, ready for the graphics card.
struct Ready {
    target: Target,
    levels: Vec<Level>,
    /// The picture is at the top left of the first level.
    shown: [u32; 2],
}

/// `small` is the format in which large images take less memory, `most` the longest side that the
/// card takes.
fn unpack(file: &[u8], small: Option<Target>, most: u32) -> Result<Ready, String> {
    if rowl_basis::is_ktx2(file) {
        return unpack_ktx2(file, small, most);
    }
    let (size, rgba) = rowl_basis::pixels(file)?;
    Ok(Ready {
        target: Target::Rgba,
        levels: rowl_basis::levels(size, &rgba),
        shown: size,
    })
}

fn unpack_ktx2(file: &[u8], small: Option<Target>, most: u32) -> Result<Ready, String> {
    let mut reader = Reader::open(file)?;
    let (size, shown) = (reader.size(), reader.shown());
    // Before memory is taken for it.
    if size.iter().any(|side| *side > most) {
        let [width, height] = size;
        return Err(RenderError::BadImage {
            width,
            height,
            most,
        }
        .to_string());
    }
    // Cards refuse other sizes; ours all fit, those of other programs may not.
    let fits = size.iter().all(|side| side.is_multiple_of(4));
    let target = small.filter(|_| fits && reader.premultiplied());
    let target = target.unwrap_or(Target::Rgba);
    if !reader.premultiplied() {
        let levels = rowl_basis::levels(size, &reader.level(0, target)?);
        return Ok(Ready {
            target,
            levels,
            shown,
        });
    }
    let levels = (0..reader.levels()).map(|level| {
        let size = reader.level_size(level);
        Ok((size, reader.level(level, target)?))
    });
    Ok(Ready {
        target,
        levels: levels.collect::<Result<_, String>>()?,
        shown,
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
            language: String::new(),
        }
    }

    /// The number and size of a picture that is there.
    pub fn get(&self, name: &str) -> Option<(TextureId, [u32; 2])> {
        let image = self.known.get(name)?.image?;
        Some((image.texture, image.size))
    }

    /// Whether a picture was asked for before, even if it cannot be read.
    pub fn knows(&self, name: &str) -> bool {
        self.known.contains_key(name)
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
        let (small, most) = (painter.small_images(gpu), gpu.longest_side());
        let read = |name: &&str| read(name).and_then(|file| unpack(&file, small, most));
        let mut failed = Vec::new();
        for (name, ready) in new.iter().zip(in_parallel(&new, read)) {
            let texture = TextureId(self.next);
            self.next += 1;
            let image = ready.and_then(|ready: Ready| {
                let Ready {
                    target,
                    levels,
                    shown,
                } = &ready;
                let done = painter.set_ready(gpu, texture, *target, levels, *shown);
                done.map_err(|error: RenderError| error.to_string())?;
                let bytes = levels.iter().map(|level| level.1.len() as u64).sum();
                Ok(Image {
                    texture,
                    size: *shown,
                    bytes,
                })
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

    /// Pictures can be others in another language.
    pub fn speak(&mut self, painter: &mut Painter, language: &str) {
        if self.language != language {
            language.clone_into(&mut self.language);
            self.clear(painter);
        }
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
        let mut bytes: u64 = all.map(|image| image.bytes).sum();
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
                bytes -= image.bytes;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A small file may be a huge picture; no memory is taken for what no card can show.
    #[test]
    fn a_picture_larger_than_the_card_takes_is_refused() {
        let kind = rowl_basis::Kind::default();
        let file = rowl_basis::write([64, 4], &[9; 64 * 4 * 4], kind).unwrap();
        assert!(unpack(&file, None, 64).is_ok());
        let why = unpack(&file, None, 63).err().unwrap();
        assert!(why.contains("64x4"), "{why}");
    }
}
