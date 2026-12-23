use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rowl_basis::Target;

use crate::choice::{Card, GpuWish, choose};
use crate::error::RenderError;
use crate::screen::{Screen, ScreenWindow};

/// A graphics card that is ready to draw.
pub struct Gpu {
    /// The card and how it is reached, for logs and reports.
    pub name: String,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    lost: Arc<AtomicBool>,
}

impl Gpu {
    /// Opens a card for pictures that no window shows.
    pub async fn without_window() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = ask_system(&instance, None, wgpu::PowerPreference::None).await?;
        Self::open(instance, adapter).await
    }

    /// Opens the card that fits a window of `size` pixels best.
    pub async fn for_window(
        window: impl ScreenWindow,
        size: [u32; 2],
        wish: &GpuWish,
    ) -> Result<(Self, Screen), RenderError> {
        let mut failed = RenderError::NoGpu("the system has no way to draw".to_owned());
        for backends in ways().await {
            // What was made in vain is gone here: a window of Android belongs to who draws on it
            // first, and nobody else can use it before that is dropped.
            match Self::for_window_by(backends, window.clone(), size, wish).await {
                Ok(done) => return Ok(done),
                Err(error) => {
                    tracing::warn!("drawing with {backends:?} does not work: {error}");
                    failed = error;
                }
            }
        }
        Err(failed)
    }

    async fn for_window_by(
        backends: wgpu::Backends,
        window: impl ScreenWindow,
        size: [u32; 2],
        wish: &GpuWish,
    ) -> Result<(Self, Screen), RenderError> {
        let display = Box::new(window.clone());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_with_display_handle(display)
        });
        let surface = instance
            .create_surface(window)
            .map_err(|error| RenderError::NoGpu(error.to_string()))?;
        let mut fitting = instance.enumerate_adapters(backends).await;
        fitting.retain(|adapter| adapter.is_surface_supported(&surface));
        let cards: Vec<Card> = fitting.iter().map(card).collect();
        let adapter = match choose(&cards, &monitors(), wish) {
            Some(at) => fitting.swap_remove(at),
            None => {
                let power = match wish {
                    GpuWish::LowPower => wgpu::PowerPreference::LowPower,
                    _ => wgpu::PowerPreference::HighPerformance,
                };
                ask_system(&instance, Some(&surface), power).await?
            }
        };
        let gpu = Self::open(instance, adapter).await?;
        let screen = Screen::new(&gpu, &gpu.adapter, surface, size)?;
        Ok((gpu, screen))
    }

    /// Another window, or a new one after the system took the first away. Images stay.
    pub fn screen(&self, window: impl ScreenWindow, size: [u32; 2]) -> Result<Screen, RenderError> {
        let surface = self
            .instance
            .create_surface(window)
            .map_err(|error| RenderError::NoGpu(error.to_string()))?;
        Screen::new(self, &self.adapter, surface, size)
    }

    /// Whether the driver gave up, as after an update or a crash of it. Then everything has to
    /// be made anew, the images as well.
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    async fn open(instance: wgpu::Instance, adapter: wgpu::Adapter) -> Result<Self, RenderError> {
        // What WebGL2 can do is enough. Only the size of images follows the card, since pictures
        // of 4K are common.
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let known = small_images().map(|(kind, _)| kind & adapter.features());
        let small = known
            .into_iter()
            .fold(wgpu::Features::empty(), |all, one| all | one);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: small,
                required_limits: limits,
                ..Default::default()
            })
            .await
            .map_err(|error| RenderError::NoGpu(error.to_string()))?;
        let lost = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&lost);
        device.set_device_lost_callback(move |reason, message| {
            // The ordinary end of the device comes here, too.
            if reason != wgpu::DeviceLostReason::Destroyed {
                tracing::error!("the graphics card was lost: {message}");
                flag.store(true, Ordering::Relaxed);
            }
        });
        // Without this an error would end the program. A picture may be wrong instead.
        device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
            tracing::error!("the graphics card refused something: {error}");
        }));
        let info = adapter.get_info();
        Ok(Self {
            name: format!("{} ({})", info.name, info.backend),
            instance,
            adapter,
            device,
            queue,
            lost,
        })
    }

    /// The format in which large images take a quarter of the memory, if the card knows one.
    pub(crate) fn small_images(&self) -> Option<Target> {
        let known = self.device.features();
        let mut all = small_images().into_iter();
        all.find(|(kind, _)| known.contains(*kind))
            .map(|(_, target)| target)
    }

    pub(crate) fn longest_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }
}

/// Ways to draw, one after the other. Elsewhere one try finds the best of all.
#[cfg(not(target_os = "android"))]
async fn ways() -> Vec<wgpu::Backends> {
    vec![wgpu::Backends::all()]
}

/// Vulkan only looks whether it is there before it gets the window: once it had it, OpenGL could
/// not take it any more. Old phones have none, or one that does not work.
#[cfg(target_os = "android")]
async fn ways() -> Vec<wgpu::Backends> {
    let vulkan = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let works = ask_system(&vulkan, None, wgpu::PowerPreference::HighPerformance).await;
    let mut ways = vec![wgpu::Backends::GL];
    match works {
        // A card that is only imitated is slower than the OpenGL of the same system.
        Ok(card) if card.get_info().device_type != wgpu::DeviceType::Cpu => {
            ways.insert(0, wgpu::Backends::VULKAN);
        }
        Ok(_) => tracing::info!("Vulkan has no real card"),
        Err(error) => tracing::info!("no Vulkan: {error}"),
    }
    ways
}

/// Best first. A card may know several.
fn small_images() -> [(wgpu::Features, Target); 3] {
    [
        (wgpu::Features::TEXTURE_COMPRESSION_BC, Target::Bc7),
        (wgpu::Features::TEXTURE_COMPRESSION_ASTC, Target::Astc),
        (wgpu::Features::TEXTURE_COMPRESSION_ETC2, Target::Etc2),
    ]
}

async fn ask_system(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
    power_preference: wgpu::PowerPreference,
) -> Result<wgpu::Adapter, RenderError> {
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|error| RenderError::NoGpu(error.to_string()))
}

fn card(adapter: &wgpu::Adapter) -> Card {
    let info = adapter.get_info();
    Card {
        name: info.name,
        vendor: info.vendor,
        device: info.device,
        bus: info.device_pci_bus_id,
    }
}

#[cfg(target_os = "linux")]
fn monitors() -> Vec<Card> {
    crate::choice::with_monitor("/sys/class/drm".as_ref())
}

/// The other systems find the card of the window themselves.
#[cfg(not(target_os = "linux"))]
fn monitors() -> Vec<Card> {
    Vec::new()
}
