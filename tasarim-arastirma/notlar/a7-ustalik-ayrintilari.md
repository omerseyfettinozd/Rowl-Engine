# Arayüzde Ustalık Ayrıntıları: Rowl Engine Editörü İçin Tasarım Araştırması (Görev A7)

Bu rapor; görsel roman ve hikâye oyunu motoru **Rowl Engine**'in kod bilmeyen yazarlara yönelik masaüstü + tablet + telefon (C# Avalonia 12) editörü için arayüz işçiliği, renk, tipografi, ikonografi, hareket, etkileşim durumları ve boş durum standartlarını somut sayılarla derler.

---

## 1. Arayüzde Ustalık Yaklaşımları ve Tasarım Mühendisliği İlkeleri

* **Rauno Freiberg — Görünmez Etkileşim Ayrıntıları ve Fizik:**
  * İyi bir arayüz, dijital öğelere fiziksel dünya yasaları (kütle, sürtünme, momentum) kazandırarak kullanıcının zihninde doğal bir uzantı gibi çalışır ([rauno.me/craft/interaction-design](https://rauno.me/craft/interaction-design)).
  * Kaydırma veya kapatma jestleri (örneğin bir paneli sürükleyip bırakma), hareketi mekanik olarak sıfırlamak yerine parmağın/imlecin **hızını ve açısını (momentum)** korumalıdır ([rauno.me/craft/interaction-design](https://rauno.me/craft/interaction-design)).
  * Tüm geçişler **kesintiye uğrayabilir (interruptible)** olmalıdır; kullanıcı hareketin ortasında fikrini değiştirirse animasyon bitmeyi beklemeden yeni girdi hızını yakalayıp yön değiştirmelidir ([devouringdetails.com](https://devouringdetails.com), [rauno.me/craft/interaction-design](https://rauno.me/craft/interaction-design)).
  * Liste veya tuval sınırına gelindiğinde doğrusal durma yerine, çekildikçe **üstel olarak artan sürtünme** ve bırakıldığında yayla geri dönme (**rubberbanding**) uygulanmalıdır ([rauno.me/craft/interaction-design](https://rauno.me/craft/interaction-design)).

* **Emil Kowalski — Algısal Hız ve Dokunsal Tepki:**
  * Düğme ve etkileşimli öğelerde basılma (`:active`) anında `scale(0.97)` küçülmesi uygulamak, sisteme fiziksel olarak basıldığı hissini verir ([emilkowal.ski/ui/7-practical-animation-tips](https://emilkowal.ski/ui/7-practical-animation-tips)).
  * Açılır öğeler `scale(0)`'dan (hiçlikten) büyütülmemelidir; `0.9` veya `0.93` başlangıç ölçeğinden açılmak doğal hacim hissi yaratır ([emilkowal.ski/ui/7-practical-animation-tips](https://emilkowal.ski/ui/7-practical-animation-tips)).
  * Arayüz giriş/çıkışlarında yavaş başlayan `ease-in` eğrisi arayüzü hantal hissettirdiği için kullanılmamalıdır; bunun yerine hızlı başlayıp yumuşak duran `ease-out` veya özel eğriler seçilmelidir ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations), [animations.dev](https://animations.dev)).

* **Refactoring UI — Karar Yorgunluğunu Kaldıran Kısıtlı Ölçekler:**
  * Gelişigüzel "sihirli sayılar" (`13px`, `17px`) yerine 8pt tabanlı geometrik bir boşluk ölçeği kullanılmalıdır: `4px, 8px, 12px, 16px, 24px, 32px, 48px, 64px, 96px, 128px` ([refactoringui.com](https://refactoringui.com)).
  * Uygulama genelinde font boyutları tam sayı piksel değerleriyle 4–6 adıma kısıtlanmalıdır: `12px, 14px, 16px, 18px, 20px, 24px, 30px, 36px`; hiyerarşi yalnızca boyutla değil, ağırlık (`400, 500, 600, 700`) ve renk tonuyla kurulmalıdır ([refactoringui.com](https://refactoringui.com)).
  * Okunabilirlik için başlık satır yüksekliği `1.0–1.25`, gövde metni satır yüksekliği `1.5–1.75`, ideal satır uzunluğu (measure) `45–75` karakter (`45ch–75ch`) arasında tutulmalıdır ([refactoringui.com](https://refactoringui.com)).
  * Gölgeler tek bir bulanık katman yerine çift katmanlı (yaygın ortam gölgesi + keskin yakın gölge) olarak 3–5 seviyede tanımlanmalıdır; örneğin kartlar için `0 1px 3px 0 rgba(0,0,0,0.1), 0 1px 2px 0 rgba(0,0,0,0.06)`, açılır menüler için `0 4px 6px -1px rgba(0,0,0,0.1), 0 2px 4px -1px rgba(0,0,0,0.06)`, modallar için `0 20px 25px -5px rgba(0,0,0,0.1), 0 10px 10px -5px rgba(0,0,0,0.04)` ([refactoringui.com](https://refactoringui.com)).
  * Kenarlıklar işlemlerin `%95`'inde `1px`, yalnızca aktif/odak durumlarında `2px` olmalıdır; köşe yarıçapı `0px`, `4px/6px`, `8px/12px`, `9999px` seçeneklerinden 2–3 tanesiyle sınırlandırılmalıdır ([refactoringui.com](https://refactoringui.com)).
  * Saf siyah (`#000000`) yerine koyu slate (`#111827`), saf gri (`#808080`) yerine soğuk/sıcak renk alt tonlu gri (`#64748b`) ve her renk ailesi için `50–900` arası 9–10 tonluk ölçek kullanılmalıdır ([refactoringui.com](https://refactoringui.com)).

* **Paco Coursey — Klavye Hızı ve Mikro Detaylar:**
  * Binlerce öğeyi gecikmesiz arayıp çalıştıran birleştirilebilir `⌘K` / `Ctrl+K` komut paleti, güç kullanıcılar ile hızlı eylem arayanlar arasında köprü kurar ([cmdk.paco.me](https://cmdk.paco.me), [github.com/pacocoursey/cmdk](https://github.com/pacocoursey/cmdk)).
  * Açık/koyu tema değişimi sırasında tüm UI geçişleri anlık olarak devre dışı bırakılmalıdır; aksi hâlde farklı öğeler farklı hızlarda renk değiştirip görsel titreme yaratır ([paco.me/writing/disable-theme-transitions](https://paco.me/writing/disable-theme-transitions)).
  * Metin alt çizgileri varsayılan tarayıcı/çerçeve çizgisi yerine taban çizgisi (baseline) boşluğu ve inceliği ayarlanarak karakter alt uzantılarıyla çakışmayacak şekilde işlenmelidir ([paco.me/writing/custom-text-underlines](https://paco.me/writing/custom-text-underlines)).
  * Kullanıcı yazı tipi boyutu tercihlerine saygı için sabit `px` yerine kök ölçeğe bağlı `rem` birimleri tercih edilmelidir ([paco.me/writing/px-vs-rem-in-font-size](https://paco.me/writing/px-vs-rem-in-font-size)).

* **Rasmus Andersson — Ekran Tipografisi Mühendisliği:**
  * UI yazı tipleri küçük piksel boyutlarında (`11px–16px`) açık karakter açıklıkları (open apertures), yüksek x-yüksekliği (tall x-height) ve köşelerde okunurluğu koruyan mürekkep tuzakları (ink traps) barındırmalıdır ([rsms.me/inter/](https://rsms.me/inter/)).
  * Sayısal alanlarda sütun kaymasını önlemek için tabular rakamlar (`tnum`), `0` ve `O` ayrımı için çizgili sıfır (`zero`) ve büyük harf hizası için bağlamsal noktalama (`calt`) aktif edilmelidir ([rsms.me/inter/](https://rsms.me/inter/)).

---

## 2. Renk Sistemleri: Radix Colors, OKLCH ve APCA

### Radix Colors 12 Adımlı Anlamsal Ölçek
Her renk ölçeğinde aynı adım numarası, açık ve koyu temada aynı işlevi üstlenir ([radix-ui.com/colors/docs/palette-composition/understanding-the-scale](https://www.radix-ui.com/colors/docs/palette-composition/understanding-the-scale)):
* **Adım 1–2 (Arka Planlar):** `1` ana uygulama/tuval arka planı; `2` ikincil panel veya zebra satır arka planı.
* **Adım 3–5 (Bileşen Arka Planları):** `3` normal bileşen arka planı (düğme, girdi); `4` hover arka planı; `5` basılı (`active`) veya seçili durum arka planı.
* **Adım 6–8 (Kenarlıklar):** `6` ince ayırıcılar ve panel bölmeleri; `7` etkileşimli bileşen kenarlığı ve odak halkası; `8` hover kenarlığı.
* **Adım 9–10 (Düz Dolgular):** `9` en yüksek saflıktaki ana vurgu dolgusu (birincil düğme, rozet); `10` Adım 9'un hover durumu. *Not:* `Sky, Mint, Lime, Yellow, Amber` gibi yüksek parlaklıktaki ölçeklerde Adım 9–10 üzerinde beyaz değil **koyu metin** kullanılmalıdır ([radix-ui.com/colors/docs/palette-composition/understanding-the-scale](https://www.radix-ui.com/colors/docs/palette-composition/understanding-the-scale)).
* **Adım 11–12 (Metin):** `11` ikincil/düşük kontrastlı metin (Adım 2 arka planı üzerinde en az **APCA Lc 60** garantili); `12` birincil/yüksek kontrastlı metin (Adım 2 üzerinde en az **APCA Lc 90** garantili) ([radix-ui.com/colors/docs/palette-composition/understanding-the-scale](https://www.radix-ui.com/colors/docs/palette-composition/understanding-the-scale)).

### OKLCH Palet Kurma
* **Algısal Eşitlik (`L`):** `L` (Lightness) `0` (`%0` tam siyah) ile `1` (`%100` tam beyaz) arasındadır. HSL'de aynı `L` değerindeki sarı ve mavi çok farklı parlaklıkta görünürken, OKLCH'de aynı `L` değerindeki (örneğin `L = 0.7`) tüm tonlar insan gözüne eşit parlaklıkta görünür ([evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl](https://evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl)).
* **Kroma (`C`) ve Gamut Sınırı:** `C = 0` nötr gridir; standart sRGB ekranlarda doygun tonlar `C ≈ 0.1–0.2` aralığında sRGB sınırına ulaşırken, Display P3 gibi geniş gamutlu ekranlarda `C ≈ 0.37–0.4+` değerine çıkabilir ([oklch.com](https://oklch.com), [evilmartians.com/chronicles/why-oklch-is-future-of-css-colors](https://evilmartians.com/chronicles/why-oklch-is-future-of-css-colors)). Çok tonlu paletlerde bazı düğümlerin "neon" patlamasını önlemek için aynı basamaktaki renklerin `C` değeri eşitlenmeli veya tavanla sınırlandırılmalıdır ([evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl](https://evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl)).
* **Ton Açısı (`H`):** `0°–360°` arası renk çarkıdır (`0°` kırmızı, `120°` yeşil, `240°` mavi) ([evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl](https://evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl)).

### APCA Kontrast Eşikleri
WCAG 2'nin tekdüze `4.5:1` oranı yerine APCA, yazı boyutunu ve ağırlığını birlikte ölçen **Lc (Lightness Contrast, `0` ile `±106`)** değerini kullanır; koyu zeminde açık metin negatif `Lc` üretir ve mutlak değer esas alınır ([apcacontrast.com](https://apcacontrast.com), [git.apcacontrast.com/documentation/APCA_in_a_Nutshell](https://git.apcacontrast.com/documentation/APCA_in_a_Nutshell)):
* **Lc 90 (Tercih edilen gövde metni):** Uzun okuma ve küçük metinler (`≥ 14px` ağırlık `400` veya `≥ 18px` ağırlık `300`). Koyu modda çok iri/kalın başlıklarda göz kamaşmasını (halation) önlemek için üst sınır olarak da önerilir ([apcacontrast.com](https://apcacontrast.com)).
* **Lc 75 (Minimum gövde metni):** Standart paragraf metni alt sınırı (`≥ 18px` ağırlık `400`, `≥ 16px` ağırlık `500` veya `≥ 14px` ağırlık `700`) ([apcacontrast.com](https://apcacontrast.com)).
* **Lc 60 (İkincil / UI metni):** Alt başlıklar, kart etiketleri ve yoğun okunmayan arayüz metinleri (`≥ 24px` ağırlık `400` veya `16–18px` ağırlık `700`) ([git.apcacontrast.com/documentation/APCA_in_a_Nutshell](https://git.apcacontrast.com/documentation/APCA_in_a_Nutshell)).
* **Lc 45 (Büyük başlık ve detaylı ikonlar):** Başlıklar (`≥ 36px` ağırlık `400` veya `≥ 24px` ağırlık `700`) ve ince çizgili büyük piktogramlar ([git.apcacontrast.com/documentation/APCA_in_a_Nutshell](https://git.apcacontrast.com/documentation/APCA_in_a_Nutshell)).
* **Lc 30 (Mutlak minimum metin):** Devre dışı öğeler, yer tutucular (placeholder) ve büyük dolu ikonlar ([apcacontrast.com](https://apcacontrast.com)).
* **Lc 15 (Görünmezlik sınırı):** En az `5px` kalınlıktaki ayırıcılar dışında `Lc 15` altındaki her öğe işlevsel olarak görünmez kabul edilir ([apcacontrast.com](https://apcacontrast.com)).

---

## 3. UI Yazı Tipi Seçimi ve Tipografik Özellikler

Kod bilmeyen bir yazarın hem diyalog yazıp hem düğüm/özellik denetlediği editörde **Türkçe karakter desteği (`Ğ, ğ, Ü, ü, Ş, ş, İ, ı, Ö, ö, Ç, ç`)**, **tabular rakamlar (`tnum`)** ve **optik boyut (`opsz`)** kritik önem taşır:

| Yazı Tipi | Türkçe Desteği | Tabular Rakam (`tnum`) | Optik Boyut (`opsz`) / Alt Aile | Editördeki Konumu |
| :--- | :--- | :--- | :--- | :--- |
| **Inter** ([rsms.me/inter/](https://rsms.me/inter/)) | Tam | Var (`tnum`) | **Var (`opsz` ekseni)** (`11–16px` text / başlık display) | Referans UI yazı tipi; küçük panel etiketlerinde çok net |
| **Geist** ([vercel.com/font](https://vercel.com/font)) | Tam | **Var (OS/2 düzeyinde varsayılan)** | Ayrı `opsz` ekseni yok; `12–14px` ile `72px+` ölçek uyarlı | Teknik ama modern; Denetçi ve Konsol'da sıfır ayar gerektirir |
| **IBM Plex Sans** ([ibm.com/plex/](https://www.ibm.com/plex/)) | Tam (100+ dil) | Var (`tnum`) | **Var (Ayrı *Text* alt ailesi)** | Uzun okuma ve yapılandırılmış paneller (Hiyerarşi, Denetçi) için güçlü |
| **Instrument Sans** ([fonts.google.com/specimen/Instrument+Sans](https://fonts.google.com/specimen/Instrument+Sans)) | Tam | Var (`tnum`) | Yok (`wght 400–700`, `wdth 75–100` eksenleri var) | Sıkı, editoryal başlık ve düğüm kartları için uygun |
| **Manrope** ([fonts.google.com/specimen/Manrope](https://fonts.google.com/specimen/Manrope)) | Tam | Var (`tnum`) | Yok (`ExtraLight–ExtraBold`) | Yarı geometrik, yumuşak ve yazar dostu |
| **Figtree** ([fonts.google.com/specimen/Figtree](https://fonts.google.com/specimen/Figtree)) | Tam (280+ dil) | Var (`tnum`) | Yok (`300–900` ağırlık) | Samimi ve temiz; kod bilmeyen yazarlara sıcak arayüz |

* **Tabular Rakam Zorunluluğu:** Denetçi'deki koordinat/süre alanları, Oyun Önizlemesi zamanlayıcıları ve Konsol satır/zaman damgalarında rakam değişirken yatay titreşimi önlemek için `tnum` kullanılmalıdır ([rsms.me/inter/](https://rsms.me/inter/)).
* **Optik Boyut Kuralı:** `11px–14px` arası panel/rozet etiketleri için ya `opsz` destekli Inter ya da küçük boyutlara özel tasarlanmış **IBM Plex Sans Text** / **Geist** kullanılmalıdır ([rsms.me/inter/](https://rsms.me/inter/), [ibm.com/plex/](https://www.ibm.com/plex/), [vercel.com/font](https://vercel.com/font)).

---

## 4. İkon Setleri ve Tutarlılık Kuralları

| İkon Seti | İkon Sayısı | Izgara | Varsayılan Çizgi Kalınlığı | Özelleştirme / Ağırlık Modeli |
| :--- | :--- | :--- | :--- | :--- |
| **Lucide** ([lucide.dev](https://lucide.dev)) | ~1.500+ | `24×24px` | `2px` | `stroke-width` ile değiştirilebilir; yuvarlak uç/birleşim |
| **Tabler** ([tabler.io/icons](https://tabler.io/icons)) | ~6.800+ | `24×24px` | `2px` | `1, 1.5, 2, 2.5px` kalınlık seçenekleri |
| **Phosphor** ([phosphoricons.com](https://phosphoricons.com)) | ~1.200+ | `256×256px` (`16×16` oranlı) | Ağırlığa bağlı | 6 sabit stil: `Thin, Light, Regular, Bold, Fill, Duotone` |
| **Iconoir** ([iconoir.com](https://iconoir.com)) | ~1.600+ | `24×24px` | `1.5px` | CSS/sağlayıcı ile kalınlık ayarlanabilir |

* **Set Karıştırma Yasağı:** `1.5px` çizgili Iconoir ile `2px` çizgili Lucide veya Tabler aynı ekranda karıştırılmamalıdır ([iconoir.com](https://iconoir.com), [lucide.dev](https://lucide.dev)).
* **Geometrik ve Optik Kurallar (Lucide Standardı):** Tüm ikonlar `24×24px` tuvalde kenarlardan en az `1px` güvenli boşluk bırakılarak tasarlanmalı; `stroke-linecap="round"` ve `stroke-linejoin="round"` kullanılmalı; iç öğeler arası boşluk en az `2px` olmalı; `≥ 8px` köşelerde `2px`, `< 8px` köşelerde `1px` köşe yarıçapı uygulanmalıdır ([lucide.dev](https://lucide.dev)).
* **Seçili/Aktif Durum Ayrımı:** Seçili sekme veya aktif araç için yalnızca renk değiştirmek yerine dolu (`Fill`) veya çift tonlu (`Duotone`) varyant sunan **Phosphor** ya da tek çizgi kalınlığına kilitli **Lucide** seçilmelidir ([phosphoricons.com](https://phosphoricons.com), [lucide.dev](https://lucide.dev)).

---

## 5. Hareket Süreleri ve Eğrileri

* **Süre Sınırları:**
  * Mikro etkileşimler (düğme basma, anahtar/toggle, onay kutusu): **100–150 ms** ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
  * Standart arayüz öğeleri (tooltip, açılır menü, popover, bağlam menüsü): **150–250 ms** ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
  * Büyük paneller (modal, yan çekmece, komut paleti): **200–300 ms**; mobil tam ekran sayfalarda en fazla **500 ms** ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
  * Genel tavan: Editör içi neredeyse tüm arayüz geçişleri **300 ms altında** tutulmalıdır ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
* **Somut Eğri (Easing) Token'ları:**
  * Girişler ve hızlı tepki (tooltip, menü, modal açılışı): `cubic-bezier(0.23, 1, 0.32, 1)` ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
  * Ekran içi konum/boyut değişimi (panel kaydırma, sekme göstergesi): `cubic-bezier(0.77, 0, 0.175, 1)` ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
  * Çekmece / alt sayfa (tablet ve telefon sheet): `cubic-bezier(0.32, 0.72, 0, 1)` ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
* **Yay (Spring) Parametreleri:** Standart arayüzde **bounce = 0** (sıçramasız) varsayılan olmalıdır; sürükle-bırak gibi fiziksel jestlerde `duration: 0.5, bounce: 0.2` (aralık `0.1–0.3`) veya `mass: 1, stiffness: 100, damping: 10` kullanılır ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).

---

## 6. Hover, Focus ve Pressed Durumları + Çoklu Cihaz Hedef Boyutları

* **Etkileşimli Hedef Boyutları:**
  * WCAG 2.2 AA yasal alt sınır: **24 × 24 CSS px** ([w3.org/WAI/WCAG22/Understanding/target-size-minimum.html](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)).
  * Apple iOS/iPadOS standardı: **44 × 44 pt** ([developer.apple.com/design/human-interface-guidelines/accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility)).
  * Material Design 3 standardı: **48 × 48 dp** ve komşu hedefler arası en az **8px** boşluk ([m3.material.io/foundations/designing/structure](https://m3.material.io/foundations/designing/structure)).
  * İkon `16–20px` kalsa dahi, tıklama/dokunma alanı dış boşlukla (`margin`) değil iç dolguyla (`padding`) `44–48px`'e tamamlanmalıdır ([w3.org/WAI/WCAG22/Understanding/target-size-minimum.html](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)).
* **Durum Katmanı (State Layer) Opaklıkları (Material Design 3):**
  * **Hover:** `%8` (`0.08`) içerik rengi katmanı ([m3.material.io/foundations/interaction/states](https://m3.material.io/foundations/interaction/states)).
  * **Focus:** `%10` (`0.10`) içerik rengi katmanı ([m3.material.io/foundations/interaction/states](https://m3.material.io/foundations/interaction/states)).
  * **Pressed (Basılı):** `%10` (`0.10`) katman + `scale(0.96–0.97)` küçülme ([m3.material.io/foundations/interaction/states](https://m3.material.io/foundations/interaction/states), [emilkowal.ski/ui/7-practical-animation-tips](https://emilkowal.ski/ui/7-practical-animation-tips)).
  * **Dragged (Sürüklenen):** `%16` (`0.16`) katman ([m3.material.io/foundations/interaction/states](https://m3.material.io/foundations/interaction/states)).
* **Cihaz Ayrımı ve Odak Halkası:**
  * Dokunmatik cihazlarda "yapışkan hover" hatasını önlemek için hover efektleri yalnızca ince işaretçi/fare ortamına (`hover: hover`) sınırlandırılmalıdır ([m3.material.io/foundations/interaction/states](https://m3.material.io/foundations/interaction/states)).
  * Klavye odağı (`:focus-visible` karşılığı) fare tıklamalarında çıkmamalı, yalnızca klavye/erişilebilirlik gezinmesinde arka planla en az **3:1** kontrastlı `2–3px` dış halka göstermelidir ([w3.org/WAI/WCAG22/Understanding/target-size-minimum.html](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)).

---

## 7. Boş Durumlar ve Mikro Metin (Kod Bilmeyen Yazar Odaklı)

Nielsen Norman Group'un karmaşık uygulama boş durum yönergelerine göre ([nngroup.com/articles/empty-state-interface-design/](https://www.nngroup.com/articles/empty-state-interface-design/)):
* **Neden Boş Olduğunu Açıkla:** *"Veri yok"* veya *"Hiçbir şey bulunamadı"* gibi belirsiz ifadeler yasaklanmalı; örneğin *"‘Orman’ aramasıyla eşleşen sahne bulunamadı"* gibi tam bağlam verilmelidir ([nngroup.com/articles/empty-state-interface-design/](https://www.nngroup.com/articles/empty-state-interface-design/)).
* **Geleceği Öğret (Eğitici Mikro Metin):** Alan dolduğunda orada ne görüleceği 1–2 sade cümleyle anlatılmalıdır; teknik terimler (*null, exception, prefab, node graph*) yerine yazarın dili (*sahne, konuşma, karakter, arka plan*) kullanılmalıdır ([nngroup.com/articles/empty-state-interface-design/](https://www.nngroup.com/articles/empty-state-interface-design/)).
* **Tek Birincil Eylem:** Boş durumda eşit ağırlıklı çoklu düğme yerine **1 adet net fiil içeren birincil düğme** (örneğin *"İlk sahneyi ekle"*, *"Görsel veya ses yükle"*) sunulmalı; örnek proje yükleme veya rehber gibi ikincil yollar sade metin bağlantısı olarak bırakılmalıdır ([nngroup.com/articles/empty-state-interface-design/](https://www.nngroup.com/articles/empty-state-interface-design/)).
* **Arama/Hata Durumunda Mizah Yasağı:** Yazar bir sahneyi veya varlığı arayıp bulamadığında şaka ya da süslü yapay zekâ dili kullanılmamalı; sakin, doğrudan ve çözüm odaklı kalınmalıdır ([nngroup.com/articles/empty-state-interface-design/](https://www.nngroup.com/articles/empty-state-interface-design/)).

---

## Rowl editörü için uygulanabilir 15-25 somut kural

Aşağıdaki **20 ölçülebilir kural**, C# Avalonia 12 üzerinde çalışan masaüstü + tablet + telefon Rowl Engine editörünün 6 paneli (**Hiyerarşi, Düğüm grafiği, Oyun önizlemesi, Denetçi, Varlıklar, Konsol**) için doğrudan uygulanacak şekilde tanımlanmıştır:

1. **OKLCH Kroma Tavanı:** Açık ve koyu tema yüzeylerinde nötr zeminler `C ≤ 0.015` değerinde tutulacak; Düğüm grafiği kategorileri (Diyalog, Seçim, Koşul, Ses) aynı basamakta `C ≤ 0.14` ve eşit `L` değeriyle tanımlanarak "neon AI slop" görüntüsü engellenecektir ([evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl](https://evilmartians.com/chronicles/oklch-in-css-why-quit-rgb-hsl)).
2. **12 Adımlı Anlamsal Renk Eşlemesi:** Tüm panellerde arka planlar Adım `1–2`, etkileşimli satırlar Adım `3–5`, panel/düğüm kenarlıkları Adım `6–8`, ana eylem düğmeleri Adım `9–10`, ikincil ve birincil metinler Adım `11–12` token'larından beslenecektir ([radix-ui.com/colors/docs/palette-composition/understanding-the-scale](https://www.radix-ui.com/colors/docs/palette-composition/understanding-the-scale)).
3. **APCA Zorunlu Kontrast Kapıları:** Denetçi etiketleri ve Hiyerarşi ağaç metinleri Adım 2 zemin üzerinde en az **APCA Lc 75** (`14px` kalın veya `16px` normal); ana başlık ve diyalog metinleri en az **Lc 90**; pasif/ipucu metinleri en az **Lc 30**; ayırıcı çizgiler ise `≥ Lc 15` olacaktır ([apcacontrast.com](https://apcacontrast.com)).
4. **Sıfır Saf Siyah ve Saf Gri:** Koyu temada `#000000` ve nötr `#808080` tamamen yasaklanacak; zeminler hafif soğuk veya sıcak alt tonlu (`C = 0.008–0.015`) koyu slate tonlarından üretilecektir ([refactoringui.com](https://refactoringui.com)).
5. **Türkçe ve Tabular Tipografi Standardı:** Editör arayüzünde yalnızca tam Türkçe (`ğ, ü, ş, ı, İ, ö, ç`) destekli ve tabular rakamlı (`tnum`) **Inter** (`opsz` aktif) veya **Geist** kullanılacak; Konsol zaman damgaları, Oyun önizlemesi sayaçları ve Denetçi sayısal kutularında `tnum` zorunlu tutulacaktır ([rsms.me/inter/](https://rsms.me/inter/), [vercel.com/font](https://vercel.com/font)).
6. **Kısıtlı 6 Adımlı Yazı Boyutu Ölçeği:** Tüm editör arayüzü yalnızca `12px, 14px, 16px, 18px, 24px, 30px` boyutlarını kullanacak; `13px` veya `15px` gibi ara değerler derleme/tasarım denetiminde yasaklanacaktır ([refactoringui.com](https://refactoringui.com)).
7. **Okunabilir Diyalog ve Denetçi Satırları:** Düğüm grafiği içindeki diyalog metin kutularında satır yüksekliği `1.5–1.6`, maksimum satır genişliği `45ch–65ch`, başlık satır yüksekliği `1.15–1.25` olarak sabitlenecektir ([refactoringui.com](https://refactoringui.com)).
8. **8pt Tabanlı Boşluk Ölçeği:** Avalonia `Margin` ve `Padding` değerleri yalnızca `4, 8, 12, 16, 24, 32, 48` px/dp adımlarından seçilecek; komşu etkileşimli öğeler arası boşluk en az `8px` olacaktır ([refactoringui.com](https://refactoringui.com), [m3.material.io/foundations/designing/structure](https://m3.material.io/foundations/designing/structure)).
9. **Tek İkon Seti ve Çizgi Kalınlığı Kilidi:** Tüm 6 panelde yalnızca **Lucide** (`24×24px` ızgara, `2px` veya tüm uygulamada tekdüze `1.75px` çizgi, `round` uç) veya yalnızca **Phosphor** kullanılacak; `1.5px` ve `2px` setler asla yan yana getirilmeyecektir ([lucide.dev](https://lucide.dev), [phosphoricons.com](https://phosphoricons.com)).
10. **Kenarlık ve Köşe Yarıçapı Disiplini:** Panel ayırıcıları ve düğüm kartı kenarlıkları standartta `1px`, seçili düğümde `2px` olacak; köşe yarıçapları yalnızca `4px` (girdiler/düğmeler), `8px` (düğüm kartları/paneller) ve `9999px` (durum rozetleri) ile sınırlandırılacaktır ([refactoringui.com](https://refactoringui.com)).
11. **Çok Katmanlı Yükselti (Elevation) Ölçeği:** Düğüm kartları Seviye 1, açılır menüler/tooltip'ler Seviye 2, modal ve komut paleti Seviye 3 çift katmanlı gölge token'ını kullanacak; düz, tek katmanlı siyah gölge uygulanmayacaktır ([refactoringui.com](https://refactoringui.com)).
12. **Masaüstü + Tablet + Telefon Dokunma Hedefi:** Tablet ve telefon görünümlerinde tüm araç çubuğu düğmeleri, düğüm bağlantı portları ve Hiyerarşi satırları görsel ikonu küçültmeden `padding` ile en az **44 × 44 pt / 48 × 48 dp** tıklama/dokunma alanına sahip olacak; masaüstünde yoğun araç çubukları dahi **24 × 24 px** WCAG 2.2 sınırının altına düşmeyecektir ([developer.apple.com/design/human-interface-guidelines/accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility), [m3.material.io/foundations/designing/structure](https://m3.material.io/foundations/designing/structure), [w3.org/WAI/WCAG22/Understanding/target-size-minimum.html](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)).
13. **Yapışkan Hover Önleme:** Hover vurguları (`%8` state layer veya Adım 4 arka plan) yalnızca fare/ince işaretçi algılandığında uygulanacak, dokunmatik ekranlarda takılı kalmayacaktır ([m3.material.io/foundations/interaction/states](https://m3.material.io/foundations/interaction/states)).
14. **Basılı (Pressed) ve Odak (Focus-Visible) Tepkisi:** Her tıklanabilir düğme ve düğüm eylemi basılma anında **100–120 ms** içinde `scale(0.97)` + `%10` state layer uygulayacak; klavye gezinmesinde yalnızca odak halkası görünür olduğunda `2px` kalınlığında, en az `3:1` kontrastlı Adım 7 odak halkası çizilecektir ([emilkowal.ski/ui/7-practical-animation-tips](https://emilkowal.ski/ui/7-practical-animation-tips), [m3.material.io/foundations/interaction/states](https://m3.material.io/foundations/interaction/states), [radix-ui.com/colors/docs/palette-composition/understanding-the-scale](https://www.radix-ui.com/colors/docs/palette-composition/understanding-the-scale)).
15. **300 ms Altı Hareket Bütçesi ve Özel Eğriler:** Tooltip/açılır menüler **150–200 ms**, modal ve yan çekmeceler **220–280 ms** sürecek ve varsayılan olarak `cubic-bezier(0.23, 1, 0.32, 1)` kullanacaktır; `ease-in` eğrisi ve `bounce > 0` varsayılanı tüm editörde yasaklanacaktır ([emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
16. **Kesintiye Uğrayabilen Düğüm Grafiği ve Çekmece Fiziği:** Mobil/tablet alt çekmeceleri (`cubic-bezier(0.32, 0.72, 0, 1)`, en fazla `450–500 ms`) ve Düğüm grafiği pan/zoom jestleri momentum koruyacak, yarıda dokunulduğunda animasyon bitmesini beklemeden anında yeni yöne geçecektir ([rauno.me/craft/interaction-design](https://rauno.me/craft/interaction-design), [emilkowal.ski/great-animations](https://emilkowal.ski/great-animations)).
17. **Tema Geçişinde Titreme Sıfırlama:** Açık/koyu tema değiştirildiğinde tüm stil geçiş animasyonları geçici olarak kapatılarak tüm panellerin tek karede senkronize güncellenmesi sağlanacaktır ([paco.me/writing/disable-theme-transitions](https://paco.me/writing/disable-theme-transitions)).
18. **Ölçeksiz Açılış Yasağı (Scale Floor 0.92):** Bağlam menüleri, düğüm ekleme popover'ı ve komut paleti `scale(0)` yerine `scale(0.92)` başlangıç değerinden açılacaktır ([emilkowal.ski/ui/7-practical-animation-tips](https://emilkowal.ski/ui/7-practical-animation-tips)).
19. **Kod Bilmeyen Yazar İçin Eylem Odaklı Boş Durumlar:** Hiyerarşi, Düğüm grafiği, Varlıklar ve Konsol boş olduğunda teknik hata metni yerine (a) durum başlığı, (b) orada ne görüneceğini anlatan 1 cümle ve (c) tek bir fiil odaklı birincil düğme (*"İlk sahneyi ekle"*, *"Görsel veya ses yükle"*) gösterilecek; Konsol boşken *"Sorun yok — hikâyeniz hatasız çalışıyor"* mesajı verilecektir ([nngroup.com/articles/empty-state-interface-design/](https://www.nngroup.com/articles/empty-state-interface-design/)).
20. **Tek Komut Paleti (`Ctrl/Cmd + K`) ile Karmaşıklığı Gizleme:** Kod bilmeyen yazarın Denetçi ve menü katmanlarında kaybolmaması için sahne oluşturma, karakter ekleme ve oyun önizlemesi başlatma işlemleri tek bir `Ctrl/Cmd + K` komut paletinden anında aranabilir olacaktır ([cmdk.paco.me](https://cmdk.paco.me)).
