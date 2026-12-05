//! Rowl Embed motoru temel testleri.
//! GPU yoksa test başarısız olur (bu makinede GPU var).

use rowl_embed::*;

fn create_view(width: u32, height: u32) -> usize {
    let mut handle = 0;
    let status = unsafe { rowl_view_create(width, height, &mut handle) };
    assert_eq!(status, RowlStatus::Ok, "view_create başarısız: {:?}", status);
    assert_ne!(handle, 0, "tutamak 0 olamaz");
    handle
}

fn destroy_view(handle: usize) {
    let status = rowl_view_destroy(handle);
    assert_eq!(status, RowlStatus::Ok, "view_destroy başarısız: {:?}", status);
}

#[test]
fn test_basit_akisi() {
    // 320x180 view oluştur
    let handle = create_view(320, 180);

    // marker_x = 0.5 (orta)
    let key = b"marker_x";
    let status = unsafe { rowl_view_set_field(handle, key.as_ptr(), key.len(), 0.5) };
    assert_eq!(status, RowlStatus::Ok, "set_field başarısız: {:?}", status);

    // Render karesi
    let width = 320u32;
    let height = 180u32;
    let stride = (width * 4) as usize; // RGBA8 = 4 bayt/piksel
    let cap = (height as usize) * stride;
    let mut dst = vec![0u8; cap];
    let mut timings = RowlFrameTimings {
        render_ms: 0.0,
        readback_ms: 0.0,
        total_ms: 0.0,
        frame_index: 0,
    };

    let status = unsafe {
        rowl_view_render_copy(
            handle,
            0.0, // t_seconds
            dst.as_mut_ptr(),
            stride,
            cap,
            &mut timings,
        )
    };
    assert_eq!(status, RowlStatus::Ok, "render_copy başarısız: {:?}", status);

    // İşaret karesi ortasındaki piksel beyaz (255,255,255,255) olmalı
    // marker_x = 0.5 -> 320 * 0.5 = 160, kare 48x48 -> ortası 160+24=184, 180/2=90 -> 90+24=114
    let mx = ((0.5 * width as f32) as u32).clamp(0, width.saturating_sub(MARKER_SIZE));
    let my = ((height as f32 * 0.5 - MARKER_SIZE as f32 * 0.5) as u32).max(0);
    let center_x = mx + MARKER_SIZE / 2;
    let center_y = my + MARKER_SIZE / 2;

    let pixel_offset = (center_y as usize * stride + center_x as usize * 4) as usize;
    let r = dst[pixel_offset];
    let g = dst[pixel_offset + 1];
    let b = dst[pixel_offset + 2];
    let a = dst[pixel_offset + 3];

    assert_eq!(r, 255, "Kırmızı kanal 255 olmalı, actual: {}", r);
    assert_eq!(g, 255, "Yeşil kanal 255 olmalı, actual: {}", g);
    assert_eq!(b, 255, "Mavi kanal 255 olmalı, actual: {}", b);
    assert_eq!(a, 255, "Alpha kanal 255 olmalı, actual: {}", a);

    // View yok et
    destroy_view(handle);
}

#[test]
fn test_buffer_too_small() {
    let handle = create_view(320, 180);

    let width = 320u32;
    let height = 180u32;
    let stride = (width * 4) as usize;
    // Yetersiz tampon: height * stride - 1
    let cap = (height as usize) * stride - 1;
    let mut dst = vec![0u8; cap];
    let mut timings = RowlFrameTimings {
        render_ms: 0.0,
        readback_ms: 0.0,
        total_ms: 0.0,
        frame_index: 0,
    };

    let status = unsafe {
        rowl_view_render_copy(handle, 0.0, dst.as_mut_ptr(), stride, cap, &mut timings)
    };
    assert_eq!(
        status,
        RowlStatus::BufferTooSmall,
        "BufferTooSmall bekleniyor, actual: {:?}",
        status
    );

    destroy_view(handle);
}

