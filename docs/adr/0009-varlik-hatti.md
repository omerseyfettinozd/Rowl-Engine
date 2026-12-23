# ADR 0009 — Varlık hattı (K14)

- **Durum:** Kabul (Chaple, 2026-12-12: kaynak PNG/WebP → mağaza paketi KTX2, web/indirme AVIF). Önceki: Önerildi (Chaple yön seçimi, 2026-12-08: PNG/WebP kaynak + mobil için KTX2)
- **Tarih:** 2026-12-12
- **Deneme:** `spikes/assets/` (ölçüm ayrıntısı `docs/design/olcumler-2026-12-11.md` §K14; ham veri `spikes/assets/results/`)

## Bağlam
- K14 varlık hattının doku kısmı seçiliyor: kaynak biçim, dağıtım biçimi ve cihazda GPU'ya yükleme yolu.
- Chaple yönü (2026-12-08): kaynak PNG/WebP, mobil için KTX2.
- Hedef biçimler cihaza göre değişir:
  - Honor: ASTC 4×4 (Vulkan ve GLES);
  - PC NVIDIA: BC7;
  - PC AMD GL: ASTC.
- Denemede `image` 0.25.10 (png/jpeg/webp), `ktx2` 0.5.0, `basis-universal` 0.3.1, `zstd` 0.14.5 ve `wgpu` 31.0.1 kullanıldı (`spikes/assets/Cargo.lock` sürümleri). PNG/JPEG/WebP kaynak olarak kabul edildi; ölçüm PNG ve WebP kayıpsız ile yapıldı.
- Lisanslar crate `Cargo.toml` dosyalarındaki `license` alanından okundu; hepsi ADR 0000 izinli listesindedir (MIT/Apache-2.0/BSD-3-Clause). Ayrıntı Adaylar tablosundadır.

