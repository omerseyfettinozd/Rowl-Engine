# K4 + K5 ölçümü — çizim ve metin

Karar belgesi: `docs/adr/0004-cizim-metin.md`.

## Makine
- CPU: AMD Ryzen (Raphael), 32 iş parçacığı; çekirdek Linux 7.3 (CachyOS)
- GPU: NVIDIA GeForce RTX 5070 Laptop (sürücü 620.73.04, Vulkan); ekran eDP-1 2560×1600 @ 300 Hz
- Oturum: Wayland / Hyprland; pencere 1920×1080 fiziksel piksel, kayan
- Rust 1.99.1, `--release` (thin LTO, `codegen-units = 4`, strip)

## Komutlar
```bash
scripts/measure.sh     # masaüstü: 2 arka uç × (3×10 sn sınırsız + 10 sn vsync + 3 açılış + 3 ekran görüntüsü)
python3 scripts/summarize.py
python3 scripts/audit.py > results/audit.json   # lisans + unsafe
scripts/android.sh build   # APK; telefon bağlıysa: scripts/android.sh run
```
Ortam değişkenleri: `RT_SECONDS`, `RT_VSYNC=1`, `RT_FREEZE=<sn>` (zamanı dondur), `RT_OUT=<json>`,
`RT_T0_NS` (kabuktan başlangıç zamanı), `RT_TRACE=1` (`tracing` olaylarını JSON satırı olarak yaz).

