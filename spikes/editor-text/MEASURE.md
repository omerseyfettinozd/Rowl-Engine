# K41 ek denemesi: uzun metinde tuş → harf (Avalonia 12)

## Nereden devam
2026-11-30'da çalışma Chaple isteğiyle durduruldu. **Karar verilmedi; Honor ölçümü yarım.**

**Yapıldı**
- Üç kipli deneme uygulaması: `textbox` (kontrol), `edit` (AvaloniaEdit 12.0.0), `lines` (satır başına `TextBox`).
- Linux: kip × 500/5400/20000 × 3 koşu (`results/linux/summary.md`, aşağıda).
- Linux: Türkçe/emoji/Arapça görüntüsü (`screenshots/linux-*.jpg`; textbox görüntüsü de var), seç/kopyala/yapıştır/geri al
  (`results/linux/ops-*.txt`, ayrı `Xwayland :9` üzerinde).
- Honor: yalnız **5400 karakter, 1 koşu** (aşağıda).

**Kaldı**
1. Honor tam seri (ön koşul: kilitsiz; telefon kullanımda olabilir):
   `scripts/android-build.sh && scripts/android-measure.sh AU3NVB5827001753 && scripts/summary.py results/android-honor`
2. `lines` kipinde Honor "ortada yazma" hatası: 100 harften yalnız 25'i ulaştı (aşağıda).
3. Eski PR #25 APK'sı ile aynı gün kalibrasyon (yarıda kesildi, sonuç yok):
   `…/worktrees/k41-editor-ui-3abd14/spikes/editor-ui/target/android/k41-avalonia12.apk`, paket `com.rowl.k41avalonia`,
   `setprop debug.k41.chars 500|5400`, `debug.k41.bench 1`.
4. Honor: ekran görüntüsü (TR/emoji/Arapça), gerçek klavye (IME) ile yazma, dokunarak seçme,
   `uiautomator dump` (ekran okuyucu ağacı; AvaloniaEdit'te var mı bilinmiyor), `K41_SHOW=ops` (`debug.k41.show ops`).
5. `scripts/licenses.py > results/licenses.txt` (koşulmadı).
6. ADR 0006 "Ek: metin denetimi" taslağı ve `butceler.md` §3 karşılaştırması.
7. Redmi: **ölçülmedi**.

Telefon: iki test uygulaması kaldırıldı, `debug.k41.*` boşaltıldı.

## Honor DNY-NX9, 5400 karakter (tek koşu, ön sonuç; ms)
| ölçü | TextBox | AvaloniaEdit | satır satır |
|---|---|---|---|
| tuş → harf, başta (ortanca / p99) | 87,9 / 165,5 | 16,8 / 34,0 | 16,6 / 33,6 |
| tuş → harf, ortada (ortanca / p99) | 102,1 / 121,2 | 16,8 / 26,6 | geçersiz (25/100 harf) |
| kaydırma karesi (ortanca / p99) | 8,2 / 10,3 | 8,2 / 11,3 | 7,8 / 20,2 |
| bellek PSS (MB) | 229 | 257 | 271 |

Bütçe (orta Android ≤ 33 ms, ortanca): AvaloniaEdit ve satır satır tutuyor görünüyor, TextBox tutmuyor; 3 koşu ve
500/20000 olmadan kesin değil. TextBox burada 88 ms, PR #25'te 176 ms: sayılar doğrudan karşılaştırılamayabilir
(yalnız metin paneli var; kaydırma karesi o gün 16,6 ms iken bugün 8,2 ms). Madde 3 bunun için.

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
