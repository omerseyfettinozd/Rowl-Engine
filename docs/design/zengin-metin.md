# K35: Zengin metin işaretleme

- **Durum:** Kabul edildi (Chaple, 2026-12-06).
- **Deneme:** `spikes/markup/`. Ham sonuçlar `spikes/markup/results/`.
- **İlgili:**
  - K5 / ADR 0004 (cosmic-text: sağdan sola, emoji, yedek yazı tipi zaten geçti),
  - K1 (diyalog metni),
  - eski motor `docs/RICH_TEXT_MARKUP_CONTRACT.md`,
  - K30 (eski projeleri içe aktarma).

## 1. Karar önerisi
1. **Bugünkü etiketler aynen korunur.**
   - Etiketler: `<b> <i> <u> <color> <size> <br> <speed> <pause> <shake> <wave>`.
   - Hata hoşgörüsü de aynı kalır: bozuk etiket düz metin olur ve uyarı verir, program hiç çökmez.
   - Böylece eski projelerin metinleri çeviri gerekmeden açılır.
   - Rust ayrıştırıcısı, eski motorun derlenmiş kütüphanesiyle **bayt bayt aynı** JSON üretmek zorunda. Eşlik testi kalıcı CI testi olur (§3).
2. **Yeni etiketler** (eski sözleşmeye ekleme, aynı `=` biçimi):

   | Etiket | Anlam |
   |---|---|
   | `<ruby=okunuş>taban</ruby>` | Japonca/Çince okunuş (furigana), tabanın üstünde küçük yazı |
   | `<font=kimlik>` … `</font>` | Projenin yazı tipi listesinden biri (K1 stil dosyası) |
   | `<link=kimlik>` … `</link>` | Sözlük/ansiklopedi girdisine bağlantı; tıklanınca olay (K42 ile) |
   | `{değişken}` | Hikâye değişkeni; `{{` düz `{` yazar |

