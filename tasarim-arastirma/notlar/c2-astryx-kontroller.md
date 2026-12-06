# Meta Astryx Bileşen Şartnameleri — Kontrol Araştırma Raporu (Rowl Engine Bağlamı)

> **Kapsam ve Şeffaflık Notu:** Bu rapor yalnızca `docs/specs/components/` altındaki `Button`, `IconButton`, `Switch`, `TextInput`, `SegmentedControl`, `Toolbar` ve `SideNav` klasörlerindeki `.spec.md` dosyalarından derlenmiştir. Bu şartnameler bileşenlerin davranış, geometri ve durum sözleşmelerini tanımlar; bazı kesin piksel/renk/yarıçap değerlerini tema dosyalarına veya paylaşılan mimari kayıtlara devrettiği yerlerde (ör. `sm`/`lg` düğme piksel yükseklikleri veya kesin `--radius-*` değerleri), yalnızca okunan dosyalarda geçen sayılar ve token adları verilmiş, olmayan değerler tahmin edilmemiştir.

---

## 1. Button (`docs/specs/components/Button/Button.spec.md`)

### Varyantlar
- **Kapalı varyant kümesi:** `primary`, `secondary` (varsayılan), `ghost`, `destructive`; ayrıca modül genişletmesiyle (`ButtonVariantMap`) özel varyant adları eklenebilir (`docs/specs/components/Button/Button.spec.md` — Public concepts, FR14).
- **`primary`:** Vurgu dolgusu (`--color-accent`) ve üstü metin (`--color-on-accent`). İçindeki nötr bir `Badge` kontrastı korumak için renk çiftini ters çevirir (`--color-on-accent` dolgu, `--color-accent` metin) (`docs/specs/components/Button/Button.spec.md` — FR2, Design relationships).
- **`secondary` (varsayılan):** Nötr dolgu ve birincil metin (`docs/specs/components/Button/Button.spec.md` — Design relationships).
- **`ghost`:** Saydam dolgu, birincil metin; kenar telafisi işaretçisi (`edge-compensation marker`) taşır ki kapsayıcı kenarına sıfır hizalanabilsin (`docs/specs/components/Button/Button.spec.md` — FR16, Design relationships).
- **`destructive`:** Hata dolgusu (`--color-error`), üstü metin (`--color-on-error`), hata renkli odak halkası; içindeki nötr `Badge` de rengi ters çevirir (`--color-on-error` dolgu, `--color-error` metin) (`docs/specs/components/Button/Button.spec.md` — FR2, ORD5, AR3, Design relationships).
- **Yükselti (`elevation`) varyantı:** `none` (varsayılan), `low`, `med`, `high`. Yalnız tekil (`standalone`) düğmede gölge tokenı boyar; `ButtonGroup` içinde her zaman `none` olur ve gölge çizmez (`docs/specs/components/Button/Button.spec.md` — Public concepts, FR13).

### Boyutlar (px), Dolgu / Boşluk ve Köşe Yarıçapı
- **Boyut seçenekleri:** `sm`, `md` (en yakın boyut sağlayıcıdan miras alınır, yoksa varsayılan `md`), `lg` (`docs/specs/components/Button/Button.spec.md` — Public concepts, FR4, ORD1).
- **Minimum yükseklik:** Her düğme en az `28 CSS px` yüksekliğindedir (çağrıcı özel `height` vermedikçe) (`docs/specs/components/Button/Button.spec.md` — AR6).
- **Kayıtlarda geçen kesin yükseklik ölçüleri:**
  - Varsayılan kök ve metin boyutunda `md` düğme yüksekliği `32 px`'tir (`md` ikon-sadece düğme `32 × 32 px`) (`docs/specs/components/Button/Button.spec.md` — Current-state impact).
  - Kök yazı tipi boyutu `%310` iken etiketli `md` düğme `62 px` yüksekliğe büyür; metin boyutu `%200` (`16 px` kök üzerinde `40 px` satır) iken etiketli `md` düğme `40 px` yüksekliğe büyür (`docs/specs/components/Button/Button.spec.md` — Current-state impact).
  - Yükseklik kuralı: Çözümlenen eleman boyutu (`element size`) veya etiket satır yüksekliğinden hangisi büyükse o alınır (`docs/specs/components/Button/Button.spec.md` — FR4). (`sm` ve `lg` için kesin px değerleri bu `.spec.md` dosyasında açıkça yazmaz, paylaşılan element boyutundan gelir.)
- **Genişlik ve daralma:**
  - Etiketli düğme içeriğe göre boyutlanır (veya `width` ile piksel/uzunluk alır); tek satır kalır, kapsayıcısını aşmaz ve sığmazsa etiketi `ellipsis` (`...`) ile keser (`docs/specs/components/Button/Button.spec.md` — Public concepts, FR5).
  - Kalabalık bir satırda daralırken en fazla toplam `24 CSS px` yatay dolgusuna (`inline padding`) kadar sıkışabilir (`docs/specs/components/Button/Button.spec.md` — AR6).
  - İkon-sadece (`isIconOnly`) düğme varsayılan `--button-icon-only-aspect` (`1 / 1`, kare) oranındadır, dolgusu yoktur (`with no padding`), genişliği yüksekliğini izler, satırda daralmaz ve kapsayıcı genişliğiyle kırpılmaz (`docs/specs/components/Button/Button.spec.md` — FR4, FR5).
- **Köşe yarıçapı:** Kesin piksel değeri bu dosyada belirtilmez; `button` tema hedefi üzerinden tema tarafından kontrol edilir (`docs/specs/components/Button/Button.spec.md` — AV1).

### Tüm Durumlar ve Değişen Değerler
- **Dinlenme (At rest):** Varyant dolgusu ve metin rengi; tekilse `elevation` gölgesi; kök `data-variant`, `data-size`, `data-elevation` yansıtır (`docs/specs/components/Button/Button.spec.md` — FR13, FR14). Zorlanmış renkler (`forced-colors`) modunda dolu varyantlar `1 px` sistem kenarlığı alır (`ButtonText`, `destructive` için `CanvasText`); `ghost` kenarlıksız kalır (`docs/specs/components/Button/Button.spec.md` — AR7).
- **Üzerine gelme (Hover):** Yalnız hover destekli işaretçilerde paylaşılan etkileşim katmanı (`shared interaction overlay`) boyanır; geçiş `fast` sürelidir (reduced motion'da anlık) (`docs/specs/components/Button/Button.spec.md` — FR15). *(Kayıtlı kontrast açığı: koyu aksan üzerinde hover katmanında metin kontrastı `4.35:1`'dir, `4.5:1` altındadır — `docs/specs/components/Button/Button.spec.md` — AR7 sonrası not).*
- **Basılı (Pressed):**
  - **Katman ve zamanlama:** Fare ve kalemde paylaşılan basılı katman anında boyanır *(mevcut kodda `:active` ile; hedef press controller)* (`docs/specs/components/Button/Button.spec.md` — FR15, Current-state impact). *(Kayıtlı kontrast açığı: koyu aksanda basılı katman kontrastı `4.02:1` — AR7 sonrası not).* Parmakta (`coarse pointer`) basılı katman düğmenin kendi `::before` sözde öğesinde boyanır ve bırakılınca temanın çıkış hareket tokenlarıyla (`--duration-exit`, `--ease-exit`) sönerek kaybolur (`docs/specs/components/Button/Button.spec.md` — FR15). Dokunma hedef bandı (`touch band`) içerik sarmalayıcısının `::after`'ında taşınır (`docs/specs/components/Button/Button.spec.md` — Ownership, Verification map).
  - **Ölçek (`scale`):** Tekil düğme fare basışında veya dokunma basışı aktifken `0.98` ölçeğine iner (`fast` geçiş); `reduced-motion` açıksa ASLA küçülmez (`none` veya `scale(1)`), anında geçiş yapar (`docs/specs/components/Button/Button.spec.md` — FR15, Verification map). `ButtonGroup` içinde basma ölçeği uygulanmaz (`docs/specs/components/Button/Button.spec.md` — FR15).
