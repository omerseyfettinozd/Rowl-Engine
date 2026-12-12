# ADR 0009 — Varlık hattı (K14)

- **Durum:** Önerildi (Chaple yön seçimi, 2026-12-08: PNG/WebP kaynak + mobil için KTX2)
- **Tarih:** 2026-12-12
- **Deneme:** `spikes/assets/` (ölçüm ayrıntısı `docs/design/olcumler-2026-12-11.md` §K14; ham veri `spikes/assets/results/`)

## Bağlam
- K14 varlık hattının doku kısmı seçiliyor: kaynak biçim, dağıtım biçimi ve cihazda GPU'ya yükleme yolu.
- Chaple yönü (2026-12-08): kaynak PNG/WebP, mobil için KTX2.
- Hedef biçimler cihaza göre değişir:
  - Honor: ASTC 4×4 (Vulkan ve GLES);
  - PC NVIDIA: BC7;
  - PC AMD GL: ASTC.
- Denemede `image` 0.25 (png/jpeg/webp), `ktx2` 0.5, `basis-universal` 0.3, `zstd` 0.14 ve `wgpu` 31 kullanıldı. PNG/JPEG/WebP kaynak olarak kabul edildi; ölçüm PNG ve WebP kayıpsız ile yapıldı.
- Lisanslar bu denemede ayrıca doğrulanmadı; yazıcı Faz 1'de seçilirken doğrulanır.

## Adaylar
| Aday | Rol | Eleme |
|---|---|---|
| PNG | Kaynak; dağıtımda doğrudan | Geçti. Cihazda çözülüp ham yüklenir; GPU belleği büyük |
| WebP kayıpsız | Kaynak; dağıtımda doğrudan | Geçti. Diskte küçük, çözüm yavaş |
| KTX2 UASTC + RDO + zstd (seviye 3) | Dağıtım | Geçti. Hedef biçim cihazda dönüştürülür |
| KTX2 ETC1S q255 | Dağıtım (arka plan) | Geçti ama dar kapsamlı. Arayüz kenarlarını bozuyor |

## Deneme görevi ve ölçütler
Aynı görev her adayla yapılır: arka plan (1920×1080), karakter dokuları ve bir arayüz parçası; PC (NVIDIA Vulkan, AMD GL) ve Honor (Vulkan, GLES) üzerinde yükleme, GPU belleği ve görüntü kalitesi (PSNR, en kötü 8×8 blok) ölçülür.
Ayrı sayısal eşik konmadı. Karşılaştırma PNG/WebP'ye göredir: GPU belleği belirgin düşük mü, yükleme PNG'den hızlı mı, arayüz kalitesi bozuluyor mu?

## Ölçümler

Arka plan 1920×1080, Honor Vulkan:

| Dosya | Disk | GPU | Yükleme | PSNR |
|---|---|---|---|---|
| PNG | 1794 KB | 8100 KB | 43 ms | kayıpsız |
| WebP kayıpsız | 1124 KB | 8100 KB | 56 ms | kayıpsız |
| KTX2 UASTC | 2025 KB | 2025 KB | 28 ms | 54,8 dB |
| KTX2 UASTC + RDO | 2025 KB | 2025 KB | 28 ms | 47,9 dB |
| KTX2 ETC1S q255 | 213 KB | 2025 KB | 15 ms | 41,1 dB |

Arayüz parçası (Honor):
- UASTC: PSNR 70,7 dB, en kötü blok 41 dB.
- ETC1S: PSNR 34 dB, en kötü blok 16,5 dB. Keskin kenarlar bozuluyor.

İkinci tur — zstd süper sıkıştırma (KTX2 scheme 2, spesifikasyona uygun yazıcı):
- Kayıpsız: zstd ile yazılan her dosya, sıkıştırmasız UASTC ile bit bit aynı çıktı (PC + Honor).
- 2048² arka plan: UASTC 2,07 MB → RDO+zstd3 1,12 MB (PNG 1,84 MB).
- Honor toplam yükleme 29,6 ms (zstd payı ~4 ms; PNG 44 ms).
- zstd19 yalnız %6 daha küçük, çözmesi daha yavaş.

PC notları:
- NVIDIA'da UASTC → BC7 dönüştürmesi yavaş (41 ms). Telefonda hedef ASTC olduğu için hızlı.
- PC iGPU GL: UASTC yüklemesi 120 ms. Alt sınır cihaz senaryosu değil.

## Puan tablosu
| Ölçüt (ağırlık) | PNG | KTX2 UASTC+RDO+zstd3 | KTX2 ETC1S q255 |
|---|---|---|---|
| Hız (×3) | 3: Honor yükleme 43–44 ms | 5: Honor'da 29,6 ms; zstd payı ~4 ms | 5: arka plan 15 ms |
| Mod / genişletme (×3) | 3: kaynak iyi, dağıtım doğrudan | 4: tek dağıtım biçimi; hedef cihazda dönüştürülür | 2: yalnız arka planda; arayüz yasak |
| Bellek güvenliği (×2) | 4: çözücü yolu tek başına | 3: native bağ (basis) | 3: native bağ (basis) |
| Olgunluk ve bakım (×2) | 5: olgun biçim | 2: basis-universal 0.3, 2023'ten beri sürüm yok | 2: aynı bağ |
| Kullanım kolaylığı (×1) | 5: doğrudan | 3: dönüştürme ve önbellek bizde | 3 |
| Derleme ve ikili boyutu (×1) | 2: GPU belleği 8100 KB | 4: dağıtım boyutu PNG'nin altında (1,12 MB) | 5: 213 KB |
| **Toplam / 60** | **43** | **44** | **39** |

## Karar
- **Kaynak:** PNG/WebP. Denemede JPEG de kabul edildi.
- **Dağıtım (varsayılan):** KTX2 UASTC + RDO + zstd süper sıkıştırma, zstd seviye 3.
- **ETC1S:** yalnız arka planda isteğe bağlı. Arayüzde kullanılmaz (en kötü blok 16,5 dB).
- **Hedef biçim cihazda dönüştürülür:** Honor ASTC 4×4, PC NVIDIA BC7.

Neden: KTX2 GPU belleği 4 kat az (8100 KB → 2025 KB). UASTC neredeyse kayıpsız (47–55 dB) ve Honor'da PNG'den hızlı yükleniyor (28 / 43 ms). RDO ancak zstd süper sıkıştırmayla işe yarıyor; birlikte dağıtım boyutu PNG'nin altına iniyor (1,12 MB) ve toplam yükleme hâlâ PNG'den hızlı (29,6 / 44 ms).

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
