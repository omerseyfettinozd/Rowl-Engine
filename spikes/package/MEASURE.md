# K34 + K46 deneme ölçümleri (2026-12-06)

Ham çıktılar `results/` klasöründe. PC: Ryzen 9 8940HX, işlemci 1,7 GHz'e sınırlı (K11/K19 ölçümündeki gibi). Honor: aarch64, `adb shell` ile, telefon boştayken.

```
cargo build --release
./target/release/pkg tamper | fuzz [N] | bench
./target/release/modiso
```

## Paket biçimi (`src/lib.rs`)
- `.rowlpkg` v2:
  - başlık,
  - kayıt verisi (zstd ya da ham; isteğe bağlı karıştırma),
  - JSON dizin,
  - imza sonu (anahtar kimliği + ed25519 açık anahtar + imza).
- İmza başlığı ve `blake3(dizin)` değerini kapsar. Dizinde her kaydın saklanan baytlarının blake3 özeti var. Böylece tek imza bütün dosyayı korur.
- Açılışta yalnız imza ve dizin denetlenir. Her kaydın özeti okunurken denetlenir. Sahne açılırken yalnız gereken dosyalar özetlenir.
- **Okuyucu sınırları:** yol kuralları, yinelenen ad (büyük/küçük harf duyarsız), üst üste binen ya da taşan kayıt, sıkıştırma oranı ≤ 200, kayıt ≤ 4 GiB, dizin ≤ 64 MiB.

## Saldırı denemeleri: 28/28 geçti
| Saldırı | Sonuç |
|---|---|
| Veri baytı değişti | Okurken özet hatası |
| Dizin baytı değişti / başlık bayrağı değişti | İmza geçersiz |
| Veri + özeti yeniden yazıldı, eski imza bırakıldı | İmza geçersiz |
| Saldırganın kendi anahtarıyla imzalandı | Güvenilmeyen anahtar |
| Yazarın açık anahtarı bırakıldı, saldırgan imzaladı | İmza geçersiz |
| Aynı yazarın başka paketinin imzası yapıştırıldı | İmza geçersiz |
| İmza söküldü / imzasız paket (imza zorunluyken) | İmzasız |
| Kesik / boş dosya | Biçim hatası |
| Yollar: `../`, `a/../../`, `/etc/passwd`, `\`, `C:`, `//`, `./`, NUL | Yol reddi (8/8) |
| `A.png` + `a.png` | Yinelenen ad |
| Üst üste binen, dizine taşan kayıt, tamsayı taşması | Biçim hatası |
| Sıkıştırma bombası (1,6 KB → 50 MiB, oran 32 403) doğru ya da yalan beyanla; 1 TiB ham boyut | Bomba reddi |
| Bilinmeyen sıkıştırma, dev dizin uzunluğu | Biçim hatası |

## Rastgele bozma (50 000 durum)
| Kip | Reddedildi | Kabul, içerik aynı | Kabul, içerik **farklı** | Çökme |
|---|---|---|---|---|
| İmzalı | 50 000 | 0 | **0** | **0** |
| İmzasız (geliştirme) | 49 983 | 0 | 17 | 0 |

- Bozma türleri: bit çevirme, kesme, araya bayt ekleme.
- İmzasız pakette dizindeki bir adın değişmesi fark edilmez. Bu beklenen bir durum: imza yoksa koruma yalnız kazara bozulmaya karşıdır.

## Hız (PC)
| Ölçü | Değer |
|---|---|
| blake3 / SHA-256 | 2489 / 751 MB/sn |
| ed25519 imzalama / doğrulama | 42 / 88 µs |
| chacha20 / AES-256-GCM | 969 / 606 MB/sn |
| zstd açma | 5781 MB/sn |
| 130 MB paket: açma (imza + dizin) | 0,6–0,7 ms |
| 130 MB paket: tamamını doğrulama | 55 ms |
| Bir sahne (2 görsel + 1 ses + sahne dosyası, ~4 MB), karıştırmasız | 1,75 ms (salt kopya 0,2 ms) |
| Aynı sahne, karıştırmalı (K46) | 5,96 ms |
| Paketin tamamını okuma: karıştırmasız / karıştırmalı | 67 / 202 ms |