- **Odak (Focus):** Klavye odağında `--button-focus-offset` mesafesinde paylaşılan odak halkası görünür; `destructive` varyantta halka hata rengindedir (`docs/specs/components/Button/Button.spec.md` — ORD5, AR3). Etiketi kesilmiş (`...`) ve kendi tooltip'i olmayan düğmede **yalnızca klavye odağında** (hover veya dokunmada değil) tam etiketi gösteren tooltip anında açılır; `Escape` veya odak kaybı kapatır (`docs/specs/components/Button/Button.spec.md` — FR18).
- **Devre dışı (Disabled):** Nativ `disabled` niteliği ASLA kullanılmaz; `aria-disabled="true"` ile Tab sırasındaki yerini ve odağını korur, yarım opaklık (`half opacity`) alır, hover/press katmanı ve `0.98` ölçek göstermez, `onClick`/`clickAction` çalıştırmaz (`docs/specs/components/Button/Button.spec.md` — FR10, FR15, AR5). `href` varsa link olmaktan çıkıp `<button>` olarak render edilir (`docs/specs/components/Button/Button.spec.md` — FR11).
- **Yükleniyor / Meşgul (Pending / Loading / Busy-only):**
  - Dış boyut ASLA değişmez; tam opaklık (`full opacity`) korunur; Tab odağı korunur; `aria-busy="true"` ve (kesilebilir değilse) `aria-disabled="true"` atanır (`docs/specs/components/Button/Button.spec.md` — FR8, FR9).
  - Düğmenin metin rengini alan içerik, yerini koruyarak `transparent` yapılır ve yardımcı teknolojiden gizlenir; ortada miras alınan önplan renginde küçük bir `Spinner` gösterilir (`docs/specs/components/Button/Button.spec.md` — FR8). *(Açık/gap: `Badge` gibi kendi rengini boyayan `endContent` görünür kalır — FR8).*
  - Zamanlama: Kesilebilir olmayan doğrudan `isLoading` durumunda içerik gizleme ve Spinner anında olur. `clickAction` beklerken veya `isInterruptible` açıkken, hızlı işlemlerin titreşim/yanıp sönme yaratmaması için **orta hareket gecikmesi (`medium motion delay`)** beklenir, ardından Spinner `fast` sürede soluklaşarak açılır. `reduced-motion` altında gecikme yoktur (ince işaretçide anında görünmesi şarttır; mevcut kodda `fast` fade açık/gap olarak kayıtlıdır) (`docs/specs/components/Button/Button.spec.md` — FR8, Current-state impact).

### Basma (Press) Davranışı
- Tıklamada önce `onClick` çalışır; `preventDefault()` çağrılmazsa `clickAction` çalışır ve promise sonuçlanana dek düğme meşgul olur (`docs/specs/components/Button/Button.spec.md` — FR6).
- **Çift tıklama koruması:** `isInterruptible` kapalıysa, bekleyen bir `clickAction` sürerken ikinci aktivasyon (aynı kare/tick çift tıklama dahil) yoksayılır (`docs/specs/components/Button/Button.spec.md` — FR7).
- **Açılır pencere / Popover çapa koruması:** Düğmenin kendi açılır menüsü açıksa (`aria-haspopup` + `aria-expanded="true"`) veya açık bir popover bu düğmeyi ayrı çapa (`anchorRef`) olarak kullanıyorsa basış düğmeyi `0.98` ölçeklemez; var olan ölçek anında biter ki açılır pencere yerinden kaymasın (`docs/specs/components/Button/Button.spec.md` — FR15, FR19, DEC-1).

### Odak Halkası ve İkon Yerleşimi
- **Odak halkası:** Yalnız klavye odağında görünür; `--button-focus-offset` dış boşluğu; `destructive` için hata rengi (`docs/specs/components/Button/Button.spec.md` — ORD5, AR3).
- **İkon yerleşimi:** Soldan sağa (mantıksal başlangıçtan sona): `icon` -> etiket metni -> `endContent`. İkon boyutu belirtilmemişse `sm` ve `md` düğmelerde `sm`, `lg` düğmede `md` olur (`docs/specs/components/Button/Button.spec.md` — FR2, FR3).

### Erişilebilirlik Kuralları
- Her düğmenin erişilebilir adı olmak zorundadır (ORD4: ikon-sadece, meşgul etiketli veya özel `children` durumunda `label` -> `aria-label` olur; aksi halde çağrıcı `aria-label` veya içerik metni kullanılır; dekoratif ikon isme eklenmez) (`docs/specs/components/Button/Button.spec.md` — ORD4, AR1).
- `tooltip` `aria-describedby` ile bağlanır, fakat tooltip metni kırpılmış olarak düğmenin adıyla birebir aynıysa çift okunmaması için `aria-describedby` listesine eklenmez (`docs/specs/components/Button/Button.spec.md` — FR12, FR18).
- Yükleme duyurusu için kalıcı, gizli `role="status"` `aria-live="polite"` bölgesi vardır; düğme ilk render'da zaten yükleniyorsa metin bir animasyon karesi (`one animation frame`) ertelenir (`docs/specs/components/Button/Button.spec.md` — AR4, PR1).
- En küçük düğme `28 CSS px` ve daralma tabanı `24 CSS px` ile WCAG 2.5.8 `24 × 24` eşiğini karşılar (`docs/specs/components/Button/Button.spec.md` — AR6).

### "Yapma" Listesi
- Nativ `disabled` niteliği kullanıp düğmeyi Tab sırasından çıkarma; `aria-disabled="true"` ile ulaşılabilir bırak (`docs/specs/components/Button/Button.spec.md` — FR10, AR5).
- Yüklenirken düğmenin genişliğini/yüksekliğini değiştirme veya odağı düşürme (`docs/specs/components/Button/Button.spec.md` — FR8, FR9).
- Kısa süren bir işlemde Spinner'ı hemen gösterip görsel flaş yaratma (`medium motion delay` bekle) (`docs/specs/components/Button/Button.spec.md` — FR8).
- Açık bir popover'ın bağlı olduğu düğmeyi veya `ButtonGroup` üyesini ya da `reduced-motion` altındaki düğmeyi `0.98` küçültme (`docs/specs/components/Button/Button.spec.md` — FR15, FR19).
- İkonu erişilebilir adın yerine koyma veya aynı metni hem `aria-label` hem `aria-describedby` olarak okutma (`docs/specs/components/Button/Button.spec.md` — FR12, AR1).
- Parmak basışının `::before` katmanıyla çakışacak süslemeleri kök `::before`'a koyma (çocuk elemana koy) (`docs/specs/components/Button/Button.spec.md` — FR15).
- Düğme sarmalayıcısında `display: contents` kullanıp WebKit'te erişilebilir ismi kaybetme (`docs/specs/components/Button/Button.spec.md` — Open questions).

### Bir Düğmeyi Premium Yapan İnce Ayrıntılar (Button + Diğer Kontrollerden Sentez)
- **Zıplamayan Yükleme (Layout Stability):** Metin DOM'dan silinmez; yerini koruyarak saydam (`transparent`) olur ve `Spinner` tam merkeze biner. Düğme genişleyip daralmaz (`docs/specs/components/Button/Button.spec.md` — FR8).
- **Gecikmeli Spinner (Anti-Flicker):** Kullanıcı kaynaklı bir `clickAction` 100–200 ms içinde bitiyorsa boşuna dönen bir çark gösterip göz yormaz; yalnız `medium motion delay` aşılırsa `fast` fade ile belirir (`docs/specs/components/Button/Button.spec.md` — FR8).
- **Sakin Çift-Tık Koruması (Fire-Once):** Asenkron iş bitene kadar düğme aynı tick'teki çift tıklamaları bile sessizce yutar; ama odağı ve tam opaklığı koruyarak "kırık/devre dışı" gibi değil "çalışıyor" gibi görünür (`docs/specs/components/Button/Button.spec.md` — FR7, FR9).
- **Mikro-Ölçek ve Çapa Zekası:** Tekil basışta `0.98` ölçek dokunsal ağırlık verir; ama `ButtonGroup`'ta yanındaki düğmelerle dikiş bozmasın diye, açık bir popover'a çapaysa menüyü titretmesin diye ve `reduced-motion`'da saygı gereği anında devre dışı kalır (`docs/specs/components/Button/Button.spec.md` — FR15, FR19).
- **Kesik Etikete Özel Klavye İpucu:** Sığmayıp `...` ile kesilen düğme metni, farede gereksiz kalabalık yapmaz ama klavye gezgininin odağı geldiğinde tam metni tooltip ile anında gösterir (`docs/specs/components/Button/Button.spec.md` — FR18).
- **Ters Çevrilen İç Rozet (Badge) Kontrastı:** Koyu aksan/hata dolgulu düğmenin içine konan nötr rozet, renk çiftini otomatik ters çevirerek kontrastını korur (`docs/specs/components/Button/Button.spec.md` — FR2).
- **Sıfır-Hizalama Kenar Telafisi:** `ghost` varyantı kenar telafisi işaretçisi taşır; böylece ikon/metin hizası panelin kenar boşluğuyla jilet gibi aynı hizaya oturur (`docs/specs/components/Button/Button.spec.md` — FR16).

