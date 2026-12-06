# K37 — Hikâye botu ve altın kareler: ölçümler

Tarih: 2026-12-06. Kod: `spikes/storybot/` (bot + koşul değerlendiricisi), `spikes/embed-view/engine/examples/golden.rs` (altın kareler).
Karar özeti: `docs/design/ajan-test-altyapisi.md`.

## Makineler
- **PC:** Ryzen 9 8940HX (32 iş parçacığı), RTX 5070 Laptop (NVIDIA Vulkan), Radeon 610M (RADV Vulkan + radeonsi GL), CachyOS. Bot tek iş parçacığı.
- **Honor DNY-NX9:** Adreno 720, Android 16; başsız ikili `adb shell` ile (ekrana dokunmadan).

## Komutlar
```bash
cd spikes/storybot
python3 testdata/make_yol_ayrimi.py
cargo build --release
./target/release/storybot testdata/yol-ayrimi --json r.json --md r.md      # çıkış kodu 1 = sorun var
./target/release/storybot --synthetic 5000 --flags 10 --seed 7 --md /dev/null
./target/release/storybot --worst 30 --tail 100 --read 30 --md /dev/null  # en kötü durum
cargo test --release --test parity -- --nocapture                         # Luau ile eşlik
cd ../embed-view/engine
cargo build --release --example golden
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/nvidia_icd.json ../target/release/examples/golden record /tmp/g/nvidia
../target/release/examples/golden compare /tmp/g/nvidia /tmp/g/radv
```

## 1. Hikâye botu — örnek hikâye (`testdata/yol-ayrimi`, 10 sahne)

Kasıtlı konan 6 sorunun 6'sı bulundu (`results/yol-ayrimi.md`):

| Konan sorun | Bot raporu |
|---|---|
| Ulaşılamayan sahne + kırık bağlantı (`orphan` → `nowhere`) | Ulaşılamayan sahneler + yükleme sorunu |
| Bütün seçenekleri yanlış olan seçim (`cave`) | `choice_all_false` + en kısa yol |
| Alt küme dışı koşul (`string.lower(...)`) | "Betikli koşullar"; `data_only: false` (K25) |
| İki ayrı daldan gelen bayrağa bağlı seçenek | "Hiç seçilemeyen seçenekler" (kilitli gösterildi) + ulaşılamayan sahne `Margot` |
| Çıkışı olmayan sahne (`inn`) | "Sonlar" listesinde |
| İkinci oyunda açılan patika (kalıcı değişken) | Ulaşıldı (`↻ yeniden başla` adımıyla) |

Her bulgu bir **en kısa oynanış yoluyla** gelir (ör. `Yol Ayrımı → seç "Çayıra git" ⟶ Çayır → devam ⟶ Köy → seç "Feneri yak"`): ajan ya da insan aynı yerden yeniden üretebilir.

## 2. Hız ve bellek

### Rastgele "dallan ve birleş" hikâyeler (`results/synthetic-linux.txt`)
| Sahne | Bayrak | Durum | Keşif | Yükleme (JSON) | Tepe bellek |
|---|---|---|---|---|---|
| 100 | 6–14 | 313–983 | 0,4–0,8 ms | 1,7 ms | 3,6 MB |
| 1000 | 6–14 | 2460–2912 | 2,6 ms | 17–19 ms | 9–10 MB |
| 5000 | 6–14 | 10 189–10 641 | 10–12 ms | 87–91 ms | 70 MB |

### En kötü durum: `k` bağımsız evet/hayır seçimi, her biri ayrı bayrak; 100 sahnelik düz kuyruk
Budamasız durum sayısı `2^k × kuyruk`. İki önlem ölçüldü:

**(a) Canlılık budaması** (`results/worst-prune.txt`): sonradan hiçbir koşulun okumadığı değişken sıfırlanır, eşdeğer durumlar birleşir. Akış ve kapsam değişmez.

| k (yalnız son 2 bayrak okunuyor) | Budamasız | Budamalı |
|---|---|---|
| 10 | 106 494 durum, 68 ms | 427 durum, 0,3 ms |
| 14 | 1,7 M durum, 1,7 sn, 162 MB | 435 durum, 0,4 ms |
| 18 | 5 M sınırı aşıldı, 843 MB, **kapsam eksik** | 443 durum, 0,5 ms |

**(b) Sahne başına durum sınırı** (`results/worst-cap.txt`; bütün bayraklar okunduğunda budama yetmez):

| k (hepsi okunuyor) | Sınırsız (5 M genel sınır) | Sahne başı 10 000 |
|---|---|---|
| 14 | tam kapsam, 1,7 sn | tam kapsam, 1,2 sn |
| 16 | **kapsam %85** (sahne 114/134) | tam kapsam |
| 18 | **kapsam %45** (62/138) | tam kapsam |
| 24 | **kapsam %36** (54/150), 14 sn | tam kapsam, 1,9 sn |
| 30 | **kapsam %36** (59/162), 16 sn | tam kapsam, 2,2 sn, 189 MB |

