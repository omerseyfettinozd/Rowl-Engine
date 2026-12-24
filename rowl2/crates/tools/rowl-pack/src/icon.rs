//! The picture of a game.

use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};

/// Side of a picture on a computer, at most.
const LARGE: u32 = 512;
/// Side of the whole picture on a phone; that cuts its own shape out of the middle.
const SIDE: u32 = 432;
/// Side of what is seen at most.
const SEEN: u32 = 288;

/// The middle of a picture, if it is not as high as it is wide.
pub fn square(file: &[u8]) -> Result<RgbaImage, String> {
    let ([width, height], rgba) = rowl_basis::pixels(file)?;
    if width == 0 || height == 0 {
        return Err("the picture is empty".to_owned());
    }
    let picture = RgbaImage::from_raw(width, height, rgba).ok_or("the picture is empty")?;
    let side = width.min(height);
    let (x, y) = ((width - side) / 2, (height - side) / 2);
    let square = imageops::crop_imm(&picture, x, y, side, side).to_image();
    if side <= LARGE {
        return Ok(square);
    }
    Ok(imageops::resize(
        &square,
        LARGE,
        LARGE,
        FilterType::Lanczos3,
    ))
}

/// The same as a file.
pub fn png(picture: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let (width, height) = picture.dimensions();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(picture, width, height, ExtendedColorType::Rgba8)
        .map_err(|error| error.to_string())?;
    Ok(out)
}

/// A file for a phone. What is beyond the picture goes on as its edge.
pub fn phone(picture: &RgbaImage) -> Result<Vec<u8>, String> {
    let small = imageops::resize(picture, SEEN, SEEN, FilterType::Lanczos3);
    let edge = (SIDE - SEEN) / 2;
    let inside = |at: u32| at.saturating_sub(edge).min(SEEN - 1);
    png(&RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        *small.get_pixel(inside(x), inside(y))
    }))
}

/// Makes a file for painting programs of a picture in a package. `None` for a damaged one.
pub fn back(file: &[u8]) -> Option<Vec<u8>> {
    let mut picture = rowl_basis::Reader::open(file).ok()?;
    let ([width, height], [shown_width, shown_height]) = (picture.size(), picture.shown());
    let mut pixels = picture.level(0, rowl_basis::Target::Rgba).ok()?;
    if picture.premultiplied() {
        for [colors @ .., alpha] in pixels.as_chunks_mut::<4>().0 {
            let alpha = u32::from(*alpha).max(1);
            for color in colors {
                let whole = (u32::from(*color) * 255 + alpha / 2) / alpha;
                *color = u8::try_from(whole).unwrap_or(u8::MAX);
            }
        }
    }
    let whole = RgbaImage::from_raw(width, height, pixels)?;
    png(&imageops::crop_imm(&whole, 0, 0, shown_width, shown_height).to_image()).ok()
}
