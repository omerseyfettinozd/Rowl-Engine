//! Images in the memory of the graphics card.

use rowl_frame::ImagePart;

use crate::error::RenderError;
use crate::gpu::Gpu;

/// The picture and ever smaller copies of it, multiplied by alpha: then edges stay clean when it
/// is scaled, and a large picture does not flicker on a small screen.
fn levels(width: u32, height: u32, rgba: &[u8]) -> Vec<([u32; 2], Vec<u8>)> {
    let mut first = rgba.to_vec();
    for pixel in first.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for value in &mut pixel[..3] {
            *value = ((u32::from(*value) * alpha + 127) / 255) as u8;
        }
    }
    let mut levels = vec![([width, height], first)];
    while let Some(([w, h], pixels)) = levels.last()
        && (*w > 1 || *h > 1)
    {
        let (small_w, small_h) = ((w / 2).max(1), (h / 2).max(1));
        // How much of each old column or row is in a new one; an odd side does not divide evenly.
        let shares = |new: u32, old: u32, at: u32| {
            let (from, to) = (at * old, (at + 1) * old);
            (from / new..to.div_ceil(new)).map(move |part| {
                let share = to.min((part + 1) * new) - from.max(part * new);
                (part as usize, u64::from(share))
            })
        };
        let all = u64::from(*w) * u64::from(*h);
        let mut small = Vec::with_capacity(small_w as usize * small_h as usize * 4);
        for y in 0..small_h {
            for x in 0..small_w {
                let mut sum = [0_u64; 4];
                for (row, high) in shares(small_h, *h, y) {
                    for (column, wide) in shares(small_w, *w, x) {
                        let at = (row * *w as usize + column) * 4;
                        for (sum, value) in sum.iter_mut().zip(&pixels[at..at + 4]) {
                            *sum += u64::from(*value) * high * wide;
                        }
                    }
                }
                small.extend(sum.map(|sum| ((sum + all / 2) / all) as u8));
            }
        }
        levels.push(([small_w, small_h], small));
    }
    levels
}

fn check(gpu: &Gpu, [width, height]: [u32; 2], bytes: Option<usize>) -> Result<(), RenderError> {
    let most = gpu.longest_side();
    let sides = 1..=most;
    // Too large for 64 bits with the greatest numbers.
    let needed = u128::from(width) * u128::from(height) * 4;
    if sides.contains(&width)
        && sides.contains(&height)
        && bytes.is_none_or(|bytes| bytes as u128 == needed)
    {
        return Ok(());
    }
    Err(RenderError::BadImage {
        width,
        height,
        most,
    })
}

fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn create(gpu: &Gpu, size: [u32; 2], levels: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("image"),
        size: extent(size),
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn write(gpu: &Gpu, to: wgpu::TexelCopyTextureInfo<'_>, size: [u32; 2], pixels: &[u8]) {
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(size[0] * 4),
        rows_per_image: None,
    };
    gpu.queue.write_texture(to, pixels, layout, extent(size));
}

pub(crate) fn upload(
    gpu: &Gpu,
    size: [u32; 2],
    rgba: &[u8],
) -> Result<wgpu::TextureView, RenderError> {
    check(gpu, size, Some(rgba.len()))?;
    let levels = levels(size[0], size[1], rgba);
    let texture = create(gpu, size, levels.len() as u32);
    for (level, (size, pixels)) in levels.iter().enumerate() {
        let to = wgpu::TexelCopyTextureInfo {
            mip_level: level as u32,
            ..texture.as_image_copy()
        };
        write(gpu, to, *size, pixels);
    }
    Ok(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

/// A clear image without smaller copies.
pub(crate) fn empty(gpu: &Gpu, size: [u32; 2]) -> Result<wgpu::Texture, RenderError> {
    check(gpu, size, None)?;
    Ok(create(gpu, size, 1))
}

pub(crate) fn fill(
    gpu: &Gpu,
    texture: &wgpu::Texture,
    part: &ImagePart,
) -> Result<(), RenderError> {
    check(gpu, part.size, Some(part.rgba.len()))?;
    let end = [0, 1].map(|axis| u64::from(part.at[axis]) + u64::from(part.size[axis]));
    if end[0] > u64::from(texture.width()) || end[1] > u64::from(texture.height()) {
        let [width, height] = part.size;
        let most = texture.width();
        return Err(RenderError::BadImage {
            width,
            height,
            most,
        });
    }
    let to = wgpu::TexelCopyTextureInfo {
        origin: wgpu::Origin3d {
            x: part.at[0],
            y: part.at[1],
            z: 0,
        },
        ..texture.as_image_copy()
    };
    write(gpu, to, part.size, &part.rgba);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smaller_copies_end_at_one_pixel() {
        let red_and_clear = [[200, 0, 0, 255], [255, 255, 255, 0]].concat();
        // Clear pixels have no colour that could leak into the edge.
        assert_eq!(
            levels(2, 1, &red_and_clear),
            [
                ([2, 1], vec![200, 0, 0, 255, 0, 0, 0, 0]),
                ([1, 1], vec![100, 0, 0, 128]),
            ]
        );
        let tall: Vec<_> = levels(1, 4, &[9; 16]).iter().map(|level| level.0).collect();
        assert_eq!(tall, [[1, 4], [1, 2], [1, 1]]);
        let sizes: Vec<_> = levels(5, 3, &[9; 60]).iter().map(|level| level.0).collect();
        assert_eq!(sizes, [[5, 3], [2, 1], [1, 1]]);
        let row = [10, 20, 30].map(|v| [v, v, v, 255]).concat();
        assert_eq!(levels(3, 1, &row)[1].1, [20, 20, 20, 255]);
        // An odd side keeps its brightness: 510 in 7 pixels, 218.6 in 3.
        let line = [0, 0, 255, 0, 255, 0, 0].map(|v| [v, v, v, 255]).concat();
        let small = &levels(7, 1, &line)[1].1;
        assert_eq!([small[0], small[4], small[8]], [36, 146, 36]);
        // Each small pixel is made of the four above it.
        let grey = |v: &[u8]| v.iter().flat_map(|&v| [v, v, v, 255]).collect::<Vec<_>>();
        let fields = [
            [10, 10, 50, 50],
            [10, 10, 50, 50],
            [90, 90, 130, 130],
            [90, 90, 130, 130],
        ];
        let levels = levels(4, 4, &grey(&fields.concat()));
        assert_eq!(levels[1].1, grey(&[10, 50, 90, 130]));
        assert_eq!(levels[2].1, grey(&[70]));
    }
}
