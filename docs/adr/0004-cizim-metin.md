# ADR 0004 — Çizim (K4) ve metin (K5)

- **Durum:** Kabul edildi (Chaple, 2026-11-30). Kalan: Redmi ölçümü; kötü çıkarsa yeniden açılır
- **Tarih:** 2026-11-29
- **Deneme:** `spikes/render-text/` (ölçüm ayrıntısı `MEASURE.md`)

## Bağlam
Yeni Rust motorunun her karesini çizecek GPU katmanı (K4) ve diyalog kutusundaki metni dizecek
katman (K5) seçiliyor. Bugünkü C++ motor SDL3 SDL_Renderer + SDL_GPU (`engine/src/render/window.cpp`)
ve HarfBuzz + FriBidi + FreeType (`engine/src/text/text_shaper.cpp`) kullanıyor. FriBidi LGPL;
mobilde statik bağlanınca ticari risk, yeni yığından çıkmalı. Hedef: Linux, Windows, macOS,
Android, iOS ve tarayıcıda oyuncu (§2 kural 2).

## Adaylar
| Karar | Aday | Sürüm | Lisans | Eleme |
|---|---|---|---|---|
| K4 | **wgpu** + winit | wgpu 30.0.2, winit 0.30.13 | MIT/Apache-2.0, Apache-2.0 | Geçti — 6 hedefin hepsinde derleniyor (web dahil) |
| K4 | SDL3 GPU (`sdl3` crate) + SDL3 pencere | sdl3 0.23.0, SDL 3.4.20 | MIT, zlib | Geçti — ama `wasm32-unknown-unknown` derlenmiyor (web yalnız Emscripten ile) |
| K5 | **cosmic-text** (harfrust + swash + unicode-bidi + fontdb) | 0.19.0 | MIT/Apache-2.0 | Geçti |
| K5 | swash + rustybuzz, elle bidi/kaydırma/yedek | 0.2.10 / 0.20.1 | MIT/Apache-2.0, MIT | Geçti (yedek; kurulmadı, aşağıya bak) |

Her iki ağaçta da izinli liste dışında lisans yok (`results/audit.json`).

## Deneme görevi
1920×1080 sahne: arka plan, 3 karakter sprite'ı, yarı saydam metin kutusu, iki sahne arası 0,5 sn
solma; kutuda Türkçe + Arapça (sağdan sola) + emoji içeren paragraf, daktilo efekti, satır
kaydırma. Sahne ve metin kodu ortak (`common/`); iki arka uç aynı köşe dizisini çizer.
`tracing` ile `text.layout`, `gpu.adapter`, `frame.first`, `run.end` olayları yayılır (K11 kancası).

Eşikler: K26 bütçeleri (`docs/design/butceler.md`). Karşılaştırma aşağıda ve `MEASURE.md`'de.

## Ölçümler (Linux, RTX 5070 Laptop, Vulkan, gerçek pencere, `--release`)
| Ölçüm | wgpu + winit | SDL3 GPU |
|---|---|---|
| Kare aralığı, sınırsız (ort / p99) | 0,253 / 1,11 ms (3947 FPS) | 0,253 / 1,25 ms (3955 FPS) |
| Kare, dikey eşitlemeli 300 Hz (ort / p99) | 3,337 / 4,89 ms | 3,337 / 3,87 ms |
| CPU iş / kare (ort) | 0,240 ms | 0,248 ms |
| Açılış exec → ilk kare (medyan, 6 koşu) | 381 ms | 397 ms |
| — pencere + GPU kurulumu | 182 ms | 302 ms |
| Bellek, en yüksek RSS (masaüstü) | 168 MB | 170 MB |
| İkili boyutu (strip) | 11,6 MB | 3,4 MB + libSDL3.so 4,8 MB |
| Temiz `--release` derleme | 68.9 sn | 22.1 sn |
| `unsafe` satırı: bizim kod / bağımlılıklar | 4 / 36 082 | 2 / 6 025 + SDL'in C kodu (tümü güvensiz) |
| Android — Honor (üst-orta), vsync 120 Hz | kare 8,33 / p99 10,98 ms; açılış medyan 0,61 sn; PSS 144 MB; askı/devam çalışıyor | Denenmedi (SDL Java katmanı + Android için SDL derlemesi gerekir) |
| Android — Redmi (alt uç) | **ölçülmedi** (bağlanamadı) | — |
| Windows / macOS / iOS / web | exe derlendi / check / check / check | check / check / check / **derlenmiyor** |

