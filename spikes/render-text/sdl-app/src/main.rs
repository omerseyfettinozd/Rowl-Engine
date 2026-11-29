//! K4 adayı B: SDL3 GPU (`sdl3` crate) + SDL3 pencere/giriş.
use std::time::Instant;

use common::{Frame, Recorder, Scene, Vertex};
use sdl3::event::Event;
use sdl3::gpu::{
    BlendFactor, BlendOp, BufferBinding, BufferRegion, BufferUsageFlags, ColorTargetBlendState,
    ColorTargetDescription, ColorTargetInfo, Device, Filter, GraphicsPipelineTargetInfo, LoadOp,
    PresentMode, PrimitiveType, SamplerCreateInfo, ShaderFormat, ShaderStage, StoreOp,
    SwapchainComposition, TextureCreateInfo, TextureFormat, TextureRegion, TextureSamplerBinding,
    TextureTransferInfo, TextureType, TextureUsage, TransferBufferLocation, TransferBufferUsage,
    VertexAttribute, VertexBufferDescription, VertexElementFormat, VertexInputRate, VertexInputState,
};
use sdl3::pixels::Color;

const MAX_VERTS: usize = 64 * 1024;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t_main = Instant::now();
    common::init_tracing();
    let seconds: f64 = std::env::var("RT_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let vsync = std::env::var("RT_VSYNC").is_ok_and(|v| v == "1");

    let t = Instant::now();
    let scene = Scene::new();
    let scene_ms = t.elapsed().as_secs_f64() * 1e3;

    let t = Instant::now();
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let window = video.window("rt-sdl", 1920, 1080).build()?;
    let gpu = Device::new(&video, ShaderFormat::SPIRV, false)?.with_window(&window)?;
    // sRGB takas zinciri (wgpu tarafıyla aynı renk yolu).
    gpu.set_swapchain_parameters(&window, PresentMode::Vsync, SwapchainComposition::SdrLinear)?;
    if !vsync {
        gpu.set_swapchain_parameters(&window, PresentMode::Immediate, SwapchainComposition::SdrLinear)
            .or_else(|_| gpu.set_swapchain_parameters(&window, PresentMode::Mailbox, SwapchainComposition::SdrLinear))?;
    }
    let driver = unsafe { std::ffi::CStr::from_ptr(sdl3::sys::gpu::SDL_GetGPUDeviceDriver(gpu.raw())) }
        .to_string_lossy()
        .into_owned();
    // Cihaz adı (SDL 3.4 özelliği); güvenli sarmalayıcı yok, ham çağrı.
    let dev_name = unsafe {
        let props = sdl3::sys::gpu::SDL_GetGPUDeviceProperties(gpu.raw());
        let p = sdl3::sys::properties::SDL_GetStringProperty(props, sdl3::sys::gpu::SDL_PROP_GPU_DEVICE_NAME_STRING, c"?".as_ptr());
        std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
    };

    let vs = gpu
        .create_shader()
        .with_code(ShaderFormat::SPIRV, include_bytes!("../shaders/quad.vert.spv"), ShaderStage::Vertex)
        .with_entrypoint(c"main")
        .build()?;
    let fs = gpu
        .create_shader()
        .with_code(ShaderFormat::SPIRV, include_bytes!("../shaders/quad.frag.spv"), ShaderStage::Fragment)
        .with_samplers(1)
        .with_entrypoint(c"main")
        .build()?;
    let format = gpu.get_swapchain_texture_format(&window);
    let attr = |loc, fmt, off| {
        VertexAttribute::new().with_format(fmt).with_location(loc).with_buffer_slot(0).with_offset(off)
    };
    let pipeline = gpu
        .create_graphics_pipeline()
        .with_primitive_type(PrimitiveType::TriangleList)
        .with_vertex_shader(&vs)
        .with_fragment_shader(&fs)
        .with_vertex_input_state(
            VertexInputState::new()
                .with_vertex_buffer_descriptions(&[VertexBufferDescription::new()
                    .with_slot(0)
                    .with_pitch(size_of::<Vertex>() as u32)
                    .with_input_rate(VertexInputRate::Vertex)])
                .with_vertex_attributes(&[
                    attr(0, VertexElementFormat::Float2, 0),
                    attr(1, VertexElementFormat::Float2, 8),
                    attr(2, VertexElementFormat::Float4, 16),
                ]),
        )
        .with_target_info(GraphicsPipelineTargetInfo::new().with_color_target_descriptions(&[
            ColorTargetDescription::new().with_format(format).with_blend_state(
                ColorTargetBlendState::new()
                    .with_enable_blend(true)
                    .with_src_color_blendfactor(BlendFactor::SrcAlpha)
                    .with_dst_color_blendfactor(BlendFactor::OneMinusSrcAlpha)
                    .with_color_blend_op(BlendOp::Add)
                    .with_src_alpha_blendfactor(BlendFactor::One)
                    .with_dst_alpha_blendfactor(BlendFactor::OneMinusSrcAlpha)
                    .with_alpha_blend_op(BlendOp::Add),
            ),
        ]))
        .build()?;
    drop(vs);
    drop(fs);

    let sampler = gpu.create_sampler(
        SamplerCreateInfo::new().with_min_filter(Filter::Linear).with_mag_filter(Filter::Linear),
    )?;

    // Dokuları yükle.
    let cmd = gpu.acquire_command_buffer()?;
    let copy = gpu.begin_copy_pass(&cmd)?;
    let mut textures = Vec::new();
    let mut staging = Vec::new();
    for t in scene.textures() {
        let tex = gpu.create_texture(
            TextureCreateInfo::new()
                .with_format(TextureFormat::R8g8b8a8UnormSrgb)
                .with_type(TextureType::_2D)
                .with_width(t.w)
                .with_height(t.h)
                .with_layer_count_or_depth(1)
                .with_num_levels(1)
                .with_usage(TextureUsage::SAMPLER),
        )?;
        let tb = gpu.create_transfer_buffer().with_size(t.rgba.len() as u32).with_usage(TransferBufferUsage::UPLOAD).build()?;
        let mut m = tb.map::<u8>(&gpu, false);
        m.mem_mut().copy_from_slice(&t.rgba);
        m.unmap();
        copy.upload_to_gpu_texture(
            TextureTransferInfo::new().with_transfer_buffer(&tb).with_offset(0),
            TextureRegion::new().with_texture(&tex).with_layer(0).with_width(t.w).with_height(t.h).with_depth(1),
            false,
        );
        textures.push(tex);
        staging.push(tb);
    }
    gpu.end_copy_pass(copy);
    cmd.submit()?;
    drop(staging);

    let vbuf = gpu
        .create_buffer()
        .with_size((MAX_VERTS * size_of::<Vertex>()) as u32)
        .with_usage(BufferUsageFlags::VERTEX)
        .build()?;
    let vtb = gpu
        .create_transfer_buffer()
        .with_size((MAX_VERTS * size_of::<Vertex>()) as u32)
        .with_usage(TransferBufferUsage::UPLOAD)
        .build()?;
    tracing::info!(target: "rowl.render", adapter = %dev_name, driver = %driver, "gpu.adapter");
    let gpu_ms = t.elapsed().as_secs_f64() * 1e3;

    let mut events = sdl.event_pump()?;
    let mut frame = Frame::default();
    let mut rec = Recorder::default();
    let mut t_first: Option<Instant> = None;
    let mut last: Option<Instant> = None;
    let (mut startup_ms, mut startup_exec_ms) = (0.0, None);

    'run: loop {
        for e in events.poll_iter() {
            if let Event::Quit { .. } = e {
                break 'run;
            }
        }
        let t_work = Instant::now();
        let tt = t_first.map_or(0.0, |f| f.elapsed().as_secs_f32());
        scene.build_frame(tt, &mut frame);

        let mut cmd = gpu.acquire_command_buffer()?;
        {
            let mut m = vtb.map::<Vertex>(&gpu, true);
            m.mem_mut()[..frame.verts.len()].copy_from_slice(&frame.verts);
            m.unmap();
        }
        let copy = gpu.begin_copy_pass(&cmd)?;
        copy.upload_to_gpu_buffer(
            TransferBufferLocation::new().with_offset(0).with_transfer_buffer(&vtb),
            BufferRegion::new()
                .with_offset(0)
                .with_size((frame.verts.len() * size_of::<Vertex>()) as u32)
                .with_buffer(&vbuf),
            true,
        );
        gpu.end_copy_pass(copy);

        let Ok(Some(sc)) = cmd.wait_and_acquire_swapchain_texture(&window) else {
            cmd.cancel();
            continue;
        };
        let targets = [ColorTargetInfo::default()
            .with_texture(&sc)
            .with_load_op(LoadOp::CLEAR)
            .with_store_op(StoreOp::STORE)
            .with_clear_color(Color::RGB(0, 0, 0))];
        let rp = gpu.begin_render_pass(&cmd, &targets, None)?;
        rp.bind_graphics_pipeline(&pipeline);
        rp.bind_vertex_buffers(0, &[BufferBinding::new().with_buffer(&vbuf).with_offset(0)]);
        for b in &frame.batches {
            rp.bind_fragment_samplers(0, &[TextureSamplerBinding::new().with_texture(&textures[b.tex]).with_sampler(&sampler)]);
            rp.draw_primitives(b.count as usize, 1, b.first as usize, 0);
        }
        gpu.end_render_pass(rp);
        cmd.submit()?;
        let now = Instant::now();

        match t_first {
            None => {
                t_first = Some(now);
                startup_ms = (now - t_main).as_secs_f64() * 1e3;
                startup_exec_ms = common::since_exec_ms();
                tracing::info!(target: "rowl.render", startup_ms, "frame.first");
            }
            Some(_) => {
                rec.work_ms.push((now - t_work).as_secs_f64() * 1e3);
                rec.frames_ms.push((now - last.unwrap()).as_secs_f64() * 1e3);
            }
        }
        last = Some(now);
        if (now - t_first.unwrap()).as_secs_f64() >= seconds {
            break;
        }
    }

    tracing::info!(target: "rowl.render", frames = rec.frames_ms.len(), "run.end");
    let (w, h) = window.size_in_pixels();
    let rep = rec.report(
        "sdl3-gpu",
        &format!("{dev_name} (SDL_GPU {driver})"),
        (w, h),
        startup_ms,
        startup_exec_ms,
        &scene.text_stats,
        &format!(",\n  \"scene_init_ms\": {scene_ms:.2},\n  \"gpu_window_init_ms\": {gpu_ms:.2}"),
    );
    match std::env::var("RT_OUT") {
        Ok(p) => std::fs::write(p, &rep)?,
        Err(_) => print!("{rep}"),
    }
    Ok(())
}
