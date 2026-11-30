//! K4 adayı A: wgpu + winit.
use std::sync::Arc;
use std::time::Instant;

use common::{Frame, Recorder, Scene, Vertex};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    groups: Vec<wgpu::BindGroup>,
    vbuf: wgpu::Buffer,
    adapter_name: String,
}

struct App {
    t_main: Instant,
    scene: Option<Scene>,
    gpu: Option<Gpu>,
    frame: Frame,
    rec: Recorder,
    t_first: Option<Instant>,
    last_present: Option<Instant>,
    startup_ms: f64,
    startup_exec_ms: Option<f64>,
    seconds: f64,
    instance: wgpu::Instance,
    unthrottled: bool,
    scene_ms: f64,
    gpu_ms: f64,
    resumes: u32,
    skip_next: bool,
    frames_after_resume: u64,
}

const MAX_VERTS: u64 = 64 * 1024;

impl App {
    fn init_gpu(&mut self, el: &ActiveEventLoop) {
        let attrs = Window::default_attributes()
            .with_title("rt-wgpu")
            .with_inner_size(winit::dpi::PhysicalSize::new(1920, 1080))
            .with_resizable(false);
        let window = Arc::new(el.create_window(attrs).unwrap());
        let surface = self.instance.create_surface(window.clone()).unwrap();
        let adapter = pollster::block_on(self.instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .unwrap();
        let info = adapter.get_info();
        let adapter_name = format!("{} ({:?})", info.name, info.backend);
        tracing::info!(target: "rowl.render", adapter = %adapter_name, "gpu.adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: None,
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .unwrap();

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(caps.formats[0]);
        let vsync = cfg_var("RT_VSYNC").is_some_and(|v| v == "1");
        log::info!("present modes: {:?}", caps.present_modes);
        eprintln!("present modes: {:?}", caps.present_modes);
        let immediate = caps.present_modes.contains(&wgpu::PresentMode::Immediate);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: if vsync { wgpu::PresentMode::AutoVsync } else if immediate { wgpu::PresentMode::Immediate } else { wgpu::PresentMode::AutoNoVsync },
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::include_wgsl!("../../common/src/quad.wgsl"));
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
            label: None,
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
        let scene = self.scene.as_ref().unwrap();
        let groups = scene
            .textures()
            .iter()
            .map(|t| {
                let size = wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 };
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
                queue.write_texture(
                    tex.as_image_copy(),
                    &t.rgba,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(t.w * 4), rows_per_image: None },
                    size,
                );
                let view = tex.create_view(&Default::default());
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
        let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: MAX_VERTS * std::mem::size_of::<Vertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        window.request_redraw();
        self.gpu = Some(Gpu { window, surface, device, queue, config, pipeline, groups, vbuf, adapter_name });
    }

    fn render(&mut self, el: &ActiveEventLoop) {
        let t_work = Instant::now();
        let Some(g) = self.gpu.as_mut() else { return };
        let scene = self.scene.as_ref().unwrap();
        let t = self.t_first.map_or(0.0, |f| f.elapsed().as_secs_f32());
        scene.build_frame(t, &mut self.frame);

        let st = match g.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(s) | wgpu::CurrentSurfaceTexture::Suboptimal(s) => s,
            _ => {
                g.surface.configure(&g.device, &g.config);
                g.window.request_redraw();
                return;
            }
        };
        let view = st.texture.create_view(&Default::default());
        g.queue.write_buffer(&g.vbuf, 0, bytemuck::cast_slice(&self.frame.verts));
        let mut enc = g.device.create_command_encoder(&Default::default());
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            rp.set_pipeline(&g.pipeline);
            rp.set_vertex_buffer(0, g.vbuf.slice(..));
            for b in &self.frame.batches {
                rp.set_bind_group(0, &g.groups[b.tex], &[]);
                rp.draw(b.first..b.first + b.count, 0..1);
            }
        }
        g.queue.submit([enc.finish()]);
        g.window.pre_present_notify();
        g.queue.present(st);
        let now = Instant::now();

        if self.t_first.is_none() {
            self.t_first = Some(now);
            self.startup_ms = (now - self.t_main).as_secs_f64() * 1e3;
            self.startup_exec_ms = common::since_exec_ms();
            tracing::info!(target: "rowl.render", startup_ms = self.startup_ms, "frame.first");
        } else if self.skip_next {
            // Askıdan dönüşteki ilk kare: aradaki boşluk kare süresi değildir.
            self.skip_next = false;
            log::info!("RT_EVENT first frame after resume #{}", self.resumes);
        } else {
            self.rec.work_ms.push((now - t_work).as_secs_f64() * 1e3);
            self.rec.frames_ms.push((now - self.last_present.unwrap()).as_secs_f64() * 1e3);
            if self.resumes > 0 {
                self.frames_after_resume += 1;
            }
        }
        self.last_present = Some(now);