---

## 2. IconButton (`docs/specs/components/IconButton/IconButton.spec.md`)

- **Varyantlar, Durumlar, Basma ve Odak:** Tamamen `Button`'ın `icon-only` modunu paylaşır; kendi başına ek DOM elemanı, state, effect veya listener eklemez (`docs/specs/components/IconButton/IconButton.spec.md` — FR1, FR4, PR1).
- **Boyutlar (px), Dolgu ve Köşe Yarıçapı:**
  - `sm`, `md` (varsayılan), `lg`. En küçük `sm` boyutu `28 × 28 CSS px`'tir (WCAG 2.5.8 `24 × 24` minimumunun üstünde) (`docs/specs/components/IconButton/IconButton.spec.md` — AR3).
  - Varsayılan en-boy oranı `1 / 1` kare, iç dolgu (padding) `0` (`with no padding`) (`docs/specs/components/IconButton/IconButton.spec.md` — FR3, Verification map).
  - Neutral temada ikon boyutları: `sm` ve `md` düğmelerde `16 px` (`sm` Icon), `lg` düğmelerde `20 px` (`md` Icon) (`docs/specs/components/IconButton/IconButton.spec.md` — FR3, Verification map).
  - Köşe yarıçapı ve tema boyaması `button` hedefinden gelir (`docs/specs/components/IconButton/IconButton.spec.md` — Ownership, Design relationships).
- **İkon Yerleşimi ve Erişilebilirlik:**
  - `icon` zorunludur; `isIconOnly`, `children` ve `endContent` TypeScript düzeyinde yasaktır (`docs/specs/components/IconButton/IconButton.spec.md` — Ownership, Public concepts).
  - `label` görünür metin olarak ASLA çizilmez, doğrudan `aria-label` olur (`docs/specs/components/IconButton/IconButton.spec.md` — FR2, AR1).
  - Otomatik tooltip üretmez; görünen bir ipucu gerekiyorsa çağrıcı `tooltip` eklemelidir (`docs/specs/components/IconButton/IconButton.spec.md` — Ownership, AR2).
- **Bilinen Açıklar (Current-state impact):** Büyük kök fontunda (`%310`) veya `%200` metin boyutunda `md` IconButton `32 × 32 px` kalarak yanında büyüyen etiketli düğmelerle hizasını ve iç ikon sığmasını kaybedebilmektedir (FR4 gereği satır yüksekliğiyle büyümesi gerekir); `reduced-motion` altında `0.98` ölçek ve Spinner fade açıkları `Button` ile aynıdır (`docs/specs/components/IconButton/IconButton.spec.md` — Current-state impact).
- **"Yapma" Listesi:**
  - Görünür etiket metni veya `endContent` render etme (`docs/specs/components/IconButton/IconButton.spec.md` — Review checks).
  - `width` veya tema oranıyla `24 × 24 CSS px` altına düşürme (`docs/specs/components/IconButton/IconButton.spec.md` — AR3).
  - Etiketsiz (`label` boş) ikon düğme bırakma veya otomatik olarak `label`'ı tooltip diye dayatma (`docs/specs/components/IconButton/IconButton.spec.md` — Ownership, AR1).

---

## 3. Switch (`docs/specs/components/Switch/Switch.spec.md`)

### Varyantlar ve Konum Seçenekleri
- **Boyut (`size`):** `sm`, `md` (varsayılan) (`docs/specs/components/Switch/Switch.spec.md` — Public concepts).
- **Etiket konumu (`labelPosition`):** `start`, `end` (varsayılan) (`docs/specs/components/Switch/Switch.spec.md` — Public concepts).
- **Etiket aralığı (`labelSpacing`):** `hug` (varsayılan, etikete bitişik), `spread` (etiketi karşı kenara yaslar) (`docs/specs/components/Switch/Switch.spec.md` — Public concepts).
- **Doğrulama durumu (`status`):** `error`, `warning`, `success` (alt tarafta ayrık `FieldStatus` ile) (`docs/specs/components/Switch/Switch.spec.md` — FR3, Representative states).

### Boyutlar (px), Dolgu / Boşluk ve Köşe Yarıçapı
- **Ray (Track) boyutları:** `sm` -> `32 × 20 CSS px`, `md` -> `40 × 24 CSS px` (`docs/specs/components/Switch/Switch.spec.md` — Public concepts).
- **Dokunmatik vuruş alanı (`hit area`):** Kaba işaretçide görünür hiçbir kutu eklemeden ray etrafında `44 × 44 CSS px`'e büyür; komşu bir hedef varsa komşuya olan boşluğun tam yarısında durur (`docs/specs/components/Switch/Switch.spec.md` — FR10, Decision log).
- **Başparmak (Thumb) kenar boşluğu:** Dinlenmede başparmak rayın yatay ucundan da üst/alt kenarından da eşit uzaklıkta durur (ray ve başparmak boyutlarından otomatik hesaplanır; `switch` üzerindeki tema padding'i en iyi çaba/best effort'tur) (`docs/specs/components/Switch/Switch.spec.md` — FR14).
- **Etiket boşluğu (`gap`):** `switch-field` üzerindeki `gap` yalnız anahtar ile etiket arasını açar, alttaki durum mesajı boşluğunu etkilemez; etiket gizliyse boşluk bırakılmaz (`docs/specs/components/Switch/Switch.spec.md` — FR2).
- **Köşe yarıçapı:** Başparmak her durum ve boyutta `%50` köşe yarıçapıyla (`50% radius`) tam dairedir; `--radius-full` ile rayı kareleştiren bir tema bile başparmağı yuvarlak bırakır (kare başparmak yalnız `switch-thumb` hedeflenerek yapılır) (`docs/specs/components/Switch/Switch.spec.md` — FR16).

### Tüm Durumlar, Basma / Sürükleme ve Hareket Ölçümleri
*(Aşağıdaki yay değerleri iOS 26.2 `UISwitch` ölçümlerinden alınmıştır — `docs/specs/components/Switch/Switch.spec.md` — Motion roles).*
- **Dinlenme (Off / On):** Görsel olarak gizli nativ `<input type="checkbox" role="switch">`, dekoratif ray (`switch`) ve başparmak (`switch-thumb`); `data-size`, `data-checked`, `data-disabled` taşır (`docs/specs/components/Switch/Switch.spec.md` — FR1, FR2). Zorlanmış renklerde `On` rayı `Highlight` rengi alır (`docs/specs/components/Switch/Switch.spec.md` — FR11).
- **Üzerine gelme (Hover):** Etkin satırın (`row`) üzerine gelindiğinde ray üzerinde hover tonu (`hover tint`) boyanır; zorlanmış renklerde başparmağı örtmemelidir (`docs/specs/components/Switch/Switch.spec.md` — FR9, FR11).
- **Basılı ve Kaldırma (Lift):**
  - Satır ve ray üzerinde basılı katman (`pressed overlay`) boyanır (`docs/specs/components/Switch/Switch.spec.md` — FR9).
  - Dokunma sunumunda parmak basarken başparmak `switchControl.lift` yayıyla (`response 0.23 s`, `damping ratio 0.55`) yükselir ve en az `switchControl.minimumLiftMs` (`235 ms`) geçmeden inmez; sonra `switchControl.settle` yayıyla (`response 0.5 s`, `damping ratio 0.7`) oturur. İnce işaretçide yükselme olmaz (`docs/specs/components/Switch/Switch.spec.md` — FR15, Motion roles).
- **Sürükleme ve Geçiş (Drag & Travel):**
  - Başparmak tüm işaretçilerde sürüklemeyi `switchControl.tracking` yayıyla (`response 0.36 s`, `damping ratio 1`) izler; uçlarda lastik bant (`rubber band`) esner ama başparmak rayın dışına boyanmaz (`docs/specs/components/Switch/Switch.spec.md` — FR14, FR15, Motion roles).
  - Konum çevirme eşiği (`flip distance`): İşaretçi başlangıçtan diğer uca doğru `ray genişliği - başparmak genişliği` kadar ilerlediğinde taraf değiştirir ve ray rengi o anda güncellenir; başlangıç noktasının gerisine dönünce geri döner (`docs/specs/components/Switch/Switch.spec.md` — FR15).
  - Bırakma / değişim: Dokunmada veya sürükleme bırakıldığında başparmak `switchControl.travel` yayıyla (`response 0.3 s`, `damping ratio 1`) bırakma hızından başlayarak hedef uca oturur. Dokunma dışı sunumda tıklama, tuş veya `value` değişimi `--duration-fast` ve `--ease-standard` tokenlarıyla kayar (`docs/specs/components/Switch/Switch.spec.md` — FR15, Motion roles).
  - Ray renk geçişi referans yayları: Açılırken `switchControl.wellOn` (`mass 1`, `stiffness 85.38`, `damping 18.48`), kapanırken `switchControl.wellOff` (`mass 1`, `stiffness 246.74`, `damping 31.42`) (`docs/specs/components/Switch/Switch.spec.md` — Motion roles).
  - `reduced-motion`: Yükselme ve yay yoktur; başparmak ve ray rengi çapraz soluklaşma (`cross-fade`) ile değişir (sürükleme sırasında işaretçi takibi sürer) (`docs/specs/components/Switch/Switch.spec.md` — FR9, FR10, FR15).
