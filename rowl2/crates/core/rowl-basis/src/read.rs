use std::fmt;

use crate::native::{File, blocks};
use crate::{MAX_SIDE, SIZE_NOTE};

const MAGIC: [u8; 12] = *b"\xABKTX 20\xBB\r\n\x1A\n";

/// What a graphics card can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Computers.
    Bc7,
    /// Phones, and some computers.
    Astc,
    /// Old phones.
    Etc2,
    /// Everything; four times the size of the others.
    Rgba,
}

impl Target {
    /// The number of the format in Basis Universal and the bytes of a block or pixel.
    fn native(self) -> (u32, usize) {
        match self {
            Self::Etc2 => (1, 16),
            Self::Bc7 => (6, 16),
            Self::Astc => (10, 16),
            Self::Rgba => (13, 4),
        }
    }

    /// The bytes that a picture of this size takes.
    pub fn bytes(self, [width, height]: [u32; 2]) -> usize {
        let blocks = |side: u32| match self {
            Self::Rgba => side as usize,
            _ => side.div_ceil(4) as usize,
        };
        blocks(width) * blocks(height) * self.native().1
    }
}

/// Whether a file says that it is a KTX2 file.
pub fn is_ktx2(file: &[u8]) -> bool {
    file.starts_with(&MAGIC)
}

/// An open KTX2 file.
pub struct Reader<'a> {
    file: File<'a>,
    size: [u32; 2],
    shown: [u32; 2],
    levels: u32,
    premultiplied: bool,
    uastc: bool,
}

impl fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reader")
            .field("size", &self.size)
            .field("shown", &self.shown)
            .field("levels", &self.levels)
            .field("premultiplied", &self.premultiplied)
            .finish_non_exhaustive()
    }
}

impl<'a> Reader<'a> {
    /// Fails for a file that is damaged or is no flat picture in UASTC or ETC1S.
    pub fn open(file: &'a [u8]) -> Result<Self, String> {
        check(file)?;
        let bad = || "it is damaged or no picture that Basis Universal can read".to_owned();
        let (mut native, info) = File::open(file).ok_or_else(bad)?;
        let size = [info.width, info.height];
        // Files of others have no note, and theirs is shown whole.
        let shown = native.note(SIZE_NOTE).and_then(|note| {
            let text = str::from_utf8(note.split(|byte| *byte == 0).next()?).ok()?;
            let (width, height) = text.split_once('x')?;
            Some([width.parse().ok()?, height.parse().ok()?])
        });
        let fits = |shown: &[u32; 2]| {
            (0..2).all(|side| shown[side] > 0 && shown[side].next_multiple_of(4) == size[side])
        };
        Ok(Self {
            file: native,
            size,
            shown: shown
                .filter(|shown| shown[0] <= MAX_SIDE && shown[1] <= MAX_SIDE)
                .filter(fits)
                .unwrap_or(size),
            levels: info.levels,
            premultiplied: info.flags & 1 != 0,
            uastc: info.uastc != 0,
        })
    }

    /// Width and height in the file.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Width and height of the picture. It begins at the top left; what is right of it and below
    /// it only fills the last blocks.
    pub fn shown(&self) -> [u32; 2] {
        self.shown
    }

    /// The number of copies, each half the size of the one before; at least one.
    pub fn levels(&self) -> u32 {
        self.levels
    }

    /// Whether the colours are multiplied by alpha.
    pub fn premultiplied(&self) -> bool {
        self.premultiplied
    }

    /// Width and height of a copy; the largest is 0.
    pub fn level_size(&self, level: u32) -> [u32; 2] {
        self.size
            .map(|side| side.checked_shr(level).unwrap_or(0).max(1))
    }

    /// The blocks or pixels of a copy, row by row.
    pub fn level(&mut self, level: u32, target: Target) -> Result<Vec<u8>, String> {
        if level < self.levels {
            let mut out = vec![0; target.bytes(self.level_size(level))];
            let (format, unit) = target.native();
            let done = if self.uastc && target != Target::Rgba {
                let mut uastc = vec![0; out.len()];
                self.file.uastc(level, &mut uastc)
                    && in_parts(&uastc, &mut out, |from, to| blocks(from, to, format))
            } else {
                self.file.level(level, format, unit, &mut out)
            };
            if done {
                return Ok(out);
            }
        }
        Err(format!("copy {level} is damaged"))
    }
}

/// Large pictures take tens of milliseconds, so all cores help.
#[cfg(not(target_arch = "wasm32"))]
fn in_parts(from: &[u8], to: &mut [u8], work: impl Fn(&[u8], &mut [u8]) -> bool + Sync) -> bool {
    /// Bytes that are worth a thread: about a millisecond of work.
    const LEAST: usize = 16 * 4096;
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let part = from.len().div_ceil(threads).next_multiple_of(16).max(LEAST);
    if from.len() <= part {
        return work(from, to);
    }
    std::thread::scope(|scope| {
        let parts = from.chunks(part).zip(to.chunks_mut(part));
        let running: Vec<_> = parts
            .map(|(from, to)| scope.spawn(|| work(from, to)))
            .collect();
        running.into_iter().all(|part| part.join().unwrap_or(false))
    })
}

#[cfg(target_arch = "wasm32")]
fn in_parts(from: &[u8], to: &mut [u8], work: impl Fn(&[u8], &mut [u8]) -> bool) -> bool {
    work(from, to)
}

/// Sizes that a damaged file or an attack may claim, before memory is taken for them.
fn check(file: &[u8]) -> Result<(), String> {
    let number = |at: usize| -> Option<u32> {
        let bytes = file.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    let long = |at: usize| -> Option<u64> {
        Some(u64::from(number(at)?) | u64::from(number(at + 4)?) << 32)
    };
    if !is_ktx2(file) {
        return Err("it is no KTX2 file".to_owned());
    }
    let short = || "it ends too early".to_owned();
    let size = [number(20), number(24)].map(|side| side.unwrap_or(0));
    if !size.iter().all(|side| (1..=MAX_SIDE).contains(side)) {
        return Err(format!("{}x{} is no size of a picture", size[0], size[1]));
    }
    let levels = number(40).ok_or_else(short)?;
    if levels > size[0].max(size[1]).ilog2() + 1 {
        return Err(format!("it has too many copies ({levels})"));
    }
    let zstd = number(44) == Some(2);
    for level in 0..levels.max(1) {
        let unpacked = long(80 + level as usize * 24 + 16).ok_or_else(short)?;
        let needed = Target::Astc.bytes(size.map(|side| (side >> level).max(1)));
        if zstd && unpacked != needed as u64 {
            return Err(format!("copy {level} does not have the size it should"));
        }
    }
    Ok(())
}
