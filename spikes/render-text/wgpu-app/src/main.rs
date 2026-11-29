fn main() {
    let ev = winit::event_loop::EventLoop::new().unwrap();
    rt_wgpu::run(ev);
}