## Sahne
Ortak `common/`: 1920×1080 sanal piksel; arka plan (`meadow.jpg`, "cover" kırpma), 3 karakter
(`margot.jpg`'den oval saydam sprite, hafif salınım), yarı saydam metin kutusu, 3 sn'de bir
sahne değişimi ve 0,5 sn çapraz solma, daktilo (80 karakter/sn, mantıksal sıraya göre açılır —
Arapça sağdan sola açılır). Metin: Türkçe + Arapça + emoji, 1680 px genişlikte 3 satıra kaydırılır.
Yazı tipleri: `default.ttf` (Liberation Sans), Noto Sans Arabic, Noto Color Emoji; sistem taraması
yok (fontdb'ye elle yüklenir, mobildeki gibi).

İki arka uç aynı köşe dizisini aynı gölgelendirici mantığıyla çizer:
- `wgpu-app`: wgpu 30.0.2 + winit 0.30.13, WGSL.
- `sdl-app`: sdl3 0.23.0 (SDL 3.4.20, sistem kütüphanesi) GPU API'si, GLSL → SPIR-V (`glslc`).

Kare süresi iki kipte ölçüldü: **sınırsız** (Immediate sunum; Wayland'da winit kare geri çağrısını
beklememek için döngü `about_to_wait`'ten sürülür) gerçek kare maliyetini, **vsync** gerçek oynatma
koşulunu gösterir. İlk 60 kare ısınma olarak atılır.

## Sonuçlar (masaüstü)
### wgpu+winit — NVIDIA GeForce RTX 5070 Laptop GPU (Vulkan) — yüzey [1920, 1080]
- Sınırsız (3 koşu × 40689+ kare): kare aralığı ort 0.253 ms, p99 1.110 ms, 3947 FPS; CPU iş ort 0.240 / p99 1.097 ms
- Dikey eşitlemeli: ort 3.337 ms, p99 4.891 ms, 300 FPS
- Açılış (6 koşu): exec→ilk kare medyan 381 ms (en çok 390); sahne 90 ms, pencere+GPU 182 ms
- Dizgi: soğuk 511 µs, sıcak medyan 106 µs / p99 141 µs; glif basımı 4.2 ms; 3 satır, 169 glif

### sdl3-gpu — NVIDIA GeForce RTX 5070 Laptop GPU (SDL_GPU vulkan) — yüzey [1920, 1080]
- Sınırsız (3 koşu × 38474+ kare): kare aralığı ort 0.253 ms, p99 1.252 ms, 3955 FPS; CPU iş ort 0.248 / p99 1.248 ms
- Dikey eşitlemeli: ort 3.337 ms, p99 3.870 ms, 300 FPS
- Açılış (6 koşu): exec→ilk kare medyan 397 ms (en çok 421); sahne 91 ms, pencere+GPU 302 ms
- Dizgi: soğuk 571 µs, sıcak medyan 105 µs / p99 144 µs; glif basımı 4.3 ms; 3 satır, 169 glif

Bellek (en yüksek RSS, 3 sn vsync): wgpu 168 MB, SDL3 170 MB — büyük kısmı NVIDIA sürücüsü; 10 MB emoji yazı tipi ve 16 MB atlas dahil (`results/rss.txt`).

Ham veriler: `results/*.json`.

Açılış notu: "sahne" süresine ölçüm yükü dahil (dizgi ısınması 200 tekrar + dört durum × 200 tekrar ≈ 60 ms).
Ölçümsüz gerçek açılış bundan ~60 ms daha kısa.

### Metin durumları (cosmic-text 0.19.0, 200 tekrar, sıcak)
| Durum | Medyan | p99 | Glif | RTL glif | notdef | Kullanılan yazı tipi |
|---|---|---|---|---|---|---|
| Türkçe | 16.5 µs | 21.2 µs | 35 | 0 | 0 | Liberation Sans |
| Arapça (sağdan sola) | 35.1 µs | 40.5 µs | 36 | 36 | 0 | Noto Sans Arabic, Liberation Sans |
| Emoji (ZWJ aile, ten rengi) | 22.4 µs | 33.8 µs | 6 | 0 | 0 | Noto Color Emoji |
| Karışık paragraf (3 satır) | 106.1 µs | 159.9 µs | 198 | 36 | 0 | Liberation Sans, Noto Sans Arabic, Noto Color Emoji |

RTL denetimi (`cargo test -p common --release --test bidi -- --nocapture`): `«` seviye 0 (solda),
Arapça + `؟` seviye 1, `»` seviye 0 (sağda) — Unicode Bidi kuralına uygun.

### Boyut, derleme, unsafe, lisans
| | wgpu-app | sdl-app |
|---|---|---|
| İkili (strip) | 11,6 MB | 3,4 MB + `libSDL3.so` 4,8 MB (sistemden) |
| Temiz `--release` derleme (32 iş parçacığı) | 68.9 sn | 22.1 sn |
| Bağımlılık sayısı (Linux) | 158 | 69 |
| `unsafe` satırı — bizim kod | 4 (Android girişi `no_mangle` + `__system_property_get` ayar okuma) | 2 blok (sürücü/cihaz adı için ham SDL çağrısı) |
| `unsafe` satırı — bağımlılıklar | 36 082 (ash 8 797, linux-raw-sys, glow, wgpu-hal…) | 6 025 + SDL'in C kodu (sayılmadı, tümü güvensiz) |
| Lisans dışı bağımlılık | yok | yok |

`unsafe` sayımı kaba: `.rs` dosyalarında `unsafe` sözcüğü geçen satır (`scripts/audit.py`).

### Ekran görüntüleri (gerçek pencere, `grim`)
- `screenshots/wgpu-t1.0.jpg`, `sdl-t1.0.jpg` — daktilo yarıda; Arapça kelimeler sağdan açılıyor.
- `screenshots/wgpu-t2.45.jpg`, `sdl-t2.45.jpg` — tam metin: Türkçe harfler, bitişik Arapça, renkli emoji, 3 satır.
- `screenshots/wgpu-t2.75.jpg`, `sdl-t2.75.jpg` — sahne solması yarıda (iki katman üst üste).

Göz kontrolü: iki arka uç piksel düzeyinde aynı sahneyi veriyor; metin doğru.

## Platformlar
| Hedef | wgpu-app | sdl-app |
|---|---|---|
| Linux x86_64 | ölçüldü | ölçüldü |
| Windows x86_64 (gnu) | `rt-wgpu.exe` derlendi (10,0 MB), koşulmadı | `cargo check` geçti (SDL3.dll bağlanmadı) |
| macOS aarch64 | `cargo check` geçti | `cargo check` geçti |
| iOS aarch64 | `cargo check` geçti | `cargo check` geçti |
| Web `wasm32-unknown-unknown` | `cargo check` geçti (WebGPU + WebGL2 arka uçları var; `Instant` yerine `web-time` gerekir) | **derlenmiyor** (`sdl3-sys` libc türleri yok; SDL web'de yalnız Emscripten) |
| Android aarch64 | Honor'da ölçüldü (aşağıda); APK `scripts/android.sh`, NativeActivity, Java yok; 19,9 MB | denenmedi (SDL Java katmanı + Android için SDL derlemesi gerekir) |

## Android — Honor (üst-orta)
Cihaz: Honor DNY-NX9, Snapdragon 7 Gen 3 (Adreno 720, Vulkan), 12 GB RAM, Android 16; ekran
2736×1264 @ 120 Hz. Bu cihaz K26 alt sınırından **güçlüdür**; sonuçlar bilgi verir, alt sınır kanıtı
sayılmaz. **Xiaomi Redmi (alt uç) ölçülmedi** — bugün bağlanamadı.

Komut: `scripts/android.sh build && scripts/android_measure.sh <seri> honor`. Süre ve vsync
`adb shell setprop debug.rt.seconds|debug.rt.vsync` ile verilir. Sahne 1920×1080 sanal uzaydan
yerel çözünürlüğe (2736×1264) gerilerek çizilir. Kare sayacı uygulamanın kendisi; NativeActivity
Vulkan ile çizdiği için `dumpsys gfxinfo` HWUI karelerini görmez.
Ham veri: `results/android-honor/`.

| Ölçüm | Değer |
|---|---|
| Kare, vsync 120 Hz (ort / p99) | 8,33 / 10,98 ms (120 FPS); askı testi koşusunda p99 12,03 ms |
| Kare, sınırsız (3 koşu, ort / p99) | 2,33–2,41 / 5,58–5,79 ms (~425 FPS) |
| Açılış: `am start -W` TotalTime (5 koşu) | 264–455 ms (ilki soğuk 455) |
| Açılış: süreç → ilk sunulan kare (5 koşu) | medyan 609 ms; en kötü 1063 ms (ilk, soğuk) |
| — sahne kurulumu (ölçüm yükü ~100 ms dahil) | 196–666 ms |
| — pencere + GPU kurulumu | 144–260 ms |
| Bellek, `dumpsys meminfo` TOTAL PSS | vsync 144 MB; sınırsız 156–157 MB |
| — PSS kırılımı (vsync) | Graphics 75 MB, Native Heap 41 MB, Code 21 MB, Java 2 MB |
| APK | 19,9 MB (10 MB emoji yazı tipi + görseller gömülü) |
| Askı / devam | 2 kez (ana ekran → geri; ekran kapat → aç); her seferinde yüzey ve GPU yeniden kuruldu, çizim döndü (devamdan sonra 1744 kare). Ekran görüntüleri `screenshots/android-honor-after-*.jpg` |

| Metin (cosmic-text, sıcak medyan / p99) | Honor | Masaüstü |
|---|---|---|
| Türkçe | 18 / 20–59 µs | 16 / 21 µs |
| Arapça (sağdan sola) | 51 / 154–483 µs | 35 / 43 µs |
| Emoji | 27 / 49–182 µs | 22 / 27 µs |
| Karışık paragraf | 172–179 µs / 1,8–2,9 ms | 106 / 141 µs |
| Soğuk ilk dizgi | 0,76–5,8 ms | 0,51 ms |

p99'daki sıçramalar büyük/küçük çekirdek geçişlerinden (200 tekrarlık kısa döngü); ortanca kararlı.
Glifler, RTL seviyeleri ve yedek yazı tipi masaüstüyle aynı; notdef 0. Ekran görüntüsü:
`screenshots/android-honor.jpg`.

## K26 bütçe karşılaştırması (`docs/design/butceler.md`)
| Bütçe | Sınıf | Eşik | wgpu ölçümü | Sonuç |
|---|---|---|---|---|
| Kare p99 | Masaüstü | ≤ 8 ms | 1,11 ms (geliştirme makinesi, referans değil) | geçti* |
| Kare p99 | Honor | ≤ 16,6 ms | 10,98 ms (vsync 120 Hz) | geçti |
| Açılış → ilk kare | Masaüstü | ≤ 1,0 sn | 0,38 sn | geçti* |
| Açılış → ilk kare | Honor | ≤ 2,0 sn | medyan 0,61, en kötü 1,06 sn | geçti |
| Bellek çekirdek | Masaüstü | ≤ 150 MB | RSS 168 MB (NVIDIA sürücüsü dahil) | **aştı** (RSS ≠ PSS; tekrar ölçülmeli) |
| Bellek çekirdek | Honor | ≤ 120 MB | PSS 144–157 MB | **aştı** |
| APK (içerik hariç) | Android | ≤ 25 MB | 19,9 MB (içerik dahil) | geçti |
| Masaüstü çalışma zamanı | Masaüstü | ≤ 40 MB | 11,6 MB | geçti |
| Temiz derleme | Geliştirme | ≤ 3 dk | 69 sn | geçti |
| Durağan ekranda çizim yok | Hepsi | — | deneme her kare çiziyor | uygulanmadı (ürün işi) |
| Web wasm (gzip) | Web | ≤ 8 MB | ölçülmedi | — |
| Redmi (alt uç) | — | — | ölçülmedi | — |

\* Geliştirme makinesi referans masaüstü değildir; referans (tümleşik GPU) ölçümü ayrıca gerekir.

Bellek aşımının nedenleri (deneme kodundan): dokuların CPU kopyaları GPU'ya yüklendikten sonra
bırakılmıyor (16 MB RGBA atlas + görseller), atlas 2048² RGBA (maske glifleri için R8 yeterli),
takas zinciri yerel 2736×1264 çözünürlükte üçlü tampon (~41 MB), 10 MB emoji yazı tipi bellekte.
Bunlar ürün kodunda düzeltilebilir; çizim katmanının kendisinden gelen bir sınır görülmedi.

## Kalan iş (2026-11-30)
- Android'de yapılan: Honor'da wgpu APK — kare (vsync + sınırsız), açılış, PSS bellek, cosmic-text dizgi, askı/devam.
- Yapılmayan: Xiaomi Redmi (alt uç) ölçümü; SDL3 adayının Android'de denenmesi; wgpu GLES yolu; bellek düzeltmesinden (CPU kopyalarını bırakma, R8 atlas, düşük iç çözünürlük) sonra Honor PSS'in yeniden ölçümü; referans masaüstü (tümleşik GPU); web wasm boyutu.
- Devam: Redmi bağlanınca `scripts/android.sh build && scripts/android_measure.sh <seri> redmi`, sonuçları bu dosyaya ve ADR 0004'teki bütçe tablosuna ekle.
