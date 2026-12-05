use rowl_bridge::{
    RowlStatus, rowl_component_get_field, rowl_debug_panic, rowl_debug_reset, rowl_last_error,
    rowl_noop, rowl_scene_close, rowl_scene_open, rowl_subscribe,
};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

extern "C" fn bos_abone(
    _: *mut c_void,
    _: u64,
    _: *const u8,
    _: usize,
    _: *const u8,
    _: usize,
    _: *const u8,
    _: usize,
) {
}

fn son_hatayi_oku() -> String {
    let mut gereken = 0usize;
    let st = unsafe { rowl_last_error(null_mut(), 0, &mut gereken) };
    if st == RowlStatus::Ok && gereken == 0 {
        return String::new();
    }
    assert_eq!(st, RowlStatus::BufferTooSmall);
    let mut buf = vec![0u8; gereken];
    let mut yazilan = 0usize;
    let st = unsafe { rowl_last_error(buf.as_mut_ptr(), buf.len(), &mut yazilan) };
    assert_eq!(st, RowlStatus::Ok);
    String::from_utf8(buf[..yazilan].to_vec()).expect("son hata geçerli UTF-8 olmalı")
}

#[test]
fn sozlesme_hatalar_ve_panik_korumasi() {
    rowl_debug_reset();

    // (a) bozuk UTF-8 -> InvalidUtf8 + last_error dolu
    let bozuk = [0xff_u8, 0xfe, 0x00];
    let mut handle = 0usize;
    let st = unsafe { rowl_scene_open(bozuk.as_ptr(), bozuk.len(), &mut handle) };
    assert_eq!(st, RowlStatus::InvalidUtf8);
    let ileti = son_hatayi_oku();
    assert!(!ileti.is_empty(), "bozuk UTF-8 sonrası last_error boş olmamalı");

    // (b) olmayan dosya -> NotFound + ileti yolu içerir
    let yok_yol = "/olmayan/dizin/bulunamayan_sahne.json";
    let st = unsafe { rowl_scene_open(yok_yol.as_ptr(), yok_yol.len(), &mut handle) };
    assert_eq!(st, RowlStatus::NotFound);
    let ileti = son_hatayi_oku();
    assert!(ileti.contains(yok_yol), "hata iletisi dosya yolunu içermeli: {ileti}");

    // (c) rowl_debug_panic -> Panic, last_error "deneme paniği" içerir, süreç ölmez;
    // ardından rowl_scene_open -> Panic (köprü kapalı) ve last_error "kapalı" içerir;
    // rowl_debug_reset sonrası open tekrar çalışır.
    let onceki_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let st = rowl_debug_panic(0);
    std::panic::set_hook(onceki_hook);

    assert_eq!(st, RowlStatus::Panic);
    let ileti = son_hatayi_oku();
    assert!(ileti.contains("deneme paniği"), "panik iletisi beklenirdi: {ileti}");

    // rowl_noop panik sonrası da çalışmaya devam eder
    assert_eq!(rowl_noop(41), 42);

    let sahne_yolu = concat!(env!("CARGO_MANIFEST_DIR"), "/../testdata/scene.json");
    let st = unsafe { rowl_scene_open(sahne_yolu.as_ptr(), sahne_yolu.len(), &mut handle) };
    assert_eq!(st, RowlStatus::Panic);
    let ileti = son_hatayi_oku();
    assert!(ileti.contains("kapalı"), "köprü kapalı iletisi beklenirdi: {ileti}");

    assert_eq!(rowl_subscribe(0, bos_abone, null_mut()), 0);
    let ileti = son_hatayi_oku();
    assert!(ileti.contains("kapalı"), "abonelik kapalı iletisi beklenirdi: {ileti}");

    rowl_debug_reset();
    let st = unsafe { rowl_scene_open(sahne_yolu.as_ptr(), sahne_yolu.len(), &mut handle) };
    assert_eq!(st, RowlStatus::Ok);
    assert_ne!(handle, 0);

    // (d) out_len null -> InvalidArgument
    let mut tampon = [0u8; 64];
    let st = unsafe {
        rowl_component_get_field(
            handle,
            2,
            b"Text".as_ptr(),
            4,
            b"value".as_ptr(),
            5,
            tampon.as_mut_ptr(),
            tampon.len(),
            null_mut(),
        )
    };
    assert_eq!(st, RowlStatus::InvalidArgument);

    let st = unsafe { rowl_last_error(tampon.as_mut_ptr(), tampon.len(), null_mut()) };
    assert_eq!(st, RowlStatus::InvalidArgument);

    let st = unsafe { rowl_scene_open(null(), 0, null_mut()) };
    assert_eq!(st, RowlStatus::InvalidArgument);

    // (e) küçük tampon -> BufferTooSmall ve out_len gereken boyut
    let mut kucuk = [0u8; 2];
    let mut gereken = 0usize;
    let st = unsafe {
        rowl_component_get_field(
            handle,
            2,
            b"Text".as_ptr(),
            4,
            b"value".as_ptr(),
            5,
            kucuk.as_mut_ptr(),
            kucuk.len(),
            &mut gereken,
        )
    };
    assert_eq!(st, RowlStatus::BufferTooSmall);
    assert_eq!(gereken, "\"Merhaba\"".len());

    let mut tam = vec![0u8; gereken];
    let mut yazilan = 0usize;
    let st = unsafe {
        rowl_component_get_field(
            handle,
            2,
            b"Text".as_ptr(),
            4,
            b"value".as_ptr(),
            5,
            tam.as_mut_ptr(),
            tam.len(),
            &mut yazilan,
        )
    };
    assert_eq!(st, RowlStatus::Ok);
    assert_eq!(yazilan, gereken);
    assert_eq!(&tam[..yazilan], b"\"Merhaba\"");

    assert_eq!(rowl_scene_close(handle), RowlStatus::Ok);
}
