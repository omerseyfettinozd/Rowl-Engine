//! K41 ortak sahne: arka plan + karakter + metin kutusu, wgpu ile çizilir.
//! İki aday da aynı kodu kullanır: egui kendi aygıtında bir dokuya çizdirir,
//! Avalonia ise `native/` cdylib'i üzerinden ekran dışı çizip kareyi kopyalar.
//! `spikes/render-text/common` (PR #23) kodundan türetildi; sahne artık parametrelidir.

mod offscreen;
pub use offscreen::Offscreen;

use std::collections::HashMap;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Wrap,
    fontdb,
};
use serde::Deserialize;

pub const W: f32 = 1920.0;
pub const H: f32 = 1080.0;
const ATLAS: u32 = 2048;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Params {
    pub speaker: String,
    pub show_speaker: bool,
    pub dialog: String,
    pub text_size: f32,
    pub text_color: String,
    pub char_visible: bool,
    pub char_x: f32,
    pub char_y: f32,
    pub char_scale: f32,
    pub char_flip: bool,
    pub char_tint: String,
    pub expression: String,
    pub background: String,
    pub bg_tint: String,
    pub box_color: String,
    pub box_opacity: f32,
    pub box_y: f32,
    pub box_height: f32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            speaker: "Eleni".into(),
            show_speaker: true,
            dialog: String::new(),
            text_size: 40.0,
            text_color: "#fff7e6".into(),
            char_visible: true,
            char_x: 770.0,
            char_y: 300.0,
            char_scale: 1.0,
            char_flip: false,
            char_tint: "#ffffff".into(),
            expression: "Sakin".into(),
            background: "Gündüz".into(),
            bg_tint: "#ffffff".into(),
            box_color: "#080814".into(),
            box_opacity: 0.7,
            box_y: 760.0,
            box_height: 280.0,
        }
    }
}

