# K41 ek denemesi: uzun metinde tuş → harf (Avalonia 12)

## Nereden devam
2026-12-05 itibarıyla Honor tam serisi tamamlandı. **Karar henüz verilmedi** (öneri ADR 0006 ekinde; kalibrasyon ve Redmi eksik).

**Yapıldı**
- Üç kipli deneme uygulaması: `textbox` (kontrol), `edit` (AvaloniaEdit 12.0.0), `lines` (satır başına `TextBox`).
- Linux: kip × 500/5400/20000 × 3 koşu (`results/linux/summary.md`, aşağıda).
- Linux: Türkçe/emoji/Arapça görüntüsü (`screenshots/linux-*.jpg`; textbox görüntüsü de var), seç/kopyala/yapıştır/geri al
  (`results/linux/ops-*.txt`, ayrı `Xwayland :9` üzerinde).
- Honor: kip × 500/5400/20000 × 3 koşu (`results/android-honor`, aşağıda); odak kaybı yaşanan 2 koşu (`edit-5400-1`, `lines-500-1`) yeniden ölçüldü, geçersiz koşu kalmadı.

**Kaldı**
1. `lines` kipinde Honor "ortada yazma" hatası: 5400'de 100 harften 25'i, 20000'de 27'si ulaştı (aşağıda).
2. Eski PR #25 APK'sı ile aynı gün kalibrasyon (henüz yapılmadı):
   `…/worktrees/k41-editor-ui-3abd14/spikes/editor-ui/target/android/k41-avalonia12.apk`, paket `com.rowl.k41avalonia`,
   `setprop debug.k41.chars 500|5400`, `debug.k41.bench 1`.
