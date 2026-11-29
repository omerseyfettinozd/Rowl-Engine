//! Düz C ABI köprüsü — adaylar (a) csbindgen ve (b) cbindgen + elle C# bu yüzeyi paylaşır.
//!
//! Sözleşme:
//! - Dizgiler girişte (işaretçi, uzunluk) UTF-8; Rust onları yalnız çağrı süresince ödünç alır.
//! - Çıkış dizgileri ÇAĞIRANIN tamponuna yazılır (`buf`, `cap`, `out_len`). Rust bellek
//!   ayırıp C#'a vermez → C# tarafında `Free` yoktur. Tampon küçükse `BufferTooSmall`
//!   döner ve `out_len` gereken boyutu söyler.
//! - Her çağrı `RowlStatus` döner; ayrıntılı ileti `rowl_last_error` ile (iş parçacığına özel).
//! - Tutamak (handle) bir kimliktir, işaretçi değil: kapanmış/yanlış tutamak `InvalidHandle` verir.
//! - Olay geri çağırması kilit bırakıldıktan sonra çağrılır; içinden köprüye dönmek güvenlidir.

use bridge_core::{BridgeError, Scene};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, OnceLock};

#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowlStatus {
    Ok = 0,
    NotFound = 1,
    InvalidJson = 2,
    ObjectNotFound = 3,
    FieldNotFound = 4,
    InvalidHandle = 5,
    InvalidUtf8 = 6,
    BufferTooSmall = 7,
    Panic = 8,
    InvalidArgument = 9,
}

struct Registry {
    scenes: HashMap<usize, Scene>,
    next: usize,
}

fn registry() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Registry { scenes: HashMap::new(), next: 1 }))
}

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
    static OUT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn status_of(e: &BridgeError) -> RowlStatus {
    match e.code() {
        1 => RowlStatus::NotFound,
        2 => RowlStatus::InvalidJson,
        3 => RowlStatus::ObjectNotFound,
        4 => RowlStatus::FieldNotFound,
        5 => RowlStatus::InvalidHandle,
        _ => RowlStatus::InvalidUtf8,
    }
}

fn fail(e: BridgeError) -> RowlStatus {
    let s = status_of(&e);
    LAST_ERROR.with(|l| {
        let mut l = l.borrow_mut();
        l.clear();
        use std::fmt::Write;
        let _ = write!(l, "{e}");
    });
    s
}

fn guard(f: impl FnOnce() -> Result<(), BridgeError>) -> RowlStatus {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(())) => RowlStatus::Ok,
        Ok(Err(e)) => fail(e),
        Err(_) => RowlStatus::Panic,
    }
}

/// # Safety
/// `ptr` `len` bayt boyunca okunabilir olmalı (len == 0 ise null olabilir).
unsafe fn str_arg<'a>(ptr: *const u8, len: usize) -> Result<&'a str, BridgeError> {
    if len == 0 {
        return Ok("");
    }
    if ptr.is_null() {
        return Err(BridgeError::InvalidUtf8);
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes).map_err(|_| BridgeError::InvalidUtf8)
}

/// # Safety
/// `buf` `cap` bayt yazılabilir olmalı; `out_len` geçerli bir işaretçi olmalı.
unsafe fn write_out(src: &[u8], buf: *mut u8, cap: usize, out_len: *mut usize) -> RowlStatus {
    if out_len.is_null() {
        return RowlStatus::InvalidArgument;
    }
    unsafe { *out_len = src.len() };
    if src.len() > cap || (buf.is_null() && !src.is_empty()) {
        return RowlStatus::BufferTooSmall;
    }
    unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), buf, src.len()) };
    RowlStatus::Ok
}

/// Ölçüm tabanı: hiçbir iş yapmayan çağrı (sınırın çıplak maliyeti).
#[unsafe(no_mangle)]
pub extern "C" fn rowl_noop(x: u64) -> u64 {
    x.wrapping_add(1)
}

