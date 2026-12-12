//! D4 entegrasyon testleri: `game/` dizininin geçici kopyasında aç, ilerle,
//! satır metnini değiştir; frame JSON'da yeni metin görünür, sahne dosyası
//! geçerli JSON kalır, geçersiz `line_id` hata verir.

use serde_json::Value as Json;
use slice_ffi::{SliceHandle, slice_advance, slice_choose, slice_close, slice_frame_json, slice_last_error, slice_open, slice_set_line_text};
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

const LINE_1: &str = "0192a6c0-0000-7000-8000-000000000057";
const LINE_2: &str = "0192a6c0-0000-7000-8000-000000000058";
const BOGUS_LINE: &str = "00000000-0000-0000-0000-000000000000";

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../game")
}

fn unique_root(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let clean: String = label.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let dir = std::env::temp_dir().join(format!("rowl-slice-ffi-test-{}-{clean}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn copy_tree(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).expect("mkdir");
    for entry in std::fs::read_dir(src).expect("read_dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if path.is_dir() && path.file_name().is_some_and(|n| n == "assets") {
            continue; // başsız testte ikili varlıklara gerek yok (bkz. slice-core d1)
        }
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("copy file");
        }
    }
}

fn cpath(p: &Path) -> CString {
    CString::new(p.to_str().expect("utf8 yol")).expect("NUL içermez")
}

fn cstr(s: &str) -> CString {
    CString::new(s).expect("NUL içermez")
}

fn open(game_dir: &Path, save_dir: &Path) -> *mut SliceHandle {
    let g = cpath(game_dir);
    let s = cpath(save_dir);
    unsafe { slice_open(g.as_ptr(), s.as_ptr()) }
}

fn last_error() -> String {
    let req = unsafe { slice_last_error(null_mut(), 0) };
    assert!(req >= 0, "last_error boyutu: {req}");
    let mut buf = vec![0u8; req as usize];
    let got = unsafe { slice_last_error(buf.as_mut_ptr(), buf.len()) };
    assert_eq!(got, req);
    String::from_utf8(buf).expect("hata metni utf8")
}

fn frame_json(h: *mut SliceHandle) -> Json {
    let req = unsafe { slice_frame_json(h, null_mut(), 0) };
    assert!(req > 0, "frame boyutu: {req}");
    let mut buf = vec![0u8; req as usize];
    let got = unsafe { slice_frame_json(h, buf.as_mut_ptr(), buf.len()) };
    assert_eq!(got, req, "ikinci çağrı tam boyutu yazmalı");
    serde_json::from_slice(&buf[..got as usize]).expect("frame JSON geçerli olmalı")
}

fn find_line_text(v: &Json, line_id: &str) -> Option<String> {
    match v {
        Json::Object(map) => {
            if map.get("content_id").and_then(|x| x.as_str()) == Some(line_id) {
                if let Some(t) = map.get("text").and_then(|x| x.as_str()) {
                    return Some(t.to_string());
                }
            }
            map.values().find_map(|c| find_line_text(c, line_id))
        }
        Json::Array(arr) => arr.iter().find_map(|c| find_line_text(c, line_id)),
        _ => None,
    }
}

