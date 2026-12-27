//! Shows a picture through a filter: other colours, less sharp.

use rowl_frame::Filter;

use crate::error::RenderError;
use crate::gpu::Gpu;
use crate::painter::bind;
use crate::picture::Picture;

/// How far a point is spread in one go, in pixels. For more the picture is made smaller first.
const SPREAD: f32 = 4.0;
/// A picture is made half as large so often at most.
const HALVES: usize = 6;
/// All passes of a frame: into the smaller ones, sideways, down, and to the target.
const PASSES: usize = HALVES + 3;
/// What a pass has to know, as in the shader.
type Glass = [f32; 12];

/// A picture that is drawn on and then looked at.
struct Layer {
    picture: Picture,
    group: wgpu::BindGroup,
}

/// The part of a target that holds the picture, in pixels.
pub(crate) type Area = [f32; 4];

pub(crate) struct Glasses {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    values: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// From one pass to the next in `values`.
    stride: u32,
    /// As large as the target, and then each half as large as the one before.
    layers: Vec<Layer>,
    /// For the way from one to itself.
    aside: Option<Layer>,
}

impl Glasses {
    pub(crate) fn new(gpu: &Gpu, image: &wgpu::BindGroupLayout) -> Self {
        let device = &gpu.device;
        let size = size_of::<Glass>() as u32;
        let stride = size.next_multiple_of(device.limits().min_uniform_buffer_offset_alignment);
        let binding = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glass"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: binding,
                count: None,
            }],
        });
        let values = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass"),
            size: u64::from(stride) * PASSES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &values,
                    offset: 0,
                    size: std::num::NonZeroU64::new(u64::from(size)),
                }),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glass"),
            bind_group_layouts: &[Some(image), Some(&layout)],
            ..Default::default()
        });
        Self {
            shader: device.create_shader_module(wgpu::include_wgsl!("filter.wgsl")),
            layout,
            pipelines: Vec::new(),
            values,
            group,
            stride,
            layers: Vec::new(),
            aside: None,
        }
    }

    /// Frees the pictures.
    pub(crate) fn rest(&mut self) {
        self.layers.clear();
        self.aside = None;
    }

    /// Where the scene has to be drawn before [`show`](Self::show), as large as the target.
    pub(crate) fn begin(
        &mut self,
        gpu: &Gpu,
        images: (&wgpu::BindGroupLayout, &wgpu::Sampler),
        size: [u32; 2],
    ) -> Result<wgpu::TextureView, RenderError> {
        if self.layers.first().map(|layer| layer.picture.size()) != Some(size) {
            self.rest();
            self.layers.push(layer(gpu, images, size)?);
        }
        Ok(self.layers[0].picture.view.clone())
    }

    /// Prepares the way of the scene to a target, and writes all of it but the last pass. That one
    /// is drawn by [`Last::draw`] in a pass of the caller.
    pub(crate) fn show(
        &mut self,
        gpu: &Gpu,
        images: (&wgpu::BindGroupLayout, &wgpu::Sampler),
        encoder: &mut wgpu::CommandEncoder,
        format: wgpu::TextureFormat,
        filter: &Filter,
        (area, scale): (Area, f32),
    ) -> Result<Last<'_>, RenderError> {
        // Half of what is spread is the deviation of a bell curve.
        let sigma = (filter.blur.max(0.0) * scale / 2.0).min(SPREAD * 2f32.powi(HALVES as i32));
        let blurred = sigma > 0.2;
        let halves = match blurred {
            true => (sigma / SPREAD).log2().ceil().clamp(0.0, HALVES as f32) as usize,
            false => 0,
        };
        while self.layers.len() <= halves {
            let size = self.layers[self.layers.len() - 1].picture.size();
            let half = size.map(|side| side.div_ceil(2));
            self.layers.push(layer(gpu, images, half)?);
        }
        let deepest = self.layers[halves].picture.size();
        if blurred && self.aside.as_ref().map(|aside| aside.picture.size()) != Some(deepest) {
            self.aside = Some(layer(gpu, images, deepest)?);
        }
        for format in [Picture::FORMAT, format] {
            if self.pipelines.iter().all(|(known, _)| *known != format) {
                let made = pipeline(&gpu.device, &self.layout, &self.shader, format);
                self.pipelines.push((format, made));
            }
        }

        let whole = self.layers[0].picture.size().map(|side| side as f32);
        // The part of a picture of this size that may be looked at, half a pixel from its edge.
        let glass = |size: [u32; 2], step: [f32; 2], sigma: f32, last: bool| -> Glass {
            let half = size.map(|side| 0.5 / side as f32);
            let low = [0, 1].map(|axis| area[axis] / whole[axis] + half[axis]);
            let high = [0, 1].map(|axis| {
                let high = (area[axis] + area[axis + 2]) / whole[axis] - half[axis];
                high.max(low[axis])
            });
            let Filter {
                gray,
                sepia,
                brightness,
                contrast,
                ..
            } = *filter;
            let last = f32::from(u8::from(last));
            [
                step[0], step[1], sigma, last, low[0], low[1], high[0], high[1], gray, sepia,
                brightness, contrast,
            ]
        };
        let mut passes: Vec<(&Layer, &Layer, Glass)> = Vec::new();
        for pair in self.layers[..=halves].windows(2) {
            let size = pair[0].picture.size();
            let step = size.map(|side| 0.5 / side as f32);
            passes.push((&pair[0], &pair[1], glass(size, step, -1.0, false)));
        }
        let from = &self.layers[halves];
        if let Some(aside) = self.aside.as_ref().filter(|_| blurred) {
            let sigma = sigma / 2f32.powi(halves as i32);
            let [wide, high] = deepest.map(|side| 1.0 / side as f32);
            passes.push((from, aside, glass(deepest, [wide, 0.0], sigma, false)));
            passes.push((aside, from, glass(deepest, [0.0, high], sigma, false)));
        }
        let known = |format| {
            let mut all = self.pipelines.iter();
            all.find(|(known, _)| *known == format)
                .map(|(_, pipeline)| pipeline)
        };
        let (Some(between), Some(last)) = (known(Picture::FORMAT), known(format)) else {
            return Err(RenderError::Read("no pipeline".to_owned()));
        };
        let mut offset = 0;
        for (from, to, glass) in &passes {
            self.write(gpu, offset, glass);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &to.picture.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(between);
            pass.set_bind_group(0, &from.group, &[]);
            pass.set_bind_group(1, &self.group, &[offset]);
            pass.draw(0..3, 0..1);
            offset += self.stride;
        }
        self.write(gpu, offset, &glass(deepest, [0.0; 2], 0.0, true));
        Ok(Last {
            pipeline: last,
            image: &from.group,
            values: &self.group,
            offset,
            calls: passes.len() as u32 + 1,
        })
    }

    fn write(&self, gpu: &Gpu, offset: u32, glass: &Glass) {
        let bytes = bytemuck::cast_slice(glass);
        gpu.queue
            .write_buffer(&self.values, u64::from(offset), bytes);
    }
}

/// The pass that brings the scene to its target.
pub(crate) struct Last<'a> {
    pipeline: &'a wgpu::RenderPipeline,
    image: &'a wgpu::BindGroup,
    values: &'a wgpu::BindGroup,
    offset: u32,
    /// Calls to the graphics card, with those before.
    pub(crate) calls: u32,
}

impl Last<'_> {
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(self.pipeline);
        pass.set_bind_group(0, self.image, &[]);
        pass.set_bind_group(1, self.values, &[self.offset]);
        pass.draw(0..3, 0..1);
    }
}

fn layer(
    gpu: &Gpu,
    (layout, sampler): (&wgpu::BindGroupLayout, &wgpu::Sampler),
    size: [u32; 2],
) -> Result<Layer, RenderError> {
    let picture = Picture::new(gpu, size)?;
    let group = bind(&gpu.device, layout, sampler, &picture.view);
    Ok(Layer { picture, group })
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("glass"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("corner"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("pixel"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