/// # Safety
/// `path` `path_len` bayt okunabilir; `out_handle` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_scene_open(
    path: *const u8,
    path_len: usize,
    out_handle: *mut usize,
) -> RowlStatus {
    if out_handle.is_null() {
        return RowlStatus::InvalidArgument;
    }
    guard(|| {
        let path = unsafe { str_arg(path, path_len)? };
        let scene = Scene::open(path)?;
        let mut r = registry().lock().unwrap();
        let h = r.next;
        r.next += 1;
        r.scenes.insert(h, scene);
        unsafe { *out_handle = h };
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn rowl_scene_close(handle: usize) -> RowlStatus {
    guard(|| {
        let removed = registry().lock().unwrap().scenes.remove(&handle);
        removed.map(|_| ()).ok_or(BridgeError::InvalidHandle)
    })
}

/// # Safety
/// Dizgi işaretçileri verilen uzunlukta okunabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_component_set_field(
    handle: usize,
    object_id: u64,
    component: *const u8,
    component_len: usize,
    field: *const u8,
    field_len: usize,
    json: *const u8,
    json_len: usize,
) -> RowlStatus {
    guard(|| {
        let component = unsafe { str_arg(component, component_len)? };
        let field = unsafe { str_arg(field, field_len)? };
        let json = unsafe { str_arg(json, json_len)? };
        let listeners = {
            let mut r = registry().lock().unwrap();
            let scene = r.scenes.get_mut(&handle).ok_or(BridgeError::InvalidHandle)?;
            scene.set_field(object_id, component, field, json)?;
            if scene.has_listeners() { scene.listeners() } else { Vec::new() }
        };
        for l in listeners {
            l(object_id, component, field, json);
        }
        Ok(())
    })
}

/// # Safety
/// Dizgi işaretçileri okunabilir; `buf` `cap` bayt yazılabilir; `out_len` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_component_get_field(
    handle: usize,
    object_id: u64,
    component: *const u8,
    component_len: usize,
    field: *const u8,
    field_len: usize,
    buf: *mut u8,
    cap: usize,
    out_len: *mut usize,
) -> RowlStatus {
    let mut status = RowlStatus::Ok;
    let g = guard(|| {
        let component = unsafe { str_arg(component, component_len)? };
        let field = unsafe { str_arg(field, field_len)? };
        let r = registry().lock().unwrap();
        let scene = r.scenes.get(&handle).ok_or(BridgeError::InvalidHandle)?;
        OUT_BUF.with(|o| {
            let mut o = o.borrow_mut();
            scene.get_field_into(object_id, component, field, &mut o)?;
            status = unsafe { write_out(&o, buf, cap, out_len) };
            Ok(())
        })
    });
    if g != RowlStatus::Ok { g } else { status }
}

/// Bu iş parçacığındaki son hatanın iletisi (UTF-8), çağıranın tamponuna.
///
/// # Safety
/// `buf` `cap` bayt yazılabilir; `out_len` yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rowl_last_error(buf: *mut u8, cap: usize, out_len: *mut usize) -> RowlStatus {
    LAST_ERROR.with(|l| unsafe { write_out(l.borrow().as_bytes(), buf, cap, out_len) })
}

/// Ham işaretçiyi iş parçacıkları arasında taşımak için; sahiplik C# tarafındadır
/// (C# `GCHandle` tutar, `rowl_unsubscribe` sonrası bırakır).
#[derive(Clone, Copy)]
struct UserData(*mut c_void);
unsafe impl Send for UserData {}
unsafe impl Sync for UserData {}

/// "Alan değişti" aboneliği. Geri çağırmadaki dizgiler yalnız çağrı süresince geçerlidir.
/// Dönüş: abonelik kimliği (0 = hata).
#[unsafe(no_mangle)]
pub extern "C" fn rowl_subscribe(
    handle: usize,
    callback: extern "C" fn(
        user_data: *mut c_void,
        object_id: u64,
        component: *const u8,
        component_len: usize,
        field: *const u8,
        field_len: usize,
        json: *const u8,
        json_len: usize,
    ),
    user_data: *mut c_void,
) -> u64 {
    let ud = UserData(user_data);
    let mut r = registry().lock().unwrap();
    let Some(scene) = r.scenes.get_mut(&handle) else {
        fail(BridgeError::InvalidHandle);
        return 0;
    };
    scene.subscribe(Arc::new(move |obj, c: &str, f: &str, j: &str| {
        let ud = ud;
        callback(ud.0, obj, c.as_ptr(), c.len(), f.as_ptr(), f.len(), j.as_ptr(), j.len());
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn rowl_unsubscribe(handle: usize, subscription: u64) -> RowlStatus {
    guard(|| {
        let mut r = registry().lock().unwrap();
        let scene = r.scenes.get_mut(&handle).ok_or(BridgeError::InvalidHandle)?;
        if scene.unsubscribe(subscription) { Ok(()) } else { Err(BridgeError::InvalidHandle) }
    })
}
