//! The picture of a game on a phone.

use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};

/// Side of the whole picture; a phone cuts its own shape out of the middle.
const SIDE: u32 = 432;
/// Side of what is seen at most.
const SEEN: u32 = 288;

/// A PNG file for the icon. What is beyond the picture goes on as its edge.
pub fn icon(file: &[u8]) -> Result<Vec<u8>, String> {
    let ([width, height], rgba) = rowl_basis::pixels(file)?;
    if width == 0 || height == 0 {
        return Err("the picture is empty".to_owned());
    }
    let picture = RgbaImage::from_raw(width, height, rgba).ok_or("the picture is empty")?;
    // The middle of it, if it is not as high as it is wide.
    let side = width.min(height);
    let square = imageops::crop_imm(
        &picture,
        (width - side) / 2,
        (height - side) / 2,
        side,
        side,
    );
    let small = imageops::resize(&square.to_image(), SEEN, SEEN, FilterType::Lanczos3);
    let edge = (SIDE - SEEN) / 2;
    let inside = |at: u32| at.saturating_sub(edge).min(SEEN - 1);
    let whole = RgbaImage::from_fn(SIDE, SIDE, |x, y| *small.get_pixel(inside(x), inside(y)));
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&whole, SIDE, SIDE, ExtendedColorType::Rgba8)
        .map_err(|error| error.to_string())?;
    Ok(out)
}
