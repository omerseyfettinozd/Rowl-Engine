# Rowl editörü tasarım dili (taslak, öneri)

Durum: öneri, Chaple onayı bekliyor (2026-12-06).
Kaynaklar: `notlar/` altındaki 18 araştırma notu (a1–a11, b1–b2, c1–c4). En çok dayanılanlar: Meta Astryx belgeleri (c1–c3), Anthropic frontend-design skill, Emil Kowalski, Vercel arayüz kuralları, JetBrains Islands, Figma UI3, Linear, Spectrum 2.
Tuval: https://claude.ai/artifact/VRQ2ugwRv2k2VcUDjiHwgG

## 1. Beş ilke

1. **Yazının hizmetinde.** Editör kromu ekranın en az %90'ı nötr kalır. Renk, yazarın içeriğine (sahne görseli, karakter) ve gerçek durumlara ayrılır.
2. **Tek vurgu, anlamlı renk.** Bir panelde dolgu renkli düğme en fazla bir tane. Renk süs değil, bilgi taşır; her renkli işaretin yanında ikon veya yazı da olur.
3. **Derinlik tonla kurulur.** Sabit paneller gölgesizdir; yüzeyler ton basamağı ve 1px ince çizgiyle ayrılır. Gölge yalnız yüzen katmanlarda (menü, ipucu, diyalog) kullanılır.
4. **Hızlı ve kesilebilir hareket.** Sık yapılan işte animasyon yoktur. Açılan katmanlar tetikleyiciden, kısa ve ease-out ile açılır; hiçbir şey kullanıcıyı bekletmez.
5. **Yazarın dili.** Kod terimi yok. Cümle düzeni ("Yeni sahne", "Seçim ekle"); tamamı büyük harf etiket yok. Hata mesajı ne olduğunu ve nasıl düzeleceğini söyler.

## 2. Üç kip, tek dil

| Kip | Ne için | Düzen |
|---|---|---|
| Yaz | Metni yazmak | Ortada okuma sütunu (640px), solda bölüm/sahne listesi, sağda önizleme ve "Bu satır" |
| Akış | Dallanmayı görmek | Ortada düğüm tuvali, solda sahne ağacı, sağda önizleme + Denetçi |
| Sahne | Ekrandakini düzenlemek | Ortada büyük önizleme, üstünde bağlam araç çubuğu, altta akış şeridi, sağda Denetçi |

Konsol varsayılan olarak 28px durum satırıdır ("Sorun yok"); hata olunca açılır.

## 3. Renk

Koyu tema (varsayılan):

| Token | Değer | Kullanım |
|---|---|---|
| `bg/window` | `#111214` | Pencere zemini, panel araları |
| `bg/island` | `#18191C` | Sabit paneller |
| `bg/canvas` | `#141518` | Düğüm tuvali, giriş alanı içi |
| `bg/raised` | `#202125` | Düğüm kartı, liste satırı yüzeyi |
| `bg/overlay` | `#232428` | Menü, popover |
| `line/hair` | `rgba(255,255,255,.06)` | Ayırıcı |
| `line/control` | `rgba(255,255,255,.14)` | Giriş kenarı (zemine ≥3:1 hedef) |
| `text/1` | `#E6E7EA` | Ana metin |
| `text/2` | `#A0A3AB` | İkincil metin, bölüm başlığı |
| `text/3` | `#868A93` | İpucu, sayı (island üstünde 4.9:1) |
| `accent` | `#7AA7F7` | Seçim, birincil eylem, odak |
| `accent/ink` | `#0B1526` | Vurgu dolgusu üstündeki yazı |

Açık tema: `bg/window #F6F6F4`, `bg/island #FFFFFF`, `line/hair #E4E4E0`, `text/1 #1C1D1F`, `text/2 #5C5F66`, `text/3 #6B6E75`, `accent #2563C9`.

Anlam renkleri (düğüm türleri en çok 4): Seçim = vurgu, Koşul = `#D9A54A`, Sahne geçişi = `#6FBF8E`, Konuşma = nötr. Durum: başarı `#6FBF8E`, uyarı `#D9A54A`, hata `#E5736A`.

Yasak: saf `#000`/`#FFF`, mor-mavi gradyan, neon parlama, renkli ikon kutucukları, renkli sol şerit.

## 4. Yazı

- Arayüz: Inter (değişken), ağırlık yalnız 400 / 500 / 600; rakamlar `tnum`.
- Boyutlar: 11 (kısayol rozeti), 12 (ikincil), 13 (varsayılan), 14 (düğüm başlığı), 17 (panel başlığı), 22, 32 (Yaz kipi sahne adı).
- Hikâye metni (yalnız yazarın içeriği): Literata 17/28; anlatım italik ve `text/2`.
- Büyük başlıkta harf aralığı -0.01 ile -0.015em. Satır uzunluğu en çok 72 karakter.
- Tablet/telefonda gövde +2px; metin kutularında en az 16px.

## 5. Ölçü

- 4px ızgara: 4, 8, 12, 16, 24, 32.
- Boşluk sırası: etiket–alan (6) < alan–alan (4–12) < bölüm–bölüm (18–24).
- Kontrol yüksekliği: 24 (küçük), 28 (masaüstü varsayılan), 32 (birincil, menü satırı), dokunmatikte görünmez vuruş alanı 44×44.
- Köşe: 4 (rozet), 6 (kontrol, ağaç satırı), 8 (giriş, kart içi), 10 (panel, düğüm, menü), 12 (diyalog). İç köşe = dış köşe − dolgu.
- Panel genişlikleri: sol 248, sağ 340–368; panel aralığı 6.

