use std::collections::{BTreeMap, BTreeSet};

use rowl_basis::{Level, Target};
use rowl_frame::{Blend, DrawList, ImagePart, Quad, Rect, TextureId, Viewport};

use crate::error::RenderError;
use crate::filter::Glasses;
use crate::gpu::Gpu;
use crate::mesh::{Mesh, Vertex};
use crate::picture::Picture;
use crate::screen::{Next, Screen};
use crate::texture;

/// What came of drawing one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Painted {
    /// Calls to the graphics card.
    pub calls: u32,
    /// Images that were to be drawn but are not there; their places stay empty.
    pub missing: BTreeSet<TextureId>,
}

/// What came of showing one frame in a window.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    /// It is there.
    Now(Painted),
    /// The system is busy; draw it again soon.
    Later,
    /// Nobody can see the window, so nothing was drawn.
    Hidden,
}

struct Pipelines {
    format: wgpu::TextureFormat,
    normal: wgpu::RenderPipeline,
    add: wgpu::RenderPipeline,
    multiply: wgpu::RenderPipeline,
}

/// An image on the graphics card.
struct Held {
    group: wgpu::BindGroup,
    /// The part of it, from the top left, that holds the picture.
    filled: [f32; 2],
}

/// Holds the images and draws the lists.
pub struct Painter {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    shader: wgpu::ShaderModule,
    /// One set for each format that was drawn on so far; there are two or three.
    pipelines: Vec<Pipelines>,
    white: wgpu::BindGroup,
    images: BTreeMap<TextureId, Held>,
    /// Images that are filled bit by bit; they are in `images` as well.
    partial: BTreeMap<TextureId, wgpu::Texture>,
    vertices: wgpu::Buffer,
    mesh: Mesh,
    /// Made when a scene is seen through a filter for the first time.
    glasses: Option<Glasses>,
    /// What came of asking for the format of large images.
    small: Option<Option<Target>>,
}

impl Painter {
    /// A painter without images.
    pub fn new(gpu: &Gpu) -> Result<Self, RenderError> {
        let device = &gpu.device;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("image"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("quad.wgsl"));
        let white = texture::upload(gpu, [1, 1], &[255; 4])?;
        Ok(Self {
            shader,
            pipelines: Vec::new(),
            white: bind(device, &layout, &sampler, &white),
            images: BTreeMap::new(),
            partial: BTreeMap::new(),
            vertices: vertex_buffer(device, 1024),
            mesh: Mesh::default(),
            glasses: None,
            small: None,
            layout,
            sampler,
        })
    }

    /// Adds an image or puts a new one in its place: red, green, blue and alpha of each pixel,
    /// row by row, not multiplied by alpha.
    pub fn set_image(
        &mut self,
        gpu: &Gpu,
        id: TextureId,
        size: [u32; 2],
        rgba: &[u8],
    ) -> Result<(), RenderError> {
        let view = texture::upload(gpu, size, rgba)?;
        self.hold(gpu, id, &view, [1.0, 1.0]);
        self.partial.remove(&id);
        Ok(())
    }

    /// The format in which large images take a quarter of the memory, if there is one that works.
    pub(crate) fn small_images(&mut self, gpu: &Gpu) -> Option<Target> {
        if let Some(known) = self.small {
            return known;
        }
        let found = gpu.small_images().find(|target| {
            let works = !gpu.may_lie() || self.shows(gpu, *target);
            if !works {
                tracing::warn!("the driver does not know {target:?}, but says it does");
            }
            works
        });
        *self.small.insert(found)
    }

    /// Draws a white image of this format and looks whether it is seen.
    fn shows(&mut self, gpu: &Gpu, target: Target) -> bool {
        const TRIAL: TextureId = TextureId(u64::MAX);
        let white: [u8; 16] = match target {
            // Every pixel of the block has the colour behind these two bytes.
            Target::Astc => {
                let mut block = [255; 16];
                block[0] = 252;
                block[1] = 253;
                block
            }
            // Solid, then two white halves.
            Target::Etc2 => [255, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 0, 0, 0, 0, 0],
            Target::Bc7 | Target::Rgba => return true,
        };
        let size = [4; 2];
        let level = (size, white.to_vec());
        let seen = self
            .set_ready(gpu, TRIAL, target, &[level], size)
            .and_then(|()| {
                let picture = Picture::new(gpu, size)?;
                let whole = Rect::new(0.0, 0.0, 4.0, 4.0);
                let list = DrawList {
                    size: [4.0; 2],
                    quads: vec![Quad::image(whole, TRIAL)],
                    filter: None,
                };
                self.paint(gpu, &picture, &list);
                picture.read(gpu)
            });
        self.remove_image(TRIAL);
        seen.is_ok_and(|pixels| pixels.iter().all(|part| *part > 200))
    }

