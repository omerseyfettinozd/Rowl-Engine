//! K7 web denemesi: Luau (C++, wasi-sdk) + wgpu + wasm-bindgen TEK ikilide,
//! hedef `wasm32-unknown-unknown`.
use mlua::{Lua, LuaOptions, StdLib, Value, VmState};
use std::fmt::Write;
use wasm_bindgen::prelude::*;

/// Rust ve WASI libc aynı doğrusal belleği tek ayırıcıyla yönetmeli
/// (mlua 0.12.3 `tests/wasm` örneğinden).
mod allocator {
    use std::alloc::{GlobalAlloc, Layout};
    use std::ffi::c_void;
    struct WasiAllocator;
    unsafe extern "C" {
        fn posix_memalign(ptr: *mut *mut c_void, align: usize, size: usize) -> i32;
        fn free(ptr: *mut c_void);
    }
    unsafe impl GlobalAlloc for WasiAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let mut ptr = std::ptr::null_mut();
            let align = layout.align().max(size_of::<usize>());
            // SAFETY: hizalama ikinin kuvveti ve işaretçi boyutundan küçük değil.
            if unsafe { posix_memalign(&mut ptr, align, layout.size()) } != 0 {
                return std::ptr::null_mut();
            }
            ptr.cast()
        }
        unsafe fn dealloc(&self, ptr: *mut u8, _: Layout) {
            // SAFETY: işaretçi posix_memalign'dan geldi.
            unsafe { free(ptr.cast()) };
        }
    }
    #[global_allocator]
    static ALLOCATOR: WasiAllocator = WasiAllocator;
}

unsafe extern "C" {
    fn __wasm_call_ctors();
}

#[wasm_bindgen]
extern "C" {
    /// Kurucular saat sorar; WASI karşılığı belleği önceden bilmeli.
    #[wasm_bindgen(js_namespace = globalThis, js_name = __wasiSetMemory)]
    fn set_wasi_memory(memory: JsValue);
}

/// C++ statik kurucuları BİR kez çalışır. Bu başvuru olmadan wasm-ld her
/// dışa aktarımı "komut" gibi sarar: kurucular her çağrıda (iç içe çağrıda
/// da) yeniden koşar ve Luau sonsuz döngüye girer (ilk denemede oldu).
#[wasm_bindgen(start)]
fn start() {
    set_wasi_memory(wasm_bindgen::memory());
    // SAFETY: modül örneklenince tek kez, başka C++ kodundan önce.
    unsafe { __wasm_call_ctors() };
}

/// `std::time::Instant` bu hedefte yok; saat JS'den.
fn now_ms() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}

/// Korumalı alan ve hız denemesi. Aynı VM çağrılar arasında yaşar mı diye
/// iki kez çağrılabilir.
#[wasm_bindgen]
pub fn script_report() -> Result<String, JsValue> {
    run().map_err(|e| JsValue::from_str(&e.to_string()))
}

