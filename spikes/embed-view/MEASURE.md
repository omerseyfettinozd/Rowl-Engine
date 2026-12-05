# K24 — Sahne görünümünü editöre gömme: ölçümler

Tarih: 2026-12-05. Deneme kodu: `spikes/embed-view/` (Rust `engine/` + Avalonia 12.2 `host/`).
Karar özeti: `docs/adr/0008-sahne-gomme.md`.

## Görev

wgpu 30 ile çizilen ortak test sahnesi (`spikes/render-text/common`, iki katmanlı geçişli fotoğraf + iki
hareketli sprite + metin kutusu) Avalonia editörünün içinde gösterilir. Her 250 ms'de bir C# tarafı
`rowl_view_set_field("marker_x")` ile sahnedeki beyaz işareti taşır.

- **Gecikme:** `set_field` çağrısı → değişikliği içeren karenin sisteme teslimi.
  - copy: Avalonia derleyicisinin o kareyi çizmesi (`RequestCompositionBatchCommitAsync().Rendered`).
  - native: wgpu `Queue::present` dönüşü (kare SurfaceFlinger'a kuyruklandı).
  - shared: `CompositionDrawingSurface.UpdateAsync` tamamlanması (derleyici yeni içeriği kullandı).
  - Üçü de "ekrana tarama" değil, teslim anı (alt sınır). native için ek olarak `latency_vsync_ms`:
    teslimden sonraki ilk Choreographer (vsync) geri çağrısı.
- **Kare:** ardışık kare geri çağrıları arası (RAF / Choreographer).
- 2 sn ısınma, 10 sn ölçüm, her durum 3 koşu. Çıktı tek satır `K24_REPORT {json}`.
- Bütçe (`docs/design/butceler.md` §3, "Alan değişikliği → sahne görünümünde görünme"):
  masaüstü ≤ 33 ms, tablet ≤ 50 ms, orta Android ≤ 80 ms.

## Adaylar

| Kip | Nasıl | Nerede var |
|---|---|---|
| **copy** | wgpu dokuya çizer → CPU'ya okur → `WriteableBitmap` → Avalonia çizer | Her platform |
| **native** | wgpu doğrudan Android `SurfaceView`'e çizer ve sunar; `NativeControlHost` içinde | Android (iOS: `CAMetalLayer` karşılığı, denenmedi) |
| **shared** | wgpu dışa aktarılan Vulkan belleğine çizer; Avalonia `ICompositionGpuInterop` ile içe alır | Linux, Avalonia ile **aynı GPU**'da. Android'de Avalonia GPU paylaşımı sunmuyor (liste boş) |

## Makineler

- **PC:** Ryzen 9 8940HX; RTX 5070 Laptop (Vulkan, NVIDIA) + Radeon 610M (RADV); Hyprland Wayland
  2560×1600@300 Hz, ölçek 1. Ölçümler `powerprofilesctl launch -p performance` altında; GPU seçimi
  `VK_DRIVER_FILES`. Ayrıntı: `results/device-pc.txt`.
- **Honor DNY-NX9:** Android 16 (API 36), Snapdragon "crow", Adreno 720, 11,6 GB RAM, 1264×2736,
  ölçek 3,5, 120 Hz. **Hedef orta telefondan (K26: 4 GB) güçlü → sonuçlar iyimser.** Redmi ölçülmedi
  (cihaz yok). Ayrıntı: `results/device-honor.txt`.

## Komutlar

```bash
# Linux
cargo test --release                         # engine: 7 test (shared dahil)
GPUS="nvidia radv" MODES=copy bash host/scripts/measure-desktop.sh
# Android
MODES="copy native" bash host/scripts/android.sh run <seri>
MODES="copy native" EXTRA="overlay=1 zfix=1" TAG=-overlay bash host/scripts/android.sh run <seri>
MODES="native copy" bash host/scripts/android-checks.sh <seri>   # hız dışı denetimler
```

## Sonuçlar (3 koşu; ortanca = koşu ortancalarının ortancası, p99 = en kötü koşu)

| Cihaz / kip | Boyut | Gecikme ms ortanca (p99) | Kare ms | render / okuma-sunum / C# iş (ms) | İşlemci % (1 çekirdek) | Ayırma MB / 10 sn | PSS MB |
|---|---|---|---|---|---|---|---|
| Linux NVIDIA copy | 720p | 9,1 (10,9) | 3,32 | 0,11 / 0,70 / 0,88 | 70 | 23,2 | – |
| Linux NVIDIA copy | 1080p | 11,3 (709,6*) | 4,07 | 0,13 / 1,41 / 1,61 | 78–84 | 17,9 | – |
| Linux AMD iGPU copy | 720p | 8,3 (11,8) | 3,27 | 0,14 / 1,11 / 1,29 | 64–65 | 23,2 | – |
| Linux AMD iGPU copy | 1080p | 13,4 (18,4) | 5,51 | 0,14 / 2,83 / 3,02 | 60 | 13,7 | – |
| Honor copy | 720p | 20,1 (24,1) | 8,33 | 0,75 / 2,30 / 3,38 | 82–90 | 8,7 | 240–242 |
| Honor copy | 1080p | 28,6 (39,1) | 11,72 | 0,68 / 4,94 / 5,97 | 84–87 | 6,1 | 250 |
| **Honor native** | 720p | **8,3 (11,6)** | 8,32 | 1,04 / 0,77 / 2,31 | **45** | **0,5** | 198 |
| **Honor native** | 1080p | **8,4 (10,4)** | 8,33 | 0,98 / 0,75 / 2,22 | **44–46** | **0,5** | 216 |
| Honor copy + editör öğeleri | 720p | 20,8 (25,6) | 8,34 | 0,69 / 2,28 / 3,33 | 91 | 8,8 | 236–237 |
| Honor copy + editör öğeleri | 1080p | 29,4 (40,6) | 12,01 | 0,65 / 4,93 / 5,98 | 87–88 | 6,1 | 245–246 |
| Honor native + editör öğeleri | 720p | 8,3 (12,0) | 8,32 | 1,04 / 0,79 / 2,36 | 46–48 | 0,5 | 197–205 |
| Honor native + editör öğeleri | 1080p | 8,2 (11,0) | 8,33 | 1,03 / 0,76 / 2,30 | 44–47 | 0,5 | 216 |

\* Tek koşuda tek bir ~700 ms takılma (kare max 698 ms); diğer iki koşunun p99'u 15 ms altında.

- native `latency_vsync_ms` (teslimden sonraki ilk vsync): 14,4–14,7 ms.
- Honor 5 dk sürekli copy 1080p (`results/android-DNY-NX9-copy-isi-5dk.txt`): kısılma yok, gecikme ortanca
  30,6 ms, p99 39,1 ms. Sıcaklık (thermalservice değerleri sabit kaldı) ve pil (şarjda %100) ölçülemedi.
- Tüm kiplerde bütçe tutuyor: masaüstü en kötü 13,4 ms (≤ 33), Honor copy 28,6 ms ve native 8,4 ms (≤ 80).
- Sürekli çizimde bir çekirdeğin %45–90'ı gidiyor → **"yalnız değişince çiz" kuralı şart** (boşta kare yok).

### shared (Linux, GPU belleği paylaşımı) — `results/linux-yuklu/NOT.md`

- Çalışıyor, görüntü doğru (ekran görüntüsüyle doğrulandı). Avalonia NVIDIA'da çiziyor (aygıt UUID eşleşti);
  AMD iGPU'da denenemedi (farklı GPU → bellek paylaşılamaz).
- İlk sürüm CPU eşitlemeli ve sıralı (çiz → GPU'yu bekle → UpdateAsync bekle → RAF): kare ~14,4 ms.
- Makine yüklüyken (yük ortalaması ~6,3) arka arkaya: shared 21 ms (720p ve 1080p); copy aynı koşulda
  9–11 ms (720p), 25 ms (1080p). **Bu sürüm copy'den iyi değil.** Daha iyisi: çift görüntü + dışa aktarılan
  semaforlar (`UpdateWithSemaphoresAsync`) + beklemesiz döngü — ileride.

## Hız dışı denetimler (Honor) — `results/android-checks/OZET.txt`

`host/scripts/android-checks.sh`, her iki kipte; piksel denetimi düğmenin sahne üstünde turuncu
görünmesini ve sahne bölgesinin dokulu (düz örtü değil) olmasını ister. **17/17 geçti.**

| Denetim | native | copy |
|---|---|---|
| Editör öğeleri (düğme, yarı saydam kutu) sahnenin üstünde görünür | ✅ (zfix ile) | ✅ |
| Ana ekrana çık → geri dön: sahne ve döngü sürüyor | ✅ yüzey yeniden oluşturuldu (1→2) | ✅ |
| Yatay ↔ dikey döndürme (yalnız bu etkinlik): görüntü doğru, çökme yok | ✅ | ✅ |
| Açılır menü + ipucu sahnenin üstünde | ✅ | ✅ |
| Sahneye ve boş alana dokunuş Avalonia'ya ulaşır | ✅ (saydam isabet zemini ile) | ✅ |
| Ekran görüntüsü: motorun `rowl_view_snapshot` karesi dolu | ✅ (Avalonia'nın kendi görüntüsünde sahne **siyah**) | ✅ |
| Aynı anda iki sahne görünümü | ✅ ikisi de çiziyor | ✅ |
| Tema ile hız değişmedi (720p, 1 koşu) | 8,3 ms | 20,7 ms |

### Bulunan ve düzeltilen sorunlar

1. **Yüzey boyutu:** eklenme anında `RenderScaling` 1 geliyordu (3,5 yerine) → yüzey 3,5 kat büyük çıkıp
   SurfaceFlinger kırpıp geriyordu. Boyut artık ölçümde hesaplanıyor.
2. **Öğeler sahnenin altında (yerel kip):** Avalonia Android da kendi içeriğini ayrı bir `SurfaceView`'e
   çiziyor; iki yüzey aynı z'de, sıra tanımsız. Çözüm (`zfix`): Avalonia'nın yüzeyi `setZOrderMediaOverlay`
   + saydam biçim; TopLevel arka planı saydam (pencere saydamlığı değil — o, arkadaki ana ekranı gösterdi).
3. **Sahneye dokunuş kayboluyordu:** `NativeControlHost` hiçbir şey çizmediği için isabet testine girmiyor;
   sahne kabına `Transparent` arka plan.
4. **Tema beyaz zemini:** Fluent şablonunun `PART_TransparencyFallback` kenarlığı `TransparencyBackgroundFallback`'i
   dinlemedi, yerel sahneyi örttü → doğrudan gizlendi.
5. **İki yerel görünüm:** ikinci görünümün zfix'i birinci sahne yüzeyini de öne alıyordu → sahne yüzeyleri atlanır.
6. **Ölçüm aracı:** native kipte Avalonia boşta olduğundan RAF hemen dönüyor, ölçüm döngüsü işlemciyi boşa
   yakıyordu (saniyede 1 kare) → bekleme duvar saatiyle.

2, 4 ve 5 Avalonia'nın iç yapısına dayanır (kırılgan): Avalonia sürümü değişince `android-checks.sh` koşulmalı.

## Ölçülmeyenler

- Başka Android GPU'ları (Mali, PowerVR, eski Adreno), Vulkan'sız cihazlar (GLES), 60 Hz orta telefon.
- iOS (`CAMetalLayer` ile yerel kip), Windows, macOS.
- Tablet (Honor'un yatay kipi dışında).
- Sıcaklık ve pil tüketimi (araçlar değer vermedi).
- shared kipinin semaforlu/çift tamponlu sürümü.