    /// Adds an image that is ready for the card, of which only `shown` pixels are the picture.
    pub(crate) fn set_ready(
        &mut self,
        gpu: &Gpu,
        id: TextureId,
        target: Target,
        levels: &[Level],
        shown: [u32; 2],
    ) -> Result<(), RenderError> {
        let view = texture::upload_levels(gpu, target, levels)?;
        let size = levels[0].0;
        let filled = [0, 1].map(|side| shown[side] as f32 / size[side] as f32);
        self.hold(gpu, id, &view, filled);
        self.partial.remove(&id);
        Ok(())
    }

    fn hold(&mut self, gpu: &Gpu, id: TextureId, view: &wgpu::TextureView, filled: [f32; 2]) {
        let group = bind(&gpu.device, &self.layout, &self.sampler, view);
        self.images.insert(id, Held { group, filled });
    }

    /// Fills a part of an image; the first one makes it.
    pub fn set_part(&mut self, gpu: &Gpu, part: &ImagePart) -> Result<(), RenderError> {
        let known = self.partial.get(&part.image);
        let known = known.filter(|known| [known.width(), known.height()] == part.image_size);
        let texture = match known {
            Some(texture) => texture.clone(),
            None => {
                let texture = texture::empty(gpu, part.image_size)?;
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.hold(gpu, part.image, &view, [1.0, 1.0]);
                self.partial.insert(part.image, texture.clone());
                texture
            }
        };
        texture::fill(gpu, &texture, part)
    }

    /// Makes an image out of what was drawn on a picture.
    pub fn keep_picture(&mut self, gpu: &Gpu, id: TextureId, picture: &Picture) {
        self.hold(gpu, id, &picture.view, [1.0, 1.0]);
        self.partial.remove(&id);
    }

    /// Frees the memory of an image.
    pub fn remove_image(&mut self, id: TextureId) {
        self.images.remove(&id);
        self.partial.remove(&id);
    }

    /// Draws a list on a picture, over black.
    pub fn paint(&mut self, gpu: &Gpu, picture: &Picture, list: &DrawList) -> Painted {
        self.paint_on(gpu, &picture.view, Picture::FORMAT, picture.size(), list)
    }

