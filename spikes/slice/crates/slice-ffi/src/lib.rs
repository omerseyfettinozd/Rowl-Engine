//! Dikey dilim editör köprüsü (M3): `SliceGame` için elle yazılmış `extern "C"`
//! arayüzü. csbindgen yok; C# tarafı `LibraryImport` ile bu yüzeyi çağırır,
//! C tarafı için başlık `include/slice.h` içindedir.
//!
//! Sözleşme (ADR 0003 deseni):
//! - Durum döndüren çağrılar başarıda `0`, hatada `-1` döner; ayrıntı aynı iş
//!   parçacığında [`slice_last_error`] ile okunur (thread-local son hata).
//! - [`slice_frame_json`] ve [`slice_last_error`] gerekli bayt sayısını döner:
//!   `out_buf == NULL, cap == 0` boyutu sorar; tampon küçükse hiçbir şey
//!   yazılmaz ve gerekli boyut döner. Başarıda `cap > uzunluk` ise son
//!   yazılabilir bayta NUL yazılır (uzunluğa dahil değildir).
//! - Her dış giriş `catch_unwind` ile sarılıdır. Panik olursa köprü `POISONED`
//!   olur; bundan sonra [`slice_close`] ve [`slice_last_error`] dışında her
//!   çağrı `-1` döner, bozuk durumla devam edilmez.
//! - Tutamak: [`slice_open`] `Box::into_raw` işaretçisi döndürür, sahiplik
//!   [`slice_close`] ile tam bir kez geri alınır.

use serde_json::{Value as Json, json};
use slice_core::{Game, Input, SliceGame};
use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_int};
use std::io::{ErrorKind, Write as _};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// C tarafında opak tutamak; alanları yalnız bu crate görür.
pub struct SliceHandle {
    game: SliceGame,
    game_dir: PathBuf,
    save_dir: PathBuf,
}

static POISONED: AtomicBool = AtomicBool::new(false);
const POISONED_MESSAGE: &str = "köprü panik sonrası kapalı; motoru yeniden başlatın";

thread_local! {
    static LAST_ERROR: RefCell<String> = RefCell::new(String::new());
}

fn set_last_error(msg: impl std::fmt::Display) {
    LAST_ERROR.with(|l| {
        if let Ok(mut l) = l.try_borrow_mut() {
            l.clear();
            let _ = std::fmt::Write::write_fmt(&mut *l, format_args!("{msg}"));
        }
    });
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.as_str()
    } else {
        "bilinmeyen"
    }
}

/// Panik sınırını kuran tek yardımcı: zehirli köprüde iş yapmadan hata döner,
/// paniği yakalayıp köprüyü zehirler. Hata metni çağırana `Err` olarak taşınır.
fn try_guard<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    if POISONED.load(Ordering::SeqCst) {
        return Err(POISONED_MESSAGE.to_string());
    }
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => {
            POISONED.store(true, Ordering::SeqCst);
            Err(format!("panik: {}", panic_message(payload.as_ref())))
        }
    }
}

/// Durum/boyut döndüren girişlerin ortak iskeleti.
fn guard_c(f: impl FnOnce() -> Result<c_int, String>) -> c_int {
    set_last_error("");
    match try_guard(f) {
        Ok(v) => v,
        Err(e) => {
            set_last_error(e);
            -1
        }
    }
}

/// NUL ile sonlanan C dizgisini sahipli `String` yapar.
unsafe fn cstr_owned(p: *const c_char, what: &str) -> Result<String, String> {
    if p.is_null() {
        return Err(format!("{what}: null işaretçi"));
    }
    match unsafe { CStr::from_ptr(p) }.to_str() {
        Ok(s) => Ok(s.to_string()),
        Err(_) => Err(format!("{what}: geçersiz UTF-8")),
    }
}

/// # Safety
/// `h` bu crate'in açtığı ve henüz kapatılmamış bir tutamak olmalı.
unsafe fn handle_ref<'a>(h: *const SliceHandle) -> Result<&'a SliceHandle, String> {
    if h.is_null() {
        return Err("geçersiz tutamak (null)".to_string());
    }
    Ok(unsafe { &*h })
}

/// # Safety
/// `handle_ref` ile aynı sözleşme; tutamağa aynı anda ikinci bir `&mut`
/// çağrının yapılmaması çağıranın sorumluluğundadır (editör tek iş parçacığı).
unsafe fn handle_mut<'a>(h: *mut SliceHandle) -> Result<&'a mut SliceHandle, String> {
    if h.is_null() {
        return Err("geçersiz tutamak (null)".to_string());
    }
    Ok(unsafe { &mut *h })
}