/// "#rrggbb" → doğrusal RGB (hedef sRGB olduğu için).
fn rgb(hex: &str) -> [f32; 3] {
    let h = hex.trim_start_matches('#');
    let c = |i: usize| {
        let v = h.get(i..i + 2).and_then(|s| u8::from_str_radix(s, 16).ok()).unwrap_or(255);
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    [c(0), c(2), c(4)]
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}

const TEX_BG: usize = 0;
const TEX_SPRITE: usize = 1;
const TEX_WHITE: usize = 2;
const TEX_ATLAS: usize = 3;

#[derive(Default)]
struct Frame {
    verts: Vec<Vertex>,
    batches: Vec<(usize, u32, u32)>,
}

impl Frame {
    fn quad(&mut self, tex: usize, r: [f32; 4], uv: [f32; 4], color: [f32; 4]) {
        let [x, y, w, h] = r;
        let [u0, v0, u1, v1] = uv;
        let first = self.verts.len() as u32;
        let v = |px, py, u, vv| Vertex { pos: [px, py], uv: [u, vv], color };
        self.verts.extend_from_slice(&[
            v(x, y, u0, v0),
            v(x + w, y, u1, v0),
            v(x, y + h, u0, v1),
            v(x + w, y, u1, v0),
            v(x + w, y + h, u1, v1),
            v(x, y + h, u0, v1),
        ]);
        match self.batches.last_mut() {
            Some(b) if b.0 == tex && b.1 + b.2 == first => b.2 += 6,
            _ => self.batches.push((tex, first, 6)),
        }
    }
}

#[derive(Clone, Copy)]
struct Placed {
    rect: [u32; 4],
    offset: [i32; 2],
    color: bool,
}

/// Dizgi + glif atlası. Atlas dolunca sıfırlanır (deneme için yeterli).
struct Text {
    fonts: FontSystem,
    cache: SwashCache,
    atlas: Vec<u8>,
    placed: HashMap<CacheKey, Option<Placed>>,
    shelf: (u32, u32, u32),
    dirty: bool,
}

const FONT_UI: &[u8] =
    include_bytes!("../../../../samples/first_light/Assets/fonts/default.ttf");
const FONT_AR: &[u8] = include_bytes!("/usr/share/fonts/noto/NotoSansArabic-Regular.ttf");
const FONT_EMOJI: &[u8] = include_bytes!("/usr/share/fonts/noto/NotoColorEmoji.ttf");
const IMG_BG: &[u8] = include_bytes!("../../../../samples/first_light/Assets/images/meadow.jpg");
const IMG_SPRITE: &[u8] =
    include_bytes!("../../../../samples/first_light/Assets/images/margot.jpg");

impl Text {
    fn new() -> Self {
        let mut db = fontdb::Database::new();
        for f in [FONT_UI, FONT_AR, FONT_EMOJI] {
            db.load_font_data(f.to_vec());
        }
        let mut t = Text {
            fonts: FontSystem::new_with_locale_and_db("tr-TR".into(), db),
            cache: SwashCache::new(),
            atlas: vec![0; (ATLAS * ATLAS * 4) as usize],
            placed: HashMap::new(),
            shelf: (4, 0, 0),
            dirty: true,
        };
        t.reset_atlas();
        t
    }

    fn reset_atlas(&mut self) {
        self.atlas.fill(0);
        self.placed.clear();
        self.shelf = (4, 0, 0);
        self.dirty = true;
    }

    fn glyph(&mut self, key: CacheKey) -> Option<Placed> {
        if let Some(p) = self.placed.get(&key) {
            return *p;
        }
        let img = self.cache.get_image_uncached(&mut self.fonts, key);
        let placed = img.and_then(|img| {
            let (w, h) = (img.placement.width, img.placement.height);
            if w == 0 || h == 0 {
                return None;
            }
            let (mut sx, mut sy, mut sh) = self.shelf;
            if sx + w + 1 > ATLAS {
                sx = 0;
                sy += sh + 1;
                sh = 0;
            }
            if sy + h >= ATLAS {
                self.reset_atlas();
                (sx, sy, sh) = self.shelf;
            }
            let color = matches!(img.content, SwashContent::Color);
            for yy in 0..h {
                for xx in 0..w {
                    let d = (((sy + yy) * ATLAS + sx + xx) * 4) as usize;
                    let i = (yy * w + xx) as usize;
                    let px = match img.content {
                        SwashContent::Mask => [255, 255, 255, img.data[i]],
                        SwashContent::Color => img.data[i * 4..i * 4 + 4].try_into().unwrap(),
                        SwashContent::SubpixelMask => [255, 255, 255, img.data[i * 4 + 1]],
                    };
                    self.atlas[d..d + 4].copy_from_slice(&px);
                }
            }
            self.shelf = (sx + w + 1, sy, sh.max(h));
            self.dirty = true;
            Some(Placed { rect: [sx, sy, w, h], offset: [img.placement.left, img.placement.top], color })
        });
        self.placed.insert(key, placed);
        placed
    }

    /// `text`i verilen kutuya dizip çizer; kutudan taşan satırlar atlanır.
    fn draw(&mut self, f: &mut Frame, text: &str, size: f32, area: [f32; 4], color: [f32; 4]) {
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.3));
        buf.set_wrap(Wrap::WordOrGlyph);
        buf.set_size(Some(area[2]), Some(area[3]));
        let attrs = Attrs::new().family(Family::Name("Liberation Sans"));
        buf.set_text(text, &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        let a = ATLAS as f32;
        let runs: Vec<_> = buf
            .layout_runs()
            .take_while(|r| r.line_top + r.line_height <= area[3] + 1.0)
            .map(|r| {
                (r.line_y, r.glyphs.iter().map(|g| g.physical((0.0, 0.0), 1.0)).collect::<Vec<_>>())
            })
            .collect();
        for (line_y, glyphs) in runs {
            for pg in glyphs {
                let Some(p) = self.glyph(pg.cache_key) else { continue };
                let [x, y, w, h] = p.rect.map(|v| v as f32);
                let c = if p.color { [1.0, 1.0, 1.0, color[3]] } else { color };
                f.quad(
                    TEX_ATLAS,
                    [
                        area[0] + (pg.x + p.offset[0]) as f32,
                        area[1] + line_y + (pg.y - p.offset[1]) as f32,
                        w,
                        h,
                    ],
                    [x / a, y / a, (x + w) / a, (y + h) / a],
                    c,
                );
            }
        }
    }
}

pub struct SceneRenderer {
    pipeline: wgpu::RenderPipeline,
    textures: Vec<wgpu::Texture>,
    groups: Vec<wgpu::BindGroup>,
    vbuf: wgpu::Buffer,
    vcap: u64,
    text: Text,
    frame: Frame,
    bg_uv: [f32; 4],
}

