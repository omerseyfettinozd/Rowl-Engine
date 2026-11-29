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
| `unsafe` satırı — bizim kod | 1 (`#[unsafe(no_mangle)]`, Android girişi) | 2 blok (sürücü/cihaz adı için ham SDL çağrısı) |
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
| Android aarch64 | APK derlendi (`scripts/android.sh`, NativeActivity, Java yok; 19,9 MB, 10 MB'ı emoji yazı tipi) | denenmedi (SDL Java katmanı + Android için SDL derlemesi gerekir) |

## Android — ölçülmedi
Ölçüm anında `adb devices` boştu: ne Honor ne Redmi bağlıydı. APK hazır; telefon bağlanınca
`scripts/android.sh run` her bağlı cihazda kurar, açar ve şunları yazar:
`results/android-<model>.txt` (kare süresi, açılış, dizgi — `RT_REPORT` günlüğü),
`results/android-<model>-amstart.txt` (`am start -W` açılış), `results/android-<model>-meminfo.txt`
(bellek), `screenshots/android-<model>.png`.
