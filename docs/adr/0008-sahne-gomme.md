# ADR 0008 — Sahne görünümünü editöre gömme (K24)

- **Durum:** Kabul edildi (Chaple, 2026-12-05). Açık kanıt: orta/alt Android, iOS, Windows, macOS; bkz. "Kabulden önce"
- **Tarih:** 2026-12-05
- **Deneme:** `spikes/embed-view/` (ham sayılar ve denetimler: `MEASURE.md`)
- **İlgili:** K24, K12, K23 (ADR 0003), K41 (ADR 0006), K4, K28, K36; `docs/design/butceler.md` §3

## Bağlam

Motor sahneyi Rust + wgpu ile çizer, editör C# + Avalonia 12'dir (ADR 0006), ikisi aynı süreçtedir
(ADR 0003). Editörün ortasındaki sahne görünümü motorun çizdiği kareyi göstermeli ve üstünde editör
öğeleri (tutamaçlar, seçim kutusu, menüler) durmalıdır. Yol haritası bunu **en büyük teknik risk**
sayar; telefonda da çalışması şarttır (K12, `rowl-her-cihaz`).

Bütçe: alan değişikliği → sahne görünümünde görünme masaüstü ≤ 33 ms, tablet ≤ 50 ms, orta Android ≤ 80 ms.

## Adaylar

| Aday | Nasıl | Platform | Eleme |
|---|---|---|---|
| **(a) copy** | wgpu dokuya çizer → CPU'ya okur → `WriteableBitmap` → Avalonia çizer | Hepsi | Geçti |
| **(b) native** | wgpu doğrudan yerel yüzeye çizer (Android `SurfaceView`, `NativeControlHost` içinde); iOS karşılığı `CAMetalLayer` | Android (iOS denenmedi) | Geçti |
| **(c) shared** | wgpu dışa aktarılan GPU belleğine çizer, Avalonia `ICompositionGpuInterop` ile içe alır | Linux/Windows/macOS, yalnız Avalonia ile **aynı GPU**'da; Android'de Avalonia desteği yok | Geçti (masaüstü) |
| (d) ayrı pencere | Sahne editörün dışında ayrı pencerede | — | Elendi: telefonda ayrı pencere yok, editör öğeleri sahnenin üstüne konamaz |

Lisans: hepsi wgpu (MIT/Apache-2.0) ve Avalonia (MIT) ile; ek bağımlılık yalnız `ash` (MIT/Apache-2.0, shared kipi).

## Ölçümler (özet; ayrıntı `MEASURE.md`)

Gecikme ortancası (3 koşu), p99 parantezde:

| | 720p | 1080p | İşlemci (1 çekirdek) | Bütçe |
|---|---|---|---|---|
| Linux NVIDIA — copy | 9,1 ms (10,9) | 11,3 ms | %70–84 | ≤ 33 |
| Linux AMD iGPU — copy | 8,3 ms (11,8) | 13,4 ms (18,4) | %60–65 | ≤ 33 |
| Linux NVIDIA — shared (ilk sürüm, yüklü makine) | 21 ms | 21 ms | %94–97 | ≤ 33 |
| Honor — copy | 20,1 ms (24,1) | 28,6 ms (39,1) | %82–90 | ≤ 80 |
| **Honor — native** | **8,3 ms (11,6)** | **8,4 ms (10,4)** | **%44–46** | ≤ 80 |