| Metin (cosmic-text, sıcak medyan) | Süre | Yazı tipleri | Not |
|---|---|---|---|
| Türkçe satır | 16 µs | Liberation Sans | notdef 0 |
| Arapça satır (sağdan sola) | 35 µs | Noto Sans Arabic | 36/36 glif RTL seviyesinde |
| Emoji (ZWJ aile, ten rengi dahil) | 22 µs | Noto Color Emoji | 6 küme → 6 glif, renkli bitmap |
| Karışık paragraf, 3 satıra kaydırılmış | 106 µs (p99 141, soğuk 511) | üçü birden | yedek seçim kendiliğinden |
| Paragrafın glif basımı (atlas, 169 glif) | 4,2 ms | | açılışta bir kez |

Göz kontrolü: `spikes/render-text/screenshots/` — Türkçe harfler, Arapça bitişik ve doğru yönde,
tırnaklar doğru tarafta, emoji renkli; daktilo Arapçayı sağdan sola açıyor; solma doğru.

## K26 bütçe karşılaştırması (wgpu)
| Bütçe | Eşik | Ölçüm | Sonuç |
|---|---|---|---|
| Kare p99, Honor | ≤ 16,6 ms | 10,98 ms | geçti |
| Açılış, Honor | ≤ 2,0 sn | 0,61 sn (en kötü 1,06) | geçti |
| Bellek çekirdek, Honor | ≤ 120 MB | PSS 144–157 MB | **aştı** |
| Kare p99 / açılış, masaüstü | ≤ 8 ms / ≤ 1,0 sn | 1,11 ms / 0,38 sn (geliştirme makinesi) | geçti (referans makinede ölçülmeli) |
| Bellek, masaüstü | ≤ 150 MB | RSS 168 MB (sürücü dahil) | **aştı** |
| APK / masaüstü ikili | ≤ 25 / ≤ 40 MB | 19,9 / 11,6 MB | geçti |
| Temiz derleme | ≤ 3 dk | 69 sn | geçti |

Bellek aşımı deneme kodundan: doku CPU kopyaları bırakılmıyor, atlas 16 MB RGBA, takas zinciri yerel
2736×1264'te, emoji yazı tipi 10 MB. Ürün kodunda düzeltilebilir; seçimi değiştiren bir sınır değil.
Alt uç (Redmi) ve referans masaüstü ölçülmedi.

## Puan tablosu — K4 (çizim)
| Ölçüt (ağırlık) | wgpu + winit | SDL3 GPU |
|---|---|---|
| Hız (×3) | 5 → 15 | 4 → 12 (kare eşit, GPU kurulumu 120 ms yavaş) |
| Mod / genişletme (×3) | 5 → 15 (WGSL çalışma anında derlenir ve doğrulanır; mod gölgelendiricisi tek dilde) | 3 → 9 (her arka uç için önceden derlenmiş SPIR-V/MSL/DXIL; mod için ek araç gerekir) |
| Bellek güvenliği (×2) | 4 → 8 (güvenli API, doğrulama katmanı; bizim kodda yalnız Android girişi) | 3 → 6 (sarmalayıcı eksik: ham çağrı gerekti, eşleme RAII değil; altında C) |
| Olgunluk ve bakım (×2) | 5 → 10 (çok etkin; Firefox, Bevy) | 3 → 6 (SDL olgun, Rust GPU sarmalayıcısı 0.x ve genç) |
| Kullanım kolaylığı (×1) | 4 (sürümler arası API kırılıyor) | 3 (gölgelendirici derleme adımı, ham çağrılar) |
| Derleme süresi ve ikili boyutu (×1) | 3 | 4 |
| **Toplam / 60** | **55** | **40** |

## Puan tablosu — K5 (metin)
swash + rustybuzz yolu kurulmadı: cosmic-text zaten bu ikisinin üstüne (harfrust = rustybuzz'ın
devamı, swash, unicode-bidi, fontdb) kurulu. Elle yolda bidi, satır kaydırma, yedek yazı tipi ve
önbelleği bizim yazmamız gerekir; puanı ölçüme değil bu değerlendirmeye dayanır.

