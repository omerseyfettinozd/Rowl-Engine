# Metin kütüphanesi: cosmic-text 0.19.0 ↔ parley 0.14.0 (2026-12-23)

Karar belgesi: `docs/adr/0004-cizim-metin.md` (K5). Cihazlar: PC (Ryzen 9 8940HX, tek çekirdeğe sabit) ve Honor DNY-NX9 (Android 16).

## Yöntem
- Aynı 13 metin, 40 px, aynı genişlik, aynı glif çizici (swash). İki ayrı ikili, sırayla 5 koşu; tablo koşuların ortancası.
- **Paket kipi:** yazı tipleri motorla gelir (Liberation Sans, Noto Arabic/Hebrew/Devanagari/CJK, renkli emoji).
- **Sistem kipi:** cihazın kendi yazı tipleri. "Ayarlı" sistem kipinde varsayılan aile ve eksik yedekler elle verildi.
- parley'e paket kipinde her yazının yedek tipi elle bildirildi; cosmic-text yedeği kendisi arar.
- Yeniden üretme: `scripts/pc.sh`, `scripts/android.sh`, `scripts/tablo.py`. Ham veri ve resimler `results/`.

## Hız (µs, ortanca; küçük iyi)
| Metin | PC paket cosmic / parley | Honor paket cosmic / parley | Honor sistem, ayarlı cosmic / parley |
|---|---|---|---|
| Türkçe satır | 14,1 / 9,7 | 14,7 / 9,4 | 17,0 / 12,3 |
| Arapça satır | 44,8 / 32,9 | 65,6 / 34,4 | 583 / 37,8 |
| Japonca satır | 46,0 / 23,6 | 402 / 25,5 | 1010 / 35,0 |
| Emoji | 27,7 / 16,6 | 27,7 / 16,1 | 37,5 / 22,7 |
| Karışık paragraf (3 satır) | 104,5 / 64,2 | 152,4 / 65,7 | 528 / 79,3 |
| Kalın parçalı paragraf | 96,0 / 54,0 | 96,9 / 51,8 | 124 / 66,7 |
| Konuşma geçmişi (40 paragraf) | 3575 / 2293 | 4149 / 2107 | 8100 / 2502 |
| Geçmişi yeni genişliğe kaydırma | 215 / 150 | 253 / 119 | 244 / 119 |

parley ölçülen her paket metninde daha hızlı. Günlük kullanımda ikisi de bütçeye sığar (kare 16,6 ms); fark geçmiş
ekranında ve Android'in kendi yazı tiplerinde önemli.
Tersi: Hintçe'nin ilk dizgisi parley'de daha yavaş (Honor paket 1,3 ms / cosmic 0,34 ms); masaüstünde 1204 yüzlü sistem
kipinde ilk paragraf parley'de 237 ms, cosmic'te 17 ms. Sistem yazı tipleri açılışta kullanılacaksa ısıtılmalı.

## Doğruluk (resimlere gözle bakıldı)
| Durum | cosmic-text | parley |
|---|---|---|
| Paket kipi, PC ve Honor: Türkçe, ayrık aksan, Arapça (harekeli), İbranice, Hintçe, Japonca, emoji, kalın, uzun kelime bölme | Doğru, eksik glif 0 | Doğru, eksik glif 0; görüntü pratikte aynı |
| Honor sistem kipi, ayarsız | **Bozuk:** varsayılan aile bulunamıyor, Latin harflerin çoğu "Emoji icon" tipinden boş geliyor | Latin, Arapça, İbranice, Hintçe doğru; **Japonca kutu kutu**, 🇹🇷 kutu |
| Honor sistem kipi, ayarlı | Düzeldi | Düzeldi (Japonca için `Noto Sans CJK JP`, bayrak için `Noto Color Emoji Flags`) |

- Sistem emojisi (bayrak dışında) iki tarafta da çizilmiyor: Honor'un tipi COLRv1, swash çizemiyor. Bilinen konu, çizici işi (K35 skrifa).
- "Honor sistem ayarlı" resminde cosmic satırının kalın görünmemesi deneme çizicisinden (değişken yazı tipi ekseni cosmic için aktarılmadı); kütüphane hatası sayılmaz.
- parley `.ttc` dosyasındaki aileleri her koşuda farklı sırayla döndürdü (HashMap). Yedek **aile adıyla** seçilmeli; ilk denemede bu yüzden iki koşuda farklı Çince/Japonca tip geldi. Düzeltilince 5/5 koşu aynı.

## Boyut, bellek, bağımlılık
| | cosmic-text | parley |
|---|---|---|
| Honor en yüksek bellek, paket (31 MB yazı tipi dahil) | 39,0 MB | 36,0 MB |
| Honor en yüksek bellek, sistem ayarlı | 11,7 MB | 8,0 MB |
| Android ikilisi (deneme) | 2,42 MB | 2,97 MB |
| Temiz derleme (32 iş parçacığı) | 25 sn | 23 sn |
| Bağımlılık sayısı (Android, yaklaşık) | 57 | 78 |
| Bakımsız `ttf-parser` (RUSTSEC-2026-0192) | **Var** (yayımlanan sürüm) | Yok |
| wasm, iOS, macOS, Windows `cargo check` | Geçti | Geçti |

## Sonuç
**Karar: parley (Chaple, 2026-12-23).** Paket kipinde görüntü aynı, hız 1,1–17 kat iyi, bakımsız bağımlılık yok. Bedeli: +0,55 MB ikili, daha
çok bağımlılık, yedek yazı tipi listesini bizim yönetmemiz. Zaten paketle yazı tipi dağıttığımız için bu liste bizde olmalı.

Koşullar: yedekler aile adıyla verilir; Android'de sistem yazı tipine sessizce güvenilmez, eksik glif sayısı testte 0 olmalı.

## Ölçülmeyenler
Daktilo efekti (küme konumu), ruby, imleç/seçim, wgpu atlasına bağlama, alt uç telefon, iOS/Windows/macOS/web'de çalıştırma.