- **Basma İptali (Pointer Cancellation Farkı):**
  - Fare/kalem: Ray kutusunun `70 px` takip genişlemesi (`UIControl` sınırı) dışına sürüklenip bırakılırsa iptal olur, değer değişmez (`docs/specs/components/Switch/Switch.spec.md` — FR15).
  - Parmak: Kısa dokunuş, uzun basma veya dışarı kaydırıp bırakma bile anahtarı çevirir (WCAG 2.5.2 Abort/Undo istisnası — geri kaydırarak veya tekrar dokunarak geri alınabilir) (`docs/specs/components/Switch/Switch.spec.md` — FR15, Accessibility).
- **Odak (Focus):** Klavye odağı paylaşılan odak halkasını **yalnızca ray (`switch`) üzerinde** boyar (`docs/specs/components/Switch/Switch.spec.md` — FR9, Review checks).
- **Devre dışı (Disabled):** `aria-disabled="true"` ile odaklanabilir kalır, `name` almaz (form göndermez ve zorunluysa gönderimi bloklamaz), tıklama/değişim engellenir, ray yarım opaklık (`half-opacity track`) alır, hover/press boyanmaz; `disabledMessage` varsa satır hover ve klavye odağında neden tooltip'i açılır (`docs/specs/components/Switch/Switch.spec.md` — FR7, FR8).
- **Yükleniyor / Meşgul (Busy):** `isLoading` veya iyimser durum `value`'dan farklıyken başparmağın **içinde** `Spinner` render edilir, `aria-busy="true"` konur, değişiklik ve işaretçi girdisi reddedilir, odak korunur ve dönem başına bir kez sesli duyuru yapılır (`docs/specs/components/Switch/Switch.spec.md` — FR3, FR5, FR6).

### Erişilebilirlik Kuralları ve "Yapma" Listesi
- `role="switch"` nativ checkbox; etiket veya açıklamaya tıklamak anahtarı çevirir; `aria-describedby` sırası: caller -> description -> status -> disabled reason (`docs/specs/components/Switch/Switch.spec.md` — FR4, ORD2).
- `off` durumu da geçerli bir form cevabı olduğu için form geneli varsayılan zorunluluk (`FormLayout` required default) Switch'i `required` yapmaz; `aria-invalid` yalnız `status="error"` iken `true` olur (`docs/specs/components/Switch/Switch.spec.md` — FR8).
- **Yapma:**
  - Odak halkasını ray dışında satır veya etiket üzerine çizme (`docs/specs/components/Switch/Switch.spec.md` — Review checks).
  - Değer değişince odağı başka yere taşıma (WCAG 3.2.2) (`docs/specs/components/Switch/Switch.spec.md` — Review checks, Accessibility).
  - Devre dışı anahtarı form gönderimine katma veya RTL'de başparmak yönünü ters çevirmeyi unutma (`docs/specs/components/Switch/Switch.spec.md` — FR7, FR10, Review checks).
  - Başparmağı sürükleme/yükselme sırasında ray sınırları dışına taşırma (`docs/specs/components/Switch/Switch.spec.md` — FR14).

---

## 4. TextInput (`docs/specs/components/TextInput/TextInput.spec.md`)

### Varyantlar
- **Girdi tipleri (`type`):** `text` (varsayılan), `password`, `email`, `search` (`searchbox` rolü verir), `tel`, `url` (`docs/specs/components/TextInput/TextInput.spec.md` — Public concepts, AR6).
- **Boyutlar (`size`):** `sm`, `md` (veya en yakın boyut sağlayıcıdan miras), `lg` (`docs/specs/components/TextInput/TextInput.spec.md` — Public concepts, ORD4).
- **Durumlar (`status` & `statusVariant`):** `error`, `warning`, `success` + opsiyonel mesaj; yerleştirme: `attached` (varsayılan), `detached`, `tooltip` (`docs/specs/components/TextInput/TextInput.spec.md` — Public concepts).
- **Dokunmatik klavye ipuçları (web):** `enterKeyHint` (`enter`, `done`, `go`, `next`, `previous`, `search`, `send`), `inputMode` (`none`, `text`, `tel`, `url`, `email`, `numeric`, `decimal`, `search`), `autoCapitalize` (`off`, `none`, `on`, `sentences`, `words`, `characters`), `hasAutoCorrect`, `hasSpellCheck` (`docs/specs/components/TextInput/TextInput.spec.md` — Public concepts, FR16).