#[test]
fn open_advance_edit_frame_file_and_invalid_line() {
    let root = unique_root("edit");
    let game_dir = root.join("game");
    copy_tree(&fixture_dir(), &game_dir);
    let save_dir = root.join("saves");

    let h = open(&game_dir, &save_dir);
    assert!(!h.is_null(), "slice_open null döndü: {}", last_error());

    // Küçük tampon: hiçbir şey yazılmaz, gerekli boyut döner.
    let req0 = unsafe { slice_frame_json(h, null_mut(), 0) };
    assert!(req0 > 0);
    let mut tiny = [0xAAu8; 1];
    let req_small = unsafe { slice_frame_json(h, tiny.as_mut_ptr(), 1) };
    assert_eq!(req_small, req0);
    assert_eq!(tiny[0], 0xAA, "küçük tamponda bayt yazılmamalı");

    let f0 = frame_json(h);
    assert_eq!(f0["background"], Json::String("asset:images/meadow.jpg".to_string()));
    assert_eq!(f0["sprites"].as_array().expect("sprites").len(), 2);
    assert_eq!(f0["textbox"]["line_id"], Json::String(LINE_1.to_string()));
    let rev0 = f0["revision"].as_u64().expect("revision");

    // İlerle: ikinci satır.
    assert_eq!(unsafe { slice_advance(h) }, 0, "advance: {}", last_error());
    let f1 = frame_json(h);
    assert_eq!(f1["textbox"]["line_id"], Json::String(LINE_2.to_string()));
    assert!(f1["revision"].as_u64().expect("revision") > rev0, "revision artmalı");

    let scene_before = std::fs::read(game_dir.join("scenes/baslangic.scene.json")).expect("sahne dosyası (önce)");

    // Geçerli satırın metnini değiştir; konum korunur.
    let new_text = "D4 TEST SATIRI: editörden güncellendi";
    let lid = cstr(LINE_2);
    let txt = cstr(new_text);
    assert_eq!(
        unsafe { slice_set_line_text(h, lid.as_ptr(), txt.as_ptr()) },
        0,
        "set_line_text: {}",
        last_error()
    );
    let f2 = frame_json(h);
    assert_eq!(f2["textbox"]["line_id"], Json::String(LINE_2.to_string()), "konum korunmalı");
    assert_eq!(f2["textbox"]["text"], Json::String(new_text.to_string()));

    // Sahne dosyası hâlâ geçerli JSON ve yeni metni içeriyor.
    let scene_path = game_dir.join("scenes/baslangic.scene.json");
    let bytes = std::fs::read(&scene_path).expect("sahne dosyası");
    let parsed: Json = serde_json::from_slice(&bytes).expect("sahne dosyası geçerli JSON kalmalı");
    assert_eq!(find_line_text(&parsed, LINE_2).as_deref(), Some(new_text));

    // Format is preserved: only the changed line differs, line count stays.
    let before_lines: Vec<&[u8]> = scene_before.split(|b| *b == b'\n').collect();
    let after_lines: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
    assert_eq!(before_lines.len(), after_lines.len(), "satır sayısı değişmemeli");
    let differing = before_lines.iter().zip(after_lines.iter()).filter(|(a, b)| a != b).count();
    assert_eq!(differing, 1, "yalnız değişen satır farklı olmalı");
    for entry in std::fs::read_dir(scene_path.parent().expect("scenes")).expect("scenes dir") {
        let name = entry.expect("entry").file_name().to_string_lossy().into_owned();
        assert!(!name.contains(".tmp-"), "geçici dosya kalmamalı: {name}");
    }

    // Geçersiz line_id: hata, oyun ve dosya dokunulmamış.
    let bad = cstr(BOGUS_LINE);
    let bad_txt = cstr("yazılmamalı");
    assert_eq!(unsafe { slice_set_line_text(h, bad.as_ptr(), bad_txt.as_ptr()) }, -1);
    assert!(last_error().contains("bulunamadı"), "hata metni: {}", last_error());
    let f3 = frame_json(h);
    assert_eq!(f3["textbox"]["text"], Json::String(new_text.to_string()));
    let bytes_after = std::fs::read(&scene_path).expect("sahne dosyası");
    assert_eq!(bytes_after, bytes, "başarısız düzenlemede dosya değişmemeli");

    // Seçim akışı: son satıra ilerle, seçenekleri gör, kilitli reddedilir,
    // açık seçenek sahneyi değiştirir.
    for _ in 0..10 {
        let f = frame_json(h);
        if !f["choices"].as_array().expect("choices").is_empty() {
            break;
        }
        assert_eq!(unsafe { slice_advance(h) }, 0);
    }
    let f = frame_json(h);
    let choices = f["choices"].as_array().expect("choices").clone();
    assert_eq!(choices.len(), 3, "üç seçenek olmalı: {f}");
    let gizli = choices.iter().find(|c| c["text"] == "Gizli patika").expect("gizli seçenek");
    assert_eq!(gizli["enabled"], Json::Bool(false), "gizli patika ilk geçişte kilitli");
    let gizli_id = cstr(gizli["id"].as_str().expect("seçim id"));
    assert_eq!(unsafe { slice_choose(h, gizli_id.as_ptr()) }, -1, "kilitli seçim reddedilmeli");

    let guven = choices.iter().find(|c| c["enabled"] == Json::Bool(true)).expect("açık seçenek");
    let guven_id = cstr(guven["id"].as_str().expect("seçim id"));
    assert_eq!(unsafe { slice_choose(h, guven_id.as_ptr()) }, 0, "choose: {}", last_error());
    let f = frame_json(h);
    assert!(f["choices"].as_array().expect("choices").is_empty(), "seçim sonrası düğme kalmamalı: {f}");
    assert!(!f["textbox"].is_null(), "yeni sahnenin metin kutusu olmalı: {f}");

    assert_eq!(unsafe { slice_close(h) }, 0);
}

