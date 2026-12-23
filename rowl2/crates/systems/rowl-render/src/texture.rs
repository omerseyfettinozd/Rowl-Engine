//! Images in the memory of the graphics card.

use rowl_basis::{Level, Target};
use rowl_frame::ImagePart;

use crate::error::RenderError;
use crate::gpu::Gpu;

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

fn create(gpu: &Gpu, size: [u32; 2], levels: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("image"),
        size: extent(size),
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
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
    upload_levels(gpu, Target::Rgba, &rowl_basis::levels(size, rgba))
}

/// An image and its smaller copies, multiplied by alpha.
pub(crate) fn upload_levels(
    gpu: &Gpu,
    target: Target,
    levels: &[Level],
) -> Result<wgpu::TextureView, RenderError> {
    let size = levels.first().map_or([0, 0], |level| level.0);
    check(gpu, size, None)?;
    let astc = wgpu::TextureFormat::Astc {
        block: wgpu::AstcBlock::B4x4,
        channel: wgpu::AstcChannel::Unorm,
    };
    // Bytes of a block and pixels along its side.
    let (format, bytes, side) = match target {
        Target::Rgba => (wgpu::TextureFormat::Rgba8Unorm, 4, 1),
        Target::Bc7 => (wgpu::TextureFormat::Bc7RgbaUnorm, 16, 4),
        Target::Astc => (astc, 16, 4),
        Target::Etc2 => (wgpu::TextureFormat::Etc2Rgba8Unorm, 16, 4),
    };
    let texture = create(gpu, size, levels.len() as u32, format);
    for (level, (size, data)) in levels.iter().enumerate() {
        let to = wgpu::TexelCopyTextureInfo {
            mip_level: level as u32,
            ..texture.as_image_copy()
        };
        let blocks = size.map(|length| length.div_ceil(side));
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(blocks[0] * bytes),
            rows_per_image: None,
        };
        let whole = extent(blocks.map(|blocks| blocks * side));
        gpu.queue.write_texture(to, data, layout, whole);
    }
    Ok(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

/// A clear image without smaller copies.
pub(crate) fn empty(gpu: &Gpu, size: [u32; 2]) -> Result<wgpu::Texture, RenderError> {
    check(gpu, size, None)?;
    Ok(create(gpu, size, 1, wgpu::TextureFormat::Rgba8Unorm))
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
