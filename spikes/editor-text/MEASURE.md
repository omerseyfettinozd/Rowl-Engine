# K41 ek denemesi: uzun metinde tuş → harf (Avalonia 12)

## Nereden devam
2026-12-05 itibarıyla Honor tam serisi ve ek ölçümler tamamlandı. **Karar henüz verilmedi** (öneri ADR 0006 ekinde; Redmi ve gerçek klavye eksik).

**Yapıldı**
- Üç kipli deneme uygulaması: `textbox` (kontrol), `edit` (AvaloniaEdit 12.0.0), `lines` (satır başına `TextBox`).
- Linux: kip × 500/5400/20000 × 3 koşu (`results/linux/summary.md`, aşağıda).
- Linux: Türkçe/emoji/Arapça görüntüsü (`screenshots/linux-*.jpg`; textbox görüntüsü de var), seç/kopyala/yapıştır/geri al
  (`results/linux/ops-*.txt`, ayrı `Xwayland :9` üzerinde).
- Honor: kip × 500/5400/20000 × 3 koşu (`results/android-honor`, aşağıda); odak kaybı yaşanan 2 koşu (`edit-5400-1`, `lines-500-1`) yeniden ölçüldü, geçersiz koşu kalmadı.

**Kaldı**
1. `lines` kipinde Honor "ortada yazma" hatası: 5400'de 100 harften 25'i, 20000'de 27'si ulaştı (aşağıda).
2. Redmi: **ölçülmedi** (bağlı değildi).

## Ek ölçümler (2026-12-05, Honor)

**Ekran yenileme.** Honor bugün 120 Hz'de (`peak/min/user_refresh_rate=120`; kaydırma karesi 8,3 ms). Tuş → harf
16,6 ms ≈ 2 kare (120 Hz). 30 Kasım ölçümü 60 Hz'deydi (kaydırma karesi 16,6 ms).

**PR #25 APK kalibrasyonu** (`k41-avalonia12.apk`, aynı senaryo, 3 koşu; `results/android-honor-calib/`):

| uzunluk | 30 Kasım (60 Hz) | bugün (120 Hz) |
|---|---|---|
| 5400 | 174–177 ms | 91,6 / 95,4 / 93,6 ms |
| 500 | 66 ms | 33,2–33,3 ms |

Aynı APK bugün ~2 kat hızlı: fark ekran yenilemesinden. Bu deneme ile PR #25 sayıları ancak aynı Hz'de karşılaştırılır.
60 Hz'de ölçüldü (aşağıda): AvaloniaEdit ~33 ms, TextBox 5400'de 130 ms.

**60 Hz serisi** (Honor ayarından Standart 60 Hz; 3 kip × 3 uzunluk × 3 koşu, geçersiz koşu yok;
`results/android-honor-60hz/summary.md`). Tuş → harf, ortanca / p99 (ms):

| uzunluk | TextBox | AvaloniaEdit | satır satır |
|---|---|---|---|
| 500 | 49,4 / 66,0 | 33,3 / 49,3 | 33,2 / 49,9 |
| 5400 | 130,4 / 177,5 | 33,2 / 56,6 | 33,2 / 55,1 (ortada yazma 25/100) |
| 20000 | 310,2 / 358,1 | 33,1 / 57,5 | 33,2 / 48,6 (ortada yazma 27/100) |

60 Hz'de AvaloniaEdit ortancası tam 2 kare (~33 ms): bütçe sınırında; p99 49–58 ms (3–4 kare). TextBox 5400'de 130,
20000'de 310 ms. 120 Hz tahmini (~2×) doğrulandı.

**Ekran görüntüleri** (`screenshots/honor-*.jpg`, 500 karakter): Türkçe, emoji, Arapça üç kipte de doğru çiziliyor.

**Ekran okuyucu ağacı** (`uiautomator dump`, `results/android-honor-extra/a11y-*.xml`):
- TextBox: `EditText`, metnin tamamı görünüyor.
- satır satır: her satır ayrı `EditText`, metin görünüyor.
- **AvaloniaEdit: metin YOK.** `TextEditor` düğümü yalnız ad ("Diyalog metni") veriyor; odaklanamaz, düzenlenebilir
  rolü yok. TalkBack kullanıcısı metni okuyamaz → ek iş (erişilebilirlik eşlemesi) gerekir.