/// Tampona yazar ve yazılan/gerekli baytı döner. Tampon küçükse hiçbir şey
/// yazılmaz, gerekli boyut döner; çağıran büyütüp yeniden dener.
fn write_out(src: &[u8], out_buf: *mut u8, cap: usize) -> Result<c_int, String> {
    if src.len() > c_int::MAX as usize {
        return Err("çıktı aşırı büyük".to_string());
    }
    if !out_buf.is_null() && cap >= src.len() && !src.is_empty() {
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), out_buf, src.len()) };
        if cap > src.len() {
            unsafe { *out_buf.add(src.len()) = 0 };
        }
    }
    Ok(src.len() as c_int)
}

fn frame_json_string(game: &SliceGame) -> Result<String, String> {
    let f = game.frame();
    let v = json!({
        "background": f.background.as_ref().map(|b| b.asset.clone()),
        "sprites": f.sprites.iter().map(|s| json!({
            "id": s.id.clone(),
            "image": s.image.asset.clone(),
            "x": s.x,
            "y_bottom": s.y_bottom,
            "height": s.height,
            "flip_x": s.flip_x,
            "tint": s.tint,
        })).collect::<Vec<_>>(),
        "textbox": f.textbox.as_ref().map(|t| json!({
            "speaker": t.speaker.clone(),
            "text": t.text.clone(),
            "line_id": t.line_id.clone(),
            "speaker_color": t.speaker_color,
        })),
        "choices": f.choices.iter().map(|c| json!({
            "id": c.id.clone(),
            "text": c.text.clone(),
            "enabled": c.enabled,
            "hint": c.hint.clone(),
        })).collect::<Vec<_>>(),
        "revision": f.revision,
        "ended": f.ended,
        "notice": f.notice.clone(),
    });
    serde_json::to_string(&v).map_err(|e| e.to_string())
}

/// `project.rowl.json` içindeki sahne manifestinden dosya yolları.
fn scene_manifest_paths(game_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let path = game_dir.join("project.rowl.json");
    let bytes = std::fs::read(&path).map_err(|e| format!("{} okunamadı: {e}", path.display()))?;
    let v: Json = serde_json::from_slice(&bytes).map_err(|e| format!("{}: JSON hatası: {e}", path.display()))?;
    let arr = v
        .get("scenes")
        .and_then(|s| s.as_array())
        .ok_or("project.rowl.json: 'scenes' dizisi yok")?;
    let mut out = Vec::new();
    for item in arr {
        let rel = match item {
            Json::String(s) => s.clone(),
            Json::Object(o) => o
                .get("path")
                .or_else(|| o.get("file"))
                .and_then(|x| x.as_str())
                .map(|s| s.to_string())
                .ok_or("project.rowl.json: scenes girdisinde 'path' yok")?,
            _ => return Err("project.rowl.json: scenes girdisi metin ya da nesne olmalı".to_string()),
        };
        out.push(game_dir.join(rel));
    }
    if out.is_empty() {
        return Err("project.rowl.json: 'scenes' listesi boş".to_string());
    }
    Ok(out)
}

/// JSON ağacında `content_id == line_id` ve `text` alanı olan her nesnenin
/// metnini değiştirir; eşleşme sayısını döner. Sahne şemasının `rowl.dialogue`
/// satırları tam bu biçimdedir.
fn edit_line_texts(v: &mut Json, line_id: &str, text: &str) -> usize {
    let mut n = 0usize;
    match v {
        Json::Object(map) => {
            let is_target = map.get("content_id").and_then(|x| x.as_str()) == Some(line_id) && map.contains_key("text");
            if is_target {
                map.insert("text".to_string(), Json::String(text.to_string()));
                n += 1;
            }
            for child in map.values_mut() {
                n += edit_line_texts(child, line_id, text);
            }
        }
        Json::Array(arr) => {
            for child in arr.iter_mut() {
                n += edit_line_texts(child, line_id, text);
            }
        }
        _ => {}
    }
    n
}

/// Aynı dizine geçici dosya yazıp `rename` eder (atomik değiştirme);
/// geçici ad süreç kimliğiyle çakışmasızdır, hata yolunda temizlenir.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: oluşturulamadı: {e}", parent.display()))?;
    let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "scene.json".to_string());
    let tmp = parent.join(format!(".{file_name}.tmp-{}", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{} yazılamadı: {e}", path.display()));
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{} atomik taşıma başarısız: {e}", path.display())
    })
}

