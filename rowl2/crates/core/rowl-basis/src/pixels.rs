use std::io::Cursor;

use image::{ImageDecoder, ImageReader};

use crate::{Level, MAX_SIDE};

/// Bytes one picture may take while it is unpacked.
const MAX_ALLOC: u64 = 1 << 30;

/// Size and pixels of a PNG, JPEG or WebP file, turned the way a photo says: the red, green, blue
/// and alpha of each pixel, row by row, not multiplied by alpha.
pub fn pixels(file: &[u8]) -> Result<Level, String> {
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
    Ok(([picture.width(), picture.height()], picture.into_raw()))
}