**Seç / kopyala / yapıştır / geri al** (`debug.k41.show ops`, `results/android-honor-extra/ops-*.txt`): üç kipte de
TAMAM; çökme yok. Aile emojisi tek geri silmede -2 birim (Linux'taki gibi). İki satır aşağı seçim: AvaloniaEdit 128
karakter + satır sonu; TextBox ve satır satır 51 karakter, satır sonu yok.

**Gerçek klavye (SwiftKey, Türkçe Q) ile yazma** (`debug.k41.show focus`, imleç metin başında, tuşlara dokunarak
"ışık " yazıldı; `screenshots/honor-ime-*.jpg`, iki kez tekrarlandı):
- TextBox ve satır satır: doğru → `ışık [1] Işığı…`.
- **AvaloniaEdit: BOZUK** → `ıışış1ık ] Işığı…` (harfler çoğalıyor, `[` siliniyor, `1` kelimenin içine giriyor).
  Her seferinde aynı. IME birleştirme (composition) AvaloniaEdit'in Android yolunda doğru işlenmiyor.

**Dokunarak seçme** (`screenshots/honor-select-*.jpg`):
- TextBox: uzun basınca kelime seçiliyor, tutamaçlar ve Kes / Kopyala / Yapıştır menüsü çıkıyor.
- **AvaloniaEdit: seçim YOK** (uzun basma da sürükleme de bir şey seçmiyor).

**Lisanslar** (`results/licenses.txt`): masaüstü 30 paket (29 MIT, ANGLE BSD-3-Clause), Android 79 paket (MIT /
MIT + Apache-2.0). Hepsi izinli.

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
- **Kare adımı:** Honor 120 Hz'de ölçüldü (yukarıda "Ek ölçümler"); 16,6 ms ≈ 2 kare. 60 Hz serisi ayrıca ölçüldü (yukarıda).

## 4. kip: Android'in kendi metin kutusu (`native`, 2026-12-05)

Avalonia içine `NativeControlHost` ile gömülü Android `EditText` (`Android/NativeEdit.cs`, `Editor/Native.cs`).
Masaüstünde yok; yalnız Android.

**Honor 120 Hz, 3 koşu, tuş → harf ortanca / p99 (ms)** (`results/android-honor/native-*.json`):

| uzunluk | TextBox | AvaloniaEdit | satır satır | **Android EditText** |
|---|---|---|---|---|
| 500 | 24,9 / 34,2 | 16,5 / 29,7 | 16,6 / 33,0 | **6,4 / 10,2** |
| 5400 | 82,9 / 100,5 | 16,7 / 33,4 | 16,6 / 33,3 | **6,7 / 9,8** |
| 20000 | 253,9 / 285,9 | 16,7 / 33,8 | 16,6 / 33,1 | **7,5 / 12,6** |

Bellek (PSS, 5400): EditText 196 MB, AvaloniaEdit 252 MB. İlk kare ~1,1 sn (diğerleri ~1,55 sn).
Ölçüm yolu farklı: Avalonia kiplerinde "birleştirici kareyi çizdi" anına kadar, EditText'te `OnDraw` sonrası ilk
Choreographer karesine kadar. Kabaca: EditText 1 kare, Avalonia kipleri 2 kare. 60 Hz'de ölçülmedi.

**Telefonda kullanım:**
- Gerçek klavye (SwiftKey): **doğru** → `ışık [1] Işığı…` (`screenshots/honor-ime-native.jpg`).
- Dokunarak seçme: **var**; kelime seçimi, tutamaçlar, telefonun kendi menüsü (Çevir, Tümünü seç…)
  (`screenshots/honor-select-native.jpg`).
- Arapça satırlar sağa yaslı (Avalonia kiplerinde sola yaslıydı).
- **Düzeltme gerekti:** Avalonia 12.2 `AvaloniaView.DispatchTouchEvent` dokunuşu EditText'e iletip sonra
  `RequestFocus()` ile odağı geri alıyor → klavye açılmıyordu. Çözüm: tünel `PointerPressed` ile dokunuş
  EditText'e geldiyse `DescendantFocusability.AfterDescendants`, başka yere geldiyse `BeforeDescendants` +
  EditText odağını bırak.
- **Açık: ekran okuyucu.** `uiautomator dump`'ta EditText görünmüyor (yalnız `NativeEditHost` düğümü):
  AvaloniaView kendi sanal erişilebilirlik ağacını sunuyor, gerçek çocuk görünümü katmıyor. Ayrı iş.
- Sınır (Avalonia belgesi): gömülü yerel görünümün üstüne Avalonia içeriği (açılır menü vb.) çizilemez.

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
