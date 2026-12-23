use std::collections::{BTreeMap, BTreeSet};

use rowl_frame::{Blend, DrawList, TextureId};

use crate::error::RenderError;
use crate::gpu::Gpu;
use crate::mesh::{Mesh, Vertex};
use crate::picture::Picture;
use crate::texture;

/// What came of drawing one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Painted {
    /// Calls to the graphics card.
    pub calls: u32,
    /// Images that were to be drawn but are not there; their places stay empty.
    pub missing: BTreeSet<TextureId>,
}

/// Holds the images and draws the lists.
pub struct Painter {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    normal: wgpu::RenderPipeline,
    add: wgpu::RenderPipeline,
    multiply: wgpu::RenderPipeline,
    white: wgpu::BindGroup,
    images: BTreeMap<TextureId, wgpu::BindGroup>,
    vertices: wgpu::Buffer,
    mesh: Mesh,
}

impl Painter {
    /// A painter for pictures.
    pub fn new(gpu: &Gpu) -> Result<Self, RenderError> {
        Self::with_format(gpu, Picture::FORMAT)
    }

    fn with_format(gpu: &Gpu, format: wgpu::TextureFormat) -> Result<Self, RenderError> {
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
        let pipeline = |blend| pipeline(device, &layout, &shader, format, blend);
        let white = texture::upload(gpu, [1, 1], &[255; 4])?;
        Ok(Self {
            normal: pipeline(Blend::Normal),
            add: pipeline(Blend::Add),
            multiply: pipeline(Blend::Multiply),
            white: bind(device, &layout, &sampler, &white),
            images: BTreeMap::new(),
            vertices: vertex_buffer(device, 1024),
            mesh: Mesh::default(),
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
        let image = bind(&gpu.device, &self.layout, &self.sampler, &view);
        self.images.insert(id, image);
        Ok(())
    }

    /// Frees the memory of an image.
    pub fn remove_image(&mut self, id: TextureId) {
        self.images.remove(&id);
    }

    /// Draws a list on a picture, over black.
    pub fn paint(&mut self, gpu: &Gpu, picture: &Picture, list: &DrawList) -> Painted {
        self.paint_on(gpu, &picture.view, picture.size(), list)
    }

    fn paint_on(
        &mut self,
        gpu: &Gpu,
        target: &wgpu::TextureView,
        size: [u32; 2],
        list: &DrawList,
    ) -> Painted {
        self.mesh.build(list, size);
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
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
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
            });
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            for batch in &self.mesh.batches {
                let image = match batch.texture {
                    None => &self.white,
                    Some(id) => match self.images.get(&id) {
                        Some(image) => image,
                        None => {
                            painted.missing.insert(id);
                            continue;
                        }
                    },
                };
                pass.set_pipeline(match batch.blend {
                    Blend::Normal => &self.normal,
                    Blend::Add => &self.add,
                    Blend::Multiply => &self.multiply,
                });
                let [x, y, w, h] = batch.clip;
                pass.set_scissor_rect(x, y, w, h);
                pass.set_bind_group(0, image, &[]);
                pass.draw(batch.vertices.clone(), 0..1);
                painted.calls += 1;
            }
        }
        gpu.queue.submit([encoder.finish()]);
        painted
    }
}

fn vertex_buffer(device: &wgpu::Device, vertices: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("quads"),
        size: (vertices * size_of::<Vertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind(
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
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4],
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