| Ölçüt (ağırlık) | cosmic-text | swash + rustybuzz (elle) |
|---|---|---|
| Hız (×3) | 5 → 15 (paragraf 0,1 ms) | 5 → 15 (aynı şekillendirici; tahmin) |
| Mod / genişletme (×3) | 4 → 12 (yazı tipi verisi çalışma anında yüklenir; zengin metin `Attrs` ile) | 4 → 12 |
| Bellek güvenliği (×2) | 5 → 10 (saf Rust) | 5 → 10 |
| Olgunluk ve bakım (×2) | 4 → 8 (COSMIC masaüstü, glyphon, iced kullanıyor; 0.x) | 3 → 6 (parçalar olgun, yapıştırıcı bizim) |
| Kullanım kolaylığı (×1) | 5 | 2 |
| Derleme süresi ve ikili boyutu (×1) | 4 | 4 |
| **Toplam / 60** | **57** | **49** |

## Karar
- **K4: wgpu (30.x) + winit (0.30.x).** Hız eşit; wgpu web dahil 6 hedefte derleniyor, modlar için tek gölgelendirici dili (WGSL) ve çalışma anı doğrulaması veriyor, Rust tarafı çok daha olgun.
- **K5: parley (0.14.x)** (Chaple, 2026-12-23; aşağıdaki Ek). Önceki seçim, artık yedek: **cosmic-text (0.19.x).** Sağdan sola, emoji ve yedek yazı tipi ek iş olmadan doğru; paragraf dizgisi 0,1 ms. FriBidi/HarfBuzz/FreeType yığını tamamen kalkar.

## Sonuçlar
- İyi: Tek Rust yığını; LGPL yok; web oyuncusu wgpu'nun WebGPU/WebGL2 yoluyla açık; metin ve çizim kodu platformdan bağımsız.
- Kötü: wgpu yılda birkaç büyük sürüm çıkarıyor ve her birinde API kırıyor; sürüm sabitlenmeli; ikili daha büyük (11,6 MB). Renkli emoji yazı tipi 10 MB — mobil paket bütçesinde (K26) ayrıca düşünülmeli.
- Risk: Android'de yalnız üst-orta Honor ölçüldü; Redmi (alt uç) ve iOS'ta ölçüm yok. Redmi'nin Vulkan'ı zayıfsa wgpu GL (GLES 3) yoluna düşer; bu yol ölçülmeli. Bellek bütçesi (120 MB) için doku/atlas yönetimi baştan tasarlanmalı.
- Web'de `std::time::Instant` çalışmaz; ürün kodunda `web-time` gibi bir katman gerekir.

## Yeniden bakma koşulu
- Redmi ölçümü 30 FPS'i ya da K26 alt uç bütçesini tutmazsa; bellek düzeltmelerinden sonra Honor PSS'i 120 MB'ın altına inmezse.
- wgpu'nun GLES yolu Redmi'de çalışmazsa.
- parley daktilo efektini, ruby gereksinimini (K35) ya da wgpu atlasına bağlamayı karşılamazsa → cosmic-text.

## Ek — parley karşılaştırması ve karar değişikliği (Chaple kabul etti, 2026-12-23)
`spikes/text-compare/MEASURE.md`. İlk puanlamada parley aday değildi. PC ve Honor'da aynı 13 metinle ölçüldü:
- Motorla gelen yazı tiplerinde görüntü pratikte aynı, eksik glif ikisinde de 0.
- parley her paket metninde daha hızlı (Honor karışık paragraf 66 / 152 µs, konuşma geçmişi 2,1 / 4,1 ms).
- cosmic-text 0.19.0 bakımsız `ttf-parser`'a bağlı; parley değil.
- parley'de yedek yazı tipi listesi bizde olmalı: ayarsız hâliyle Honor'da Japonca ve bayrak emojisi kutu çıktı, liste verilince düzeldi.

**Karar:** K5 parley 0.14.x. Faz 1 iş 37'de daktilo (küme konumu), ruby ve wgpu atlası ilk iş olarak doğrulanır;
biri tıkanırsa cosmic-text yedek kalır.

## Ek — harf çizici: glifo (2026-12-23)

Glifler swash yerine **glifo 0.6.0** (`vello_cpu` 0.5.0) ile çizilir. Honor'un COLRv1 emojilerini swash hiç çizemedi, glifo 12/12 doğru çizdi; CBDT emojide
6 kat hızlı, düz harfte glif başına 1–4 µs yavaş (yalnız ilk çizim). Deneysel olduğu için sürüm sabitlenir ve `rowl-text` dışına sızmaz; yedek swash.
Chaple'ın ölçütüyle seçildi: test iyi çıkarsa güncel olan, ticari lisansı temiz. Ölçüm: `spikes/part-compare/MEASURE.md`.