fn restore_slot_file(slot_path: &Path, backup: &Option<Vec<u8>>) -> Result<(), String> {
    match backup {
        Some(bytes) => write_atomic(slot_path, bytes),
        None => match std::fs::remove_file(slot_path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{} silinemedi: {e}", slot_path.display())),
        },
    }
}

fn set_line_text_inner(h: &mut SliceHandle, line_id: &str, text: &str) -> Result<(), String> {
    if line_id.is_empty() {
        return Err("slice_set_line_text: boş line_id".to_string());
    }

    // (1) Satırı sahne dosyalarında bul (değişiklik yalnız bellek kopyasında).
    let mut found: Option<(PathBuf, Vec<u8>, Json)> = None;
    let mut matches = 0usize;
    for path in scene_manifest_paths(&h.game_dir)? {
        let bytes = std::fs::read(&path).map_err(|e| format!("{} okunamadı: {e}", path.display()))?;
        let mut v: Json =
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: JSON hatası: {e}", path.display()))?;
        let n = edit_line_texts(&mut v, line_id, text);
        if n > 0 {
            matches += n;
            if found.is_none() {
                found = Some((path, bytes, v));
            }
        }
    }
    if matches == 0 {
        return Err(format!("satır bulunamadı: {line_id}"));
    }
    if matches > 1 {
        return Err(format!("satır kimliği belirsiz: {line_id} ({matches} eşleşme); yazılmadı"));
    }
    let (scene_path, original_bytes, edited) = found.expect("tek eşleşme bulundu");

    // (2) Konumu kayıt mekanizmasıyla koru. 1. yuva geçici kullanılır; eski
    // içeriği yedeklenir ve iş bitince geri yüklenir (editör save_dir'i
    // zaten geçici dizindir, API çağrısında da kullanıcının kaydı korunur).
    let slot_path = h.save_dir.join("save-1.json");
    let backup: Option<Vec<u8>> = match std::fs::read(&slot_path) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{} okunamadı: {e}", slot_path.display())),
    };
    if let Err(e) = h.game.input(Input::Save(1)) {
        let _ = restore_slot_file(&slot_path, &backup);
        return Err(format!("konum kaydedilemedi, satır yazılmadı: {e}"));
    }

    // (3) Sahne dosyasını atomik yaz.
    let mut edited_bytes = serde_json::to_string_pretty(&edited).map_err(|e| e.to_string())?.into_bytes();
    edited_bytes.push(b'\n');
    if let Err(e) = write_atomic(&scene_path, &edited_bytes) {
        let _ = restore_slot_file(&slot_path, &backup);
        return Err(e);
    }

    // (4) Projeyi yeniden oku ve kayıtlı konumdan yükle. Başarıda yeni oyun
    // tutamağa yerleşir; başarısızlıkta sahne dosyası geri alınır ve eski
    // oyun olduğu gibi tutamakta kalır.
    let game_dir = h.game_dir.clone();
    let save_dir = h.save_dir.clone();
    let reload = (|| -> Result<SliceGame, String> {
        let mut g = SliceGame::from_dir(&game_dir, &save_dir, None)?;
        g.input(Input::Load(1))?;
        Ok(g)
    })();
    match reload {
        Ok(new_game) => {
            h.game = new_game;
            restore_slot_file(&slot_path, &backup)
                .map_err(|e| format!("satır güncellendi ve oyun yenilendi ama eski kayıt geri yüklenemedi: {e}"))
        }
        Err(e) => {
            let rollback = write_atomic(&scene_path, &original_bytes);
            let _ = restore_slot_file(&slot_path, &backup);
            match rollback {
                Ok(()) => Err(format!("oyun yeni metinle yeniden yüklenemedi, sahne geri alındı: {e}")),
                Err(re) => Err(format!("oyun yeniden yüklenemedi ({e}) ve sahne geri alınamadı: {re}")),
            }
        }
    }
}

/// Oyunu açar. Hata durumunda `NULL` döner; ayrıntı [`slice_last_error`] ile okunur.
///
/// # Safety
/// `game_dir` ve `save_dir` NUL ile sonlanan geçerli UTF-8 dizgiler ya da NULL
/// (NULL hata olarak raporlanır) olmalıdır.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slice_open(game_dir: *const c_char, save_dir: *const c_char) -> *mut SliceHandle {
    set_last_error("");
    let opened = try_guard(|| -> Result<SliceHandle, String> {
        let game_dir = PathBuf::from(unsafe { cstr_owned(game_dir, "slice_open game_dir") }?);
        let save_dir = PathBuf::from(unsafe { cstr_owned(save_dir, "slice_open save_dir") }?);
        std::fs::create_dir_all(&save_dir)
            .map_err(|e| format!("save_dir {} oluşturulamadı: {e}", save_dir.display()))?;
        let game = SliceGame::from_dir(&game_dir, &save_dir, None)?;
        Ok(SliceHandle { game, game_dir, save_dir })
    });
    match opened {
        Ok(h) => Box::into_raw(Box::new(h)),
        Err(e) => {
            set_last_error(e);
            std::ptr::null_mut()
        }
    }
}