3. Honor: ekran görüntüsü (TR/emoji/Arapça), gerçek klavye (IME) ile yazma, dokunarak seçme,
   `uiautomator dump` (ekran okuyucu ağacı; AvaloniaEdit'te var mı bilinmiyor), `K41_SHOW=ops` (`debug.k41.show ops`).
4. `scripts/licenses.py > results/licenses.txt` (koşulmadı).
5. Redmi: **ölçülmedi**.

## Honor DNY-NX9 (3 koşu, ms)

**500 karakter**
| ölçü | TextBox | AvaloniaEdit | satır satır |
|---|---|---|---|
| tuş → harf, başta (ortanca / p99) | 24,9 / 34,2 | 16,5 / 29,7 | 16,6 / 33,0 |
| tuş → harf, ortada (ortanca / p99) | 25,0 / 34,0 | 16,6 / 25,9 | 16,6 / 33,0 |
| kaydırma karesi (ortanca / p99) | 0,0 / 0,0 | 0,0 / 9,0 | 0,0 / 0,0 |
| ilk kare (ms) | 1481,7 | 1551,0 | 1513,4 |
| bellek PSS, senaryo sonu (MB) | 229 | 235 | 230 |

**5400 karakter**
| ölçü | TextBox | AvaloniaEdit | satır satır |
|---|---|---|---|
| tuş → harf, başta (ortanca / p99) | 82,9 / 100,5 | 16,7 / 33,4 | 16,6 / 33,3 |
| tuş → harf, ortada (ortanca / p99) | 83,4 / 102,8 | 16,7 / 26,3 | geçersiz (25/100 harf) |
| kaydırma karesi (ortanca / p99) | 8,2 / 10,5 | 8,2 / 10,6 | 7,8 / 21,4 |
| ilk kare (ms) | 1577,5 | 1560,3 | 1570,7 |
| bellek PSS, senaryo sonu (MB) | 252 | 246 | 269 |

**20000 karakter**
| ölçü | TextBox | AvaloniaEdit | satır satır |
|---|---|---|---|
| tuş → harf, başta (ortanca / p99) | 253,9 / 285,9 | 16,7 / 33,8 | 16,6 / 33,1 |
| tuş → harf, ortada (ortanca / p99) | 253,0 / 279,6 | 16,8 / 34,3 | geçersiz (27/100 harf) |
| kaydırma karesi (ortanca / p99) | 8,3 / 12,2 | 8,3 / 12,4 | 12,0 / 35,5 |
| ilk kare (ms) | 1780,1 | 1559,3 | 1602,8 |
| bellek PSS, senaryo sonu (MB) | 260 | 264 | 267 |

- **Bütçe (orta Android ≤ 33 ms, ortanca):** `AvaloniaEdit` üç uzunlukta da bütçeyi tutuyor (16,5–16,8 ms; 100/100 harf). `TextBox` yalnız 500 karakterde bütçe içinde (24,9 / 25,0 ms), 5400 ve 20000'de bütçeyi aşıyor. `satır satır` başta yazmada 16,6 ms ile bütçede, ancak 5400 ve 20000'de ortada yazma geçersiz.
- **`TextBox` uzunlukla büyüyor:** Tuş → harf ortancası 500'de 24,9 ms iken 5400'de 82,9 ms'ye, 20000'de 253,9 ms'ye çıkıyor; ilk kare süresi de 1481,7 ms'den 1780,1 ms'ye yükseliyor. `AvaloniaEdit`'te yazma süresi (16,5–16,8 ms) ve ilk kare (1551,0–1560,3 ms) uzunlukla neredeyse değişmiyor.
- **`lines` (`satır satır`) hatası ve kaydırma p99'u:** 5400 ve 20000'de ortada yazmada 100 harften yalnız 25 ve 27'si işlendiği için ortada yazma sayıları geçersiz. Ayrıca kaydırma karesi p99'u uzunlukla bozuluyor (5400'de 21,4 ms, 20000'de 35,5 ms; diğer iki kipte 10,5–12,4 ms) ve 5400'de PSS belleği en yüksek (269 MB).
- **60 Hz kare adımı uyarısı:** Honor DNY-NX9 üst-orta sınıf bir cihaz ve ekranı 60 Hz olduğundan ölçümler ~16,6 ms kare adımlarına (1 kare ≈ 16,6 ms, 2 kare ≈ 33 ms) oturuyor (`baseline_ms.median` 16,4–16,6 ms). Daha zayıf orta sınıf cihazlar (Redmi ölçülmedi) ve PR #25 APK kalibrasyonu olmadan gerçek güvenlik payı kesin değil.

## Linux gözlemleri
- Bütçe (masaüstü ≤ 16 ms, ortanca): AvaloniaEdit 6,7, satır satır 6,0 (her uzunlukta); TextBox 5400'de 16,7,
  20000'de 45. Referans masaüstü değil.
- AvaloniaEdit: pano yavaşken yapıştırma bitmeden gelen geri al uygulamayı **çökertti**
  (`There are no open undo groups`, `EditingCommandHandler.OnPaste`); odaksız XWayland panosunda görüldü.
- Aile emojisi (👨‍👩‍👧) tek geri silmede parçalanıyor (-2 birim, üç kipte de).
- Satır satır: satırlar arası seçim ve ortak geri al yok.
- Satır satır, 20000'de kaydırma p99 41,6 ms.
- 500 karakterde kaydırılacak içerik olmadığı için kaydırma karesi 0 çıkıyor (anlamsız).

## Linux tablosu

**500 karakter** (3/3/3 koşu)

| ölçü | TextBox | AvaloniaEdit | satır satır |
|---|---|---|---|
| key_ms.median | 6.3 | 6.7 | 6.3 |
| key_ms.p99 | 6.9 | 8.3 | 6.4 |
| key_draw_ms.median | 3.2 | 2.2 | 3.2 |
| key_ui_ms.median | 1.5 | 0.5 | 0.7 |
| key_mid_ms.median | 6.3 | 6.7 | 6.2 |
| key_mid_ms.p99 | 7.7 | 9.4 | 6.5 |
| scroll_frame_ms.median | 0.0 | 0.0 | 0.0 |
| scroll_frame_ms.p99 | 0.0 | 0.0 | 0.0 |
| baseline_ms.median | 6.1 | 6.1 | 6.1 |
| first_frame_in_process_ms | 348.0 | 363.4 | 358.1 |
| key_typed | 100.0 | 100.0 | 100.0 |
| key_mid_typed | 100.0 | 100.0 | 100.0 |
| rss_peak_kb | 182592.0 | 181168.0 | 180900.0 |

**5400 karakter** (3/3/3 koşu)

| ölçü | TextBox | AvaloniaEdit | satır satır |
|---|---|---|---|
| key_ms.median | 16.7 | 6.7 | 6.0 |
| key_ms.p99 | 26.0 | 9.7 | 7.8 |
| key_draw_ms.median | 12.6 | 1.2 | 3.2 |
| key_ui_ms.median | 10.6 | 0.6 | 0.7 |
| key_mid_ms.median | 16.7 | 6.7 | 6.2 |
| key_mid_ms.p99 | 21.1 | 9.4 | 8.5 |
| scroll_frame_ms.median | 0.0 | 3.3 | 0.0 |
| scroll_frame_ms.p99 | 2.9 | 4.5 | 4.2 |
| baseline_ms.median | 6.1 | 6.1 | 6.1 |
| first_frame_in_process_ms | 366.4 | 369.7 | 375.3 |
| key_typed | 100.0 | 100.0 | 100.0 |
| key_mid_typed | 100.0 | 100.0 | 100.0 |
| rss_peak_kb | 191428.0 | 196576.0 | 200936.0 |

**20000 karakter** (3/3/3 koşu)

| ölçü | TextBox | AvaloniaEdit | satır satır |
|---|---|---|---|
| key_ms.median | 45.3 | 6.7 | 6.0 |
| key_ms.p99 | 59.5 | 10.3 | 8.6 |
| key_draw_ms.median | 39.9 | 1.2 | 3.2 |
| key_ui_ms.median | 39.0 | 0.6 | 0.7 |
| key_mid_ms.median | 45.5 | 6.7 | 6.3 |
| key_mid_ms.p99 | 54.0 | 10.1 | 8.2 |
| scroll_frame_ms.median | 3.3 | 3.3 | 3.3 |
| scroll_frame_ms.p99 | 4.7 | 6.3 | 41.6 |
| baseline_ms.median | 6.1 | 6.1 | 6.1 |
| first_frame_in_process_ms | 370.0 | 367.8 | 394.1 |
| key_typed | 100.0 | 100.0 | 100.0 |
| key_mid_typed | 100.0 | 100.0 | 100.0 |
| rss_peak_kb | 199492.0 | 196208.0 | 227000.0 |
