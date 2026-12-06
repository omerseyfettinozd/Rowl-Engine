# Bileşen Düzeyinde Premium UI Tasarım Ayrıntıları (Görev A10)

Bu rapor; Linear, Vercel Geist, Raycast, Stripe, Apple HIG, Figma, Arc, Radix/shadcn, Family ve Emil Kowalski ile Rauno Freiberg'in üretim pratiklerinden derlenen ölçülebilir bileşen standartlarını özetler. Yalnızca doğrudan doğrulanan kaynaklar referans gösterilmiştir.

---

## 1. Düğme (Birincil / İkincil / Hayalet / Tehlikeli / İkon Düğme)

* **Ölçüler (px) ve varyant hiyerarşisi:**
  * Yoğunluk ölçeği üç ana basamakta kurulur: `28px` (XS / araç çubuğu ve tablo satırı, yatay dolgu `10px`, font `12px`, ikon-metin aralığı `4px`), `32px` (SM / kompakt form ve panel denetçi düğmeleri, yatay dolgu `12px`, font `13px`, aralık `6px`) ve `36px` (MD / standart birincil eylem, yatay dolgu `16px`, font `14px`, aralık `8px`) .
  * İkon düğme kare oranlıdır (`28×28`, `32×32`, `36×36 px`) ; dokunmatik ekranlarda (tablet/telefon) görünmez vurgu alanıyla en az `44×44 pt/px` dokunma hedefi sağlanır ([Apple HIG](https://developer.apple.com/design/human-interface-guidelines/controls)).
  * Varyant rolleri: **Birincil** yüksek kontrastlı dolgu + iç üst ışık; **İkincil** nötr yüzey + `1px` kenarlık; **Hayalet (Ghost)** başlangıçta kenarlıksız/dolgusuz, yalnız hover'da hafif yüzey dolgusu; **Tehlikeli (Destructive)** kırmızı anlamsal vurgu ve `Fiil + İsim` etiketi (ör. "Sahneyi Sil") ([Vercel Geist Button](https://vercel.com/geist/button), [koalaui.com]).
* **Köşe yarıçapı:**
  * Kompakt düğmelerde `4px–5px`, standart `32–36px` düğmelerde `6px–8px` (Geist `--geist-radius: 5px/6px`; Linear `8px`), kapsül CTA'larda `9999px` (Raycast) .
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * Gradyanlı yüzey + üst kenar iç ışık vurgusu + ince alt gölge (Stripe / Linear / Clerk yaklaşımı):
    ```css
    background: linear-gradient(180deg, rgba(255,255,255,0.08) 0%, rgba(255,255,255,0) 100%), #161b22;
    border: 1px solid rgba(255, 255, 255, 0.12); /* veya ::before ile gradyan kenar */
    box-shadow:
      inset 0 1px 0 0 rgba(255, 255, 255, 0.16), /* Üst kenar iç ışığı */
      inset 0 -1px 0 0 rgba(0, 0, 0, 0.4),       /* Alt iç derinlik */
      0 1px 2px rgba(0, 0, 0, 0.4),              /* Sıkı temas gölgesi */
      0 4px 12px rgba(0, 0, 0, 0.3);             /* Yumuşak ortam gölgesi */
    ```
    .
  * Gradyan kenar için `::before` pseudo-öğesi `inset: -1px; border-radius: inherit; background: linear-gradient(180deg, rgba(255,255,255,0.25), rgba(255,255,255,0.02) 60%, rgba(255,255,255,0));` katmanıyla üst kenar ışığı yakalanır .
  * Açık temada Stripe stili soğuk gölge: `0 4px 6px -1px rgba(50, 50, 93, 0.11), 0 1px 3px 0 rgba(0, 0, 0, 0.08), inset 0 1px 0 0 rgba(255, 255, 255, 0.8)` .
* **Durumlar:**
  * **Normal:** Üstten alta hafif dikey gradyan + `1px` kenar + iç üst vurgu.
  * **Hover:** Üst yüzey parlaklığı artar (`rgba(255,255,255,0.12)` veya iç ışık `0.24`), kenarlık opaklığı yükselir (`0.18 -> 0.30`), isteğe bağlı çok hafif marka rengi ışıması eklenir .
  * **Pressed (`:active`):** `transform: scale(0.97)` (veya `0.97–0.98`; kullanıcı küçülmeyi bariz görüyorsa aşırıdır) ve/veya üst iç ışık yerine `inset 0 2px 4px rgba(0,0,0,0.4–0.6)` iç gölge ile fiziksel çökme hissi verilir ([Emil Kowalski](https://emilkowal.ski/ui/7-practical-animation-tips), [signocore.com]).
  * **Focus (`:focus-visible`):** Fare tıklamasında çıkmaz, yalnızca klavye odağında belirir: `outline: none; box-shadow: 0 0 0 2px var(--bg), 0 0 0 4px var(--ring)` veya `0 0 0 3px rgba(99, 91, 255, 0.3)` .
  * **Disabled:** `opacity: 0.5; pointer-events: none`; mümkünse neden devre dışı olduğunu açıklayan Tooltip ile eşleştirilir ([Vercel Geist Button](https://vercel.com/geist/button), [shadcn/ui]).
  * **Loading:** Genişlik zıplamasını önlemek için etiket metni `display: none` ile kaldırılmaz; `visibility: hidden` yapılır ve `grid-area: stack` veya `position: absolute` ile ortalanmış dönen çember (`1.25em`, `0.6s linear infinite`) gösterilir; `aria-busy="true"` ve `pointer-events: none` eklenir .
* **Geçiş süreleri ve eğrileri:**
  * Basma ölçeği: `transition: transform 160ms ease-out` ([Emil Kowalski](https://emilkowal.ski/ui/7-practical-animation-tips)).
  * Renk/gölge geçişi: `150ms–200ms cubic-bezier(0.16, 1, 0.3, 1)` veya `cubic-bezier(0.23, 1, 0.32, 1)` .
* **Karanlık temada nasıl yapılır:**
  * Saf siyah gölge görünmez; bu nedenle `inset 0 1px 0 rgba(255,255,255,0.12–0.16)` üst ışık kenarı ve `%8–15` opaklıkta beyaz çerçeve ile derinlik kurulur .
  * Birincil CTA açık nötr dolguysa (`#f3f4f6` üzerine `#07080a` metin) veya doygunluğu hafif kısık vurgu rengiyse halasyon yapmaz .
* **Yaygın ucuz görünme hataları:**
  * Basılı durumda (`:active`) sıfır tepki veya `scale(0.90)` gibi abartılı küçülme ([Emil Kowalski](https://emilkowal.ski/ui/7-practical-animation-tips)).
  * Yükleniyor durumunda metni silip spinner koyarak düğmenin aniden daralıp komşularını kaydırması .
  * Karanlık zeminde `%100` beyaz çerçeve veya koyu gri üstüne bulanık siyah drop-shadow atmak .
  * "OK" / "Gönder" gibi belirsiz etiketler kullanmak ([Vercel Geist Button](https://vercel.com/geist/button)).

---

## 2. Giriş Kutusu (Text Input)

* **Ölçüler (px):**
  * Masaüstü yoğunluk basamakları düğmelerle birebir hizalanır: `28px` (XS, yatay dolgu `8px`, font `12px`), `32px` (SM, yatay dolgu `10px`, font `13px`), `36px` (MD, yatay dolgu `12px`, font `14px`) .
  * Mobil web / iOS görünümünde otomatik ekran yakınlaştırmasını tetiklememek için metin boyutu en az `16px`, yükseklik en az `44px` tutulur .
* **Köşe yarıçapı:**
  * Küçük denetçi alanlarında `4px–6px`, standart form alanlarında `6px–8px` ([Vercel Geist Input](https://vercel.com/geist/input), [Raycast CSS]).
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * Giriş kutusu yükselen değil **oyuk/çökük** bir yüzeydir; düğmelerin aksine dışa gölge yerine hafif iç üst gölge kullanılır:
    ```css
    background-color: #121316;
    border: 1px solid rgba(255, 255, 255, 0.08);
    box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.2);
    ```
    .
  * Odak halkası: `border-color: #5e6ad2; box-shadow: inset 0 1px 2px rgba(0,0,0,0.2), 0 0 0 3px rgba(59, 130, 246, 0.2);` veya `0 0 0 1px #5e6ad2, 0 0 0 4px rgba(94, 106, 210, 0.35)` .
* **Durumlar:**
  * **Normal:** Düşük kontrastlı kenar (`rgba(255,255,255,0.08)`), gerçekçi örnek içeren placeholder (talimat değil) ([Vercel Geist Input](https://vercel.com/geist/input)).
  * **Hover:** Kenarlık opaklığı artar (`0.15–0.16`), zemin hafif aydınlanır .
  * **Focus:** Dış halka + yüksek kontrastlı kenar; doğrulama her tuşta değil odaktan çıkınca (`onBlur`) yapılır ki yazar daha cümleyi bitirmeden kırmızı hata görmesin ([Vercel Geist Input](https://vercel.com/geist/input)).
  * **Error:** Kırmızı kenar (`#ff6363`) + odaklanınca kırmızı halka (`0 0 0 3px rgba(255, 99, 99, 0.2)`) + altında `11–12px` net hata metni .
  * **Disabled / Read-only:** Soluk metin ve etkileşimsiz imleç; salt okunur değerlerde kopyalanabilir kalır.
* **Geçiş süreleri ve eğrileri:**
  * `transition: border-color 150ms ease, box-shadow 150ms ease, background-color 150ms ease` (giriş kutusu sık kullanılan öğe olduğu için giriş animasyonu konmaz, durum geçişi anlık kalır) ([Rauno Freiberg](https://rauno.me/craft/interaction-design), [Geist CSS]).
* **Karanlık temada nasıl yapılır:**
  * Tuval (`#090a0f`) ile aynı renk bırakılmaz; bir ton farklı yüzey (`#111217` / `#121316`) ve üst içte hafif koyu iç gölgeyle çukur hissi verilir .
* **Yaygın ucuz görünme hataları:**
  * Tarayıcı varsayılan kalın mavi/siyah `outline` halkasını bırakmak .
  * Placeholder içine talimat yazıp etiketi silmek ([Vercel Geist Input](https://vercel.com/geist/input)).
  * Yanındaki düğmeyle farklı yükseklikte (`34px` input yanında `36px` düğme) hizasız satır oluşturmak.

---

## 3. Arama Kutusu (Search Input / Command Bar)

* **Ölçüler (px):**
  * Panel içi arama (Hiyerarşi/Varlıklar/Konsol): `32px–36px` yükseklik; sol ikon için `padding-left: 34–36px`, sağdaki temizle (`×`) veya kısayol rozeti için `padding-right: 40–48px` .
  * Komut paleti (`⌘K` / Raycast / Arc tarzı): `40px–44px` yükseklik, `16×16px` arama ikonu solda `12–14px` içeride, sağda `⌘K` rozeti (`font-size: 11px`, `padding: 2px 6px`, `border-radius: 4–6px`) .
* **Köşe yarıçapı:**
  * Panel içi arama `6px–8px`; yüzen komut arama çubuğu `10px` (Arc/Raycast squircle estetiği) .
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * Komut çubuğu (Raycast):
    ```css
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.08),
      0 4px 24px rgba(0, 0, 0, 0.4),
      0 1px 2px rgba(0, 0, 0, 0.6),
      inset 0 1px 0 rgba(255, 255, 255, 0.06);
    ```
    .
  * `⌘K` rozeti: `background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.08); box-shadow: inset 0 1px 0 rgba(255,255,255,0.05);` .
* **Durumlar:**
  * **Normal:** Sol arama ikonu soluk (`#8a8f98`), sağda `⌘K` veya `/` rozeti.
  * **Typing / Doluyken:** Temizle (`×`) düğmesi yalnızca `value.length > 0` iken görünür; tıklanınca metni siler ve odağı kutuda tutar; dokunmatikte görünmez dokunma alanı `44×44px` olur .
  * **Focus (`:focus-within`):** Dış sarmalayıcı aydınlanır (`0 0 0 1px #5e6ad2, 0 0 0 4px rgba(94, 106, 210, 0.35)`), yazım denetimi (`spellcheck="false"`) kapatılır .
  * **Mobil / Tablet uyumu:** Fiziksel klavye yoksa `⌘K` rozeti gizlenir, yerine "İptal/Kapat" eylemi konur .
* **Geçiş süreleri ve eğrileri:**
  * Sık tetiklenen `⌘K` komut kutusu açılışında uzun ölçek/solma animasyonu **kullanılmaz** (Rauno Freiberg'in "novelty tax" ilkesi: günde yüzlerce kez açılan aramada 200ms gecikme yavaşlık hissi yaratır) .
  * Kenarlık/gölge odak geçişi `150ms–200ms ease` .
* **Karanlık temada nasıl yapılır:**
  * Tuvalin bir basamak üstünde (`#111217` / `#121316`) konumlanır; `⌘K` rozeti tuş başlığı gibi görünmesi için `%5–6` beyaz dolgu ve `inset 0 1px 0 rgba(255,255,255,0.05)` üst ışık alır .
* **Yaygın ucuz görünme hataları:**
  * Metnin sağdaki `×` düğmesinin veya `⌘K` rozetinin altına girip gizlenmesi (yetersiz `padding-right`) .
  * Dokunmatik cihazda `⌘K` rozeti göstermeye devam etmek.
  * Komut paletine yavaşlatıcı açılış animasyonu koymak ([Rauno Freiberg](https://rauno.me/craft/interaction-design)).

---

## 4. Seçim Kutusu / Açılır Liste (Select / Dropdown)

* **Ölçüler (px):**
  * Tetikleyici (Trigger) yüksekliği giriş kutusuyla eşittir: `28px / 32px / 36px` (Geist `36px`, yatay dolgu `12px`) .
  * Açılan liste iç dolgu (`Viewport padding`): `4px`, her seçenek satırı (`SelectItem`) yüksekliği `32px` (`2rem`), satır içi yatay dolgu `8px` .
  * Liste genişliği tetikleyiciyle en az eşit (`--radix-select-trigger-width`), maksimum yükseklik ekran taşmasını önleyecek şekilde sınırlanır .
* **Köşe yarıçapı:**
  * Tetikleyici ve açılır kutu: `6px–8px`; içindeki seçili/vurgulu öğe satırı eşmerkezli olarak `4px` (`0.25rem`) .
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * Yüzen liste katmanı diğer panellerin üstünde ayrışmak için çift katmanlı derin gölge + `1px` kenarlık taşır:
    ```css
    border: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 10px 38px -10px rgba(22, 23, 24, 0.35), 0 10px 20px -15px rgba(22, 23, 24, 0.2);
    ```
    .
  * Dış gölgenin kesilmemesi için `overflow: visible` dış sarmalayıcıda, `overflow-y: auto` iç kaydırma viewport'unda tutulur .
* **Durumlar:**
  * **Normal / Open:** Açıkken tetikleyici ok (chevron) durumu veya `data-state="open"` görselleşir; odak liste içine taşınır, kapanınca odak tetikleyiciye geri döner .
  * **Highlighted / Active:** Klavye okları veya imleç üzerindeki satır (`[data-highlighted]`) yumuşak vurgu dolgusu alır; seçili öğe tik ikonuyla işaretlenir .
  * **Kısa vs Uzun liste:** Kısa sabit listelerde `<Select>`, çok öğeli veya aranabilir listelerde `<Combobox>` / `<MultiSelect>` kullanılır ([Vercel Geist Select](https://vercel.com/geist/select)).
  * **Alt menüler (Submenus):** İmleci alt menüye taşırken yanlışlıkla kapanmayı önlemek için üçgen tahmin konisi (prediction cone) uygulanır .
* **Geçiş süreleri ve eğrileri:**
  * **Kaynak duyarlı (Origin-aware) açılış:** Menü merkezden değil, tetikleyici düğmeye bağlanan köşeden `scale(0.95–0.96)` ve `opacity: 0` değerinden `scale(1)` ve `opacity: 1` değerine açılır (`transform-origin: var(--radix-select-content-transform-origin)`) ([Emil Kowalski](https://emilkowal.ski/ui/7-practical-animation-tips), [Radix CSS]).
  * Süre ve eğri: `150ms–200ms cubic-bezier(0.23, 1, 0.32, 1)` (asla `scale(0)`'dan başlatılmaz ve `ease-in` kullanılmaz) .
* **Karanlık temada nasıl yapılır:**
  * Açılan menü yüzeyi arka panelden bir basamak daha açık olmalıdır (ör. panel `#121212` ise açılır liste `#1e1e1e` / `#2a2a2a`) + `1px solid rgba(255,255,255,0.1)` kenarlık ve üst kenarda hafif iç parıltı .
* **Yaygın ucuz görünme hataları:**
  * Açılır listenin tam ortadan büyüyüp tetikleyiciyle bağını koparması ([Emil Kowalski](https://emilkowal.ski/ui/7-practical-animation-tips)).
  * `scale(0)` ile patlayarak açılması veya `300ms+` süren ağır kapanış ([Emil Kowalski](https://emilkowal.ski/ui/7-practical-animation-tips)).
  * Dış `overflow: hidden` nedeniyle açılır menü gölgesinin bıçak gibi kesilmesi .
  * İki seçenek için bile açılır liste kullanmak veya işletim sisteminin stilize edilmemiş ham `<select>` penceresini basmak.

---

## 5. Onay Kutusu (Checkbox)

* **Ölçüler (px):**
  * Kutu boyutu: `14×14 px` (XS / 28px satır), `16×16 px` (standart / 32px satır; shadcn `h-4 w-4`), `18×18 px` (MD / 36px satır); iç ikon `10×10 px`, etiketle arası `gap: 8px` .
  * Dokunmatikte etiket alanı kapsayıcıya dahil edilerek tıklama alanı genişletilir.
* **Köşe yarıçapı:**
  * `4px` (küçük kareye uyumlu, asla tam daire yapılmaz ki radyo düğmesiyle karışmasın) .
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * İşaretsizken: `border: 1.5px solid` (veya `1px solid` + iç gölge `inset 0 1px 2px rgba(0,0,0,0.15)`), işaretliyken `border-color` vurgu rengiyle birleşir; odakta `box-shadow: 0 0 0 3px var(--ring)` .
* **Durumlar:**
  * **Unchecked:** Nötr kenarlık, boş iç alan.
  * **Checked:** Dolgulu arka plan + beyaz tik ikonu (SVG `stroke-dashoffset` çizim efektiyle).
  * **Indeterminate (Belirsiz/Kısmi):** Yalnızca üst-alt ağaç seçimlerinde alt öğelerin bir kısmı seçiliyken yatay çizgi (`x1="4" y1="8" x2="12" y2="8"`) gösterir; tüm alt öğeler çözülünce temizlenir ([Vercel Geist Checkbox](https://vercel.com/geist/checkbox), [Radix Checkbox](https://www.radix-ui.com/primitives/docs/components/checkbox)).
  * **Focus / Disabled:** `focus-visible` halkası; `disabled` durumda `opacity: 0.5–0.7` ve tıklanamaz etiket .
* **Geçiş süreleri ve eğrileri:**
  * Arka plan/kenarlık: `150ms–200ms ease`; tik/çizgi SVG çizimi `stroke-dashoffset 150ms–200ms ease-out` (uzun sürmez, çünkü checkbox gün boyu sık tıklanır) ([Rauno Freiberg](https://vercel.app), [Stripe CSS]).
* **Karanlık temada nasıl yapılır:**
  * Boş kutunun içi tamamen saydam bırakılırsa koyu panelde kaybolur; çok hafif çukur dolgu (`#121316`) + `%15–20` opaklıkta beyaz kenar (`rgba(255,255,255,0.18)`) kullanılır; işaretlenince kontrastlı tik (`#07080a` veya `#ffffff` arka plan kontrastına göre) verilir .
* **Yaygın ucuz görünme hataları:**
  * Anlık sistem ayarını (ör. "Otomatik Kayıt Açık/Kapalı") Toggle yerine tek başına Checkbox ile sunmak ([Vercel Geist Checkbox](https://vercel.com/geist/checkbox)).
  * Kutuyu tam yuvarlak yapıp radyo düğmesiyle karıştırmak.
  * Etikete tıklayınca kutunun işaretlenmemesi (etiket bağının kopuk olması).

---

## 6. Anahtar (Toggle / Switch)

* **Ölçüler (px):**
  * Kompakt / Geist: iz `36×20 px`, iç düğme (thumb) `16×16 px`, kenar boşluğu `2px` (`translateX(16px)`) .
  * Standart (`32px` satır ritmi): iz `44×24 px`, thumb `18×18 px`, boşluk `3px` (`translateX(20px)`) .
  * Büyük / Dokunmatik: iz `52×28 px`, thumb `22×22 px`, boşluk `3px` (`translateX(24px)`) .
* **Köşe yarıçapı:**
  * İz tam kapsül `9999px`, iç düğme tam daire `50%` .
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * İz (track) düz renk veya ince kenarlıdır; derinliği **iç düğme (thumb)** taşır: `box-shadow: 0 1px 3px rgba(0, 0, 0, 0.15)` (açık) / `0 1px 3px rgba(0,0,0,0.45), inset 0 1px 0 rgba(255,255,255,0.6)` (koyu) .
* **Durumlar:**
  * **Off / On:** Anında etki eden ikili durum ("Kaydet" düğmesi gerektirmeyen ayarlar) için kullanılır ([Apple HIG](https://developer.apple.com/design/human-interface-guidelines/controls)). Durum değişikliği yalnızca renkle değil konum kaymasıyla da açıkça okunmalıdır .
  * **Focus:** İz üzerinde `box-shadow: 0 0 0 3px var(--ring)`.
  * **Disabled:** Düşük opaklık (`0.5`), thumb gölgesi kaldırılır.
* **Geçiş süreleri ve eğrileri:**
  * Thumb kayması (`transform: translateX(...)`) ve iz rengi: `150ms–200ms cubic-bezier(0.4, 0, 0.2, 1)` veya `ease-out` .
* **Karanlık temada nasıl yapılır:**
  * Kapalıyken iz çok koyu olmamalı; `#27272a` veya `rgba(255,255,255,0.14)` zemin üzerinde hafif koyu iç kenar, thumb ise `#e4e4e7` / `#ffffff` ile net kontrast verir. Açıkken doygun neon yerine yumuşatılmış vurgu tonu kullanılır .
* **Yaygın ucuz görünme hataları:**
  * Form gönderiminde ("Kaydet" tuşuna basana kadar uygulanmayan onaylarda) Toggle kullanmak ([Apple HIG](https://developer.apple.com/design/human-interface-guidelines/controls)).
  * Thumb'un iz kenarlarına sıfır sürtmesi (`2–3px` iç boşluk bırakmamak).
  * Konumu kaydırmadan yalnızca rengi değiştirerek renk körü kullanıcılar için anlamsız kılmak .

---

## 7. Kaydırıcı (Slider)

* **Ölçüler (px):**
  * Ray (track) kalınlığı: `2px–4px` (kompakt Figma/Geist: `2px` / `3px` / `4px`) veya `6px` (Stripe), dokunma/etkileşim kapsayıcısı `24px / 28px / 32px` (dokunmatik cihazlarda `44px` görünmez temas yüksekliği) ([Figma UI3 CSS], [Vercel Geist], [Apple HIG](https://developer.apple.com/design/human-interface-guidelines/controls)).
  * Tutamaç (thumb): `12px / 14px / 16px` çap .
  * Canlı sayısal değer ve birim daima ray yanında `font-variant-numeric: tabular-nums` ile gösterilir; kesin sayı girişi gerekiyorsa yanına sayısal Input konur ([Vercel Geist Slider](https://vercel.com/geist/slider), [Apple HIG](https://developer.apple.com/design/human-interface-guidelines/controls)).
* **Köşe yarıçapı:**
  * Ray `999px` (uçları yuvarlak), tutamaç tam daire `50%` .
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * Tutamaç normal: `box-shadow: 0 1px 3px rgba(0, 0, 0, 0.2);` (koyu temada ince `1px` çerçeveyle ayrışır).
  * Tutamaç hover/focus: `box-shadow: 0 0 0 4px var(--ring)` .
* **Durumlar:**
  * **Normal:** Dolu kısım vurgu rengi, boş ray soluk gri.
  * **Hover / Pressed:** Tutamaç hafif büyür (`transform: scale(1.15)`) ve çevresinde yarı saydam halka açılır .
  * **Sürükleme (Forgiving Drag):** Parmak veya fare imleci sürükleme sırasında rayın dışına dikey olarak taşsa bile basılı kaldığı sürece değer güncellenmeye devam eder .
  * **Adımlama (Step):** `47.83291` gibi küsuratları önlemek için anlamlı adımlara (`1`, `5`, `%10`) oturur ([Vercel Geist Slider](https://vercel.com/geist/slider)).
* **Geçiş süreleri ve eğrileri:**
  * Sürüklerken konum takibi **0ms (anlık)** olmalıdır (CSS `transition` sürükleme sırasında gecikme/lastik hissi verir); yalnız hover/focus halka büyümesi `100ms ease` olur ([Rauno Freiberg](https://rauno.me/craft/interaction-design), [Stripe CSS]).
* **Karanlık temada nasıl yapılır:**
  * Boş ray `rgba(255,255,255,0.12)`, dolu ray vurgu rengi, tutamaç parlak off-white (`#f3f4f6`) + koyu zeminden ayıran ince gölge/kenarlık.
* **Yaygın ucuz görünme hataları:**
  * Değer değişirken sayıların zıplaması (`tabular-nums` kullanmamak) ([Vercel Geist Slider](https://vercel.com/geist/slider)).
  * Sürükleme sırasında ray dışına çıkınca kontrolün kopması .
  * Hassas değer girilecek yerde (ör. bekleme süresi `1.5sn` veya font boyutu) tek başına kaydırıcı koyup yanına metin kutusu eklememek ([Vercel Geist Slider](https://vercel.com/geist/slider)).

---

## 8. Sekmeler (Tabs)

* **Ölçüler (px):**
  * Sekme çubuğu yüksekliği: `32px–40px` (Geist `36–40px`; kompakt araç çubuğunda `28–32px`) .
  * Sekme tetikleyici dolgusu: `padding: 8px 12px` ile `12px 20px` arası, font `13px–14px` (`font-weight: 500`).
  * Alt çizgi (underline) göstergesi yüksekliği: `2px` (`bottom: -2px` veya alt kenara sıfır) .
* **Köşe yarıçapı:**
  * Alt çizgili sekmelerde çizgi ucu keskin (`0px`) veya hafif yuvarlak (`1px`); kapsül/hap sekmelerde `6px` .
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * Alt taban çizgisi: `border-bottom: 1px solid rgba(255,255,255,0.08)` (koyu) / `border-bottom: 1–2px solid #e2e8f0` (açık) .
  * Aktif gösterge gölge taşımaz; kontrastlı `2px` alt çubukla veya `1px` saç kılı kenarlıkla ayrılır ([Vercel Geist](https://vercel.com/geist/tabs)).
* **Durumlar:**
  * **Normal:** İkincil metin rengi (`#8a8f98` / `#64748b`).
  * **Hover:** Metin rengi birincile yaklaşır (`#f0f6fc`), isteğe bağlı çok hafif arka plan tonu (`rgba(255,255,255,0.04)`) eklenir; düzen kaymasını önlemek için **hover veya active'de `font-weight` değiştirilmez**.
  * **Active:** Birincil metin rengi + `2px` kayan alt gösterge; klavye ok tuşlarıyla sekmeler arası geçiş desteklenir ([Radix Tabs](https://www.radix-ui.com/primitives/docs/components/tabs)).
  * **Disabled:** Soluk (`opacity: 0.45`), odak sırasından çıkarılır.
* **Geçiş süreleri ve eğrileri:**
  * Kayan alt çizgi: `transform` ve `width` üzerinden `150ms–250ms cubic-bezier(0.23, 1, 0.32, 1)` (veya `cubic-bezier(0.4, 0, 0.2, 1)`) .
  * İçerik paneli geçişi: Sık kullanılan çalışma alanı sekmelerinde içerik kademeli sıçrama animasyonu yapmadan **anlık** açılır ([Rauno Freiberg](https://vercel.app)); yalnızca bağlamsal mobil akışlarda Family tarzı yön duyarlı kayma uygulanır .
* **Karanlık temada nasıl yapılır:**
  * Aktif sekme metni `#f7f8f8`, pasif `#8a8f98`, taban çizgisi `rgba(255,255,255,0.08)`, kayan gösterge marka rengi veya parlak beyaz.
* **Yaygın ucuz görünme hataları:**
  * Aktif sekmede `font-weight: 500 -> 600` değişimi yüzünden tüm sekme başlıklarının yatayda titremesi.
  * Kayan alt çizgi yerine her sekmeye ayrı `border-bottom` koyup küt kesintili sıçrama yaratmak .
  * Yalnızca 2-3 görünüm modu seçimi varken ağır sekme çubuğu kullanmak ([Vercel Geist Switch](https://vercel.com/geist/switch)).

---

## 9. Segment Kontrol (Segmented Control)

* **Ölçüler (px):**
  * Dış ray yüksekliği: `24px` (XS araç çubuğu), `28px` (kompakt), `32px–36px` (standart masaüstü/tablet), `44px` (mobil dokunmatik hedef) .
  * Dış ray iç boşluğu (`padding`): `2px`; içteki hareketli kapsül yüksekliği dış raydan `4px` kısadır (`20px / 24px / 28px`) .
  * Tüm bölmeler **eşit genişlikte** (`flex: 1`) olur ve dar ekranda en fazla `2–3` (mobilde mutlak üst sınır `5`) seçenek içerir ([Apple HIG](https://developer.apple.com/design/human-interface-guidelines/controls), [Vercel Geist Switch](https://vercel.com/geist/switch)).
* **Köşe yarıçapı (Eşmerkezli / Concentric Kuralı):**
  * Dış kapsayıcı `8px–9px` ise içteki seçili gösterge (thumb) `6px–7px` olur (`iç yarıçap = dış yarıçap - 2px padding`) . Küçük `24–32px` rayda dış `6px`, iç `4px` uygulanır .
* **Kenar / gölge katmanları (CSS değerleriyle):**
  * Dış ray çökük, aktif hap yükseltilmiştir:
    ```css
    /* Dış Ray */
    background-color: rgba(118, 118, 128, 0.12); /* Koyu temada #111217 + border: 1px solid rgba(255,255,255,0.08) */
    padding: 2px;
    border-radius: 9px;

    /* Kayan Aktif Hap */
    background-color: #ffffff; /* Koyu temada #23252d */
    border-radius: 7px;
    box-shadow: 0 3px 8px rgba(0, 0, 0, 0.12), 0 3px 1px rgba(0, 0, 0, 0.04);
    ```
    .
* **Durumlar:**
  * **Normal / Active:** Aynı bağlamın farklı görünümlerini (ör. Masaüstü / Tablet / Telefon önizleme) değiştirir; tek seçenek aktiftir (radyo semantiği) ([Vercel Geist Switch](https://vercel.com/geist/switch), [Apple HIG](https://developer.apple.com/design/human-interface-guidelines/controls)).
  * **Hover / Pressed:** Pasif bölme üzerinde metin parlaklığı artar; seçili bölmeye basınca çok hafif ölçek tepkisi (`0.98`) verilebilir.
  * **Hızlı art arda tıklama:** Gösterge `transform: translateX(...)` kullandığından yarı yolda hedef değiştirince takılmadan yeni hedefe akar .
* **Geçiş süreleri ve eğrileri:**
  * `transition: transform 250ms cubic-bezier(0.25, 1, 0.5, 1)` (yalnızca `transform` GPU katmanında animasyonlanır, `left`/`width` animasyonlanmaz) .
* **Karanlık temada nasıl yapılır:**
  * Dış ray koyu çökük yüzey (`#0f1014` veya `rgba(255,255,255,0.06)`), aktif hap yükseltilmiş yüzey (`#22242c`) + `inset 0 1px 0 rgba(255,255,255,0.10)` üst ışık çizgisi + `1px solid rgba(255,255,255,0.08)` kenarla belirginleşir .
* **Yaygın ucuz görünme hataları:**
  * Dış köşe `8px` iken iç hapı da `8px` veya `4px` yapıp köşe eğriliklerinin birbirini bozması (eşmerkezli yarıçap ihlali).
  * 5'ten fazla seçeneği veya uzun cümleleri segmente sıkıştırıp metni kestirmek .
  * Kayan hap yerine sadece renk değiştiren düz kutular kullanmak.

---

## Rowl Editörü İçin Uygulanabilir Somut Kurallar (20 Ölçülebilir Kural)

Aşağıdaki kurallar; **C# Avalonia 12** üzerinde masaüstü, tablet ve telefonda çalışan, kod bilmeyen hikâye yazarlarına yönelik **Rowl Engine** editörünün panelleri (*Hiyerarşi, Düğüm Grafiği, Oyun Önizlemesi, Denetçi, Varlıklar, Konsol*) için doğrudan uygulanabilir ve ölçülebilir standartlardır:

1. **Üçlü yükseklik ızgarası:** Tüm Denetçi, Hiyerarşi, Varlıklar ve Konsol araç çubuğu düğmeleri, giriş kutuları ve açılır listeleri yalnızca `28px` (araç çubuğu/kompakt), `32px` (Denetçi standart satırı) veya `36px` (ana eylemler) yüksekliğinde olacak; aynı satırdaki tüm bileşenler birebir aynı yükseklik basamağını kullanacak.
2. **Dokunmatik cihazlarda 44px minimum hedef:** Tablet ve telefon görünümlerinde her düğme, ikon düğmesi, onay kutusu, kaydırıcı tutamacı ve segment bölmesi görsel olarak küçük kalsa bile görünmez temas alanı (`MinWidth="44" MinHeight="44"`) en az `44×44` cihaz-bağımsız piksel olacak.
3. **Eşmerkezli köşe yarıçapı formülü:** Panel ve kart yarıçapları `12px`, standart düğme/giriş/açılır liste `6px`, küçük rozet/onay kutusu/liste öğesi `4px` olacak; iç içe her bileşende `İç Yarıçap = Dış Yarıçap - İç Dolgu` kuralı korunacak (ör. `8px` segment rayında `2px` dolgu varsa aktif hap `6px`).
4. **Karanlık temada saf siyah ve beyaz yasağı:** Tuval ve Düğüm Grafiği arka planı `#000000` yerine `#090a0f`–`#121212` aralığında tutulacak; ana metin `#FFFFFF` yerine `#ededed`–`#f7f8f8` yumuşak kırık beyaz olacak.
5. **Dört basamaklı yüzey merdiveni:** Koyu modda derinlik drop-shadow ile değil ton basamaklamasıyla kurulacak: Tuval `#090a0f` < Panel `#111217` < Kart/Giriş yüzeyi `#161b22` < Yüzen Açılır Liste/Düğüm Menüsü `#1e222b`; her basamakta `1px` `%8–12` beyaz çerçeve yer alacak.
6. **Birincil düğmede üst ışık ve gradyan kuralı:** "Oyunu Oynat" (Oyun Önizlemesi), "Sahne Ekle" ve ana onay düğmelerinde düz renk yerine dikey `180°` gradyan ve üst kenarda `1px` `rgba(255,255,255,0.16)` iç ışık vurgusu kullanılacak.
7. **Basma tepkisi (`0.97` ölçek):** Tüm tıklanabilir düğmeler basılı anda (`:pressed` / `:pointerover` sonrası basış) `160ms` `cubic-bezier(0.23, 1, 0.32, 1)` eğrisiyle `scale(0.97)` ölçeğine inecek; kullanıcı küçülmeyi bariz fark edecek kadar büyütülmeyecek.
8. **Yükleniyor düğmesinde sıfır kayma:** Varlık dışa aktarma veya oyun önizlemesi derleme düğmeleri yüklenirken etiket metni DOM/görsel ağaçtan silinmeyecek (`Opacity="0"` veya görünmez tutulacak), ortasına aynı hizada dönen çember konacak; düğme genişliği `0px` bile oynamayacak.
9. **Sık eylemlerde sıfır açılış gecikmesi:** Hiyerarşi/Varlıklar arama kutusu, düğüm ekleme (`⌘K`) paleti, sekme geçişleri ve Denetçi metin alanları `0ms` giriş animasyonuyla anında açılacak; dekoratif fade/scale gecikmesi konmayacak.
10. **Açılır menü ve bağlam menüsünde kaynak duyarlılık:** Düğüm Grafiği sağ-tık menüsü ve Denetçi Seçim Kutuları `scale(0.95) -> scale(1)` ve `opacity 0 -> 1` geçişini `150ms–200ms` `ease-out` (`cubic-bezier(0.23, 1, 0.32, 1)`) ile açıldığı tetikleyici köşeden yapacak; asla `scale(0)`'dan başlamayacak.
11. **Odak halkası yalnızca klavyede (`FocusVisible`):** Fare/dokunma tıklamasında düğme ve sekmelerde odak çerçevesi çıkmayacak; klavye gezinmesinde `2px` boşluklu `2–3px` marka rengi odak halkası görünecek.
12. **Anlamsal düğme etiketleri ve tehlikeli eylem güvenliği:** "Tamam" / "Gönder" gibi belirsiz etiketler yasaklanacak; tehlikeli düğmeler `Fiil + İsim` ("Düğümü Sil", "Varlığı Kaldır") yapısında kırmızı anlamsal tonda ve devre dışıysa nedenini açıklayan Tooltip ile sunulacak.
13. **Giriş kutularında `blur` anında doğrulama:** Kod bilmeyen yazar Denetçi'ye karakter adı, diyalog metni veya değişken ismi yazarken her tuşta kırmızı hata yakılmayacak; doğrulama alan odağı terk edilince (`LostFocus`) çalışacak ve baştaki/sondaki boşluklar otomatik kırpılacak.
14. **Arama kutularında güvenli iç boşluk ve uyarlanabilir rozet:** Hiyerarşi, Varlıklar ve Konsol arama kutularında sol arama ikonu için en az `36px` sol iç dolgu, sağ temizle (`×`) düğmesi için en az `40px` sağ iç dolgu bırakılacak; `×` düğmesi yalnızca metin varken görünecek ve tablet/telefonda `⌘K` kısayol rozeti gizlenecek.
15. **Seçim vs Segment vs Sekme ayrım kuralı:** İkili anlık açık/kapalı ayarlar (ör. "Daktilo Efekti", "Otomatik Kayıt") için yalnızca **Anahtar (Toggle)**; 2–3 mod seçimi (ör. Oyun Önizlemesi'nde `Masaüstü | Tablet | Telefon` veya Konsol'da `Tümü | Uyarı | Hata`) için **Segment Kontrol**; 4+ görünüm için **Sekmeler**; 4+ sabit değer seçimi için **Seçim Kutusu** kullanılacak.
16. **Sekme başlığında sıfır yazı ağırlığı zıplaması:** Paneller arası geçiş sekmelerinde normal, hover ve seçili durumlar aynı `FontWeight` (`500`) değerini koruyacak; aktif durum yalnızca renk kontrastı ve `2px` yüksekliğinde `200ms` kayan alt çizgiyle gösterilecek.
17. **Kaydırıcılarda affedici sürükleme ve `tabular-nums`:** Denetçi'deki ses seviyesi, bekleme süresi ve saydamlık kaydırıcılarında parmak/imleç ray dışına taşsa bile sürükleme kesilmeyecek, canlı değer `tabular-nums` + birimle (`0.45 sn`, `%80`) ray yanında gösterilecek ve kesin sayı yazılabilmesi için yanında sayısal giriş kutusu bulunacak.
18. **Kaydırıcı sürüklemede `0ms` gecikme:** Kaydırıcı tutamacının imleci/parmağı takip etmesinde CSS/Avalonia konum animasyonu bulunmayacak (`0ms` doğrudan takip); yalnızca hover/focus halka büyümesi `100ms` olacak.
19. **Çoklu seçimde `Indeterminate` disiplini:** Varlıklar veya Hiyerarşi toplu seçimlerinde üst onay kutusu yalnızca alt öğelerin bir kısmı seçiliyken yatay çizgi (`Indeterminate`) gösterecek; tüm alt öğeler seçildiğinde veya temizlendiğinde otomatik güncellenecek.
20. **İkon–metin ve satır aralığı disiplini:** Düğme ve açılır liste satırlarında ikon ile metin arası `28px` boyutta `4px`, `32px` boyutta `6px`, `36px` boyutta `8px` olacak; metinler yazarın kod bilmediği varsayımıyla teknik jargon yerine sade hikâye terimleriyle ("Sahne", "Diyalog", "Koşul", "Değişken") yazılacak.