### Boyutlar (px), Dolgu / Boşluk ve Köşe Yarıçapı
- **Yükseklik:** Tekil halde çözümlenen boyutun paylaşılan `element size` değerini **minimum yükseklik** olarak alır ve büyük yazı tipinde (`%200` vb.) metin satırını kesmeyecek şekilde büyür; `InputGroup` içinde ise grup satırının yüksekliğini doldurur (`docs/specs/components/TextInput/TextInput.spec.md` — FR11, Verification map). *(Not: Kaynak `TextInput.tsx` JSDoc'unda `18 px` ve `26 px` notu bulunduğu, ancak güncel yüksekliklerin paylaşılan element boyutundan geldiği belirtilmiştir — Current-state impact; kesin `sm`/`md`/`lg` px değerleri ve köşe yarıçapı bu `.spec.md` dosyasında yer almaz).*
- **Yazı tipi tabanı:** Tüm boyutlarda gövde metin boyutu (`body type size`) kullanılır; yalnız iOS dokunmatik yolda tarayıcı yakınlaştırmasını önlemek için `16 CSS px` tabanı uygulanır (diğer platformlarda bu taban zorlanmaz) (`docs/specs/components/TextInput/TextInput.spec.md` — FR11, AR5).
- **Genişlik:** Minimum iç genişlik (`minimum inline size`) yoktur, böylece dar satırlarda taşmadan daralabilir (`docs/specs/components/TextInput/TextInput.spec.md` — FR15).

### Tüm Durumlar ve Değişen Değerler
- **Dinlenme / Boş:** Kontrol kutusu (`astryx-text-input`) `data-size`, `data-status`, `data-disabled`, `data-readonly` yansıtır; boşken placeholder ikincil renkte (`secondary-color hint`) görünür (`docs/specs/components/TextInput/TextInput.spec.md` — FR14, Design relationships).
- **Basma / Tıklama:** Etkin alanda kontrol kutusunun input dışındaki boş bölgelerine (dolgu vb.) tıklamak da doğrudan `<input>`'a odak verir (`docs/specs/components/TextInput/TextInput.spec.md` — FR12).
- **Odak (Focus):** Klavye odağında odak halkası boyanır (`docs/specs/components/TextInput/TextInput.spec.md` — FR6).
- **Yazma / Yükleniyor (Busy):** `onChange` -> `preventDefault` yoksa transition içinde `changeAction` çalışır, `value` onaylanana kadar iyimser değer görünür, `aria-busy="true"` ayarlanır, sonda dekoratif küçük `Spinner` görünür ve meşgul başlangıcı 1 kez duyurulur (`docs/specs/components/TextInput/TextInput.spec.md` — FR3, FR4).
- **Temizle Düğmesi (`hasClear`):** Yalnız `value` boş değilken ve alan düzenlenebilirken görünür; küçük (`sm`) `ghost` `Button`'dır, tıklanınca `''` değerini boru hattından geçirip odağı input'a döndürür (klavyede anında, işaretçide kaydırmadan) (`docs/specs/components/TextInput/TextInput.spec.md` — FR5). *(Kayıtlı açık: `reduced-motion`'da `0.98` basma ölçeği hâlâ uygulanıyor — Current-state impact).*
- **Doğrulama Durumu (`status`):** Durum kenarlığı boyar; `error` `aria-invalid="true"` yapar. `InputGroup` dışında `attached` ve `tooltip` sonda durum ikonu gösterir (`tooltip` placement'ta mesaj varsa ikon odaklanabilir düğme olup tooltip açar); `detached` glifi yalnız mesaj kutusunda gösterir (`docs/specs/components/TextInput/TextInput.spec.md` — FR9). *(Kayıtlı açıklar: mesajsız `error` yalnız renk+ikon gösterir; mesajsız `detached` yalnız renkli kenarlık gösterir — AR4, Current-state impact).*
- **Salt okunur (`readOnly`):** Tam opaklık (`full opacity`), odaklanabilir, `name` ile form gönderir, `onChange` çalışmaz, temizle düğmesi gizlenir (`docs/specs/components/TextInput/TextInput.spec.md` — FR8).
- **Devre dışı (`isDisabled` / grup):** `readOnly`'ye baskındır; `aria-disabled="true"` ve `readOnly`, Tab durağını korur, `name` kaldırılır (form göndermez), kontrol soluklaşır (`control dims`), temizle düğmesi gizlenir, odak halkası görünür, focus/blur dışındaki olay işleyicileri ve Enter iptal edilir; `disabledMessage` varsa hover ve klavye odağında neden tooltip'i açılır (`docs/specs/components/TextInput/TextInput.spec.md` — FR6, FR7, ORD1).

### İkon Yerleşimi, Erişilebilirlik ve "Yapma" Listesi
- **İkon yerleşimi:** Başta küçük ikincil `startIcon`; sonda metnin üstüne asla binmeyen akış-içi (`in-flow flex`) öğeler: temizle düğmesi, `Spinner`, durum ikonu (`docs/specs/components/TextInput/TextInput.spec.md` — FR12, FR15, Design relationships).
- **Erişilebilirlik:**
  - `Enter` tuşu IME birleştirme onayı (`IME composition`) sırasındaysa `onEnter`'ı çalıştırmaz; `onKeyDown` her tuşu alır (`docs/specs/components/TextInput/TextInput.spec.md` — FR10).
  - `aria-describedby` sırası: caller -> description -> status message -> status tooltip -> disabled reason (`docs/specs/components/TextInput/TextInput.spec.md` — ORD3).
  - Hata durumu yalnız renkle verilemez (WCAG 1.4.1 / 3.3.1) (`docs/specs/components/TextInput/TextInput.spec.md` — AR4).
- **Yapma:**
  - IME birleştirme sırasındaki Enter'ı form onayı sayma (`docs/specs/components/TextInput/TextInput.spec.md` — FR10, Review checks).
  - Sağdaki ikon/spinner/temizle düğmelerini metin alanının üstüne bindirme (`docs/specs/components/TextInput/TextInput.spec.md` — FR15).
  - Devre dışı alanı Tab sırasından düşürme veya `name` ile forma gönderme (`docs/specs/components/TextInput/TextInput.spec.md` — FR6).
  - `enterKeyHint` ayarıyla Enter tuşunun yaptığı işi değiştirme (`docs/specs/components/TextInput/TextInput.spec.md` — FR16, DEC-1).

---

## 5. SegmentedControl & SegmentedControlItem (`SegmentedControl.spec.md` & `SegmentedControlItem.spec.md`)

### Varyantlar, Boyutlar (px), Dolgu ve Köşe Yarıçapı
- **Boyut (`size`):** `sm`, `md` (veya miras, varsayılan `md`), `lg` (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — Public concepts, FR6).
- **Düzen (`layout`):** `hug` (varsayılan; etiketli segmentler kapsayıcıya sığmak için daralıp `...` ile kesilir, yalnız ikon-sadece segmentler daralmaz), `fill` (tam genişlik, eşit paylı segmentler) (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — Public concepts, FR5).
- **Segment yükseklikleri:** Boyutun element yüksekliğinden `4 CSS px` azdır -> `24 px` (`sm`), `28 px` (`md`), `32 px` (`lg`) minimum yükseklik; büyük metin boyutunda büyür (`docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR6).
- **Dolgu ve köşe yarıçapı:** Segment köşeleri kapsayıcı kontrolle eşmerkezlidir (`corners concentric with the control`); `sm` boyutu destekleyici metin boyutu ve daha sıkı dolgu (`tighter padding`) kullanır (`docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR6). *(Kayıtlı hedef boyutu açığı: `sm` segment kesilip daralınca genişliği `24 CSS px` altına düşebilir, WCAG 2.5.8 açığıdır — `docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — AR2, Current-state impact).*

### Tüm Durumlar, Basma / Sürükleme ve Hareket Ölçümleri
- **Seçili olmayan dinlenme:** Saydam düğme yüzeyi, orta (`Medium`) metin ağırlığı (`docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — Design relationships).
- **Seçili (`aria-checked="true"`):** Yükseltilmiş yüzey (`raised surface`), düşük gölge (`low shadow`), yarı kalın (`semibold`) birincil metin; zorlanmış renklerde `Highlight` dolgusu ve `HighlightText` (`docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR5).
- **Üzerine gelme (Hover):** Yalnız seçili olmayan etkin segmentler paylaşılan hover tonunu boyar (`docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR5).
- **Basılı ve Kaldırma (Lift):**
  - Seçili olmayan segment basılıyken üzerine basılı katman (`pressed overlay`) boyanır; soluklaştırılmaz (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR11; `docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR5).
  - **Seçili segment istisnası:** Seçili segment basıldığında basılı katman ALMAZ; yükseltilmiş yüzeyini korur (`docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR5). Dokunma sunumunda seçili yüzey yükselir (`lift`): iOS 26.2 `UISegmentedControl` ölçümüyle `24 × 16 pt` (`24 × 16 px`) büyür, kritik sönümlü `0.25 s` yayla açılıp bırakınca geri oturur ve altta rayın görünmesi için düşük yükselti gölgesi taşır. İnce işaretçide yükselme olmaz (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR14).
- **Kayma ve Sürükleme:**
  - Seçim değiştiğinde seçili yüzey (`radiogroup::before` — ek DOM öğesi yok) yalnız `transform` ve `opacity` animasyonuyla kayar (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR9, PR2).
  - Dokunma sunumunda tıklama, tuş veya programatik değişim `segmented.*` yayında durgunluktan yerleşir; sürüklemede tüm işaretçiler bırakma hızından (`release velocity`) başlayarak yerleşir. Dokunma dışı sunumda tıklama/tuş/programatik değişim temanın süre ve eğri tokenlarıyla kayar *(gap: fare/kalemde sürükleme bırakışı da şimdilik tema süresinde kayıyor)* (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR9, FR10).
  - Sürükleme takibi: Seçili segmentten başlayan sürükleme uçlarda içsel bir taşmayla (`overshoot`) işaretçiyi izler; etiket rengi sınırlarda histerezisle yüzeyi takip ederken yazı kalınlığı (`weight`) yalnız bırakmada değişir. Kontrol dışına sürüklenip bırakılsa bile yatay konumdaki en yakın segment seçilir; `Escape` veya `pointercancel` iptal eder (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR3, FR12, FR13).
  - `reduced-motion`: Yükselme yok; dokunmada çapraz soluklaşma (`cross-fade`), ince işaretçide anında geçiş; sürükleme sırasında yüzey yine doğrudan işaretçiyi izler (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR10, FR13, FR14).
- **Odak (Focus):** Paylaşılan odak halkası; ilk klavye odağında ok tuşlarını açıklayan bir ipucu (`hint`) çıkar ve ilk ok tuşuna, `Escape`'e (yalnız ipucunu kapatır) veya blur'a kadar kalır (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR4; `docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR6).
- **Devre dışı (Disabled):** Grup `isDisabled` iken `aria-disabled`, yarım opaklık (`half opacity`), tek Tab durağı korunur, neden tooltip'i açılır (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR7). Tek segment `isDisabled` ise devre dışı metin rengi alır, hover/press boyaması olmaz, ok tuşları atlar (ama seçili olan devre dışıysa Tab durağını korur) (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR2; `docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR4).

### İkon Yerleşimi, Erişilebilirlik ve "Yapma" Listesi
- **İkon yerleşimi:** İkon (segment boyutuna göre) + etiket; `isLabelHidden` ise etiket yalnız `aria-label` olur ve segment daralmaz (`docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR3).
- **Erişilebilirlik:** `role="radiogroup"` + `<button type="button" role="radio">` ve `aria-checked`. Yalnız **1 Tab durağı** vardır; Tab ile girişte değer ASLA değişmez; `ArrowLeft`/`ArrowRight` (RTL'de görsel yönde) döngüsel gezinip seçer, `Home`/`End` uçlara gider, `ArrowUp`/`ArrowDown` etkisizdir (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR1, FR2, FR3).
- **Yapma:**
  - Seçili segmente basılı katmanı boyama (`docs/specs/components/SegmentedControl/SegmentedControlItem.spec.md` — FR5).
  - Tab girişinde veya ok tuşlarıyla devre dışı segmente odak götürmede değer değiştirme (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR2, FR3).
  - Sürükleme ortasında `font-weight` değiştirip metin genişliğini titretme (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR12).
  - Kayma için ek DOM elemanı koyma veya `left`/`width` animasyonuyla Layout/Paint tetikleme (`docs/specs/components/SegmentedControl/SegmentedControl.spec.md` — FR9, PR2).

---

## 6. Toolbar (`docs/specs/components/Toolbar/Toolbar.spec.md`)

### Varyantlar, Boyutlar, Dolgu / Boşluk ve Yerleşim
- **Varyant ve yüzey:** `variant="transparent"` (varsayılan) ve `dividers`; dış krom, dolgu ve kenar ayırıcıları `Section` bileşeni sağlar (`docs/specs/components/Toolbar/Toolbar.spec.md` — At a glance, FR1, FR3).
- **Boyut kapsamı (`size`):** Varsayılan `md`. Altındaki tüm kontrollere varsayılan boyut verir ve **kendi boyut kapsamını başlatır** (dışarıdaki size provider'ı miras almaz) (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR7).
- **Boşluk (`gap`):** Varsayılan `1`; şerit içi ve şeritler arası boşlukları yönetir (`docs/specs/components/Toolbar/Toolbar.spec.md` — At a glance, FR2).
- **Yönelim (`orientation`) ve şeritler:** `horizontal` (varsayılan) veya `vertical`. Yuvalar: `startContent`, `centerContent` (opsiyonel), `endContent` (`docs/specs/components/Toolbar/Toolbar.spec.md` — At a glance, FR2).
- **Sarma (Wrapping) ve sığdırma kuralları:**
  - `centerContent` yoksa şeritler yatayda satır, dikeyde sütun olur; `centerContent` varsa orta şerit aracın tam ortasında durur, yan şeritler kalan yarılara sığar (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR2).
  - Hiçbir şerit diğerini kesemez veya üstüne binemez; sığmayan `end` (ve gerekirse `center`) şeridi alt satıra sarar, şerit içi kontroller sığmazsa kendi içinde sarar (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR2). *(Test/mevcut durum sayıları: `320 px` taşmama testi, `390 px` ve `1024 px` iki şerit sarma testi, `402 px` `%165`/`%194` yazı boyutu testi; `OverflowList` ~`135 px` altında katlanıp çakışabiliyor — Current-state impact, Verification map).*

### Durumlar, Odak, Erişilebilirlik ve "Yapma" Listesi
- **Durumlar / Basma:** Kendi doğrudan basma boyaması yoktur; içindeki düğmeler arasında `family:action-groups` basınç takibi (`press tracking`) taşır (`docs/specs/components/Toolbar/Toolbar.spec.md` — Ownership).
- **Erişilebilirlik ve Klavye:**
  - `role="toolbar"`, `aria-label={label}`, `aria-orientation` (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR1).
  - **Tek Tab durağı:** Yatayda `ArrowRight`/`ArrowLeft`, dikeyde `ArrowDown`/`ArrowUp` ile döngüsel gezinir, devre dışıları atlar, `Home`/`End` uçlara gider (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR4).
  - İlk klavye odağında ok tuşu yönü ipucu açılabilir (`Escape` yalnız ipucunu kapatır) (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR6).
  - **Bağlam koruması:** İçindeki metin kutusunda imleç satır ortasındaysa ok tuşları odağı kaçırmaz; açık menünün içindeyken ok tuşları menüye aittir (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR4).
- **Yapma:**
  - Araç çubuğundaki her düğmeye ayrı Tab durağı vermek (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR4).
  - Metin girişi içinde imleç hareket ettiren ok tuşlarını Toolbar gezintisi için çalmak (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR4, Review checks).
  - `orientation="vertical"` ve `centerContent` varken görsel eksenle `aria-orientation` eksenini çeliştirmek *(mevcut gap)* (`docs/specs/components/Toolbar/Toolbar.spec.md` — Current-state impact).
  - Dar ekranda şeritleri üst üste bindirmek veya yatay kaydırma yaratmak (`docs/specs/components/Toolbar/Toolbar.spec.md` — FR2, Verification map).

---

## 7. SideNav ve Alt Bileşenleri (`SideNav`, `SideNavItem`, `SideNavHeading`, `SideNavSection`, `SideNavCollapseButton`)

### Varyantlar, Boyutlar (px), Dolgu ve Köşe Yarıçapı
- **Satır boyutları (`size`):** `sm`, `md` (varsayılan), `lg`; genişletilmiş satırın minimum yüksekliğini ve taban iç dolgusunu belirler, metin büyüdüğünde satır büyür (`docs/specs/components/SideNav/SideNav.spec.md` — Public concepts; `docs/specs/components/SideNav/SideNavItem.spec.md` — AV1). Daraltılmış ray satırları sabit karedir (`docs/specs/components/SideNav/SideNav.spec.md` — Public concepts).
- **İç içe girinti (`indent`):** Derinlik `n` için satırın **içine** (inline-start padding'e ek olarak) `n × --spacing-6` eklenir; dış grup kutusu ek girinti koymaz. Flyout'un en üst seviyesi derinlik `0` kabul edilir (`docs/specs/components/SideNav/SideNav.spec.md` — FR3, ORD1).
- **Satır eylemleri (`actions`):** Satır boyutundan bağımsız olarak `sm` kontrol boyutunda render edilir (`docs/specs/components/SideNav/SideNavItem.spec.md` — FR4).
- **Başlık (Heading) dolgu testi:** İkon ve başlık arası `0 px start`, `8 px end` dolgu (RTL'de terslenir) (`docs/specs/components/SideNav/SideNavHeading.spec.md` — Verification map). *(Kesin satır yüksekliği ve köşe yarıçapları `side-nav-item` tema hedefine devredilmiştir — `docs/specs/components/SideNav/SideNav.spec.md` — Ownership).*

### Tam Genişlik, Durumlar, Hareket ve Odak Kuralları
- **Tam genişlikli satır ilkesi (`DD1`):** Derinlik ne olursa olsun her `SideNavItem` satırı listenin **tam genişliğini** kaplar. Dinlenme, hover, basılı, seçili ve odak dolguları girinti alanını da kapsayarak tüm satırda aynı kenardan başlar; girintiye tıklamak birincil öğeye tıklamakla özdeştir (`docs/specs/components/SideNav/SideNav.spec.md` — FR3, FR4, DD1).
- **Seçili (`isSelected`):** Birincil öğede `aria-current="page"` (daraltılmış parent flyout tetikleyicide yok) ve verilmişse `selectedIcon` gösterilir (`docs/specs/components/SideNav/SideNavItem.spec.md` — FR1, FR2, ORD2).
- **Devre dışı (`isDisabled`) ve Alt Ağaç Koruması (`DEC-1`):**
  - Öğenin kendi linki/aksiyonu devre dışıdır (`aria-disabled="true"`, odaklanabilir kalır, `onClick` çalışmaz) ama satır `actions` etkin kalır (`docs/specs/components/SideNav/SideNavItem.spec.md` — FR1, FR3, FR4).
  - **Devre dışı üst öğe (parent) kuralı:** Alt sayfalar erişilemez olmasın diye açma/kapama kontrolü etkin kalır (`aria-disabled` almaz): bölünmüş satırda toggle çalışır, bütün-satır parent'ta satır açılıp kapanır ve etiketi `4.5:1+` kontrast için ikincil metin renginde (leading ikonu devre dışı renginde) görünür; daraltılmış rayda ikon `3:1+` kontrastta ikincil renkte kalıp flyout'u açar (`docs/specs/components/SideNav/SideNavItem.spec.md` — FR3, DEC-1).
- **Ray Daraltma / Genişletme Hareketi (`SideNav FR6`, `DEC-2`):**
  - **Genişlik animasyonu YOK:** Düzen anında hedef genişliğe atlar (`snap`), ray temanın eğri tokenlarıyla (asla yay/spring değil) tek saatte kırpma (`clip`), ana içeriğin kaymasına eşlik etme ve eski durumun inert/gizli geçici kopyasıyla çapraz soluklaşma yapar; öğeler unmount edilmez (`docs/specs/components/SideNav/SideNav.spec.md` — FR6, DEC-2).
  - `reduced-motion`: İnce işaretçide anlık, kaba işaretçide `<= 200 ms` yalnız opaklık değişimi (`docs/specs/components/SideNav/SideNav.spec.md` — Verification map). Aynı `<= 200 ms` kaba işaretçi cross-fade kuralı açılma/kapanma chevron'u ve `SideNavCollapseButton` için de geçerlidir (`docs/specs/components/SideNav/SideNavItem.spec.md` — FR12; `docs/specs/components/SideNav/SideNavCollapseButton.spec.md` — FR5).
- **Odak halkası ve Kırpma Kuralı:** Açık iç içe grup, çocuk satırların odak halkasını kesmemek için taşmayı ASLA kırpmaz (`MUST NOT clip`; yalnız kapalıyken veya açılış/kapanış animasyonu sırasında kırpabilir). `actions` olan satırda birincil öğe odaktayken odak halkası dış sarmalayıcı (`wrapper`) etrafına çizilir (`docs/specs/components/SideNav/SideNav.spec.md` — FR5, AR2; `docs/specs/components/SideNav/SideNavItem.spec.md` — FR11).
- **Daraltılma Sonrası Odak Kurtarma:** Ray daraldığında odaktaki öğe ekrandan kalktıysa odak kaybolup sayfa gövdesine düşmez: kept satırın kontrolüne, ya da daraltma düğmesine, ya da en yakın korunan satıra (önce bir önceki) taşınır (`docs/specs/components/SideNav/SideNav.spec.md` — AR3).
- **SideNavHeading Menüsü ve Hover Gecikmesi:** İlk hover-open `150 ms` gecikmeyle açılır (aynı navigasyondaki başka açık menüden geçerken anında), odağı taşımaz; tıklama odağı ilk menü öğesine taşır; hover-open sonrası `500 ms` içinde gelen tıklama menüyü açık tutar; menü öğesi sürükle-bırak (`useMenuPress`) destekler ve modal dialog içine sarılmaz; açma chevronu görünür `heading` metnini adında taşır (`docs/specs/components/SideNav/SideNavHeading.spec.md` — FR5, FR6, FR10, FR11).
- **SideNavSection Gizli Başlık Kuralı:** Başlık gizlendiğinde veya ray daraldığında bölüm başlığı erişilebilirlik ağacında kalıp `role="group"`'u adlandırır, ancak içindeki `endContent` `inert` yapılarak Tab ve ekran okuyucudan tamamen çıkarılır (`docs/specs/components/SideNav/SideNavSection.spec.md` — FR1, FR3).
- **SideNavCollapseButton:** İkon-sadece `ghost` Button'dır; `aria-expanded` ve `aria-controls` taşır; mobil düzende hiç render edilmez; chevron RTL'de aynalanır (`docs/specs/components/SideNav/SideNavCollapseButton.spec.md` — FR2, FR3, FR5, AR2).

### "Yapma" Listesi (SideNav Ailesi)
- İç içe satırları dış grup kutusuyla daraltıp hover/seçim dolgularını basamaklı/düzensiz hale getirme (`docs/specs/components/SideNav/SideNav.spec.md` — FR3, DD1, Review checks).
- Girinti alanını tıklanabilir hedefin dışında bırakma (`docs/specs/components/SideNav/SideNav.spec.md` — FR4, Review checks).
- Açık iç içe gruba `overflow: hidden` verip odak halkasının kenarını kesme (`docs/specs/components/SideNav/SideNav.spec.md` — FR5, Review checks).
- Rayı daraltırken genişliği kare kare animasyonlayıp tüm editör düzenini her karede yeniden çizdirme (`docs/specs/components/SideNav/SideNav.spec.md` — FR6, DEC-2, Review checks).
- Devre dışı üst menü öğesinin açma/kapama okunu da kilitleyip alt öğeleri ulaşılmaz bırakma (`docs/specs/components/SideNav/SideNavItem.spec.md` — FR3, DEC-1).
- Daraltılmış rayda ikonsuz satır veya etiketsiz (tooltip/aria-label olmayan) ikon bırakma (`docs/specs/components/SideNav/SideNav.spec.md` — FR2; `docs/specs/components/SideNav/SideNavHeading.spec.md` — FR8; `docs/specs/components/SideNav/SideNavItem.spec.md` — FR8).

---

## Rowl İçin En Değerli 25 Somut Kural (Ölçülebilir, C# Avalonia 12)

1. **Minimum Hedef Boyutları:** Her düğme en az `28 px` yüksekliğinde; ikon-sadece düğme en az `28 × 28 px` (`1:1` kare, `0 px` dolgu) ve `16 px` (`sm`/`md`) veya `20 px` (`lg`) ikonla; etiketli `md` düğme varsayılan ölçekte `32 px` yüksekliğinde ve daralırken en az `24 px` yatay dolgu tabanıyla çizilmelidir (`Button.spec.md` — FR4, AR6; `IconButton.spec.md` — FR3, AR3).
2. **Segment Yükseklikleri ve Eşmerkezli Köşe:** SegmentedControl öğeleri `24 px` (`sm`), `28 px` (`md`), `32 px` (`lg`) minimum yükseklikte olmalı ve köşe yarıçapı dış kapsayıcıyla eşmerkezli (dış yarıçap = iç yarıçap + dolgu) hesaplanmalıdır (`SegmentedControlItem.spec.md` — FR6).
3. **Dokunmatik/Tablet Genişletilmiş Vuruş Alanı:** Switch ve dokunmatik hedefler görsel boyutu (`32 × 20` / `40 × 24 px`) değiştirmeden en az `44 × 44 px` görünmez vuruş alanına sahip olmalı, komşu hedef varsa aradaki mesafenin tam `%50`'sinde kesilmelidir (`Switch.spec.md` — FR10).
4. **Dış Boyutu Değişmeyen Yükleme (Anti-Layout-Shift):** Kaydet/Dışa Aktar düğmesi `isLoading` olduğunda metin `opacity: 0` (veya `Transparent`) olarak yerini korumalı, `Spinner` merkeze binmeli ve düğme genişliği/yüksekliği `0 px` bile değişmemelidir (`Button.spec.md` — FR8).
5. **Anti-Flicker Spinner Gecikmesi:** Kullanıcı tıklamasından sonraki hızlı işlemlerde (`clickAction`) Spinner hemen gösterilmemeli, orta hareket gecikmesi (`medium motion delay`) kadar bekledikten sonra hızlı soluklaşmayla (`fast fade`) açılmalıdır (`Button.spec.md` — FR8).
6. **Aynı Tick Çift-Tık Koruması:** Kesilebilir (`isInterruptible`) olmayan asenkron düğmelerde işlem sürerken ikinci tıklama kesinlikle yoksayılmalıdır (`Button.spec.md` — FR7).
7. **Mikro-Ölçek ve Popover Çapa Güvenliği:** Tekil düğmeler basıldığında `0.98` ölçeğine küçülmeli; ancak grup içinde (`ButtonGroup`), `reduced-motion` aktifken veya açık bir açılır pencere/menünün çapasıyken ölçek `1.00` kalmalıdır (`Button.spec.md` — FR15, FR19).
8. **Yarım Opaklık Devre Dışı + Odaklanabilirlik:** Devre dışı kontroller `0.5` opaklık almalı, hover/basma tepkisi vermemeli, ancak Tab/klavye odağından atılmamalı ve varsa nedeni tooltip olarak göstermelidir (`Button.spec.md` — FR10; `Switch.spec.md` — FR7; `TextInput.spec.md` — FR6).
9. **Seçili Segmente Basma Katmanı Koymama:** Seçili olmayan segment basıldığında basılı katman alır, ancak zaten seçili olan segment basıldığında koyulaşmaz; dokunmada yalnızca `24 × 16 px` büyüyen `0.25 s` kritik sönümlü yükseltme (`lift`) ve düşük gölge gösterir (`SegmentedControlItem.spec.md` — FR5; `SegmentedControl.spec.md` — FR14).
10. **Sürüklemede Histerezis ve Bırakmada Kalınlık:** SegmentedControl sürüklenirken kayan kapsül `transform`/`opacity` ile işaretçiyi izlemeli, metin kalınlığı (`semibold`) sürükleme ortasında değil yalnız bırakma anında değişmelidir (`SegmentedControl.spec.md` — FR9, FR12).
11. **Switch Başparmak Geometrisi ve Sürükleme:** Başparmak daima `50%` yarıçaplı daire olmalı, ray kenarlarından eşit boşlukta durmalı ve `ray genişliği - başparmak genişliği` mesafesinde çevrilip `response 0.3 s / damping 1` yayıyla oturmalıdır (`Switch.spec.md` — FR14, FR15, FR16).
12. **Switch İptal Sınırı (Masaüstü vs Tablet):** Fare/kalemde `70 px` takip genişlemesi dışına çıkıp bırakmak değişimi iptal etmeli; parmakla dokunmada ise basıp sürüklemeden bırakma çevirmelidir (`Switch.spec.md` — FR15).
13. **Odak Halkası Doğru Elemana:** Switch'te odak halkası tüm satıra değil yalnız `32 × 20` / `40 × 24 px` raya; `actions` içeren SideNavItem'da ise sarmalayıcıya çizilmelidir (`Switch.spec.md` — FR9; `SideNavItem.spec.md` — FR11).
14. **Tam Genişlikli Hiyerarşi Satırları:** SideNav içindeki her alt sahne/bölüm satırı derinlikten bağımsız `100%` liste genişliğinde olmalı, iç içe girinti yalnız satırın sol iç dolgusuna `n × --spacing-6` eklenerek verilmeli ve girinti alanı da tıklanabilir olmalıdır (`SideNav.spec.md` — FR3, FR4, DD1).
15. **Odak Halkasını Kesmeyen Alt Ağaç:** Açılmış bir iç içe navigasyon grubunda `ClipToBounds` (`overflow: hidden`) kapalı olmalı, yalnız kapalıyken veya açılış/kapanış geçişinde kırpmalıdır (`SideNav.spec.md` — FR5).
16. **Devre Dışı Üst Öğenin Altını Kilitlememe:** Bir klasör/bölüm düğümü devre dışı olsa bile açma/kapama oku etkin kalmalı, etiketi en az `4.5:1` kontrastta okunabilir olmalıdır (`SideNavItem.spec.md` — FR3, DEC-1).
17. **Panel Daraltmada Sıfır Yeniden Düzen (Snap + Clip):** Yan panel daralırken genişlik kare kare küçültülmemeli; hedef genişliğe anında atlayıp kırpma (`clip`) ve `opacity` çapraz soluklaşmasıyla tek saatte geçmeli, daralan öğedeki odak kaybolmayıp en yakın korunan öğeye aktarılmalıdır (`SideNav.spec.md` — FR6, AR3, DEC-2).
18. **Azaltılmış Hareket (Reduced Motion) Üst Sınırı:** İnce işaretçide (fare) hareketler anında (`0 ms`), dokunmatik ekranda geçişler en fazla `200 ms` yalnız opaklık değişimiyle yapılmalı, `0.98` basma küçülmesi kapatılmalıdır (`Button.spec.md` — FR8, FR15; `SideNav.spec.md` — Verification map; `SideNavItem.spec.md` — FR12).
19. **Araç Çubuğu Tek Tab Durağı ve İmleç Koruması:** Toolbar tek Tab durağı olmalı, ok tuşlarıyla (`Home`/`End` dahil) öğeler arasında gezmeli, ancak içindeki metin kutusunda imleç satır ortasındayken ok tuşlarını asla çalmamalıdır (`Toolbar.spec.md` — FR4).
20. **Araç Çubuğu Şerit Sarma (No Overlap):** Orta yuva varsa tam ortada durmalı; dar pencerede şeritler birbirinin üstüne binmek veya yatay kaydırmak yerine alt satıra sarmalıdır (`Toolbar.spec.md` — FR2).
21. **Bağımsız Araç Çubuğu Boyut Kapsamı:** Toolbar dış kapsayıcının boyutunu miras almamalı, kendi `size` kapsamını başlatarak içindeki düğme ve giriş alanlarını tutarlı tutmalıdır (`Toolbar.spec.md` — FR7).
22. **IME Birleştirme Korumalı Enter:** Metin girişlerinde IME karakter birleştirme onayı (`isComposing`) sırasındaki `Enter`, formu veya eylemi tetiklememelidir (`TextInput.spec.md` — FR10).
23. **Akış-İçi (In-Flow) Sağ Kontroller:** TextInput içindeki temizle düğmesi, `Spinner` ve durum ikonu metnin üstüne binen mutlak konumlandırma yerine esnek akış öğesi (`in-flow flex`) olmalıdır (`TextInput.spec.md` — FR15).
24. **Kesik Etiketlere Klavye Odaklı Tam Metin:** Dar alanda `...` ile kesilen düğme etiketleri, farede gürültü yapmayıp yalnız klavye odağı geldiğinde tam metni tooltip ile anında göstermelidir (`Button.spec.md` — FR18).
25. **Hover Menü Gecikmesi ve Sürükleyerek Seçim:** Yan menü başlık pop-over'ı ilk hover'da `150 ms` beklemeli (açık menüden geçerken `0 ms`), hover sonrası `500 ms` içindeki tıklamada kapanmamalı ve menü içinde basılı tutup kaydırarak bırakılan öğeyi çalıştırmalıdır (`SideNavHeading.spec.md` — FR5, FR10).

---

## 8. Bu Kaynaklarda Masaüstü Uygulamaya Uymayan / Web'e Özgü Olanlar

- **SSR / Hidrasyon Öncesi Form Korumaları:** `Button` şartnamesindeki sunucu tarafı (SSR) ilk HTML çıktısında `submit`/`reset` düğmelerini hidrasyon tamamlanana kadar `type="button"` basma ve "hidrasyon öncesi tek alanlı formda Enter'ın göndermeyi önleyememesi" (`Button.spec.md` — FR9, FR10, Current-state impact) tamamen web HTML/React hidrasyon mimarisine özgüdür; C# Avalonia'da yoktur.
- **`href`, `<a>`, `LinkProvider`, `target`/`rel`, Orta/Ctrl-Tık Link Modları:** `Button` (FR11), `SideNavItem` (FR1, FR10) ve `SideNavHeading` (FR2, FR3) içindeki tarayıcı bağlantısı, yeni sekmede açma (Ctrl/Cmd/orta tık) ve özel yönlendirici (`LinkProvider`) ayrımı web tarayıcı navigasyonuna özgüdür; masaüstü editörde sahne/sekme komutlarına dönüştürülmelidir.
- **HTML `name` ile Form Submit / `autoComplete` / Touch Klavye HTML Nitelikleri:** `Switch` (FR7, FR8) ve `TextInput` (FR2, FR16) içindeki form `name` silinerek submit engelleme, `enterkeyhint`, `inputmode`, `autocapitalize`, `autocorrect`, `spellcheck` nitelikleri DOM/tarayıcı form sözleşmesidir (Avalonia'da desktop'ta doğrudan karşılığı yok, yalnız mobil/tablet sanal klavye IP/input-scope eşlemesi gerekir).
- **iOS Safari Focus-Zoom `16 px` Metin Tabanı:** `TextInput` (FR11, AR5) şartnamesindeki iOS dokunmatik yolda tarayıcının sayfayı otomatik yakınlaştırmasını önlemek için fontu `16 CSS px` altına düşürmeme kuralı Safari/WebKit'e özgü bir web yamasıdır; Avalonia'da gereksizdir.
- **CSS `::before` / `::after` ve `display: contents` / WebKit Erişilebilirlik Tuzakları:** `Button` (FR15, Open questions) ve `SegmentedControl` (FR9, PR2) içindeki ekstra DOM düğümü açmamak için `::before`/`::after` kullanma veya WebKit'in `display: contents` üzerinde erişilebilir adı düşürmesini engelleme kuralları CSS/DOM motora özgüdür; Avalonia'da görsel ağaç (`ControlTemplate` / `Border` / `Canvas`) ve `AutomationProperties` üzerinden doğrudan temiz şekilde çözülür.
- **Dokunmatik Odaklı Parmak Kaydırma (Slide-off) İstisnası:** `Switch` (FR15) içindeki "parmak ray dışına kayıp bıraksa bile toggle etsin" kuralı küçük telefon ekranları için UIKit/web dokunma istisnasıdır; masaüstü fare kullanımında iptal davranışı (`70 px` takip sınırı dışında bırakınca iptal) daha doğaldır ve Avalonia'da işaretçi türüne (`PointerType.Touch` vs `Mouse`) göre ayrılmalıdır.
- **ARIA ve Zorlanmış Renkler (Windows High Contrast karşılığı var ama isimler Web):** `role="radiogroup"`, `aria-busy`, `aria-live="polite"`, `inert` ve CSS `forced-colors` (`Highlight`/`ButtonText`/`CanvasText`) web ARIA/CSS adlandırmasıdır; Avalonia 12'de karşılığı `AutomationProperties` (`LiveSetting`, `Name`, `HelpText`, `ItemStatus`) ve sistem yüksek kontrast tema kaynaklarıdır.
- **JavaScript Dinamik Modül Yükleme Gecikmesi:** `Button` (FR18) şartnamesindeki "ilk boyamadan sonra kesilmiş-metin ölçüm modülünü lazy-load etme" notu web paket boyutu optimizasyonudur; derlenmiş yerel/masaüstü Avalonia uygulamasında anlamsızdır.
