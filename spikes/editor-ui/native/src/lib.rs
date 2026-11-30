//! K41 adayı A için küçük köprü: Avalonia (C#) → wgpu sahne, C arayüzü.
//! Kare kopyalama yolu: ekran dışına çiz, çağıranın tamponuna BGRA kopyala.
//! Her giriş noktası `catch_unwind` ile sarılır; panik sınırı geçemez (§5a K3).

use std::cell::RefCell;
use std::ffi::{CStr, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

use scene::{Offscreen, Params};

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

fn guard<T>(fallback: T, f: impl FnOnce() -> Result<T, String>) -> T {
    let err = match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(v)) => return v,
        Ok(Err(e)) => e,
        Err(p) => p
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panik".into()),
    };
    tracing::error!(target: "rowl.bridge", error = %err, "ffi.error");
    LAST_ERROR.with(|e| *e.borrow_mut() = err);
    fallback
}

/// Sahne oluşturur; hata halinde null döner.
#[unsafe(no_mangle)]
pub extern "C" fn k41_scene_new(width: u32, height: u32) -> *mut Offscreen {
    guard(std::ptr::null_mut(), || Ok(Box::into_raw(Box::new(Offscreen::new(width, height, true)?))))
}

/// # Safety
/// `scene` `k41_scene_new`den gelmeli, `json` sıfır sonlu UTF-8, `out` `len` bayt yazılabilir
/// olmalı. Aynı sahne aynı anda tek iş parçacığından çağrılır. 0 = başarılı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn k41_scene_render(
    scene: *mut Offscreen,
    json: *const c_char,
    out: *mut u8,
    len: usize,
    stride: usize,
) -> i32 {
    guard(-1, || {
        if scene.is_null() || json.is_null() || out.is_null() {
            return Err("null işaretçi".into());
        }
        // SAFETY: işlev sözleşmesi (yukarıda) işaretçilerin geçerliliğini şart koşar.
        let (scene, json, out) =
            unsafe { (&mut *scene, CStr::from_ptr(json), std::slice::from_raw_parts_mut(out, len)) };
        let params: Params = serde_json::from_slice(json.to_bytes()).map_err(|e| e.to_string())?;
        scene.render(&params, out, stride)?;
        Ok(0)
    })
}

/// # Safety
/// `scene` `k41_scene_new`den gelmeli ve bir kez serbest bırakılmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn k41_scene_free(scene: *mut Offscreen) {
    guard((), || {
        if !scene.is_null() {
            // SAFETY: sözleşme gereği Box::into_raw'dan gelen ve henüz bırakılmamış işaretçi.
            drop(unsafe { Box::from_raw(scene) });
        }
        Ok(())
    })
}

/// Son hata metnini (UTF-8, sıfır sonlu) `buf`a kopyalar.
///
/// # Safety
/// `buf` `len` bayt yazılabilir olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn k41_last_error(buf: *mut u8, len: usize) {
    if buf.is_null() || len == 0 {
        return;
    }
    // SAFETY: sözleşme gereği `buf` `len` bayt.
    let out = unsafe { std::slice::from_raw_parts_mut(buf, len) };
    LAST_ERROR.with(|e| {
        let b = e.borrow();
        let n = b.len().min(len - 1);
        out[..n].copy_from_slice(&b.as_bytes()[..n]);
        out[n] = 0;
    });
}