- Genel sınır BFS'i baştaki sahnelerde boğuyor. Sahne başı sınır en kısa durumları tutuyor ve kapsamı koruyor. Rapor `exhaustive: false` ve `capped_scenes` ile "örneklemeli" olduğunu söylüyor.
- Gerçek görsel romanlarda bayraklar çoğunlukla birkaç sahne sonra okunur ve unutulur. Budama orada asıl kazancı verir.

## 3. Koşul değerlendiricisi ↔ Luau eşliği (K25 karar 2) — `results/parity.txt`

- 60 000 rastgele ifade (derinlik 4; sayı, metin, mantık, nil, liste, sözlük değişkenleri; `+ - * / % .. == ~= < >= and or not - # has`).
- **Fark 0.** 59 714 aynı sonuç; 286 "daha katı" (Rust hata verir, Luau verir):
  - tablo eşitliği (`inv == nil`) alt küme dışı sayıldı,
  - metinden sayıya otomatik çevirme (`-"5"`, `"5" * 2`) yasak.
  - İkisi de bilerek. Editör bunları yazara "betikli" diye gösterir.
- **Bulunan ve düzeltilen gerçek fark:** sayının metne çevrilmesi.
  - `-0` → `"-0"`, `nan`.
  - Üslü biçim: `1e-07`, `1e+21`; 1e-7 < |n| < 1e21 arası düz yazım.
  - Luau'nun kuralı 25 sabit örnekle sabitlendi (`FMT` satırları).
- Desteklenmeyen sözdizimi (çağrı, `string.*`, `^`, `//`, tablo kurucu, indeksleme) "alt küme dışı" olarak reddediliyor.

## 4. Altın kareler (belirlenimci kare) — `../embed-view/results/golden-k37/`

`rowl_view_snapshot` (ADR 0008) ile ortak test sahnesi (fotoğraf + hareketli sprite'lar + Türkçe metin), 1280×720, sabit zamanlar t = 0; 0,25; 1; 2,5; 7 sn.
Kare yalnız `t`'ye bağlı (duvar saati yok).

| Karşılaştırma | Aynı mı | En büyük kanal farkı | >2 farklı piksel | PSNR |
|---|---|---|---|---|
| NVIDIA ↔ NVIDIA (iki ayrı çalıştırma) | **bit bit aynı** | 0 | 0 | ∞ |
| Aynı çalıştırmada iki kez | **bit bit aynı** (5/5 kare, 4 cihaz) | 0 | 0 | ∞ |
| NVIDIA ↔ AMD RADV | hayır | 5 | %0,005 | 61 dB |
| NVIDIA ↔ AMD GL (radeonsi, K26 GLES yolu) | hayır | 5 | %0,005 | 61 dB |
| RADV ↔ GL (aynı GPU) | hayır | 1–2 | %0 | 71–112 dB |
| NVIDIA ↔ Honor Adreno 720 | hayır | 5–7 | %0,006 | 56,6 dB |
| RADV ↔ Honor | hayır | 2–3 | %0,0003 | 56,9 dB |
| **Duyarlılık:** aynı GPU, t=0 ↔ t=0,25 (sprite'lar kaydı) | — | — | **%7 piksel > 8** | — |

- Önerilen tolerans: kare başına **en büyük kanal farkı ≤ 8** ve **> 2 farklı piksel ≤ %0,1**. GPU farkı 5–7'de ve %0,006'da kalıyor; gerçek değişiklik %7. Arada üç kat büyüklük farkı var.
- Aynı cihazda kare bit bit tekrar ediyor. Aynı makinedeki regresyonda tam eşitlik de kullanılabilir.
- Kare yakalama süresi: PC 0,9–2,7 ms, Honor 3–4,5 ms.
- **GL notu:** NVIDIA'nın EGL'i pencere tutamağı olmadan aygıt açamadı (`Device(Lost)`). Mesa EGL (`__EGL_VENDOR_LIBRARY_FILENAMES=…/50_mesa.json`) ile radeonsi GL çalıştı. Başsız GL testi CI'da Mesa ile koşulur.

## Ölçülmeyenler
- Windows, macOS, iOS (Faz 4); Mali/PowerVR GPU; Honor'da GLES arka ucu.
- Gerçek çalışma zamanında yol oynatma (bot yolu → motor → kare); Faz 1 çekirdeği gerektiriyor.
- Editör tarafı başsız arayüz testleri (Avalonia.Headless); K41 denemesinde var, burada tekrar edilmedi.
