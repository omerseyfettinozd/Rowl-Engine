# Üç parça karşılaştırması — ses açma, resim açma, harf çizme (2026-12-23)

Cihazlar: PC (Linux) ve Honor DNY-NX9. Süreler tekrarların ortancasıdır; ham veri `results/`.
Ölçüt (Chaple): testte iyi çıkarsa güncel olanı kullan, ticari kullanımda lisans sorunu olmasın.

## Sonuç

| Parça | Seçim | Yedek |
|---|---|---|
| Opus | **libopus kalır** (opusic-sys 0.7.9, zaten güncel libopus 1.6.1'i derler) | `rusty-opus` / `opus1` (saf Rust) |
| Vorbis | **Symphonia 0.6.1** (lewton yerine) | lewton |
| Resim açma | **Resmî Basis Universal 2.5**, ince kendi C++ bağımız (`basis-universal` 0.3.1 paketi yerine) | `basisu` 0.1.1 (saf Rust) |
| Harf çizme | **glifo 0.6.0**, `vello_cpu` 0.5.0 üzerinden (swash yerine) | swash + kendi COLRv1 çizicimiz |

## Ses (gerçek zamanın katı; büyük iyi)

| Dosya | libopus PC / Honor | opus-rs | rusty-opus | opus1 | ruopus |
|---|---|---|---|---|---|
| Müzik 128k | 354 / 369 | 247 / 284 | 266 / 287 | **414 / 509** | 285 / 292 |
| Müzik 64k | 466 / 488 | 312 / 354 | 355 / 371 | **588 / 730** | 370 / 379 |
| Konuşma 16k (SILK) | 544 / 772 | 442 / 461 | 558 / 549 | **1022 / 1310** | 487 / 571 |

| Vorbis | lewton PC / Honor | Symphonia PC / Honor |
|---|---|---|
| Müzik | 389 / 324 | **831 / 590** |
| Konuşma | 753 / 623 | **1486 / 1014** |

- Çıktı libopus ile duyulmaz düzeyde aynı: SNR 137–162 dB (ruopus 107–140 dB). Symphonia ↔ lewton 131 dB. Uzunluklar aynı.
- Bozuk veri (PC): libopus, opus-rs, rusty-opus ve opus1'e 6 × 5000 bozuk paket, iki Vorbis çözücüye 2 × 60 bozuk dosya: panik 0,
  NaN/sonsuz 0. ruopus bozuk veride denenmedi: `spectrograms` kapalı derlemede 45 sn'de bitmedi, açık derlemede yinelenmedi.
- Neden libopus kalıyor: güncel, yirmi yıllık kullanımı var ve hızı fazlasıyla yeterli. `opus1` en hızlısı, ama ilk sürümü 2026-10-27,
  tek depo ve 654 satırda `unsafe` geçiyor. ADR 0005'in "saf Rust ≥ 100×" koşulu artık sağlanıyor: web ya da Apple'da C derlemesi sorun çıkarırsa saf Rust'a geçilir.

## Resim (UASTC+RDO ve ETC1S; ms)

| Dosya → hedef | Eski C++ (0.3.1) PC / Honor | Resmî 2.5 PC / Honor | basisu PC / Honor |
|---|---|---|---|
| Arka plan UASTC → ASTC | 15,0 / 18,7 | 15,1 / 19,2 | 23,2 / 20,2 |
| Karakter UASTC → ASTC | 17,0 / 21,3 | 17,1 / 21,5 | 25,9 / 22,0 |
| Arka plan UASTC → BC7 | 26,0 / 29,2 | 26,6 / 29,7 | 43,6 / 31,6 |
| Arka plan ETC1S → ASTC | 14,0 / 11,3 | 15,5 / 12,5 | 13,1 / 10,5 |

- PC'de basisu, resmî 2.5 ile 24 sonucun hepsinde bayt bayt aynı. Honor'da ASTC/ETC2/RGBA aynı; BC7'de fark var (telefonda BC7 kullanılmıyor).
- RGBA32 çıktısının PNG'ye PSNR'ı eski C++ ile basisu'da eşit (35–71 dB).
- Bozuk dosya: basisu 1320 denemede 1 panik (`dispatch.rs:320`; yakalanabilir). Eski ve resmî C++ açıcıya ASan+UBSan altında
  1000'er deneme: bellek taşması 0, ikisinde de 2'şer hizasız erişim uyarısı.
- Neden resmî 2.5: hız kaybı yok (ETC1S'te biraz yavaş), sahibi güncelliyor, KTX2 yazmak için kodlayıcısı zaten gerekiyor. Kodlayıcı burada ölçülmedi.

## Harf (glif başına ilk çizim, µs, 40 px; sonra önbellekten gelir)

| Yazı | swash PC / Honor | glifo PC / Honor |
|---|---|---|
| Latin + Türkçe | **7,1 / 6,4** | 9,5 / 10,2 |
| Arapça | **8,2 / 7,9** | 10,7 / 11,3 |
| Japonca | 21,5 / **13,7** | 22,0 / 16,7 |
| Emoji (CBDT) | 555 / 470 | **85 / 75** |
| Emoji (COLRv1, Honor'un kendi yazı tipi) | **çizemedi (12/12 boş)** | **78 / 69, 12/12 doğru** |

- Harflerin görüntüsü aynı; ortalama kenar yumuşatma farkı 255'te 2–6. Resimlere gözle bakıldı: `pc-emoji-colrv1.png` (üst satır swash, alt satır glifo).
- glifo kendini deneysel sayıyor ve sık API kırıyor: sürüm `=` ile sabitlenir, `rowl-text` içinde saklanır.

## Lisans

Ölçülen bütün bağımlılık ağacı MIT, Apache-2.0, BSD-3, Zlib, Unicode-3.0, 0BSD, Unlicense (OR MIT) ya da MPL-2.0; GPL/LGPL/AGPL yok. Kapalı kaynak ve ücretli
oyunda kullanılabilir. Yükümlülükler: lisans metinleri ve telif satırları oyunla birlikte verilir; Symphonia'nın (MPL-2.0)
kendi dosyalarını değiştirirsek yalnız o dosyaların kaynağını açarız; Apache-2.0 kodunu yamalarsak değiştirdiğimizi belirtiriz.

## Ölçülmedi

Gerçek müzik kaydı (sesler sentez + espeak-ng), alt uç telefon, iOS/Windows/macOS/web'de çalıştırma, glifo'nun wgpu atlası.
`cargo check`: basisu, vello_cpu, opus-rs, rusty-opus, opus1 ve Symphonia kurulu 12 hedefin hepsinde geçti (wasm, iOS, macOS, Windows dahil).

## Yeniden koşma

`scripts/ses-uret.sh gen/ses` · `scripts/basis25.sh` · `cargo build --release` · `scripts/android.sh` · `scripts/tablo.py results/<dosya>.json`.
`gen/resim`: `spikes/assets` `assets-prep` çıktısı. `gen/yazi`: Liberation Sans, Noto Sans Arabic/CJK, Noto Color Emoji ve telefonun
`/system/fonts/NotoColorEmoji.ttf` dosyası (`HonorEmoji.ttf`; depoya konmaz). Bozuk C++ denemesi: `scripts/bozuk-basis.cpp` (clang++, ASan+UBSan).