## 6. Yükselti

- Sabit panel: gölge yok, `inset 0 0 0 1px rgba(255,255,255,.05)`.
- Yüzen katman: `0 0 0 1px rgba(255,255,255,.10)` + `0 4px 8px -2px rgba(0,0,0,.35)` + `0 16px 32px -8px rgba(0,0,0,.5)`.
- Diyalog arkası: `rgba(0,0,0,.5)`, bulanıklık yok.
- Kenar ya da gölge: ikisi tam güçle üst üste binmez.

## 7. Hareket

| Ne | Süre | Eğri |
|---|---|---|
| Hover renk | 0–120ms | doğrusal |
| Basma | 100ms, `scale(.98)`; açık menünün tetikleyicisinde ölçek yok | ease-out |
| Menü, popover açılış | 150ms, `scale(.96)→1` + opaklık, köken tetikleyici | `cubic-bezier(.16,1,.3,1)` |
| Kapanış | 100ms, yalnız opaklık | ease-out |
| İpucu | 300ms gecikme (aynı grupta 0), kapanış 0 | — |
| Alt menü | 150ms açılma, 200ms kapanma, güvenli üçgen | — |
| Panel kayması (tablet/telefon) | 220ms | ease-out |
| Sürükleme, yakınlaştırma, arama, sekme | 0ms | — |

Azaltılmış hareket: farede her şey anında; dokunmatikte yalnız opaklık, ≤200ms. Hiçbir şey `scale(0)`dan başlamaz; ease-in kullanılmaz.

## 8. İkon

- 16px, 1.5px çizgi, yuvarlak uç; araç çubuğunda 16, sol rayda 18, küçük işaretçide 12.
- Varsayılan renk `text/2`; hover'da `text/1`. Emoji yok.
- Yalnız ikonlu düğmede `aria-label` ve ipucu zorunlu.

## 9. Bileşen kuralları (öz)

- **Düğme.** Türler: birincil (vurgu dolgu, üst kenarda 1px iç ışık), ikincil (yükseltilmiş yüzey + 1px halka), hayalet, tehlikeli (yazısı kırmızı, onayda dolgu). Yükleniyorsa etiket görünmez kalır, yerine dönen işaret gelir; genişlik değişmez. Döner işaret 300ms'den kısa işlerde hiç görünmez.
- **Devre dışı.** %50 opaklık, klavyeyle odaklanabilir, nedenini ipucuyla söyler.
- **Odak.** Yalnız klavyede: 2px vurgu halkası, 2px boşluk.
- **Giriş.** Doğrulama alan terk edilince; başta ve sonda boşluk kırpılır. Temizle düğmesi ve döner işaret metnin üstüne binmez, akışta durur.
- **Menü.** Köşe 10, dolgu 4, satır 32, satır köşesi 6. En çok 300px yükseklik. Basılı tut, sürükle, bırak ile seçim. Dokunmatikte alt menü yana açılmaz, yerinde "Geri" satırıyla açılır.
- **İpucu.** En çok 300px, ok yok, ters yüzey (açık zemin, koyu yazı), kısayol sağda soluk.
- **Ağaç.** Tek Tab durağı, oklar WAI-ARIA ağaç kuralları; girinti 16 (sol dolguya eklenir, satır tam genişlik).
- **Düğüm.** Genişlik 248, köşe 10. Giriş soketi boş halka (10px), çıkış dolu (12px); vuruş alanı 24 (dokunmatikte 40). Bağ 2px; seçili düğümün bağları vurgu renginde. Seçili düğüm: köşeyi izleyen 1.5px halka + 4px soluk dış halka.
- **Boş durum.** Ne olduğunu söyleyen bir cümle + tek eylem düğmesi.
- **Bildirim.** Alt ortada, 4sn; geri al eylemi varsa 8sn.

## 10. Yazım kuralları

- Cümle düzeni; tamamı büyük harf etiket yok ("DÜĞÜM", "NE OLUYOR?" yerine "Ne oluyor?").
- Orta noktayla zincir yok ("Ana Bölüm · 3 nesne · 2 seçim" yerine "Seçim düğümü, Fener bölümünde").
- Düğme ve bağlantılarda "→" yok; hedef, sahne adı çipiyle gösterilir.
- "Tamam", "Gönder" yok; fiil + isim ("Sahneyi sil", "Seçim ekle").
- Teknik kelime yerine yazar kelimesi: düğüm türleri Konuşma, Seçim, Koşul, Sahne geçişi.

## 11. Eski editördeki AI slop işaretleri ve karşılığı

| Eski | Yeni |
|---|---|
| `#0A0A0B` zemin + krem `#F2EFE6` yazı ve vurgu | Nötr grafit ada basamakları + tek mavi vurgu |
| Tamamı büyük harf küçük etiketler | Cümle düzeni, 13px 500 bölüm başlığı |
| "A · B · C" meta satırları | Virgüllü tek cümle ya da ayrı satır |
| "→ Lamba Odası" | Sahne adı çipi (tıklanınca gider) |
| Her şey kart içinde kart | Boşluk basamağı; kart yalnız bağımsız nesneye |
| Paneller arası kalın çerçeveler | 6px ara + 1px iç çizgi |
| Konsol hep açık | 28px durum satırı |