fn run() -> mlua::Result<String> {
    let mut out = String::new();
    let lua = Lua::new_with(StdLib::MATH | StdLib::STRING | StdLib::TABLE, LuaOptions::new())?;
    lua.set_memory_limit(64 * 1024 * 1024)?;
    let deadline = std::rc::Rc::new(std::cell::Cell::new(f64::INFINITY));
    let d = deadline.clone();
    lua.set_interrupt(move |_| {
        if now_ms() > d.get() {
            return Err(mlua::Error::runtime("süre sınırı aşıldı"));
        }
        Ok(VmState::Continue)
    });
    for name in ["getfenv", "setfenv", "newproxy", "collectgarbage", "loadstring", "require"] {
        lua.globals().set(name, Value::Nil)?;
    }
    lua.sandbox(true)?;

    for name in ["io", "os and os.execute", "require", "loadstring"] {
        let v: Value = lua.load(format!("return {name}")).eval()?;
        writeln!(out, "erisim:{name} = {}", v.type_name()).unwrap();
    }
    for (name, src) in [
        ("sonsuz_dongu", "while true do end"),
        ("pcall_dongu", "while true do pcall(function() while true do end end) end"),
        ("desen_geri_izleme", "return string.find(string.rep('a', 3000), string.rep('a*', 10) .. 'b')"),
        ("bellek_200MiB", "return string.rep('x', 200*1024*1024)"),
        ("salt_okunur", "string.rep = nil"),
        ("hata", "error('deneme')"),
        ("derin_ozyineleme", "local function f() return 1 + f() end return f()"),
        ("lt_ozyineleme", "local mt = {} mt.__lt = function(a, b) return a < b end return setmetatable({}, mt) < setmetatable({}, mt)"),
    ] {
        let t = now_ms();
        deadline.set(t + 5.0);
        let r = lua.load(src).exec();
        deadline.set(f64::INFINITY);
        let ms = now_ms() - t;
        let alive: i32 = lua.load("return 1 + 1").eval()?;
        let note = match &r {
            Ok(()) => "KALDI: hata yok".to_string(),
            Err(e) => format!("GECTI: {}", e.to_string().lines().next().unwrap_or("")),
        };
        writeln!(out, "{name}\t{ms:.2} ms\tvm={}\t{note}", alive == 2).unwrap();
    }
    let vars = lua.create_table()?;
    vars.set("gold", 25)?;
    vars.set("met_evelyn", false)?;
    let inv = lua.create_sequence_from(["fener", "ip", "harita", "mektup", "anahtar"])?;
    inv.set_readonly(true);
    vars.set("inventory", inv)?;
    let aff = lua.create_table()?;
    aff.set("margot", 7)?;
    aff.set_readonly(true);
    vars.set("affinity", aff)?;
    vars.set(
        "has",
        lua.create_function(|_, (list, item): (mlua::Table, mlua::LuaString)| {
            for v in list.sequence_values::<mlua::LuaString>() {
                if v? == item {
                    return Ok(true);
                }
            }
            Ok(false)
        })?,
    )?;
    vars.set_readonly(true);
    let cond = lua
        .load(r#"return gold >= 10 and has(inventory, "anahtar") and affinity.margot >= 5 and not met_evelyn"#)
        .set_environment(vars)
        .into_function()?;
    // Tarayıcı saati kaba; 1000'lik kümeler ölçülür.
    let mut samples: Vec<f64> = (0..300)
        .map(|_| {
            let t = now_ms();
            for _ in 0..1000 {
                assert!(cond.call::<bool>(()).unwrap());
            }
            now_ms() - t // 1000 çağrının ms değeri = çağrı başına µs
        })
        .collect();
    samples.sort_by(f64::total_cmp);
    writeln!(out, "kosul\tortanca={:.2} us\tp99={:.2} us (1000'lik küme ortalaması)", samples[150], samples[297]).unwrap();
    Ok(out)
}

/// wgpu aynı ikilide: tuvali tek renge boyar, kullanılan arka ucu döner.
#[wasm_bindgen]
pub async fn draw(canvas: web_sys::HtmlCanvasElement) -> Result<String, JsValue> {
    let err = |e: String| JsValue::from_str(&e);
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL;
    let instance = wgpu::util::new_instance_with_webgpu_detection(desc).await;
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
        .map_err(|e| err(e.to_string()))?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })
        .await
        .map_err(|e| err(e.to_string()))?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_webgl2_defaults(),
            ..Default::default()
        })
        .await
        .map_err(|e| err(e.to_string()))?;
    let config = surface
        .get_default_config(&adapter, canvas.width(), canvas.height())
        .ok_or_else(|| err("yüzey ayarı yok".into()))?;
    surface.configure(&device, &config);
    let wgpu::CurrentSurfaceTexture::Success(frame) = surface.get_current_texture() else {
        return Err(err("kare alınamadı".into()));
    };
    let view = frame.texture.create_view(&Default::default());
    let mut enc = device.create_command_encoder(&Default::default());
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.0, g: 0.6, b: 0.3, a: 1.0 }),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    queue.submit([enc.finish()]);
    queue.present(frame);
    Ok(format!("wgpu: {:?}", adapter.get_info().backend))
}
