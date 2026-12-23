use crate::error::RenderError;

/// A graphics card that is ready to draw.
pub struct Gpu {
    /// Which card and driver it is.
    pub info: wgpu::AdapterInfo,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
}

impl Gpu {
    /// Opens a card for pictures that no window shows.
    pub async fn without_window() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .map_err(|error| RenderError::NoGpu(error.to_string()))?;
        Self::open(&adapter).await
    }

    pub(crate) async fn open(adapter: &wgpu::Adapter) -> Result<Self, RenderError> {
        // What WebGL2 can do is enough, and what works here then works everywhere.
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: limits,
                ..Default::default()
            })
            .await
            .map_err(|error| RenderError::NoGpu(error.to_string()))?;
        Ok(Self {
            info: adapter.get_info(),
            device,
            queue,
        })
    }

    pub(crate) fn longest_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }
}