#[test]
fn test_invalid_handle() {
    // Geçersiz tutamak (0 veya var olmayan)
    let width = 320u32;
    let height = 180u32;
    let stride = (width * 4) as usize;
    let cap = (height as usize) * stride;
    let mut dst = vec![0u8; cap];
    let mut timings = RowlFrameTimings {
        render_ms: 0.0,
        readback_ms: 0.0,
        total_ms: 0.0,
        frame_index: 0,
    };

    let status = unsafe {
        rowl_view_render_copy(999999, 0.0, dst.as_mut_ptr(), stride, cap, &mut timings)
    };
    assert_eq!(
        status,
        RowlStatus::InvalidHandle,
        "InvalidHandle bekleniyor, actual: {:?}",
        status
    );

    // 0 tutamak da geçersiz
    let status = unsafe {
        rowl_view_render_copy(0, 0.0, dst.as_mut_ptr(), stride, cap, &mut timings)
    };
    assert_eq!(
        status,
        RowlStatus::InvalidHandle,
        "InvalidHandle bekleniyor (0 handle), actual: {:?}",
        status
    );
}

#[test]
fn test_destroy_twice() {
    let handle = create_view(320, 180);
    destroy_view(handle);

    // İkinci destroy InvalidHandle vermeli
    let status = rowl_view_destroy(handle);
    assert_eq!(
        status,
        RowlStatus::InvalidHandle,
        "İkinci destroy InvalidHandle bekleniyor, actual: {:?}",
        status
    );
}

#[test]
fn test_resize() {
    let handle = create_view(320, 180);

    let status = rowl_view_resize(handle, 640, 360);
    assert_eq!(status, RowlStatus::Ok, "resize başarısız: {:?}", status);

    // Yeniden boyutlandırılmış view ile render
    let width = 640u32;
    let height = 360u32;
    let stride = (width * 4) as usize;
    let cap = (height as usize) * stride;
    let mut dst = vec![0u8; cap];
    let mut timings = RowlFrameTimings {
        render_ms: 0.0,
        readback_ms: 0.0,
        total_ms: 0.0,
        frame_index: 0,
    };

    let status = unsafe {
        rowl_view_render_copy(handle, 0.0, dst.as_mut_ptr(), stride, cap, &mut timings)
    };
    assert_eq!(status, RowlStatus::Ok, "resize sonrası render_copy başarısız: {:?}", status);

    destroy_view(handle);
}

#[test]
fn test_adapter_info() {
    let mut buf = vec![0u8; 256];
    let mut out_len = 0;
    let status = unsafe { rowl_view_adapter_info(buf.as_mut_ptr(), buf.len(), &mut out_len) };
    assert_eq!(status, RowlStatus::Ok, "adapter_info başarısız: {:?}", status);
    assert!(out_len > 0, "out_len > 0 olmalı");
    let info = std::str::from_utf8(&buf[..out_len]).expect("UTF-8 olmalı");
    assert!(info.contains("backend="), "backend bilgisi içermeli: {}", info);
    assert!(info.contains("name="), "name bilgisi içermeli: {}", info);
}
#[cfg(all(unix, not(target_os = "android")))]
#[test]
fn test_shared_create_render() {
    use rowl_embed::*;
    let mut h: usize = 0;
    let mut img = RowlSharedImage::default();
    let st = unsafe { rowl_view_create_shared(320, 180, &mut h, &mut img) };
    assert_eq!(st, RowlStatus::Ok, "create_shared");
    assert!(img.fd >= 0 && img.memory_size >= 320 * 180 * 4, "fd={} size={}", img.fd, img.memory_size);
    assert_ne!(img.device_uuid, [0u8; 16]);
    let mut t = RowlFrameTimings { render_ms: 0.0, readback_ms: 0.0, total_ms: 0.0, frame_index: 0 };
    for i in 0..3 {
        assert_eq!(unsafe { rowl_view_render_shared(h, i as f32 * 0.016, &mut t) }, RowlStatus::Ok);
    }
    assert_eq!(t.frame_index, 2);
    assert_eq!(rowl_view_destroy(h), RowlStatus::Ok);
    unsafe { libc_close(img.fd) };
}

#[cfg(all(unix, not(target_os = "android")))]
unsafe extern "C" {
    #[link_name = "close"]
    fn libc_close(fd: i32) -> i32;
}