/// Tutamacı serbest bırakır. Panik sonrası (zehirli) köprüde bile güvenlidir.
///
/// # Safety
/// `handle` [`slice_open`] çıktısı olmalı ve bir kez kapatılmalıdır.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slice_close(handle: *mut SliceHandle) -> c_int {
    if handle.is_null() {
        set_last_error("slice_close: null tutamak");
        return -1;
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let owned = unsafe { Box::from_raw(handle) };
        drop(owned);
    }));
    match result {
        Ok(()) => {
            set_last_error("");
            0
        }
        Err(payload) => {
            POISONED.store(true, Ordering::SeqCst);
            set_last_error(format!("panik: {}", panic_message(payload.as_ref())));
            -1
        }
    }
}

/// Sonraki satıra ilerler (`Input::Advance`). 0 / -1.
///
/// # Safety
/// `handle` geçerli ve açık bir tutamak olmalıdır.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slice_advance(handle: *mut SliceHandle) -> c_int {
    guard_c(|| {
        let h = unsafe { handle_mut(handle) }?;
        h.game.input(Input::Advance)?;
        Ok(0)
    })
}

/// Seçimi uygular (`Input::Choose(option_id)`). 0 / -1.
///
/// # Safety
/// `handle` geçerli bir tutamak, `option_id` NUL ile sonlanan UTF-8 olmalıdır.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slice_choose(handle: *mut SliceHandle, option_id: *const c_char) -> c_int {
    guard_c(|| {
        let option_id = unsafe { cstr_owned(option_id, "slice_choose option_id") }?;
        let h = unsafe { handle_mut(handle) }?;
        h.game.input(Input::Choose(option_id))?;
        Ok(0)
    })
}

/// Frame'in JSON'unu `out_buf`'a yazar ve gerekli baytı döner (-1: hata).
/// Alanlar: `background`, `sprites`, `textbox{speaker,text,line_id,speaker_color}`,
/// `choices[{id,text,enabled,hint}]`, `revision`, `ended`, `notice`.
///
/// # Safety
/// `out_buf` `cap` bayt yazılabilir olmalı (NULL ise yalnız boyut sorulur).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slice_frame_json(handle: *mut SliceHandle, out_buf: *mut u8, cap: usize) -> c_int {
    guard_c(|| {
        let h = unsafe { handle_ref(handle) }?;
        let s = frame_json_string(&h.game)?;
        write_out(s.as_bytes(), out_buf, cap)
    })
}

/// Sahne dosyasındaki `line_id` satırının metnini değiştirir, dosyayı atomik
/// yazar ve oyunu aynı konumda yeniden yükler. 0 / -1.
///
/// # Safety
/// `handle` geçerli bir tutamak; `line_id` ve `text` NUL ile sonlanan UTF-8 olmalıdır.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slice_set_line_text(
    handle: *mut SliceHandle,
    line_id: *const c_char,
    text: *const c_char,
) -> c_int {
    guard_c(|| {
        let line_id = unsafe { cstr_owned(line_id, "slice_set_line_text line_id") }?;
        let text = unsafe { cstr_owned(text, "slice_set_line_text text") }?;
        let h = unsafe { handle_mut(handle) }?;
        set_line_text_inner(h, &line_id, &text)?;
        Ok(0)
    })
}

/// Son hata metnini `out_buf`'a yazar ve gerekli baytı döner (-1: hata).
/// Diğer girişlerin aksine son hatayı temizlemez ve zehirli köprüde de çalışır.
///
/// # Safety
/// `out_buf` `cap` bayt yazılabilir olmalı (NULL ise yalnız boyut sorulur).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slice_last_error(out_buf: *mut u8, cap: usize) -> c_int {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<c_int, String> {
        LAST_ERROR.with(|l| {
            let s = l.borrow();
            write_out(s.as_bytes(), out_buf, cap)
        })
    }));
    match result {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            set_last_error(e);
            -1
        }
        Err(payload) => {
            POISONED.store(true, Ordering::SeqCst);
            set_last_error(format!("panik: {}", panic_message(payload.as_ref())));
            -1
        }
    }
}
