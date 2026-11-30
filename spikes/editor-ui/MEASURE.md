# K41 ölçümü: editörün arayüz dili (Avalonia ↔ egui)

> **Durum:** Linux ve Honor ölçümleri tamam. Redmi **ölçülmedi** (bağlı değildi).

## 1. Ortam
- Dizüstü: Ryzen 9 8940HX, RTX 5070 Laptop + Radeon 610M, 30 GB RAM; CachyOS, Hyprland (Wayland),
  masaüstü NVIDIA GPU'da çiziliyor; ekran 2560×1600, ölçek 1, 300 Hz.
- Rust 1.99.1, .NET SDK 10.0.114. egui 0.37 + egui_dock 0.22 + wgpu 30. Avalonia 11.3.23 + Dock 11.3.12.1
  (karşılaştırma için ayrıca Avalonia 12.2.0 + Dock 12.2.0, aynı kaynak).
- **Referans masaüstü değil** (güçlü makine, `butceler.md` §1). Ölçümlerde başka oturumların derlemeleri de
  çalışıyordu; yük `results/*.load` dosyalarında.

Aynı mini editör: 20×50 = 1000 nesneli hiyerarşi (sanallaştırılmış düz liste), `shared/schema.json`'dan
kurulan 20 alanlı denetçi, 5400 karakterlik diyalog, wgpu sahne görünümü (1280×720), 4 panelli dock.
Sahne kodu ortaktır (`scene/`, PR #23'ten türetildi). Avalonia sahneyi `native/` cdylib'i ile ekran dışında
çizip `WriteableBitmap`e kopyalar.

## 2. Linux sayıları
Komut: `scripts/measure.sh high` (RTX) ve `scripts/measure.sh low` (tümleşik GPU, yalnız wgpu tarafı);
tablo: `scripts/summarize.py` (3 koşunun ortancası). Ham veri: `results/linux-*.json`.

**Gecikme tanımı (iki aday farklı ölçülüyor, ±1 kare belirsizlik var, hiçbiri ekrandaki ışığı ölçmez):**
- egui: girdinin verildiği kare başından bir sonraki karenin başına (gönderme dahil, vsync'e bağlı).
- Avalonia: girdiden birleştiricinin "Rendered" bildirimine (`*_ms`) ve çizim iş parçacığının yeni
  kareyi çizdiği ana (`draw_ms.*`, daha iyimser).
- Avalonia 11, Linux'ta ekran 300 Hz olsa da **sabit 60 Hz zamanlayıcıyla** çiziyor; 12 ekran hızını izliyor.

| ölçü | linux-high-avalonia-aot | linux-high-avalonia-r2r | linux-high-avalonia12-aot | linux-high-egui | linux-low-avalonia-aot | linux-low-avalonia-r2r | linux-low-egui |
|---|---|---|---|---|---|---|---|
| first_frame_from_exec_ms | 568.9 | 1076.4 | 564.7 | 329.6 | 474.2 | 963.5 | 253.0 |
| select_ms.median | 32.3 | 32.7 | 25.1 | 3.4 | 32.3 | 32.8 | 6.7 |
| select_ms.p99 | 37.1 | 59.3 | 35.1 | 9.4 | 48.1 | 59.4 | 6.7 |
| key_ms.median | 32.4 | 32.4 | 22.4 | 3.4 | 32.4 | 32.4 | 6.7 |
| key_ms.p99 | 48.7 | 48.7 | 30.6 | 4.5 | 48.7 | 48.6 | 7.1 |
| field_to_scene_ms.median | 32.3 | 32.2 | 10.0 | 3.4 | 32.2 | 32.2 | 6.7 |
| field_to_scene_ms.p99 | 32.8 | 32.8 | 14.7 | 4.6 | 32.8 | 32.8 | 6.8 |
| undo_ms.median | 32.3 | 32.2 | 10.0 | 3.4 | 32.2 | 32.3 | 6.7 |
| scroll_frame_ms.median | 16.1 | 16.0 | 3.3 | 3.3 | 16.2 | 16.0 | 6.7 |
| scroll_frame_ms.p99 | 16.7 | 16.8 | 5.6 | 6.5 | 16.7 | 16.7 | 7.7 |
| baseline_ms.median | 32.5 | 32.6 | 6.0 | — | 32.5 | 32.5 | — |
| frame_cpu_ms.median | — | — | — | 1.3 | — | — | 1.3 |
| frame_cpu_ms.p99 | — | — | — | 2.5 | — | — | 2.4 |
| ui_thread_ms.select.median | 9.6 | 15.0 | 12.1 | — | 10.7 | 15.9 | — |
| ui_thread_ms.key.median | 14.6 | 12.4 | 13.0 | — | 15.5 | 13.6 | — |
| ui_thread_ms.field.median | 1.5 | 1.6 | 2.1 | — | 2.9 | 2.9 | — |
| draw_ms.baseline.median | 16.6 | 16.7 | 3.2 | — | 16.6 | 16.7 | — |
| draw_ms.select.median | 16.7 | 16.8 | 12.9 | — | 16.7 | 16.9 | — |
| draw_ms.key.median | 16.7 | 16.6 | 15.7 | — | 16.7 | 16.6 | — |
| draw_ms.field.median | 16.5 | 16.4 | 3.2 | — | 16.5 | 16.4 | — |
| bridge_render_ms.median | 1.4 | 1.4 | 1.7 | — | 2.7 | 2.7 | — |
| rss_peak_kb | 535248.0 | 597104.0 | 538324.0 | 235780.0 | 382088.0 | 439696.0 | 210708.0 |

(ms; `rss_peak_kb` kB. `low` sütunlarında Avalonia arayüzü yine NVIDIA'da, yalnız sahne köprüsü tümleşik GPU'da.)

60 Hz ekranda alınan tek ön koşu (aynı gün, ekran 60 Hz iken): egui seçim 16,3 / tuş 16,7 / alan 16,6 ms;
Avalonia 11 (JIT) seçim 48–64 / tuş 32–37 / alan 32 ms.

### `butceler.md` §3 karşılaştırması (RTX sütunu; referans masaüstü değil)
| Ölçü | Bütçe | Avalonia 11 AOT | Avalonia 12 AOT | egui |
|---|---|---|---|---|
| Soğuk açılış (sıcak disk önbelleği) | ≤ 2,5 sn | 0,57 | 0,56 | 0,33 |
| Tuş → ekranda harf | ≤ 16 ms | 32 (çizim 16,7) ❌ | 22 (çizim 15,7) ⚠️ | 3,4 ✅ |
| Seçim → Denetçi | ≤ 30 ms | 32 (çizim 16,7) ⚠️ | 25 ✅ | 3,4 ✅ |
| Alan → sahne görünümü | ≤ 33 ms | 32 ✅ | 10 ✅ | 3,4 ✅ |
| Geri al | ≤ 16 ms | 32 ❌ | 10 ✅ | 3,4 ✅ |
| 1000 nesnede kaydırma, kare | (60 fps: 16,6) | 16,1 / p99 16,7 | 3,3 / 5,6 | 3,3 / 6,5 |
| Bellek tepe (RSS) | ≤ 800 MB | 535 MB | 538 MB | 236 MB |

"Soğuk" açılış disk önbelleği boşaltılmadan ölçüldü (root gerekir). JIT'li (ReadyToRun) Avalonia 1,0–1,1 sn.
Köprü kare kopyalama süresi (1280×720, çizim + geri okuma + kopya): RTX 1,4 ms, tümleşik 2,7 ms.
1000 sahneli proje açılışı ve genel arama bu denemede yok.

## 3. Boyut ve derleme süresi
| | Avalonia 11 | egui |
|---|---|---|
| Linux dağıtım | NativeAOT 64 MB (32 exe + 20 köprü + 12 Skia/HarfBuzz); ReadyToRun bağımsız 142 MB | tek dosya 34 MB |
| Android APK (arm64) | 11: 31 MB · 12: 33 MB (tam AOT 43 MB) | 23 MB |

İki ikilide de gömülü yazı tipi + görseller (~11 MB) var. `results/build-time.txt` (yük ortalaması 8–13
iken, o yüzden yüksek):

| | süre |
|---|---|
| egui temiz release / debug | 69 / 32 sn |
| egui artımlı (tek dosya) release / debug | 18,7 / 2,6 sn |
| Avalonia C# temiz / artımlı (paketler önbellekte) | 3,3 / 2,7 sn |
| Avalonia NativeAOT yayın | 47 sn |
| Köprü cdylib temiz release | 36 sn |

Bütçe (temiz ≤ 3 dk, artımlı ≤ 15 sn) motor içindir; egui release artımlı (thin LTO) 15 sn'yi aşıyor,
debug'da 2,6 sn.

## 4. Metin, IME, ekran okuyucu (Linux)
| | Avalonia 11 | Avalonia 12 | egui 0.37 |
|---|---|---|---|
| Türkçe harfler (yazma) | ✅ | (aynı denetim, ayrıca sınanmadı) | ✅ |
| Renkli emoji | ✅ renkli (ZWJ aile bazen tek renk) | ✅ | ❌ varsayılanda hiç yok; elle eklenince tek renk, 👨‍👩‍👧 ve ten rengi parçalanıyor |
| Arapça (sağdan sola) | ✅ doğru | ✅ doğru | ❌ harfler bitişiyor ama **sözcük sırası ters** (bidi yok) |
| Seç / kopyala / yapıştır / geri al | ✅ (XTEST ile) | sınanmadı | ✅ |
| Gerçek IME (fcitx/ibus, ön düzenleme) | **ölçülmedi** (kurulu değil) | ölçülmedi | ölçülmedi (Android: §5.5) |
| AT-SPI ağacı | ❌ uygulama ağaçta hiç yok | ✅ 962 düğüm; giriş/kaydırıcı/liste rolleri ve adları (+ çok sayıda adsız "Border/Panel") | ✅ 142 düğüm; etiketli giriş, kaydırıcı, onay kutusu; ağaç yapısı yok, nesneler "toggle button" |

Ağaçlar: `results/atspi-*.txt` (`scripts/atspi_dump.py`). Orca ile dinleme yapılmadı; ağaç varlığı dolaylı kanıttır.
Ekran görüntüleri (gerçek pencere, grim): `screenshots/linux-{egui,avalonia,avalonia12}.jpg`.

### Yol boyunca çıkan pürüzler
- Avalonia: `TreeView` sanallaştırmıyor (düz `ListBox` kullanıldı). Dock yerleşimi `System.Text.Json`
  serileştiricisiyle döngü hatası veriyor (Newtonsoft'a geçildi). NativeAOT'ta tema `StyleInclude` kodla
  yüklenemiyor (XAML'e alındı) ve yerleşim geri yükleme `TrimmerRootAssembly` istiyor.
- egui: 0.37'de varsayılan emoji yazı tipi yok; wasm hedefi için ayrı giriş noktası gerekir.
- Bu makinede sistem .NET'inin iş yükü kaydı bozuk (`Workload set version 10.0.111.1 has missing manifests`);
  `MSBuildEnableWorkloadResolver=false` ile geçildi. Android için `~/.cache/k41-dotnet` altına .NET kopyası +
  `android` iş yükü kuruldu (silinebilir).

## 5. Android: Honor DNY-NX9 (Snapdragon 7 Gen 3, Android 16; **üst-orta**, alt sınır kanıtı değil)
Komut: `scripts/android-measure.sh <seri>` + `scripts/android-summary.py`; 3'er koşu; telefon dik, sade kip
(tek panel + sekme). egui: Gradle + GameActivity. Avalonia: .NET android Release (profilli AOT).
Ses denemesinin süreci ölçümler sırasında arka planda duruyor olabilirdi (ön planda değildi).

### 5.1 Tam metin (5400 karakter)
| ölçü | egui | Avalonia 11 | Avalonia 12 |
|---|---|---|---|
| first_frame_in_process_ms | 435.2 | 2085.1 | 2276.6 |
| select_ms.median | 16.5 | 81.6 | 49.9 |
| select_ms.p99 | 19.9 | 131.6 | 75.1 |
| key_ms.median | 16.7 | 215.1 | 176.4 |
| key_ms.p99 | 20.2 | 250.3 | 204.8 |
| field_to_scene_ms.median | 16.6 | 32.7 | 32.9 |
| field_to_scene_ms.p99 | 20.5 | 59.1 | 48.0 |
| undo_ms.median | 16.5 | 32.8 | 33.1 |
| scroll_frame_ms.median | 16.6 | 16.6 | 16.6 |
| scroll_frame_ms.p99 | 20.5 | 69.5 | 19.9 |
| frame_cpu_ms.median | 1.4 | — | — |
| ui_thread_ms.key.median | — | 163.0 | 138.8 |
| bridge_render_ms.median | — | 9.8 | 10.2 |
| am start TotalTime (ms) | 227 | 2349 | 2369 |
| bellek PSS, senaryo sonu (kB) | 129975 | 376687 | 383658 |
| bellek PSS, boşta (kB) | 199822 | 289671 | 294725 |

### 5.2 Kısa metin (500 karakter, `debug.k41.chars=500`)
| ölçü | egui | Avalonia 11 | Avalonia 12 |
|---|---|---|---|
| first_frame_in_process_ms | 429.1 | 1933.9 | 2066.7 |
| select_ms.median | 16.7 | 65.6 | 50.0 |
| select_ms.p99 | 19.8 | 116.8 | 76.7 |
| key_ms.median | 16.7 | 66.3 | 66.2 |
| key_ms.p99 | 20.4 | 132.6 | 82.8 |
| field_to_scene_ms.median | 16.7 | 32.7 | 33.0 |
| field_to_scene_ms.p99 | 21.0 | 35.5 | 65.8 |
| undo_ms.median | 16.5 | 32.8 | 33.0 |
| scroll_frame_ms.median | 16.6 | 16.7 | 16.7 |
| scroll_frame_ms.p99 | 20.4 | 71.8 | 18.9 |
| frame_cpu_ms.median | 1.3 | — | — |
| ui_thread_ms.key.median | — | 43.5 | 39.8 |
| bridge_render_ms.median | — | 8.6 | 8.8 |
| am start TotalTime (ms) | 218 | 2238 | 2163 |
| bellek PSS, senaryo sonu (kB) | 121197 | 352889 | 366730 |
| bellek PSS, boşta (kB) | 191842 | 275569 | 282238 |

### 5.3 Avalonia 12 tam AOT (5400 karakter)
Açılış `am start` 1,54 sn (profilli: 2,37), ilk kare 1,39 sn; **tuş → harf 170 ms (değişmedi)**, APK 43 MB.
Yani tuş gecikmesi derlemeden değil, `TextBox`'ın uzun metni her tuşta baştan dizmesinden (500 karakterle
düşmesi bunu destekliyor; profil alınmadı).

### 5.4 `butceler.md` §3, "Orta Android (sade kip)" sütunu
| Ölçü | Bütçe | egui | Avalonia 12 |
|---|---|---|---|
| Soğuk açılış | ≤ 4 sn | 0,44 ✅ | 2,3 ✅ (tam AOT 1,4) |
| Tuş → harf, 5400 karakter | ≤ 33 ms | 17 (yalnız uygulama içinden verilen harf) | 176 ❌ |
| Tuş → harf, 500 karakter | ≤ 33 ms | 17 | 66 ❌ |
| Seçim → Denetçi | ≤ 80 ms | 17 ✅ | 50 ✅ (11: 82 ❌) |
| Alan → sahne | ≤ 80 ms | 17 ✅ | 33 ✅ |
| Geri al | ≤ 33 ms | 17 ✅ | 33 ⚠️ |
| Bellek (PSS) | ≤ 400 MB | 130 ✅ | 384 ⚠️ sınırda |
| APK | ≤ 120 MB | 23 ✅ | 33 ✅ |

Kare kopyalama köprüsü telefonda 9–10 ms (1280×720).

### 5.5 Gerçek klavye (SwiftKey), dokunma, ekran okuyucu
| | egui | Avalonia 11 | Avalonia 12 |
|---|---|---|---|
| Ekran klavyesi açılıyor | ✅ | ✅ | ✅ |
| **Klavyeden yazı uygulamaya ulaşıyor** | ❌ **hiçbir harf** (`adb input text` tuş olayları da; 0 girdi olayı) | ✅ ğ ü ş ö ç | ✅ ğ ü ş ö ç ı |
| Dokunarak sekme, seçim, kaydırma | ✅ | ✅ | ✅ |
| `uiautomator` ağacı (ekran okuyucunun gördüğü) | ❌ yalnız boş `SurfaceView` (7 düğüm) | ✅ adlar var; metin alanları `EditText` değil | ✅ adlar + `EditText` + metin içeriği |

- TalkBack **açılmadı** (kullanıcının telefonunda sistem ayarı değiştirilmedi); ağaç dolaylı kanıttır.
- Emoji klavyesinden yazma ve kopyala/yapıştır telefonda sınanmadı.
- Dökümler `results/android-honor/*a11y*.xml` (`scripts/a11y-summary.py`), görüntüler `screenshots/honor-*.jpg`.
- Avalonia 11'in `libSkiaSharp.so`su Android 16'nın 16 KB sayfa şartını karşılamıyor (derleme uyarısı XA0141);
  12'de uyarı yok.

## 5a. K24: kare kopyalama yerine GPU paylaşımı (fizibilite, **denenmedi**)
- Avalonia 11.3 `Compositor.TryGetCompositionGpuInterop()` bu Linux'ta `VulkanOpaquePosixFileDescriptor`
  görüntü ve semaforu bildiriyor (`results/interop.txt`). Genel API'deki diğer tanıtıcılar: D3D11 (Windows),
  IOSurface (macOS). **Android için tanıtıcı (AHardwareBuffer) yok**: telefonda kare kopyalama kalır.
- Gereken iş: wgpu dokusunu `wgpu-hal` ile dışa aktarılabilir Vulkan belleğinde oluşturmak, fd + semaforu
  C arayüzünden vermek (`unsafe`, platform başına ayrı yol). egui'de bu iş yok: sahne aynı aygıtta dokudur.
- Kopyalama maliyeti 1280×720'de 1,4–2,7 ms (bkz. §2); 4K panelde yaklaşık 9 kat piksel demektir.

## 6. Diğer platformlar (yalnız derleme kanıtı; `results/crosscheck.txt`)
- egui + köprü `cargo check`: Windows (gnu, msvc), macOS arm64, iOS arm64 ✅. wasm: köprü/sahne ✅,
  egui-app ❌ (`run_native` web'de yok; `WebRunner` girişi yazılmadı).
- Avalonia `dotnet publish -r win-x64` ve `-r osx-arm64` ✅ (köprü kütüphanesi hariç). iOS ve tarayıcı:
  **derlenmedi** (iş yükü macOS/ek kurulum ister).

## 7. Lisans ve unsafe
`scripts/licenses.py` → `results/licenses.txt`.
- Rust: tek liste dışı `epaint_default_fonts` (gömülü yazı tipleri OFL-1.1 ve Ubuntu Font Licence; kod MIT/Apache).
  Ürüne geçerse yazı tipi lisansı için ayrı karar gerekir.
- NuGet: hepsi MIT / Apache-2.0 (ANGLE yerel paketi dosyadan: BSD-3). Avalonia'nın Inter yazı tipi OFL.
- `unsafe`: egui editörü 1 (`android_main` dışa aktarımı); Avalonia köprüsü 3 `unsafe` blok, 3 `unsafe fn`,
  C# tarafında işaretçili 2 yer. Ortak sahne kodu 0.