    /// Draws a list in a window, over black. `before_show` runs right before it is shown.
    pub fn show(
        &mut self,
        gpu: &Gpu,
        screen: &mut Screen,
        list: &DrawList,
        before_show: impl FnOnce(),
    ) -> Result<Shown, RenderError> {
        let texture = match screen.next(gpu)? {
            Next::Draw(texture) => texture,
            Next::Later => return Ok(Shown::Later),
            Next::Hidden => return Ok(Shown::Hidden),
        };
        let format = screen.format();
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(format),
            ..Default::default()
        });
        let painted = self.paint_on(gpu, &view, format, screen.size(), list);
        before_show();
        gpu.queue.present(texture);
        Ok(Shown::Now(painted))
    }

    fn pipelines(&mut self, gpu: &Gpu, format: wgpu::TextureFormat) -> usize {
        let known = self.pipelines.iter().position(|set| set.format == format);
        known.unwrap_or_else(|| {
            let make = |blend| pipeline(&gpu.device, &self.layout, &self.shader, format, blend);
            self.pipelines.push(Pipelines {
                format,
                normal: make(Blend::Normal),
                add: make(Blend::Add),
                multiply: make(Blend::Multiply),
            });
            self.pipelines.len() - 1
        })
    }

    fn paint_on(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        list: &DrawList,
    ) -> Painted {
        let images = &self.images;
        self.mesh.build(list, size, |id| {
            images.get(&id).map_or([1.0, 1.0], |image| image.filled)
        });
        let bytes: &[u8] = bytemuck::cast_slice(&self.mesh.vertices);
        if bytes.len() as u64 > self.vertices.size() {
            self.vertices =
                vertex_buffer(&gpu.device, self.mesh.vertices.len().next_power_of_two());
        }
        gpu.queue.write_buffer(&self.vertices, 0, bytes);

        let mut painted = Painted::default();
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        if self.paint_filtered(gpu, &mut encoder, target, format, size, list, &mut painted) {
            gpu.queue.submit([encoder.finish()]);
            return painted;
        }
        let pipelines = self.pipelines(gpu, format);
        let mut pass = begin(&mut encoder, target);
        let all = 0..self.mesh.batches.len();
        self.batches(&mut pass, all, pipelines, size, &mut painted);
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
        painted
    }

    /// Draws a list with a filter. Does nothing when there is none, or no memory for it.
    #[allow(clippy::too_many_arguments, reason = "it is a part of `paint_on`")]
    fn paint_filtered(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        list: &DrawList,
        painted: &mut Painted,
    ) -> bool {
        let view = Viewport::fit(list.size, size.map(|side| side as f32));
        let Some(((filter, _), view)) = list.filter.zip(view) else {
            if let Some(glasses) = &mut self.glasses {
                glasses.rest();
            }
            return false;
        };
        let sets = [Picture::FORMAT, format].map(|format| self.pipelines(gpu, format));
        let mut glasses = match self.glasses.take() {
            Some(glasses) => glasses,
            None => Glasses::new(gpu, &self.layout),
        };
        let images = (&self.layout, &self.sampler);
        let area = [view.area.x, view.area.y, view.area.w, view.area.h];
        let filtered = self.mesh.filtered;
        let done = glasses.begin(gpu, images, size).and_then(|scene| {
            let mut pass = begin(encoder, &scene);
            self.batches(&mut pass, 0..filtered, sets[0], size, painted);
            drop(pass);
            let last = glasses.show(gpu, images, encoder, format, &filter, (area, view.scale))?;
            let mut pass = begin(encoder, target);
            let edge = |at: f32, most: u32| (at.round().max(0.0) as u32).min(most);
            let (x, y) = (edge(area[0], size[0]), edge(area[1], size[1]));
            let (right, bottom) = (area[0] + area[2], area[1] + area[3]);
            let (right, bottom) = (edge(right, size[0]), edge(bottom, size[1]));
            if right > x && bottom > y {
                pass.set_scissor_rect(x, y, right - x, bottom - y);
                last.draw(&mut pass);
                painted.calls += last.calls;
            }
            let over = filtered..self.mesh.batches.len();
            self.batches(&mut pass, over, sets[1], size, painted);
            Ok(())
        });
        self.glasses = Some(glasses);
        match done {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!("the scene is shown without its filter: {error}");
                false
            }
        }
    }

    fn batches(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        which: std::ops::Range<usize>,
        pipelines: usize,
        size: [u32; 2],
        painted: &mut Painted,
    ) {
        let pipelines = &self.pipelines[pipelines];
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for batch in &self.mesh.batches[which] {
            let image = match batch.texture {
                None => &self.white,
                Some(id) => match self.images.get(&id) {
                    Some(image) => &image.group,
                    None => {
                        painted.missing.insert(id);
                        continue;
                    }
                },
            };
            pass.set_pipeline(match batch.blend {
                Blend::Normal => &pipelines.normal,
                Blend::Add => &pipelines.add,
                Blend::Multiply => &pipelines.multiply,
            });
            let [x, y, w, h] = batch.clip;
            pass.set_scissor_rect(x, y, w, h);
            pass.set_bind_group(0, image, &[]);
            pass.draw(batch.vertices.clone(), 0..1);
            painted.calls += 1;
        }
        // `wgpu` shows a picture in a browser with the last area that was drawn, and what is
        // outside of it would be black.
        pass.set_scissor_rect(0, 0, size[0], size[1]);
    }
}

/// A pass that draws on a target, over black.
fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("frame"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

fn vertex_buffer(device: &wgpu::Device, vertices: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("quads"),
        size: (vertices * size_of::<Vertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(crate) fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("image"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    blend: Blend,
) -> wgpu::RenderPipeline {
    use wgpu::BlendFactor::{Dst, One, OneMinusSrcAlpha, Zero};
    let mix = |src_factor, dst_factor| wgpu::BlendComponent {
        src_factor,
        dst_factor,
        operation: wgpu::BlendOperation::Add,
    };
    // Colours are multiplied by alpha already. Light and shadow make nothing more opaque.
    let (color, alpha) = match blend {
        Blend::Normal => (mix(One, OneMinusSrcAlpha), mix(One, OneMinusSrcAlpha)),
        Blend::Add => (mix(One, One), mix(Zero, One)),
        Blend::Multiply => (mix(Dst, OneMinusSrcAlpha), mix(Zero, One)),
    };
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("quads"),
        bind_group_layouts: &[Some(layout)],
        ..Default::default()
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("quads"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("corner"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x2, 4 => Float32x2, 5 => Float32x2],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("pixel"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState { color, alpha }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_that_works_is_found_to_work() {
        let gpu = pollster::block_on(Gpu::without_window()).unwrap();
        let mut painter = Painter::new(&gpu).unwrap();
        for target in gpu.small_images() {
            assert!(painter.shows(&gpu, target), "{target:?}");
        }
        assert_eq!(painter.small_images(&gpu), gpu.small_images().next());
        // One that the card was not asked for is refused, and black.
        for target in [Target::Astc, Target::Etc2] {
            if gpu.small_images().all(|known| known != target) {
                assert!(!painter.shows(&gpu, target), "{target:?}");
            }
        }
    }
}
