use std::fmt;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::error::RenderError;
use crate::gpu::Gpu;

/// A window that can be drawn on.
pub trait ScreenWindow:
    HasWindowHandle + HasDisplayHandle + fmt::Debug + Clone + Send + Sync + 'static
{
}

impl<T: HasWindowHandle + HasDisplayHandle + fmt::Debug + Clone + Send + Sync + 'static>
    ScreenWindow for T
{
}

/// What a window shows.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// A minimised window has no pixels.
    empty: bool,
    /// It works, but the window has changed since it was set up.
    stale: bool,
}

/// A picture to draw on, or why there is none.
pub(crate) enum Next {
    Draw(wgpu::SurfaceTexture),
    Later,
    Hidden,
}

impl Screen {
    pub(crate) fn new(
        gpu: &Gpu,
        adapter: &wgpu::Adapter,
        surface: wgpu::Surface<'static>,
        size: [u32; 2],
    ) -> Result<Self, RenderError> {
        let can = surface.get_capabilities(adapter);
        let (Some(format), Some(any_alpha)) = (best(&can.formats), can.alpha_modes.first()) else {
            let why = format!("{} cannot draw on this window", gpu.name);
            return Err(RenderError::NoGpu(why));
        };
        let opaque = wgpu::CompositeAlphaMode::Opaque;
        let plain = format.remove_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: if can.alpha_modes.contains(&opaque) {
                opaque
            } else {
                *any_alpha
            },
            view_formats: if plain == format {
                Vec::new()
            } else {
                vec![plain]
            },
        };
        let mut screen = Self {
            surface,
            config,
            empty: true,
            stale: false,
        };
        screen.resize(gpu, size);
        Ok(screen)
    }

    /// The window has another size.
    pub fn resize(&mut self, gpu: &Gpu, [width, height]: [u32; 2]) {
        self.empty = width == 0 || height == 0;
        if !self.empty {
            let most = gpu.longest_side();
            self.config.width = width.min(most);
            self.config.height = height.min(most);
            self.surface.configure(&gpu.device, &self.config);
        }
    }

    /// Width and height in pixels.
    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    pub(crate) fn format(&self) -> wgpu::TextureFormat {
        self.config.format.remove_srgb_suffix()
    }

    pub(crate) fn next(&mut self, gpu: &Gpu) -> Result<Next, RenderError> {
        use wgpu::CurrentSurfaceTexture as Current;
        if self.empty {
            return Ok(Next::Hidden);
        }
        if std::mem::take(&mut self.stale) {
            self.surface.configure(&gpu.device, &self.config);
        }
        // The window may have changed since it was set up; once more is enough then.
        for _ in 0..2 {
            match self.surface.get_current_texture() {
                Current::Success(texture) => return Ok(Next::Draw(texture)),
                Current::Suboptimal(texture) => {
                    self.stale = true;
                    return Ok(Next::Draw(texture));
                }
                Current::Outdated => self.surface.configure(&gpu.device, &self.config),
                Current::Lost => return Err(RenderError::ScreenLost),
                Current::Occluded => return Ok(Next::Hidden),
                Current::Timeout | Current::Validation => return Ok(Next::Later),
            }
        }
        Ok(Next::Later)
    }
}

/// Colours are mixed as they are stored, so the card must not turn them into light.
fn best(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};
    [Bgra8Unorm, Rgba8Unorm, Bgra8UnormSrgb, Rgba8UnormSrgb]
        .into_iter()
        .find(|format| formats.contains(format))
        .or_else(|| formats.first().copied())
}

#[cfg(test)]
mod tests {
    use wgpu::TextureFormat::{Bgra8UnormSrgb, Rgba8Unorm, Rgba16Float};

    use super::*;

    #[test]
    fn plain_formats_are_best() {
        assert_eq!(
            best(&[Rgba16Float, Bgra8UnormSrgb, Rgba8Unorm]),
            Some(Rgba8Unorm)
        );
        assert_eq!(best(&[Rgba16Float, Bgra8UnormSrgb]), Some(Bgra8UnormSrgb));
        assert_eq!(best(&[Rgba16Float]), Some(Rgba16Float));
        assert_eq!(best(&[]), None);
    }
}