        if (now - self.t_first.unwrap()).as_secs_f64() >= self.seconds {
            let rep = self.rec.report(
                "wgpu+winit",
                &g.adapter_name,
                (g.config.width, g.config.height),
                self.startup_ms,
                self.startup_exec_ms,
                &scene.text_stats,
                &format!(",\n  \"scene_init_ms\": {:.2},\n  \"gpu_window_init_ms\": {:.2},\n  \"present_mode\": \"{:?}\",\n  \"resumes\": {},\n  \"frames_after_resume\": {}", self.scene_ms, self.gpu_ms, g.config.present_mode, self.resumes, self.frames_after_resume),
            );
            tracing::info!(target: "rowl.render", frames = self.rec.frames_ms.len(), "run.end");
            emit(&rep);
            el.exit();
            return;
        }
        if !self.unthrottled {
            g.window.request_redraw();
        }
    }
}

/// Ayar: önce ortam değişkeni; Android'de `adb shell setprop debug.rt.<ad> <değer>`.
fn cfg_var(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name) {
        return Some(v);
    }
    #[cfg(target_os = "android")]
    {
        unsafe extern "C" {
            fn __system_property_get(name: *const std::ffi::c_char, value: *mut std::ffi::c_char) -> i32;
        }
        let key = std::ffi::CString::new(format!("debug.rt.{}", name.trim_start_matches("RT_").to_lowercase())).ok()?;
        let mut buf = [0 as std::ffi::c_char; 92];
        let n = unsafe { __system_property_get(key.as_ptr(), buf.as_mut_ptr()) };
        if n > 0 {
            return Some(unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned());
        }
    }
    None
}

fn emit(rep: &str) {
    match std::env::var("RT_OUT") {
        Ok(p) => std::fs::write(p, rep).unwrap(),
        Err(_) => print!("{rep}"),
    }
    log::info!("RT_REPORT {}", rep.replace('\n', " "));
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.scene.is_none() {
            let t = Instant::now();
            self.scene = Some(Scene::new());
            self.scene_ms = t.elapsed().as_secs_f64() * 1e3;
        }
        if self.gpu.is_none() {
            if self.t_first.is_some() {
                self.resumes += 1;
                self.skip_next = true;
                log::info!("RT_EVENT resumed #{}", self.resumes);
                tracing::info!(target: "rowl.render", n = self.resumes, "app.resumed");
            }
            let t = Instant::now();
            self.init_gpu(el);
            self.gpu_ms = t.elapsed().as_secs_f64() * 1e3;
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // Wayland'da winit RedrawRequested'i kare geri çağrısına (ekran tazelemesine) bağlar;
        // gerçek kare maliyetini ölçmek için döngüyü buradan sürüyoruz.
        if self.unthrottled && self.gpu.is_some() {
            el.set_control_flow(winit::event_loop::ControlFlow::Poll);
            self.render(el);
        }
    }

    fn suspended(&mut self, _el: &ActiveEventLoop) {
        log::info!("RT_EVENT suspended");
        tracing::info!(target: "rowl.render", "app.suspended");
        self.gpu = None;
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                if let Some(g) = self.gpu.as_mut() {
                    g.config.width = s.width.max(1);
                    g.config.height = s.height.max(1);
                    g.surface.configure(&g.device, &g.config);
                }
            }
            WindowEvent::RedrawRequested if !self.unthrottled || self.t_first.is_none() => self.render(el),
            _ => {}
        }
    }
}

pub fn run(ev: EventLoop<()>) {
    let t_main = Instant::now();
    common::init_tracing();
    let seconds = cfg_var("RT_SECONDS").and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let mut app = App {
        t_main,
        scene: None,
        gpu: None,
        frame: Frame::default(),
        rec: Recorder::default(),
        t_first: None,
        last_present: None,
        startup_ms: 0.0,
        startup_exec_ms: None,
        seconds,
        instance,
        scene_ms: 0.0,
        gpu_ms: 0.0,
        resumes: 0,
        skip_next: false,
        frames_after_resume: 0,
        unthrottled: !cfg_var("RT_VSYNC").is_some_and(|v| v == "1"),
    };
    ev.run_app(&mut app).unwrap();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("rt"));
    let ev = EventLoop::builder().with_android_app(app).build().unwrap();
    run(ev);
}
