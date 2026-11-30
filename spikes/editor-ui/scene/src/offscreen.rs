//! Ekran dışı çizim + CPU'ya geri okuma ("kare kopyalama" yolu, K24).

use crate::{Params, SceneRenderer};

pub struct Offscreen {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: SceneRenderer,
    target: wgpu::Texture,
    readback: wgpu::Buffer,
    pub width: u32,
    pub height: u32,
    padded: u32,
    pub adapter: String,
}

impl Offscreen {
    /// `bgra`: Avalonia'nın `WriteableBitmap`i BGRA ister.
    pub fn new(width: u32, height: u32, bgra: bool) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let format = if bgra { wgpu::TextureFormat::Bgra8UnormSrgb } else { wgpu::TextureFormat::Rgba8UnormSrgb };
        let renderer = SceneRenderer::new(&device, &queue, format);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = (width * 4).div_ceil(align) * align;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * height) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let adapter = format!("{} ({:?})", info.name, info.backend);
        tracing::info!(target: "rowl.render", adapter = %adapter, width, height, "offscreen.ready");
        Ok(Offscreen { device, queue, renderer, target, readback, width, height, padded, adapter })
    }

    /// Sahneyi çizer ve `out`a satır adımı `stride` olacak şekilde kopyalar.
    pub fn render(&mut self, params: &Params, out: &mut [u8], stride: usize) -> Result<(), String> {
        let row = self.width as usize * 4;
        if stride < row || out.len() < stride * (self.height as usize - 1) + row {
            return Err("hedef tampon küçük".into());
        }
        let view = self.target.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.renderer.render(&self.device, &self.queue, &mut enc, &view, params);
        enc.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.padded), rows_per_image: None },
            },
            self.target.size(),
        );
        self.queue.submit([enc.finish()]);
        let slice = self.readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| drop(tx.send(r)));
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        {
            let data = slice.get_mapped_range().map_err(|e| e.to_string())?;
            for y in 0..self.height as usize {
                let src = &data[y * self.padded as usize..][..row];
                out[y * stride..][..row].copy_from_slice(src);
            }
        }
        self.readback.unmap();
        Ok(())
    }
}