impl SceneRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let decode = |b: &[u8]| image::load_from_memory(b).expect("görsel").to_rgba8();
        let bg = decode(IMG_BG);
        let (bw, bh) = (bg.width() as f32, bg.height() as f32);
        let s = (W / bw).max(H / bh);
        let (vw, vh) = (W / s / bw, H / s / bh);
        let bg_uv = [(1.0 - vw) / 2.0, (1.0 - vh) / 2.0, (1.0 + vw) / 2.0, (1.0 + vh) / 2.0];
        let mut spr = decode(IMG_SPRITE);
        let (sw, sh) = (spr.width() as f32, spr.height() as f32);
        for (x, y, p) in spr.enumerate_pixels_mut() {
            let dx = (x as f32 / sw - 0.5) / 0.42;
            let dy = (y as f32 / sh - 0.5) / 0.5;
            let d = (dx * dx + dy * dy).sqrt();
            p.0[3] = (((1.0 - d) * 12.0).clamp(0.0, 1.0) * 255.0) as u8;
        }

        let shader = device.create_shader_module(wgpu::include_wgsl!("quad.wgsl"));
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let make = |w: u32, h: u32, rgba: Option<&[u8]>| {
            let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            if let Some(data) = rgba {
                write(queue, &tex, data, w, h);
            }
            tex
        };
        let textures = vec![
            make(bg.width(), bg.height(), Some(&bg)),
            make(spr.width(), spr.height(), Some(&spr)),
            make(2, 2, Some(&[255; 16])),
            make(ATLAS, ATLAS, None),
        ];
        let groups = textures
            .iter()
            .map(|t| {
                let view = t.create_view(&Default::default());
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    ],
                })
            })
            .collect();
        let vcap = 6 * 4096;
        let vbuf = vertex_buffer(device, vcap);
        SceneRenderer { pipeline, textures, groups, vbuf, vcap, text: Text::new(), frame: Frame::default(), bg_uv }
    }

    fn build(&mut self, p: &Params) {
        let f = &mut self.frame;
        f.verts.clear();
        f.batches.clear();
        let tone = match p.background.as_str() {
            "Akşam" => [1.0, 0.6, 0.45],
            "Gece" => [0.2, 0.25, 0.55],
            _ => [1.0, 1.0, 1.0],
        };
        let bt = rgb(&p.bg_tint);
        f.quad(TEX_BG, [0.0, 0.0, W, H], self.bg_uv, [tone[0] * bt[0], tone[1] * bt[1], tone[2] * bt[2], 1.0]);
        if p.char_visible {
            let c = rgb(&p.char_tint);
            let uv = if p.char_flip { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 0.0, 1.0, 1.0] };
            f.quad(TEX_SPRITE, [p.char_x, p.char_y, 380.0 * p.char_scale, 450.0 * p.char_scale], uv, [c[0], c[1], c[2], 1.0]);
        }
        let bc = rgb(&p.box_color);
        f.quad(TEX_WHITE, [80.0, p.box_y, 1760.0, p.box_height], [0.25, 0.25, 0.75, 0.75], [bc[0], bc[1], bc[2], p.box_opacity]);
        let tc = rgb(&p.text_color);
        let color = [tc[0], tc[1], tc[2], 1.0];
        let mut top = p.box_y + 24.0;
        let size = p.text_size.clamp(8.0, 120.0);
        if p.show_speaker {
            let name = format!("{} ({})", p.speaker, p.expression);
            self.text.draw(f, &name, size, [120.0, top, 1680.0, size * 1.4], [1.0, 0.6, 0.2, 1.0]);
            top += size * 1.4;
        }
        // Kutuya sığacak kadarını diz; 5000 karakterlik metnin tamamını her karede dizmek gerekmez.
        let cut = p.dialog.char_indices().nth(600).map_or(p.dialog.len(), |(i, _)| i);
        let room = (p.box_y + p.box_height - top - 12.0).max(0.0);
        self.text.draw(f, &p.dialog[..cut], size, [120.0, top, 1680.0, room], color);
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        params: &Params,
    ) {
        self.build(params);
        if self.text.dirty {
            write(queue, &self.textures[TEX_ATLAS], &self.text.atlas, ATLAS, ATLAS);
            self.text.dirty = false;
        }
        let n = self.frame.verts.len() as u64;
        if n > self.vcap {
            self.vcap = n.next_power_of_two();
            self.vbuf = vertex_buffer(device, self.vcap);
        }
        queue.write_buffer(&self.vbuf, 0, bytemuck::cast_slice(&self.frame.verts));
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        rp.set_pipeline(&self.pipeline);
        rp.set_vertex_buffer(0, self.vbuf.slice(..));
        for &(tex, first, count) in &self.frame.batches {
            rp.set_bind_group(0, &self.groups[tex], &[]);
            rp.draw(first..first + count, 0..1);
        }
        tracing::debug!(target: "rowl.render", quads = n / 6, "scene.rendered");
    }
}

fn vertex_buffer(device: &wgpu::Device, verts: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: verts * std::mem::size_of::<Vertex>() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn write(queue: &wgpu::Queue, tex: &wgpu::Texture, data: &[u8], w: u32, h: u32) {
    queue.write_texture(
        tex.as_image_copy(),
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}