#[test]
fn open_invalid_returns_null() {
    let root = unique_root("invalid");
    let missing = root.join("yok-boyle-oyun");
    let h = open(&missing, &root.join("saves"));
    assert!(h.is_null(), "olmayan oyun NULL dönmeli");
    assert!(last_error().contains("project.rowl.json"), "hata metni: {}", last_error());

    // NULL argümanlar da hata (çökmeyle değil).
    assert!(unsafe { slice_open(null_mut(), null_mut()) }.is_null());
    assert_eq!(unsafe { slice_close(null_mut()) }, -1);
    assert_eq!(unsafe { slice_advance(null_mut()) }, -1);
}

#[test]
fn set_same_text_keeps_scene_file_bytes() {
    let root = unique_root("same-text");
    let game_dir = root.join("game");
    copy_tree(&fixture_dir(), &game_dir);
    let save_dir = root.join("saves");
    let h = open(&game_dir, &save_dir);
    assert!(!h.is_null(), "slice_open null döndü: {}", last_error());

    let scene_path = game_dir.join("scenes/baslangic.scene.json");
    let before = std::fs::read(&scene_path).expect("sahne dosyası");
    let parsed: Json = serde_json::from_slice(&before).expect("geçerli JSON");
    let current = find_line_text(&parsed, LINE_1).expect("ilk satır metni");

    let lid = cstr(LINE_1);
    let txt = cstr(&current);
    assert_eq!(
        unsafe { slice_set_line_text(h, lid.as_ptr(), txt.as_ptr()) },
        0,
        "aynı metin: {}",
        last_error()
    );
    assert_eq!(std::fs::read(&scene_path).expect("sahne dosyası"), before, "değişiklik yoksa bayt bayt aynı");
    assert_eq!(unsafe { slice_close(h) }, 0);
}

#[test]
fn set_line_text_with_escapes_round_trips() {
    let root = unique_root("escapes");
    let game_dir = root.join("game");
    copy_tree(&fixture_dir(), &game_dir);
    let save_dir = root.join("saves");
    let h = open(&game_dir, &save_dir);
    assert!(!h.is_null(), "slice_open null döndü: {}", last_error());

    let scene_path = game_dir.join("scenes/baslangic.scene.json");
    let before = std::fs::read(&scene_path).expect("sahne dosyası");
    let new_text = "Şafak \"sıcak\" \\ ıslak\nyol\tİçöşüĞü";
    let lid = cstr(LINE_1);
    let txt = cstr(new_text);
    assert_eq!(
        unsafe { slice_set_line_text(h, lid.as_ptr(), txt.as_ptr()) },
        0,
        "kaçışlı metin: {}",
        last_error()
    );

    let f = frame_json(h);
    assert_eq!(f["textbox"]["line_id"], Json::String(LINE_1.to_string()), "konum korunmalı");
    assert_eq!(f["textbox"]["text"], Json::String(new_text.to_string()));

    let bytes = std::fs::read(&scene_path).expect("sahne dosyası");
    let parsed: Json = serde_json::from_slice(&bytes).expect("sahne dosyası geçerli JSON kalmalı");
    assert_eq!(find_line_text(&parsed, LINE_1).as_deref(), Some(new_text));
    assert_eq!(
        bytes.split(|b| *b == b'\n').count(),
        before.split(|b| *b == b'\n').count(),
        "\n metinde kaçış olarak kalmalı, gerçek satır eklememeli"
    );
    assert_eq!(unsafe { slice_close(h) }, 0);
}

#[test]
fn broken_scene_json_errors_and_file_is_untouched() {
    let root = unique_root("broken");
    let game_dir = root.join("game");
    copy_tree(&fixture_dir(), &game_dir);
    let save_dir = root.join("saves");
    let h = open(&game_dir, &save_dir);
    assert!(!h.is_null(), "slice_open null döndü: {}", last_error());

    // Corrupt the scene file on disk after opening; the in-memory game is
    // unaffected, but the edit must fail and leave the file as-is.
    let scene_path = game_dir.join("scenes/baslangic.scene.json");
    let broken: &[u8] = br#"{"format": "rowl.scene/1", "objects": [{"kesik": "#;
    std::fs::write(&scene_path, broken).expect("bozuk sahne yaz");
    let lid = cstr(LINE_1);
    let txt = cstr("yazılmamalı");
    assert_eq!(unsafe { slice_set_line_text(h, lid.as_ptr(), txt.as_ptr()) }, -1);
    assert!(last_error().contains("JSON hatası"), "hata metni: {}", last_error());
    assert_eq!(std::fs::read(&scene_path).expect("sahne dosyası"), broken, "bozuk dosya daha da değişmemeli");

    let f = frame_json(h);
    assert_eq!(f["textbox"]["line_id"], Json::String(LINE_1.to_string()), "bellekteki oyun etkilenmemeli");
    assert_eq!(unsafe { slice_close(h) }, 0);
}
