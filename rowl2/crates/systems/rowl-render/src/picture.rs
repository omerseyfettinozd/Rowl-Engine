use std::sync::mpsc;

use crate::error::RenderError;
use crate::gpu::Gpu;

/// A target that no window shows: for the small pictures of saves, for
/// a scene that has just gone, and for tests.
pub struct Picture {
    texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
}

impl Picture {
    pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    /// A picture of `width` times `height` pixels.
    pub fn new(gpu: &Gpu, [width, height]: [u32; 2]) -> Result<Self, RenderError> {
        let most = gpu.longest_side();
        if !(1..=most).contains(&width) || !(1..=most).contains(&height) {
            return Err(RenderError::BadImage {
                width,
                height,
                most,
            });
        }
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Ok(Self { texture, view })
    }

    /// Width and height.
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }

    /// The picture as a PNG file; see [`read`](Self::read).
    pub fn png(&self, gpu: &Gpu) -> Result<Vec<u8>, RenderError> {
        png(self.size(), &self.read(gpu)?)
    }

    /// The pixels, row by row, four bytes each. It waits for the graphics card, so not for
    /// browsers, which cannot wait; see [`read_later`](Self::read_later).
    pub fn read(&self, gpu: &Gpu) -> Result<Vec<u8>, RenderError> {
        let failed = |error: &dyn std::fmt::Display| RenderError::Read(error.to_string());
        let reading = self.read_later(gpu)?;
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| failed(&error))?;
        // Another thread may still be about to tell it.
        let answer = reading.answer.recv().map_err(|error| failed(&error))?;
        reading.take(answer)
    }

    /// Begins to read the pixels, and does not wait for them.
    pub fn read_later(&self, gpu: &Gpu) -> Result<Reading, RenderError> {
        let failed = |error: &dyn std::fmt::Display| RenderError::Read(error.to_string());
        let size = self.texture.size();
        let row = size.width * 4;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let bytes = u64::from(padded) * u64::from(size.height);
        if bytes > gpu.device.limits().max_buffer_size {
            return Err(failed(&"it is too large"));
        }
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read"),
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            size,
        );
        gpu.queue.submit([encoder.finish()]);
        let (sender, answer) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // Nobody waits any more when the reading was given up.
            let _ = sender.send(result);
        });
        Ok(Reading {
            buffer,
            answer,
            row: [row, padded].map(|bytes| bytes as usize),
        })
    }
}

/// Pixels that are on their way; see [`Picture::read_later`].
pub struct Reading {
    buffer: wgpu::Buffer,
    answer: mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
    /// Bytes of a row, and with what comes behind them.
    row: [usize; 2],
}

impl Reading {
    /// The pixels as from [`Picture::read`], once, when they are there.
    pub fn done(&self, gpu: &Gpu) -> Option<Result<Vec<u8>, RenderError>> {
        if let Err(error) = gpu.device.poll(wgpu::PollType::Poll) {
            return Some(Err(RenderError::Read(error.to_string())));
        }
        Some(self.take(self.answer.try_recv().ok()?))
    }

    fn take(&self, answer: Result<(), wgpu::BufferAsyncError>) -> Result<Vec<u8>, RenderError> {
        let failed = |error: &dyn std::fmt::Display| RenderError::Read(error.to_string());
        answer.map_err(|error| failed(&error))?;
        let bytes = self.buffer.get_mapped_range(..);
        let bytes = bytes.map_err(|error| failed(&error))?;
        let [row, padded] = self.row;
        let rows = bytes.chunks_exact(padded);
        Ok(rows.flat_map(|padded| &padded[..row]).copied().collect())
    }
}

/// Pixels as [`Picture::read`] gives them as a PNG file.
pub fn png([width, height]: [u32; 2], pixels: &[u8]) -> Result<Vec<u8>, RenderError> {
    let mut file = std::io::Cursor::new(Vec::new());
    let color = image::ExtendedColorType::Rgba8;
    let kind = image::ImageFormat::Png;
    image::write_buffer_with_format(&mut file, pixels, width, height, color, kind)
        .map_err(|error| RenderError::Read(error.to_string()))?;
    Ok(file.into_inner())
}