3. **Değişken değeri etiket olarak yorumlanmaz.**
   - Oyuncunun yazdığı ad (`Ay<b>şe</b>`) olduğu gibi görünür.
   - Değer araya konmadan önce `<` ve `\` kaçışlanır. Bu denendi.
4. **Sağdan sola, emoji ve yedek yazı tipi** için ek etiket gerekmez. cosmic-text kendiliğinden çözer (ADR 0004 + bu deneme).
5. **Dikey yazı** (Japonca tategaki) ilk sürümde yok. cosmic-text desteklemiyor. Gerekirse 1.0 sonrası değerlendirilir.

> **2026-12-23:** K5 parley'e geçti (ADR 0004 Ek). Bu bölüm ve cosmic-text geçen yerler eski denemeyi anlatır; etiketler
> değişmez, etiket → parley stil karşılığı ve ruby Faz 1 iş 37'de yazılıp denenir.

## 2. Yerleşim (cosmic-text 0.19)
- Ayrıştırıcının stil akışı cosmic-text span'lerine çevrilir:

  | Etiket | cosmic-text karşılığı |
  |---|---|
  | `b` | `Weight::BOLD` |
  | `i` | `Style::Italic` |
  | `u` | `UnderlineStyle` |
  | `color` | `color` |
  | `size` | span `metrics` |

- `shake`/`wave` ve daktilo (`speed`/`pause`) çizim aşamasında karakter başına uygulanır. Daktilo birimi grafem kümesidir (eski sözleşme §1).
- **Ruby:**
  - Tabanın glifleri span `metadata` ile işaretlenir. Yerleşimden sonra her satırdaki x aralığı bulunur.
  - Okunuş ayrı küçük bir tamponda dizilir ve ortalanır.
  - Satır yüksekliği ruby için yer ayırır.
  - Taban satır sonunda bölünürse okunuş parçalara oransal dağıtılır.
- **Ölçüm:** Türkçe + Arapça + emoji + Japonca + stilli tipik diyalog satırı 40 µs (p99 112 µs), PC 1,7 GHz sınırlı.
- **Honor (2026-12-06):** aynı satır p50 42 µs, p99 89 µs. Görsel `spikes/markup/results/honor-layout.png`.
  - Android'de cosmic-text sistem yazı tiplerini kendiliğinden bulmuyor: `/system/fonts` elle yüklenip sans-serif = Roboto verildi. Motorda yazı tipi yükleme platforma göre yapılmalı (Faz 1).
  - **Bulgu:** renkli emojiler (👍🏽, aile) telefonda çizilmedi; Türkçe, Arapça, CJK ve ruby doğru. Telefondaki emoji yazı tipi (NotoColorEmoji, renkli bit eşlem) bu yolda çizilmiyor. Faz 1'de emoji yazı tipini motorla birlikte dağıtma ya da renkli bit eşlem desteği denenecek.
- **Görsel:** `spikes/markup/results/layout.png`. Doğru görünenler:
  - bütün stiller,
  - Arapça sağdan sola,
  - aile emojisi tek glif,
  - ruby tabanın üstünde.
- **Düzeltilecek (Faz 1):** Okunuş tabandan genişse (ör. 5 karakterlik tabana 10 karakterlik okunuş) komşu karakterlere taşıyor. Kural: tabana harf aralığı eklenir ya da okunuş sıkıştırılır (JIS X 4051'deki gibi).

## 3. Eşlik testi (eski ↔ yeni)
- `parity` ikilisi, eski `libRowlEngineCore.so` içindeki `RowlEngine_ParseMarkup` ile Rust portunun JSON çıktısını karşılaştırır.
- Girdi 100 000 rastgele metin:
  - geçerli ve bozuk etiketler,
  - Türkçe, Arapça, CJK, emoji, birleşik karakterler,
  - CRLF, kaçış karakteri,
  - geçersiz UTF-8 baytları.
- **Sonuç:** §5'te.
- Faz 1'de bu test, eski kütüphane yerine eski motorun test vakalarından üretilmiş sabit bir derlemle (golden corpus) CI'a girer. Eski kütüphane CI'da derlenmez.

## 4. Editör
- Diyalog düzenleyicisi etiketleri renklendirir ve uyarıları satırda gösterir. Uyarı listesi ayrıştırıcıdan gelir; C# tarafında ikinci bir ayrıştırıcı **yazılmaz**, FFI'dan alınır (K3).
- "Önizleme" aynı cosmic-text yerleşimini kullanır (K24 sahne gömme).
- Çeviri tablosunda (K40/K13) etiketler korunur. Çevirmenin etiketi bozması uyarı verir.

## 5. Deneme sonuçları
Hepsi PC'de (1,7 GHz sınırlı). Ham çıktılar `spikes/markup/results/`.

| Ölçüm | Sonuç |
|---|---|
| Eşlik: 100 000 rastgele + 13 sabit girdi | **100 013 / 100 013 bayt bayt aynı**, 0 fark |
| Atlanan | 2 (262 147 ve 360 000 bayt). Eski C ABI 256 KiB üstünü `INVALID_ARGUMENT` ile reddediyor (`c_api_markup.cpp`). Yeni FFI de aynı sınırı koyacak |
| Sabit uç girdiler | tam 256 KiB, 5000 bilinmeyen etiket (uyarı tavanı), 3000 bozuk bayt, sayı biçimleri (`1e-3`, `3.4028235e38`, `1e39`, `-0.0`, `.5`), 20 000 aile emojisi, yarım ve vekil (surrogate) UTF-8 |
| Yerleşim (tipik diyalog kutusu) | p50 40 µs, p99 112 µs |
| Değişken kaçışı | `Ay<b>şe</b>` → `Ay\<b>şe\</b>`, düz metin görünür |

**Port sırasında bulunan farklar (hepsi düzeltildi; Faz 1'de aynı tuzaklara dikkat):**
1. Girdi baştan "kayıplı UTF-8" dizgiye çevrilince bayt konumları kayıyor ve U+FFFD uyarısı kayboluyordu. Ayrıştırıcı ham bayt üzerinde çalışmalı.
2. Kod noktası UTF-8'e çevrilirken baytlar tek tek `char` olarak yazılınca bozuk karakter (mojibake) çıkıyordu.
3. Sayı biçimi: C++ `std::to_chars` sabit ve bilimsel gösterimin kısasını seçiyor, üs en az iki haneli (`9.999999974752427e-07`). Rust `{}` hep sabit gösterim yazıyor.

**Kapsam notu:**
- Port yalnız eski sözleşmeyi kapsar.
- Yeni etiketler (`ruby`, `font`, `link`, `{değişken}`) Faz 1'de aynı ayrıştırıcıya eklenir. Ekleme eski çıktıyı değiştirmemeli: eşlik testi bunu yakalar.
- Yeni etiketler eski motorda "bilinmeyen etiket" sayıldığından, o girdiler eşlik derleminden çıkarılır.
