# K24 — Sahne görünümünü editöre gömme: deneme planı

Soru: wgpu ile çizilen oyun sahnesi Avalonia editörünün içinde nasıl gösterilir? Telefonda da çalışmalı.
Bağlı kararlar: ADR 0003 (aynı süreç, csbindgen köprüsü), ADR 0004 (wgpu), ADR 0006 (Avalonia 12).

## Adaylar

| Kip | Nasıl | Nerede çalışabilir | Beklenen sorun |
|---|---|---|---|
| **copy** (kare kopyalama) | wgpu sahneyi dokuya çizer → CPU'ya okunur → Avalonia `WriteableBitmap` | Her yerde | Her karede GPU→CPU→GPU kopya; 1080p'de gecikme ve pil |
| **interop** (GPU paylaşımı) | wgpu dokusu dışa aktarılır (Vulkan opaque fd / D3D11 / IOSurface) → `ICompositionGpuInterop.ImportGpuImage` | Linux, Windows, macOS, iOS (Avalonia belgesi) | **Android'de yok** (Avalonia tutamak türleri listesinde AHardwareBuffer yok). wgpu dışa aktarmayı doğrudan vermez: `wgpu-hal` + `ash` ile Vulkan görüntüsü elle kurulur |
| **native** (yerel yüzey) | `NativeControlHost` içine yerel yüzey (Android `SurfaceView`, X11 alt pencere); wgpu doğrudan ona çizer | Android (K41'de EditText ile kanıtlı desen), X11/Windows/macOS | Avalonia o alanın üstüne çizemez (seçim kutusu, tutamaçlar motorda çizilmeli); Wayland'de alt pencere yok (XWayland gerekir) |

## Ölçümler (her kip × Linux + Honor; Redmi bulunca)

- Kare süresi ortanca / p99 (720p ve 1080p görünüm).
- **Alan değişikliği → ekranda görünme** gecikmesi (bütçe: masaüstü ≤ 33 ms, orta Android sade kip ≤ 80 ms; `docs/design/butceler.md` §3). Ölçüm: C# `set_field` zamanı → değişen pikselin ekrana çıktığı kare.
- CPU %, bellek (PSS), Honor'da 5 dk ısı/pil gözlemi.
- Doğruluk: renk (sRGB), boyut değişimi, arka plana alıp dönme (Android yüzey kaybı), ekran döndürme.
- Avalonia'nın çalışma anında bildirdiği `SupportedImageHandleTypes` (Linux GLX/Vulkan, Honor EGL/Vulkan) kayda geçer.

## Sıra

1. `engine/`: wgpu 30 ile sahne çizen Rust cdylib (render-text `common` sahnesi yeniden kullanılır), C ABI (ADR 0003 sözleşmesi, csbindgen). Önce `copy`.
2. `host/`: Avalonia 12.2 masaüstü + Android uygulaması; `copy` kipi, ölçüm raporu (`K24_REPORT` JSON).
3. Android `native` kipi (`SurfaceView` + `ANativeWindow` → wgpu yüzeyi).
4. Linux `interop` kipi (Vulkan opaque fd; Avalonia `RenderingMode=Vulkan`).
5. MEASURE.md + ADR 0008 (Önerildi).

## Karar ölçütü

- Bütçeyi tutmayan kip o platformda elenir.
- Telefonda tutan kip yoksa yedek: telefonda sahne görünümü tam ekran ayrı görünüm (yol haritası risk tablosu).
- Tek kip her yerde tutuyorsa basitlik için o; değilse platform başına kip (ortak arayüz `ISceneView`).