## Mod yalıtımı (Luau, `modiso`): 18/18
- **Ortak VM, mod başına ortam:**
  - genel ad başka moda sızmıyor,
  - kütüphaneler, metin metatablosu ve `rowl` salt okunur,
  - izinsiz mod `rowl.files`'ı hiç görmüyor,
  - dosya API'si `../`, mutlak, `C:`, `\` yollarını reddediyor,
  - mod kendi klasörüne yazıp okuyabiliyor.
- **Ortak VM'de görülen riskler:**
  1. Motor iki moda aynı tabloyu verirse biri değiştirir, öbürü görür. Önlem: dondurulmuş tablo (denendi, yazma hata verdi).
  2. B modunun işlevi A'ya ulaşırsa B'nin ortamında çalışır. Önlem: motor modlar arasında işlev taşımaz.
  3. **Bellek kotası ortaktır:** A kotayı doldurunca B bellek alamadı.
- **Ayrı VM:**
  - A kotayı doldurunca B etkilenmedi.
  - A sonsuz döngüye girince B çalışmaya devam etti.

| Maliyet (PC) | Değer |
|---|---|
| VM kurma (korumalı alan dahil) | 270–310 µs |
| VM başına Luau belleği | 426 KB (küçük modla 458 KB) |
| Mod başına ortam (ortak VM) | 8–10 µs, 2,5 KB |
| Küçük modu yükleme | 39 µs |
| Olay işleyicisi çağrısı (aynı VM / 20 VM'ye sırayla) | 673 / 787 ns |

## Honor (2026-12-06, telefon boştayken)
Ham çıktılar `results/honor-*.txt`. `modiso` için `libc++_shared.so` ikiliyle aynı klasöre kondu (`LD_LIBRARY_PATH=.`).

- **Saldırılar:** 28/28 reddedildi (PC ile aynı).
- **Bozma:** imzalı 50 000'de 0 kabul / 0 çökme (1,6 sn); imzasız geliştirme kipi PC ile aynı (17 farklı kabul).
- **Mod yalıtımı:** 18/18 geçti.

| Ölçü | PC | Honor |
|---|---|---|
| blake3 / SHA-256 | 2489 / 751 MB/sn | 1143 / 303 MB/sn |
| ed25519 imzalama / doğrulama | 42 / 88 µs | 21 / 60 µs |
| chacha20 / AES-256-GCM | 969 / 606 MB/sn | 490 / 99 MB/sn |
| zstd açma | 5781 MB/sn | 3661 MB/sn |
| 130 MB paket açma (imza + dizin) | 0,6–0,7 ms | 0,4 ms |
| 130 MB paket tamamını doğrulama | 55 ms | 114 ms |
| ~4 MB sahne, karıştırmasız / karıştırmalı | 1,75 / 5,96 ms | 5,55 / 13,29 ms |
| Paketin tamamını okuma, karıştırmasız / karıştırmalı | 67 / 202 ms | 168 / 433 ms |
| VM kurma | 270–310 µs | 281 µs |
| VM başına Luau belleği | 426 KB | 426 KB |
| Olay çağrısı (aynı VM / 20 VM) | 673 / 787 ns | 425 / 514 ns |

Sonuç:
- Güvenlik sonuçları telefonda da aynı.
- Karıştırma (K46) telefonda sahne yüklemeyi 5,5 → 13,3 ms yapıyor (~2,4 kat). Varsayılan kapalı kalmalı; açan yazara dışa aktarmada bu maliyet gösterilmeli.
- AES-256-GCM telefonda 99 MB/sn (chacha20'nin 1/5'i): chacha20 seçimi doğru.