## Adaylar
| Aday | Sürüm | Lisans | Rol | Eleme |
|---|---|---|---|---|
| PNG (`image`) | image 0.25.10 | MIT OR Apache-2.0 | Kaynak; dağıtımda doğrudan | Geçti. Cihazda çözülüp ham yüklenir; GPU belleği büyük |
| WebP kayıpsız (`image`) | image 0.25.10 | MIT OR Apache-2.0 | Kaynak; dağıtımda doğrudan | Geçti. Diskte küçük, çözüm yavaş |
| KTX2 UASTC + RDO + zstd3 | ktx2 0.5.0 + basis-universal 0.3.1 + zstd 0.14.5 (yükleme wgpu 31.0.1) | Apache-2.0; MIT OR Apache-2.0; BSD-3-Clause (wgpu: MIT OR Apache-2.0) | Dağıtım | Geçti. Hedef biçim cihazda dönüştürülür |
| KTX2 ETC1S q255 | ktx2 0.5.0 + basis-universal 0.3.1 (yükleme wgpu 31.0.1) | Apache-2.0; MIT OR Apache-2.0 (wgpu: MIT OR Apache-2.0) | Dağıtım (arka plan) | Geçti ama dar kapsamlı. Arayüz kenarlarını bozuyor |
| AVIF | ravif 0.13.0 (kodlama, rav1e 0.8.1) + rav1d 1.1.0 (çözme) | BSD-3-Clause; BSD-2-Clause | Kaynak / indirme | **Ölçüldü (2026-12-12, PC Vulkan, `spikes/assets/results/pc-vulkan-avif-2026-12-12.json`):** 1920×1080 arka plan 39 KB (PNG 1,84 MB, UASTC+RDO+zstd3 1,12 MB), PSNR 45,7 dB, çözme 34 ms (PNG 17 ms), GPU belleği 8,1 MB (KTX2 2,0 MB). Dağıtım biçimi olarak elendi (GPU belleği 4 kat, çözme 2 kat); **web/indirme boyutu için güçlü aday** (cihazda KTX2'ye dönüştürme ölçülmedi). **Ölçüm 2 (2026-12-12):** alfa destekleniyor (karakter 1024×2048: AVIF 108 KB, PNG 3,2 MB, KTX2 1,42 MB; PSNR RGB 41,7 / alfa 57,4 dB). Cihazda AVIF→KTX2 (UASTC+RDO+zstd3) çevirme görsel başına PC 6–8 sn, emülatör 19–20 sn (neredeyse tamamı KTX2 kodlaması; `results/transcode-*.json`) → cihazda çevirme elendi; AVIF yalnız web/indirme biçimi, mağaza paketinde KTX2 |

### Platform ve telemetri (eleme)

| Aday | Platform (ölçüm/belge/CI) | Telemetri kancası |
|---|---|---|
| PNG, WebP kayıpsız | Linux ölçüldü (PC), Android ölçüldü (Honor); Windows, macOS, iOS doğrulanmadı | Açık: okuma/çözme/yükleme süreleri JSON'da ayrı alanlar (`read_ms`, `decode_ms`, `upload_ms`); ürün telemetri olayı Faz 1'de yükleme katmanına bağlanacak, bu denemede takılmadı |
| KTX2 UASTC + RDO + zstd3 | Linux ölçüldü (PC), Android ölçüldü (Honor); Windows, macOS, iOS bütün hat olarak doğrulanmadı (`ktx2` ayrıştırıcısının kendi CI'ında linux/macOS/windows/wasm hedefleri var; basis/zstd native bağı ve wgpu içeren bütün hat bu platformlarda doğrulanmadı) | Açık: okuma/zstd çözme/dönüştürme/yükleme süreleri ayrı ölçüldü (`read_ms`, `zstd_decompress_ms`, `transcode_ms`, `upload_ms`); dönüştürme hatası ayrı telemetri olayı olabilir |
| KTX2 ETC1S q255 | Linux ölçüldü (PC), Android ölçüldü (Honor); Windows, macOS, iOS bütün hat olarak doğrulanmadı (`ktx2` CI notu yukarıdaki satırla aynı) | Açık: okuma/dönüştürme/yükleme süreleri ayrı ölçüldü; kalite ölçümü (PSNR, en kötü blok) telemetriye eklenebilir |
| AVIF | Linux ölçüldü (PC); Android, Windows, macOS, iOS, web doğrulanmadı | Açık: çözme ve yükleme süreleri ayrı (`decode_ms`, `upload_ms`) |

## Deneme görevi ve ölçütler
Aynı görev her adayla yapılır: arka plan (1920×1080), karakter dokuları ve bir arayüz parçası; PC (NVIDIA Vulkan, AMD GL) ve Honor (Vulkan, GLES) üzerinde yükleme, GPU belleği ve görüntü kalitesi (PSNR, en kötü 8×8 blok) ölçülür.
Ayrı sayısal eşik konmadı. Karşılaştırma PNG/WebP'ye göredir: GPU belleği belirgin düşük mü, yükleme PNG'den hızlı mı, arayüz kalitesi bozuluyor mu?

## Ölçümler

Arka plan 1920×1080, Honor Vulkan. Yükleme sütunu JSON `total_ms` ortancasıdır (`spikes/assets/results/DNY-NX9-vulkan.json`):

| Dosya | Disk | GPU | Yükleme | PSNR |
|---|---|---|---|---|
| PNG | 1794 KB | 8100 KB | 44 ms | kayıpsız |
| WebP kayıpsız | 1124 KB | 8100 KB | 54 ms | kayıpsız |
| KTX2 UASTC | 2025 KB | 2025 KB | 27 ms | 54,8 dB |
| KTX2 UASTC + RDO | 2025 KB | 2025 KB | 27 ms | 47,9 dB |
| KTX2 ETC1S q255 | 213 KB | 2025 KB | 15 ms | 41,1 dB |

Arayüz parçası (Honor):
- UASTC: PSNR 70,7 dB, en kötü blok 41 dB.
- ETC1S: PSNR 34 dB, en kötü blok 16,5 dB. Keskin kenarlar bozuluyor.

İkinci tur — zstd süper sıkıştırma (KTX2 scheme 2, spesifikasyona uygun yazıcı):
- Kayıpsız: zstd ile yazılan her dosya, sıkıştırmasız UASTC ile bit bit aynı çıktı (PC + Honor).
- 1920×1080 nomip arka plan: UASTC 2,07 MB → RDO+zstd3 1,12 MB (PNG 1,84 MB).
- Honor toplam yükleme 29,6 ms (zstd payı ~4 ms; PNG 44 ms).
- zstd19 yalnız %6 daha küçük, çözmesi daha yavaş.

PC notları:
- NVIDIA'da UASTC → BC7 dönüştürmesi yavaş (41 ms). Telefonda hedef ASTC olduğu için hızlı.
- PC iGPU GL: UASTC yüklemesi 120 ms. Alt sınır cihaz senaryosu değil.

## Puan tablosu
| Ölçüt (ağırlık) | PNG | KTX2 UASTC+RDO+zstd3 | KTX2 ETC1S q255 |
|---|---|---|---|
| Hız (×3) | 3: Honor yükleme 44 ms | 5: Honor'da 29,6 ms; zstd payı ~4 ms | 5: arka plan 15 ms |
| Mod / genişletme (×3) | 3: kaynak iyi, dağıtım doğrudan | 4: tek dağıtım biçimi; hedef cihazda dönüştürülür | 2: yalnız arka planda; arayüz yasak |
| Bellek güvenliği (×2) | 4: çözücü yolu tek başına | 3: native bağ (basis) | 3: native bağ (basis) |
| Olgunluk ve bakım (×2) | 5: olgun biçim | 2: basis-universal 0.3, 2023'ten beri sürüm yok | 2: aynı bağ |
| Kullanım kolaylığı (×1) | 5: doğrudan | 3: dönüştürme ve önbellek bizde | 3 |
| Dağıtım boyutu (×1) | 2: dağıtım 1794 KB, GPU belleği 8100 KB | 4: dağıtım boyutu PNG'nin altında (1,12 MB), GPU 2025 KB | 5: 213 KB, GPU 2025 KB |
| **Toplam / 60** | **43** | **44** | **39** |

Bu ADR'de şablonun "Derleme süresi ve ikili boyutu" ölçütü yeniden tanımlandı: derleme süresi ve ikili boyutu bu denemede ölçülmedi (doğrulanmadı); puan dağıtım ve GPU boyutuna verildi.

## Karar
- **Kaynak:** PNG/WebP. Denemede JPEG de kabul edildi.
- **Dağıtım (varsayılan):** KTX2 UASTC + RDO + zstd süper sıkıştırma, zstd seviye 3.
- **ETC1S:** yalnız arka planda isteğe bağlı. Arayüzde kullanılmaz (en kötü blok 16,5 dB).
- **Hedef biçim cihazda dönüştürülür:** Honor ASTC 4×4, PC NVIDIA BC7, PC AMD GL: ASTC.

Neden: KTX2 GPU belleği 4 kat az (8100 KB → 2025 KB). UASTC neredeyse kayıpsız (47–55 dB) ve Honor'da PNG'den hızlı yükleniyor (27 / 44 ms). RDO ancak zstd süper sıkıştırmayla işe yarıyor; birlikte dağıtım boyutu PNG'nin altına iniyor (1,12 MB) ve toplam yükleme hâlâ PNG'den hızlı (29,6 / 44 ms).

## Sonuçlar
- **İyi:**
  - GPU belleği 4 kat az; Honor'da yükleme PNG'den hızlı.
  - Dağıtım boyutu PNG'nin altında; zstd kayıpsız, seviye 3 yeterli (19 yalnız %6 küçük ve daha yavaş çözülüyor).
  - Tek dağıtım biçimi her cihaza uyar; hedef biçim cihazda seçiliyor.
- **Kötü:**
  - PC'de UASTC → BC7 dönüştürmesi 41 ms. **Önlem:** dönüştürme sonucu önbelleklenecek.
  - `basis-universal` 0.3 bağı 2023'ten beri güncellenmese de PC ve Android'de derlenip çalıştı; Android'de `libc++_shared.so` gerekiyor. Bağın bakımı bizim riskimiz.
- **Risk:**
  - Denemedeki KTX2 kabı elle yazıldı ve BasisLZ düzenine tam uymuyor (vkFormat=0; DFD/uncompressedByteLength gerçek UASTC düzenini taşımıyor). Boyut ve süre ölçümü geçerli; dosyalar libktx/ktx2check gibi araçlarla açılmaz.
  - zstd yazıcı ikinci turda spesifikasyona uygun (scheme 2) yazıldı ve kayıpsızlığı doğrulandı; ana yazıcı yine de uyumlu tutulmalı.

### Faz 1 işleri
1. libktx/`toktx` uyumlu KTX2 yazıcı. Elle yazılan kap BasisLZ'ye tam uymuyordu; zstd yazıcı spesifikasyona uygun.
2. PC BC7 dönüştürme yavaşlığı (41 ms) önbellekle çözülür.
3. basis-universal bağının bakımı (sürüm yokluğu riski izlenir).

## Ölçülmeyenler
- Windows, macOS ve iOS çalıştırılmadı.
- Alt uç Android ölçülmedi (eldeki cihazlar PC + Honor).
- Atlas, ses formatları, önbellek ve önceden yükleme bu denemede yok; yalnız doku hattı ölçüldü.
- Doğrudan BC7/ASTC dağıtımı (cihaz başına ayrı dosya) bu denemede yok.

## Yeniden bakma koşulu
- libktx uyumlu yazıcıda boyut/süre ölçümü değişirse ya da dosya doğrulaması başarısız olursa.
- PC BC7 önbelleği 41 ms maliyetini kapatmazsa.
- basis-universal'in yerine geçen bakımlı yol çıkarsa ya da bağ kıran sürüm gelirse.
- iOS'ta ASTC yolu sorun çıkarırsa (ölçülmedi; bkz. Ölçülmeyenler).

## Ek — Basis Universal 2.5 (2026-12-23)

2023'ten beri güncellenmeyen `basis-universal` 0.3.1 paketi yerine **resmî Basis Universal 2.5** (commit `c9891ef`, Apache-2.0) ince kendi bağımızla kullanılır.
Açma hızı eskisine yakın. Saf Rust `basisu` 0.1.1 PC'de bayt bayt aynı çıktıyı verdi, UASTC'de 1,2–2,5 kat yavaş; yedek kalır. 2.5'in kodlayıcısı iş 40'ta ölçülür.
Ölçüm: `spikes/part-compare/MEASURE.md`.

## Ek — Faz 1'de yazılan hat (2026-12-23, iş 40)
- `rowl2/crates/core/rowl-basis`: resmî Basis Universal 2.5 (`vendor/basis_universal`, `c9891ef`) ile KTX2 yazar ve açar. Yazılan dosyayı iki bağımsız okuyucu açar: `ktx2` 0.5 (kap) ve `basisu` 0.1.1 (resim; BC7/ASTC/ETC2/RGBA bayt bayt aynı). `libktx` ile denenmedi (makinede yok).
- Resim ve küçük kopyaları saydamlıkla çarpılmış saklanır, dosya bunu söyler (DFD bayrağı). Kenarlar dörde tamamlanır, asıl boy `RowlSize` notundadır.
- **BC7 önbelleği yapılmadı, gerek kalmadı:** açma işi çekirdeklere bölünür. 1920×1080 resim bütün küçük kopyalarıyla PC'de 8–12 ms (aynı resmin JPEG/PNG yolu 65 ms); önbellek ilk açılışı hızlandırmazdı.
- Boyut: 1920×1080 arka plan 422 KB JPEG → 2341 KB KTX2 (44,7 dB); 560×700 karakter 633 KB PNG → 370 KB (44,4 dB). JPEG'den gelen arka planlar paketi büyütür. RDO bu resimlerde yalnız %1–11 kazandırdı ve yazmayı 5 kat yavaşlattı (6,5 sn); yazılanlar projede `.rowl/cache` içinde saklanır.
- `rowl-pack <proje> <oyun.rowlpkg> --key <dosya>` resimleri çevirir, imzalı tek dosya yapar; oyuncu bu dosyayı doğrudan açar.
