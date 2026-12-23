use std::ffi::CString;
use std::fmt;
use std::thread::available_parallelism;

use crate::{MAX_SIDE, SIZE_NOTE, levels, native};

/// How a picture is made smaller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Looks like the picture. A higher number makes smaller files that differ more; 0 is exact.
    Uastc { rdo: f32 },
    /// Much smaller, with errors that are seen in letters and lines: only for backgrounds, when
    /// the author asks for it.
    Etc1s,
}

impl Default for Kind {
    fn default() -> Self {
        Self::Uastc { rdo: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// A side is 0 or too long, or there are not four bytes for each pixel.
    BadSize,
    /// The encoder gave up; there may be too little memory.
    Failed,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadSize => "the picture has no size that can be written",
            Self::Failed => "the picture could not be written",
        })
    }
}

impl std::error::Error for WriteError {}

/// Makes a KTX2 file. `rgba` has the red, green, blue and alpha of each pixel, row by row, not
/// multiplied by alpha.
pub fn write(size: [u32; 2], rgba: &[u8], kind: Kind) -> Result<Vec<u8>, WriteError> {
    let sides = size.iter().all(|side| (1..=MAX_SIDE).contains(side));
    if !sides || rgba.len() != size[0] as usize * size[1] as usize * 4 {
        return Err(WriteError::BadSize);
    }
    let (full, pixels) = filled(size, rgba);
    let levels = levels(full, &pixels);
    let note = CString::new(format!("{}x{}", size[0], size[1])).map_err(|_| WriteError::Failed)?;
    let (uastc, rdo) = match kind {
        Kind::Uastc { rdo } => (true, rdo.clamp(0.0, 10.0)),
        Kind::Etc1s => (false, 0.0),
    };
    let threads = available_parallelism().map_or(1, |threads| threads.get() as u32);
    let file = native::encoder::write(&levels, uastc, rdo, threads, (SIZE_NOTE, &note));
    let mut file = file.ok_or(WriteError::Failed)?;
    // The encoder cannot say that colours are multiplied by alpha: the lowest bit of the flags in
    // the description of the format, whose place is told in the header.
    let place = file.get(48..52).and_then(|at| at.try_into().ok());
    let place = place.map(|at| u32::from_le_bytes(at) as usize + 15);
    *place
        .and_then(|at| file.get_mut(at))
        .ok_or(WriteError::Failed)? |= 1;
    Ok(file)
}

/// The picture with its last column and row repeated until its sides are multiples of four.
fn filled(size: [u32; 2], rgba: &[u8]) -> ([u32; 2], Vec<u8>) {
    let full = size.map(|side| side.next_multiple_of(4));
    let mut pixels = Vec::with_capacity(full[0] as usize * full[1] as usize * 4);
    for y in 0..full[1] {
        let row = y.min(size[1] - 1) as usize * size[0] as usize * 4;
        let row = &rgba[row..row + size[0] as usize * 4];
        pixels.extend_from_slice(row);
        for _ in size[0]..full[0] {
            pixels.extend_from_slice(&row[row.len() - 4..]);
        }
    }
    (full, pixels)
}