- Editör öğeleri sahnenin üstündeyken sayılar değişmiyor (native 8,2–8,3 ms; copy 20,8–29,4 ms).
- native, copy'ye göre telefonda **2,5–3,5 kat daha az gecikme**, **yarı işlemci**, **~15 kat az bellek
  ayırma** (0,5 MB'a karşı 6–9 MB / 10 sn), 25–50 MB daha az bellek (PSS).
- shared aynı koşulda copy'den kötü: ilk sürüm CPU eşitlemeli ve sıralı. Semaforlu/çift tamponlu sürüm denenmedi.

### Hız dışı denetimler (Honor, `host/scripts/android-checks.sh`, 17/17 geçti)

Her iki kipte: editör öğeleri sahnenin üstünde görünüyor; ana ekrana çıkıp dönünce sahne ve kare döngüsü
sürüyor (native'de yüzey yeniden kuruluyor); yatay ↔ dikey döndürmede bozulma/çökme yok; açılır menü ve
ipucu sahnenin üstünde; dokunuşlar editöre ulaşıyor; aynı anda iki sahne görünümü çalışıyor.

**native'e özgü:** editörün kendi ekran görüntüsünde (RenderTargetBitmap) sahne **siyah** çıkar; bunun için
motorda her kipte çalışan `rowl_view_snapshot` (tek kare yakalama) eklendi ve doğrulandı.

## Puan tablosu (ADR 0000 ölçütleri)

| Ölçüt (ağırlık) | a (copy) | b (native) | c (shared) |
|---|---|---|---|
| **Hız (×3)** | 3 → 9 | 5 → 15 | 3 → 9 |
| **Mod / genişletme (×3)** | 4 → 12 | 3 → 9 | 3 → 9 |
| **Bellek güvenliği (×2)** | 4 → 8 | 3 → 6 | 2 → 4 |
| **Olgunluk ve bakım (×2)** | 5 → 10 | 3 → 6 | 2 → 4 |
| **Kullanım kolaylığı (×1)** | 5 | 2 | 2 |
| **Derleme ve ikili boyutu (×1)** | 5 | 4 | 3 |
| **Toplam / 60** | **49** | **42** | **31** |

Gerekçeler:
- **Hız:** native telefonda açık ara en iyi. copy masaüstünde bütçenin çok altında, telefonda içinde ama
  işlemci yükü yüksek. shared'ın bu sürümü copy'yi geçemedi.
- **Mod / genişletme:** copy'de sahne sıradan bir Avalonia denetimi: her yerleşime, kaydırmaya, yuvarlak köşeye,
  saydamlığa uyar; mod yazarı özel bir şey bilmez. native ayrı katman olduğundan kırpma/animasyon/saydamlık
  sınırlıdır; editör yerleşimi buna göre kurulmalı.
- **Bellek güvenliği:** copy'de güvensiz yüzey yalnız piksel kopyası. native `ANativeWindow` ömrünü ve
  Avalonia iç yapısına dayanan z-sırası düzeltmesini ister. shared ham Vulkan (`ash`), dışa aktarılan
  bellek ve dosya tanıtıcısı sahipliği ister.
- **Olgunluk:** copy her platformda aynı ve standart API'lerle. native'in üç düzeltmesi (z-sırası, tema
  zemini, isabet zemini) Avalonia iç ayrıntısına dayanır (kırılgan; denetim betiği bunu yakalar).
  shared Avalonia'nın az kullanılan GPU paylaşım API'sine ve aynı GPU şartına dayanır.
- **Toplam puan copy'yi öne koyuyor**; ama telefonda hız ve pil (işlemci yarı yarıya) belirleyici olduğu
  için karar platforma göre ayrılır.

## Karar (öneri)

1. **Tek arayüz, platforma göre gerçekleştirim.** Editör sahneyi `ISceneView` benzeri tek bir arayüzle
   kullanır (kip adı, piksel boyutu, alan değiştirme, `Snapshot`). Editörün geri kalanı kipten habersizdir;
   ileride daha iyi bir yol bulunursa yalnız bu parça değişir.
2. **Android (telefon + tablet): native.** wgpu doğrudan `SurfaceView`'e çizer; Avalonia yüzeyi üstte ve
   saydam (zfix), sahne kabının saydam isabet zemini, tema yedek zemini gizli.
3. **Masaüstü (Linux, Windows, macOS): copy.** Bütçenin 3–4 kat altında, her GPU düzeninde çalışır.
   shared, ileride ölçümle copy'yi geçerse masaüstü hızlandırması olarak eklenebilir (copy yedek kalır).
4. **iOS: native hedeflenir** (`CAMetalLayer`), denenene kadar copy yedek yoldur.
5. **Her kipte:**
   - **Yalnız değişince çiz:** sürekli çizim bir çekirdeğin %45–90'ını yiyor; editörde boşta kare yok.
   - **Ekran görüntüsü ve test aracı** (RowlEye, belgeleme görüntüleri) sahneyi `rowl_view_snapshot` ile alır,
     Avalonia'nın kendi görüntüsüne güvenmez.
   - **Denetim betiği** (`android-checks.sh` eşdeğeri) Avalonia sürümü her değiştiğinde koşulur.
6. **Oyna modu ve süreç (ADR 0003'ün K24'e bıraktığı soru):** Bu karar Oyna modunun ayrı süreçte
   çalışmasını engellemez ama ölçülmedi: Android'de yüzey başka sürece verilebilir (`SurfaceControlViewHost`),
   masaüstünde copy kipi paylaşılan bellekle süreçler arası taşınabilir. Kesin karar K28/K36 ile.

## Sonuçlar

- **İyi olan:** Telefonda 8 ms gecikme ve yarı işlemci; editör öğeleri, menüler, dokunuş, döndürme, arka
  plana gidip gelme, iki görünüm denetimle doğrulandı; masaüstünde basit ve her yerde çalışan yol;
  ileride kip değiştirmeyi kolaylaştıran tek arayüz.
- **Kötü olan:** İki gerçekleştirim bakımı (Android native + copy). native, Avalonia iç ayrıntısına dayanan
  üç düzeltme içerir. native'de sahne Avalonia ile birlikte kırpılmaz/kaymaz/saydamlaşmaz: sahne panelinin
  yerleşimi buna göre tasarlanmalı (kaydırılan liste içinde sahne yok). Aynı süreç olduğundan GPU sürücüsü
  çökmesi editörü de düşürür (ADR 0003) → otomatik kayıt şart.
- **Kabul edilen risk:** Yalnız tek ve hedeften güçlü bir telefonda (Honor, Adreno 720, 120 Hz) ölçüldü.

## Kabulden önce / açık işler

- **GLES (2026-12-12, alt sınır emülatörü, yazılım GPU, 720p):** copy 39 ms (p99 49), native 17 ms (p99 34);
  bütçe 80 ms. native kip GLES'te ilk denemede çöktü: yüzey biçimi sabit `Rgba8UnormSrgb` idi, emülatör GL'i sRGB
  yüzey vermiyor. Yüzeyin desteklediği biçime düşecek şekilde düzeltildi (sRGB yoksa renkler koyu çıkar; Faz 3'te
  gölgelendiricide sRGB dönüşümü gerekir). Ayrıntı: `spikes/embed-view/results/android-sdk_gphone64_x86_64-ozet.txt`.
- **Eksik cihazlar:** Redmi veya benzeri orta/alt Android (Mali/PowerVR GPU, 60 Hz), gerçek Vulkan'sız cihaz, tablet; iOS `CAMetalLayer` denemesi (Mac/bulut, Faz 4); Windows ve macOS copy ölçümü.
- **Sıcaklık ve pil:** Honor'da araçlar değer vermedi; uzun oturum ölçümü (şarjsız) yapılmalı.
- **Yalnız değişince çiz:** denemede sürekli çizim vardı; boşta işlemci/pil ölçümü üretim döngüsüyle tekrarlanmalı.
- **shared'ın iyi sürümü** (semafor + çift görüntü) masaüstünde ölçülmeli; aynı GPU seçimi (UUID ile adaptör)
  çözülmeli.
- **Telemetri:** kare/gecikme/yüzey yeniden kurma olayları K11 kataloğuna bağlanmalı.

## Yeniden bakma koşulu

- Orta/alt Android'de native bütçeyi aşar ya da bir GPU sürücüsünde bozulursa (copy'ye dönülür, ikisi de elde),
- Avalonia, Android'de GPU paylaşımı ya da yerel yüzeylerin z-sırası için resmi çözüm sunarsa (zfix kaldırılır),
- Masaüstünde copy bütçeyi zorlarsa (yüksek çözünürlük, çoklu görünüm) → shared'ın semaforlu sürümü,
- iOS'ta `CAMetalLayer` ile native mümkün olmazsa (iOS copy ile kalır).
