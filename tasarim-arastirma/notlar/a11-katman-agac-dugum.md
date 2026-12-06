# GÖREV A11 — Bileşen Düzeyinde "Premium Hissedilen" Tasarım Ayrıntıları Araştırması

> **Kapsam Notu:** Aşağıdaki bulgular Linear, Vercel Geist, Raycast, Figma UI3, Apple macOS HIG, Zed, Arc, Radix UI/shadcn, Emil Kowalski (Sonner/Vaul), Rauno Freiberg, `cmdk`, WAI-ARIA APG ve React Flow/Blender/Unreal arayüz belgelerinden derlenmiştir. Rowl Engine (C# Avalonia 12, masaüstü + tablet + telefon, kod bilmeyen yazar odaklı) için eklenen uygulama çıkarımları açıkça *"Rowl çıkarımı"* olarak işaretlenmiştir.

---

## 1. Açılır menü ve bağlam (sağ tık) menüsü

* **Ölçüler (px):**
  * Menü kabı genişliği genellikle `240px` veya minimum `128px` (`min-w-[8rem]`), iç dolgu (`padding`) `4px` (`p-1`) olarak kurulur .
  * Tetikleyici ile menü arasında `8px` (`top: calc(100% + 8px)`) dikey boşluk bırakılır .
  * Satır yüksekliği masaüstünde `28px` civarında kompakt tutulurken, tablet/telefonda uzun basma ile açılan bağlam menülerinde dokunma güvenliği gerekir (*Rowl çıkarımı*: dokunmatik modda satır yüksekliği en az `40–44px`).
* **Köşe (`border-radius`):**
  * Dış kap `12px` (Vercel Geist standardı) veya `6px–8px` (shadcn `rounded-md`); içindeki seçili/hover satırları eşmerkezli kalacak biçimde dış yarıçaptan küçük (`8px` veya `6px`) yuvarlanır .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Düz `border: 1px solid` yerine 4 katmanlı "border-as-shadow" yığını kullanılır :
    ```css
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.08),
      0 1px 1px rgba(0, 0, 0, 0.02),
      0 4px 8px -4px rgba(0, 0, 0, 0.04),
      0 16px 24px -8px rgba(0, 0, 0, 0.06);
    ```
* **Arka plan bulanıklığı:**
  * macOS HIG'de bağlam menüleri yarı saydam canlı (vibrant) menü materyali kullanır ; CSS karşılığı `backdrop-filter: blur(20px) saturate(180%)` ve `rgba(22, 22, 22, 0.65)` ile sağlanır .
* **Açılış/kapanış animasyonu:**
  * Süre `150ms – 250ms`; eğri `ease-out` veya `cubic-bezier(0.16, 1, 0.3, 1)` .
  * Asla `scale(0)`'dan başlatılmaz; `scale(0.93–0.97)` ve `opacity: 0` ile açılır .
  * `transform-origin`: Açılır menüde tetikleyici konumu (`--radix-popper-transform-origin`), sağ tık bağlam menüsünde tam imleç koordinatı (`transform-origin` açıldığı noktaya sabit) olur .
* **Klavye davranışı:**
  * `ArrowDown`/`ArrowUp` öğeler arası dolaşır ve uçtan uca sarar; `ArrowRight` alt menüyü açıp ilk öğeye odaklanır, `ArrowLeft` alt menüyü kapatır; `Enter`/`Space` çalıştırır; `Escape` menüyü kapatıp odağı tetikleyiciye döndürür; harf yazarak hızlı odaklanma (typeahead) desteklenir .
* **Karanlık temada nasıl yapılır:**
  * Yüzey `#0a0a0a` veya `rgba(22, 22, 22, 0.65)`; dış halka `0 0 0 1px rgba(255, 255, 255, 0.14)` ve altta çok koyu temas gölgeleri (`0 8px 16px -4px rgba(0,0,0,0.5)`) kullanılır . Yıkıcı eylemler (Sil) sistem kırmızısı ile ayrılır ve menü içinde yalnızca ana UI'da da var olan eylemler bulunur .
* **Ucuz görünme hataları:**
  * Dış kap ile iç satırın aynı köşe yarıçapına sahip olması sonucu köşelerin taşması; düz gri kalın `border`; `transform-origin: center` yüzünden menünün imleçten bağımsız şişmesi; sadece sağ tık menüsüne gizlenmiş, başka yerden ulaşılamayan özellikler .

---

## 2. Komut paleti

* **Ölçüler (px):**
  * Genişlik `max-width: 640px`, üstten konum `top: 20%`, giriş alanı `padding: 16px 20px` ve `font-size: 16px`, liste `max-height: 350px` ve `padding: 8px`, her öğe satırı `height: 44px`, `padding: 0 12px`, `font-size: 14px`, ikon `16x16px`, grup başlığı `11px` büyük harf .
* **Köşe (`border-radius`):**
  * Dış pencere `12px – 16px`, içteki seçili öğe satırları `8px` (Linear/Raycast eşmerkezli oran) .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Dış kenarlık `1px solid rgba(255, 255, 255, 0.1)`, iç parlama + derin düşme gölgesi:
    ```css
    box-shadow: 0 20px 70px -10px rgba(0, 0, 0, 0.5),
                0 0 0 1px rgba(255, 255, 255, 0.05) inset;
    ```
    Arama girişi ile liste arasında `border-bottom: 1px solid rgba(255, 255, 255, 0.1)` ayırıcısı yer alır .
* **Arka plan bulanıklığı:**
  * Arka plan perdesi (`[cmdk-overlay]`): `background-color: rgba(0, 0, 0, 0.6); backdrop-filter: blur(12px);` . Palet kabının kendisi Raycast stilinde yarı saydam buzlu cam `rgba(22, 22, 22, 0.75)` üzerinde çalışabilir .
* **Açılış/kapanış animasyonu:**
  * `150ms cubic-bezier(0.16, 1, 0.3, 1)` ile açılır; başlangıç durumu `transform: translate(-50%, -10px) scale(0.96); opacity: 0;` → hedef `scale(1)` .
  * `transform-origin`: Ortadan (`center`), üstten hafif aşağı kayma ile .
  * Alt sayfa/filtreleme sırasında yükseklik zıplaması yerine `--cmdk-list-height` ile `transition: height 150ms ease` uygulanır .
* **Klavye davranışı:**
  * `Cmd+K` / `Ctrl+K` açar; açıldığı anda odak doğrudan arama girişindedir; `ArrowDown`/`ArrowUp` seçili öğeyi (`aria-selected="true"`) değiştirir; `Enter` komutu çalıştırır; `Backspace` (boş girişte) alt sayfadan bir üst sayfaya döner; `Escape` kapatır .
* **Karanlık temada nasıl yapılır:**
  * Zemin `rgba(22, 22, 22, 0.75)`, seçili satır `rgba(255, 255, 255, 0.06)`, ana metin `#ededed`, ikincil metin `#888888`, kenarlık `rgba(255, 255, 255, 0.1)` .
* **Ucuz görünme hataları:**
  * Sonuç listesi kısaldıkça pencerenin aniden zıplaması (height animasyonu olmaması); arama yazarken düzen kayması (layout shift); açılışta yavaş `300ms+` animasyonla kullanıcının ilk tuş vuruşunu kaçırması; sağ tarafta kısayol `<kbd>` rozetlerini gereksiz neon renklerle boyamak .

---

## 3. Araç ipucu (tooltip)

* **Ölçüler (px):**
  * Dolgu `px-3 py-1.5` (`12px` yatay, `6px` dikey), metin boyutu `12px` (`text-xs`), tetikleyici ile ara mesafe (`sideOffset`) `4px – 6px`, satır kırma için `max-width: 200px – 220px` .
* **Köşe (`border-radius`):**
  * Geist ve shadcn standardı `6px` (`rounded-md`) .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Sıkı kontak gölgesi + `0 0 0 1px rgba(255,255,255,0.12)` ince kenar halkası; yüksek kontrastlı koyu/ters zemin kullanılır .
* **Arka plan bulanıklığı:**
  * Çoğunlukla opak yüksek kontrastlı zemin tercih edilir; macOS'ta arka plan karmaşıksa okunabilirliği korumak için hafif yarı saydamlık veya yüksek kontrastlı dolgu uygulanır .
* **Açılış/kapanış animasyonu:**
  * Süre `125ms – 200ms`, eğri `ease-out`, başlangıç `scale(0.95) opacity: 0`, `transform-origin` tetikleyici yönüne bağlıdır (`--radix-tooltip-content-transform-origin` / `--radix-popper-transform-origin`) .
  * İlk ipucu için `delayDuration` (`300ms – 700ms`, Radix varsayılanı `700ms`) beklenir; ancak kullanıcı bir ipucunu açtıktan sonra yanındaki diğer araçlara geçerken sonraki ipuçları `0ms` (`[data-instant]`) gecikmesiz açılır .
* **Klavye davranışı:**
  * Tetikleyici klavye odağı aldığında (`onFocus`) açılır, `onBlur` ve `Escape` ile kapanır; ipucunun kendisi **asla odak almaz** ve içine tıklanabilir buton konmaz, metni `aria-describedby` ile okutulur .
* **Karanlık temada nasıl yapılır:**
  * Zemin panel yüzeyinden bir ton daha yüksek (`#1c1c1f` veya `#27272a`), çevresi `1px solid rgba(255,255,255,0.12)` kenar halkalı tutulur; böylece koyu kanvas üzerinde kaybolmaz.
* **Ucuz görünme hataları:**
  * Fare imleci geçerken gecikmesiz yanıp sönen (strobe) ipuçları; butonun görünür etiketini aynen tekrar eden gereksiz metinler ; içine form veya link koymak .

---

## 4. Açılır pencere (popover)

* **Ölçüler (px):**
  * Varsayılan genişlik `240px – 288px` (`w-72`), iç dolgu `16px` (`p-4`), tetikleyici mesafesi `4px – 8px` .
* **Köşe (`border-radius`):**
  * Geist'te `12px`, shadcn'de `6px – 8px` .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Açık ve koyu temada 4 katmanlı yükselti gölgesi (`0 0 0 1px` kenar halkası + temas + orta + derin yayılım gölgesi) kullanılır .
* **Arka plan bulanıklığı:**
  * macOS HIG'de popover'lar yarı saydam sistem materyali ve canlılık (vibrancy) katmanı taşır ve tetikleyiciye okla veya hizayla bağlanır ; arka planı karartmaz (dimming overlay koymaz) .
* **Açılış/kapanış animasyonu:**
  * Süre `125ms – 200ms`, eğri `ease-out`, başlangıç `scale(0.95) opacity: 0`, `transform-origin: var(--radix-popover-content-transform-origin)` ile tam tetikleyiciden doğar; ekran kenarına çarpıp yön değiştirirse `transform-origin` dinamik olarak güncellenir .
* **Klavye davranışı:**
  * İçindeki etkileşimli denetimler (filtre, renk seçici, küçük form) arasında `Tab` ile gezilir; dışarı tıklama veya `Escape` tuşu pencereyi kapatıp odağı tetikleyiciye geri verir .
* **Karanlık temada nasıl yapılır:**
  * İçerik arka planı kanvastan belirgin biçimde ayrılan `#111111` veya `rgba(22, 22, 22, 0.75)` + `0 0 0 1px rgba(255,255,255,0.14)` dış kontur.
* **Ucuz görünme hataları:**
  * Popover açıldığında arka planı karartıp kullanıcıyı kilitlemek (bunu modal yapar); `transform-origin: center` kullanıp tetikleyiciden kopuk büyütmek; küçük bir popover içine çok adımlı ağır ayar sayfası tıkıştırmak .

---

## 5. İletişim kutusu (dialog/modal)

* **Ölçüler (px):**
  * Genişlik `max-w-lg` (`512px`), iç boşluk `p-6` (`24px`), başlık/gövde/alt düğmeler arası boşluk `gap-4` (`16px`) . Mobilde alt çekmece (sheet) olarak tam genişliğe yakın çalışır (*Rowl çıkarımı*).
* **Köşe (`border-radius`):**
  * Masaüstünde `8px – 12px` (`sm:rounded-lg` veya Geist `12px`) .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Arka perde (`overlay`): `bg-black/80` veya `rgba(0,0,0,0.6)` ; içerik kutusu `1px` yarı saydam sınır halkası + derin `shadow-lg` .
* **Arka plan bulanıklığı:**
  * Perde katmanında hafif `backdrop-filter: blur(4px – 12px)` odağı arka plandan ayırır; Geist'te modal yüzeyi yükseltilmiş materyal (elevated material) kullanır .
* **Açılış/kapanış animasyonu:**
  * Süre masaüstü dialoglarda `200ms`, alt çekmecelerde `200ms – 500ms` .
  * Eğri: Dialog için `cubic-bezier(0.16, 1, 0.3, 1)` / `ease-out`; mobil çekmece (Vaul) için `cubic-bezier(0.32, 0.72, 0, 1)` .
  * Başlangıç: `scale(0.95) translateY(4px) opacity: 0`; **`transform-origin: center`** (tetikleyiciye değil ekran merkezine bağlıdır) .
* **Klavye davranışı:**
  * Odak kutu içinde hapsedilir (**focus trap**): `Tab` ve `Shift+Tab` dışarı kaçmaz; açılışta odak ilk etkileşimli öğeye gider; `Escape` kapatıp odağı açan düğmeye döndürür . Yıkıcı onay pencerelerinde (AlertDialog) dışarı tıklama ile kapanma kapatılır.
* **Karanlık temada nasıl yapılır:**
  * Arka perde `rgba(0,0,0,0.75–0.80)`, diyalog yüzeyi `#141416` (ana kanvas `#0b0b0c`'den bir basamak açık), üst/dış sınır `1px solid rgba(255,255,255,0.12)`.
* **Ucuz görünme hataları:**
  * Odak tuzağı olmaması ve `Tab`'ın arka sayfadaki panellere geçmesi; `scale(0)`'dan veya aşırı sıçramalı (`bounce`) animasyonla açılması; kutunun içinde iç içe ikinci kenarlıklı kartlar yığmak .

---

## 6. Bildirim (toast)

* **Ölçüler (px):**
  * Sonner standardı sabit genişlik `--width: 356px`, iç dolgu `16px` (`p-4`), elemanlar arası dikey yığın boşluğu ve esnek yükseklik .
* **Köşe (`border-radius`):**
  * `8px – 12px` (`rounded-xl` veya `0.75rem`) .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * `1px` ince sınır + yumuşak yayılımlı gölge: `box-shadow: 0 4px 12px rgba(0, 0, 0, 0.1)` ve derinlikte arkaya giden kartlarda gölge geçişi (`transition: box-shadow 400ms ease`) uygulanır; arkadaki yığılmış bildirimlerin gölgesi büyüyüp çamurlaşmasın diye küçültülür .
* **Arka plan bulanıklığı:**
  * Çoğunlukla opak kart yüzeyi tercih edilir; yığın halindeyken alttaki kartların metni üsttekiyle karışmasın diye tam opaklık gerekir (*Rowl çıkarımı*).
* **Açılış/kapanış animasyonu:**
  * **`@keyframes` yerine CSS `transition` kullanılır** çünkü çoklu bildirim geldiğinde animasyon yarıda kesilebilir (interruptible) olmalıdır .
  * Süre ve eğri: `transform 400ms cubic-bezier(0.16, 1, 0.3, 1), opacity 400ms ease` .
  * Başlangıç: `translateY(100%) scale(0.9)` (`opacity: 0`) → aktif `translateY(0) scale(1)`. Yığındaki arka kartlar derinlik ölçeğiyle küçülür: `scale(calc(1 - (var(--toasts-before) * 0.05)))` ve `transform-origin` açıldığı kenara göre (ör. alt köşe için `bottom center`) hizalanır .
* **Klavye davranışı:**
  * Polite live region (`Notifications alt+T`) olarak sunulur; `Alt+T` basıldığında yığın genişler, odak bildirim alanına geçer ve **otomatik kapanma zamanlayıcısı duraklar**; `Tab` ile kartlar ve kapat/geri al düğmeleri gezilir .
* **Karanlık temada nasıl yapılır:**
  * Koyu yüzey `#18181b` (`zinc-900`), `1px solid rgba(255,255,255,0.1)` kenarlık; başarı/uyarı/hata durumları tüm kartı boyamak yerine yalnızca sol ikonu renklendirir (*Rowl çıkarımı*).
* **Ucuz görünme hataları:**
  * `@keyframes` kullanıp ardışık 3 bildirimde kartların zıplaması; üst üste yığılırken `scale` ve `box-shadow` azaltılmadığı için koyu siyah leke oluşması; fare üzerindeyken veya `Alt+T` sonrası sayacın hâlâ akıp bildirimi kullanıcının elinden kaçırması .

---

## 7. Panel başlığı ve panel sekmesi

* **Ölçüler (px):**
  * İkincil/kompakt panel başlığı `32px`, birincil IDE sekme şeridi `35px – 36px` (VS Code / Zed standardı), geniş/dokunmatik uyumlu modern panel başlığı `40px` .
  * Sekme metni `11px – 13px` (Figma UI3 panel başlığı `11px`, IDE sekmeleri `12–13px`), kapatma ikonu `14x14px – 16x16px` .
* **Köşe (`border-radius`):**
  * Kenetli (docked) panellerde `0px` (Figma UI3 başlangıçta yüzen `12–13px` yuvarlatılmış adacıklar denemiş ancak kullanıcı geri bildirimleriyle görsel gürültüyü azaltmak için kenarlara kenetli panellere geri dönmüştür) ([Figma UI3](https://www.figma.com/blog/our-approach-to-designing-ui3/), [midio/UI3]). Sekme içi hap (segmented/pill) görünümde `6px`.
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Başlık altında `border-bottom: 1px solid rgba(255, 255, 255, 0.1)`; aktif sekmede ya `2px` vurgu çizgisi (`border-bottom: 2px solid var(--accent)`) ya da alt çizgiyi şeffaf yapıp gövde arka planıyla birleştirme (`border-bottom: 1px solid transparent`) uygulanır .
* **Arka plan bulanıklığı:**
  * Pencere dışı/yan çubuk alanlarında macOS vibrancy (`blur(20px) saturate(180%)`) kullanılabilir; aktif içerik panel başlığı genellikle okunabilirlik için opaktır ([Apple HIG](https://developer.apple.com/design/human-interface-guidelines/sidebars)).
* **Açılış/kapanış animasyonu:**
  * Sekme geçişi **anlık (`0ms – 60ms`)** olmalıdır; Zed'de sekme değişimi 60Hz+ altında sıfır gecikme hedefler . Yalnızca aktif sekme alt çizgisi veya hover arka planında `100–120ms ease` geçişi kullanılır; `transform-origin` alt çizgi için `center`.
* **Klavye davranışı:**
  * `Ctrl+Tab` / `Ctrl+Shift+Tab` (veya `Cmd+Option+Left/Right`) sekmeler arası geçer; sekme şeridi odaklandığında `ArrowLeft`/`ArrowRight` gezinir, `Delete` veya `Ctrl+W` kapatır. Zed'de tek tıkla açılan dosya *eğik yazılı önizleme sekmesi* (preview tab) olur, düzenlenince kalıcı sekmeye terfi eder .
* **Karanlık temada nasıl yapılır:**
  * Pasif sekme çubuğu `#121215`, aktif sekme içerik gövdesiyle aynı `#18181b` tonuna yükseltilir; sekme ayırıcıları tam yükseklik yerine içte `14px` yükseklikte soluk çizgiler (`rgba(255,255,255,0.08)`) olarak verilir .
* **Ucuz görünme hataları:**
  * Figma UI3'ün ilk sürümünde eleştirildiği gibi her kenetli panelin etrafına gereksiz boşluk ve ağır gölge koyarak kanvas alanını yemek ; sekme geçişine `300ms` kayma animasyonu koyup arayüzü ağırlaştırmak; aktif olmayan sekmelerin kapatma (`×`) butonunu sürekli parlatıp görsel gürültü yaratmak.

---

## 8. Ağaç görünümü (tree/hierarchy satırı)

* **Ölçüler (px):**
  * Kenar çubuğu genişliği `240px – 260px` (Figma UI3 `240px`, Linear `240px`, Zed `240–300px`) .
  * Satır yüksekliği Figma UI3'te `24px`, Linear'da `28px`; yazı boyutu `11px – 13px`; seviye başına girinti (`indent_size`) `12px – 20px` (Figma `12px`, Zed `~20px`) .
* **Köşe (`border-radius`):**
  * Satır vurgusu `6px` (Linear & Arc kenar çubuğu satırları) .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Satırlarda kutu kenarlığı veya gölge olmaz; panel ayrımı için sağda `border-right: 1px solid rgba(255, 255, 255, 0.08)` ve hiyerarşi derinliği için ince dikey girinti kılavuz çizgileri (indent guides) kullanılır .
* **Arka plan bulanıklığı:**
  * macOS kenar çubukları yarı saydam materyal (`Apple HIG Sidebars`) taşır; içerik aşağı kayarken üst ebeveyn düğüm yapışkan (sticky scroll) kalabilir ([Apple HIG](https://developer.apple.com/design/human-interface-guidelines/sidebars), [Zed]).
* **Açılış/kapanış animasyonu:**
  * Hover ve seçim geçişi `120ms ease`; açılır/kapanır ok (chevron) döndürmesi `120–150ms ease-out`, `transform-origin: center` (yaprak satır açılımları yüksek performansta anlık veya `150ms` yükseklik kaymasız) .
* **Klavye davranışı:**
  * WAI-ARIA Tree View tek bir `Tab` durağına sahiptir; `ArrowDown`/`ArrowUp` görünür düğümler arasında gezer; `ArrowRight` kapalı dalı açar (odak yerinde kalır), açıksa ilk çocuğa iner; `ArrowLeft` açık dalı kapatır, kapalı veya yapraksa ebeveyne zıplar; `Home`/`End` ilk/son görünür düğüme gider; `Shift+Arrow` çoklu seçim yapar; harf yazma (typeahead) eşleşen düğüme atlar .
* **Karanlık temada nasıl yapılır:**
  * Kenar çubuğu `#0f1011`, normal metin `#98989f` (ikon `opacity: 0.8`), hover `rgba(255,255,255,0.04)`, seçili satır `rgba(255,255,255,0.08)` + `#f7f7f8` + `font-weight: 500`; kısayol veya eylem rozetleri yalnızca hover/seçili satırda görünür .
* **Ucuz görünme hataları:**
  * Her ağaç satırının etrafına kutu/kenarlık çizmek ; tek çocuklu zincir klasörleri sıkıştırmadan (auto-fold olmadan) ekranı boş yere derinleştirmek ; sağ oka basınca doğrudan çocuğa geçmek yerine açmayı unutmak; sil/gizle/kilitle ikonlarını tüm satırlarda her zaman görünür bırakmak.

---

## 9. Liste satırı ve seçili satır

* **Ölçüler (px):**
  * Kenar çubuğu/yoğun liste satırı `28px` (Linear), komut paleti/varlık listesi satırı `44px` (`cmdk`), yatay dolgu `8px – 12px`, ikon `16x16px` + `8–10px` boşluk, metin `13px – 14px` .
* **Köşe (`border-radius`):**
  * Yoğun listelerde `6px`, daha geniş listelerde `8px` .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Satırlar arası ağır alt çizgi veya kutu gölgesi yerine yumuşak arka plan farkı tercih edilir; yalnızca klavye odağı görünürken (focus-visible) net odak halkası çizilir (*Rowl çıkarımı*).
* **Arka plan bulanıklığı:**
  * Yok (metin okunabilirliğini ve kaydırma performansını korumak için saydamlık yalnızca çok düşük alfa dolguda kullanılır).
* **Açılış/kapanış animasyonu:**
  * Hover ve seçim durumu `100ms – 120ms ease` arka plan/renk geçişi; liste satırına uzun basmada hafif dokunsal/ölçek tepkisi `100ms` .
* **Klavye davranışı:**
  * `ArrowDown`/`ArrowUp` satırlar arası gezer, `Enter`/`Space` seçer/açar, `Home`/`End` başa/sona gider; tek satır uzun metinde `text-overflow: ellipsis` ile kesilir .
* **Karanlık temada nasıl yapılır:**
  * Seçili satır cırtlak mavi veya parlak mor dolgu yerine düşük opaklıklı beyaz tint (`rgba(255, 255, 255, 0.08)` veya `0.06`), beyaz metin (`#f7f7f8` / `#ededed`) ve tam opaklıkta (`opacity: 1`) ikon kullanır .
* **Ucuz görünme hataları:**
  * Seçili satırı neon mavi/mor degradeyle boyamak ; seçili duruma `font-weight: 700` verip metni genişleterek satırı zıplatmak (bunun yerine `400` → `500` geçişi kullanılır) ; her satırın altına `1px` tam genişlikli çizgi çekmek.

---

## 10. Kaydırma çubuğu

* **Ölçüler (px):**
  * Zed/Arc tarzı minimalist çubuk `6px` genişlik/yükseklik (`width: 6px; height: 6px`), shadcn `ScrollArea` varsayılanı `10px` (`w-2.5`) .
* **Köşe (`border-radius`):**
  * Tam yarım daire hap biçimi: `6px` çubukta `3px` (`border-radius: 3px`) veya `9999px` .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Ray (`track`) tamamen şeffaftır (`background: transparent`), kenarlık veya gölge konmaz; yalnızca tutamaç (`thumb`) görünür . Zed'de kod/konsol çubuğu izi arama eşleşmesi ve tanı (hata/uyarı) işaretlerini barındıran ince bir gösterge oluğu işlevi görür .
* **Arka plan bulanıklığı:**
  * Yok; bunun yerine alttaki içeriği kapatmayan düşük opaklıklı yarı saydam tutamaç (`rgba(255,255,255,0.15)`) kullanılır .
* **Açılış/kapanış animasyonu:**
  * Boştayken gizlenip (`opacity: 0`) kaydırma/hover sırasında `150ms ease` ile görünür hale gelir (`opacity: 1`); `hover` durumunda tutamaç opaklığı `0.15`'ten `0.30`'a çıkar .
* **Klavye davranışı:**
  * Kaydırılabilir bölge odaklanabilirse `PageUp`/`PageDown`, `Home`/`End` ve `ArrowUp`/`ArrowDown` ile kayar; `scrollbar-gutter` veya üst üste bindirilen (overlay) çubuk sayesinde yatay düzen kayması yaşanmaz (*Rowl çıkarımı*).
* **Karanlık temada nasıl yapılır:**
  * `color-scheme: dark` ile sistem çubuğu beyaz parlamaz; özel tutamaç `rgba(255, 255, 255, 0.15)`, hover `rgba(255, 255, 255, 0.30)`, ray `transparent` .
* **Ucuz görünme hataları:**
  * Koyu temada bembeyaz Windows/tarayıcı varsayılan `17px` kaydırma çubuğunun görünmesi (`color-scheme: dark` eksikliği); iç içe iki kaydırma çubuğunun yan yana binmesi; ok düğmeli (stepper arrow) hantal raylar.

---

## 11. Bölücü/ayraç

* **Ölçüler (px):**
  * Yatay ayraç: `width: 100%; height: 1px; margin: 12px 0` (menü içinde `margin: 4px 0`). Dikey ayraç (araç çubuğu veya kırıntı menüsü içinde): `width: 1px; height: 14px; margin: 0 8px` .
* **Köşe (`border-radius`):**
  * `0px` (keskin saç teli çizgisi).
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * `border: none; background-color: rgba(255, 255, 255, 0.08)` (koyu) veya `rgba(0, 0, 0, 0.1)` (açık); çift çizgili kabartmalı (bevel) gölge kullanılmaz .
* **Arka plan bulanıklığı:**
  * Yok; şeffaf beyaz/siyah alfa değerinin kendisi alttaki zeminle doğal karışır.
* **Açılış/kapanış animasyonu:**
  * Statiktir; yalnızca yeniden boyutlandırılabilir panel ayırıcısı (splitter) üzerine gelindiğinde vurgu rengi `120ms ease` ile belirir (*Rowl çıkarımı*).
* **Klavye davranışı:**
  * Dekoratif ayraçlar odak almaz; ancak iki paneli ayıran sürüklenebilir bölücü (splitter) erişilebilirlik için odak alabilir ve `Arrow` tuşlarıyla panel genişliğini adım adım değiştirebilir (*Rowl çıkarımı*).
* **Karanlık temada nasıl yapılır:**
  * Asla opak `#333` veya `#555` gri verilmez; `rgba(255, 255, 255, 0.06 – 0.10)` gibi düşük opaklıklı saç teli beyazı kullanılır .
* **Ucuz görünme hataları:**
  * Her küçük grubun arasına çizgi koyup "kutu içinde kutu" gürültüsü üretmek (boşlukla ayrışabilecek yerde çizgi kullanmamak gerekir) ; `2px` veya opak sert gri çizgi çekmek.

---

## 12. Rozet/etiket (badge/chip)

* **Ölçüler (px):**
  * Kompakt/satır içi rozet yüksekliği `22px – 24px`, etkileşimli filtre chip'i `~28px`, dolgu `2px 8px` ile `4px 10px` arası (`0 8px`), yazı `11.5px – 12px`, `font-weight: 500`, ikonla metin arası `gap: 6px` .
* **Köşe (`border-radius`):**
  * Durum/kategori rozeti `4px – 6px`; etiket hapı (pill) `9999px` .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * İnce tek piksel çevre: `border: 1px solid rgba(255, 255, 255, 0.08)` (hover'da `0.16`); gölge kullanılmaz .
* **Arka plan bulanıklığı:**
  * Yok; düşük doygunluklu yarı saydam renk dolgusu veya yüzey tonu `#161b22` kullanılır .
* **Açılış/kapanış animasyonu:**
  * Etkileşimli chip'lerde `background 150ms ease, color 150ms ease, border-color 150ms ease`; eklenen/silinen etiketlerde `150ms ease-out` `scale(0.95) opacity: 0`, `transform-origin: center` .
* **Klavye davranışı:**
  * Sadece okuma amaçlı rozet odak almaz; filtre chip'i ise `Tab` ile odaklanır, `Enter`/`Space` seçili durumu açıp kapatır, silinebilir etiketlerde `Backspace`/`Delete` etiketi kaldırır (*Rowl çıkarımı*).
* **Karanlık temada nasıl yapılır:**
  * Doygun neon dolgu yerine düşük doygunluklu %10–15 renk dolgusu + aynı rengin açık pastel tonunda metin + %20 opaklıkta ince kenarlık; nötr rozetlerde `#161b22` zemin ve `#9099a4` metin .
* **Ucuz görünme hataları:**
  * Koyu ekranda fosforlu yeşil/mor rozetlerin gözü yorması; rozetlerle düğmelerin ayırt edilememesi; alt alta çok satıra taşan uzun cümleleri chip içine sokmak (`white-space: nowrap` bozulması) .

---

## 13. Klavye kısayolu gösterimi (kbd)

* **Ölçüler (px):**
  * Yükseklik `20px` (shadcn `h-5`; Raycast/Linear `20px – 22px`), minimum genişlik `20px`, dolgu `0 5px` (veya `px-1.5`), yazı boyutu `10px – 11px` eş aralıklı (monospace) veya sistem yazı tipi .
* **Köşe (`border-radius`):**
  * `4px` (`rounded`) .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Fiziksel tuş başlığı hissi veren mikro 3B katmanlar:
    ```css
    background: linear-gradient(180deg, rgba(255, 255, 255, 0.08) 0%, rgba(255, 255, 255, 0.02) 100%);
    background-color: #161b22;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-bottom-color: rgba(0, 0, 0, 0.6);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.1), 0 1px 2px rgba(0, 0, 0, 0.4);
    ```
    .
* **Arka plan bulanıklığı:**
  * Yok; yalnızca üstten alta çok hafif %2–8 parlaklık eğimi bulunur.
* **Açılış/kapanış animasyonu:**
  * Statik gösterge; kenar çubuğu satırlarında yalnızca satır hover veya seçili iken görünür (`display: inline-flex` / `opacity`) ve `120ms ease` ile belirir .
* **Klavye davranışı:**
  * Tıklanamaz ve odaklanamaz (`pointer-events: none; user-select: none`); macOS'ta `⌘` Windows/Linux'ta `Ctrl` olarak işletim sistemine göre uyarlanır; tablet/telefonda donanım klavyesi yoksa gizlenir ([shadcn kbd], *Rowl çıkarımı*).
* **Karanlık temada nasıl yapılır:**
  * Zemin `#161b22`, üst iç parlama `inset 0 1px 0 rgba(255,255,255,0.1)`, alt kenar `rgba(0,0,0,0.6)`, metin `#8a8a93` veya `#f0f2f5` .
* **Ucuz görünme hataları:**
  * `⌘ + K` yerine artı işaretini de tuş kutusuna koymak (her tuşu ayrı `<kbd>` kutusuna bölmek gerekir) ; telefon/tablet dokunmatik ekranında kullanıcıya klavye kısayolu gösterip kafa karıştırmak; kenar çubuğundaki 20 satırın hepsinde sürekli kısayol kutusu sergileyerek kalabalık yaratmak .

---

## 14. Boş durum

* **Ölçüler (px):**
  * Ortalanmış dikey düzen: üstte monokrom/çizgisel simge (`32–48px`), başlık (`14–16px`), kısa açıklama (en fazla `280–360px` satır genişliği, `13px`), altta **tek bir ana eylem düğmesi** (ve gerekiyorsa ikincil dokümantasyon bağlantısı) .
* **Köşe (`border-radius`):**
  * Dış çerçeve kullanılıyorsa panelle uyumlu `8px – 12px`; eylem düğmesi sistem standardı `6px` .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Çoğu zaman kenarlıksız geniş nefes alanı bırakılır; sürükle-bırak alanı (ör. Varlıklar paneli) ise `1px dashed rgba(255, 255, 255, 0.14)` kesikli sınır kullanır (*Rowl çıkarımı*).
* **Arka plan bulanıklığı:**
  * Yok; panel zemini üzerinde sakin boşluk (whitespace) ile odak oluşturulur.
* **Açılış/kapanış animasyonu:**
  * Veri gelip boş durum kaybolurken ani sıçrama yerine `150ms ease-out` opaklık geçişi (`opacity: 0 → 1`) uygulanır; yükleme/hata/boş durum simgeleri aynı çizgi kalınlığını paylaşır .
* **Klavye davranışı:**
  * Ana eylem düğmesi `Tab` ile doğrudan erişilebilir olmalıdır; Linear tarzında boş görünüm ilgili kısayolu (`N` veya `C`) gösterip tek tuşla yaratımı başlatabilir .
* **Karanlık temada nasıl yapılır:**
  * Renkli stok vektör illüstrasyonlar yerine koyu zeminle uyumlu ince çizgili monokrom ikonlar (`rgba(255,255,255,0.28)`), olumlu/eyleme dönük başlık (*"İlk sahneni oluştur"* gibi), soluk açıklayıcı alt metin .
* **Ucuz görünme hataları:**
  * Kurumsal stok "el sallayan karakter" çizimleri ; arama sonucu sıfırken "Filtreleri temizle" yerine "İlk öğeni oluştur" yazmak ; düğme gibi görünen ama tıklanamayan sahte metinler koymak .

---

## 15. Yükleniyor iskeleti

* **Ölçüler (px):**
  * Gerçek bileşenin birebir ölçüsünü taklit etmelidir (düzen zıplamasını önlemek için): metin satırı `12–16px` yükseklik, liste/ağaç satırı `24–28px`, küçük resim/avatar için sabit `width === height` .
* **Köşe (`border-radius`):**
  * Metin ve rozetler `4px – 6px`, kart/kapsayıcılar `12px – 16px`, avatarlar `50%` .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Kenarlık ve gölge içermez; düz dolgu veya yatay parıltı (shimmer) gradyanı kullanır (`background-size: 300% 100%`) .
* **Arka plan bulanıklığı:**
  * Yok.
* **Açılış/kapanış animasyonu:**
  * **Shimmer (önerilen):** Soldan sağa `1.5s linear infinite` (`background-position: 100% 0` → `-200% 0`), bekleme süresini daha kısa hissettirir .
  * **Pulse (daha az GPU yükü):** `1.6s ease-in-out infinite` (`opacity: 1 ↔ 0.4`) .
  * `prefers-reduced-motion: reduce` aktifken animasyon tamamen durdurulur .
* **Klavye davranışı:**
  * İskeletler etkileşimsizdir ve odak almaz; kapsayıcı `aria-busy="true"` ile işaretlenir (*Rowl çıkarımı*).
* **Karanlık temada nasıl yapılır:**
  * Asla parlak beyaz parlama (`#ffffff`) kullanılmaz; zemin `#27272a`, parıltı şeridi `#3f3f46` gibi çok düşük kontrast farkıyla ayarlanır .
* **Ucuz görünme hataları:**
  * `0.6s` gibi telaşlı hızlı shimmer kullanmak; koyu temada göz alan beyaz şerit geçirmek; `100ms`'den kısa yüklemelerde bile iskelet gösterip ekranı kırpıştırmak (flash) .

---

## 16. Düğüm grafiği düğümü ve bağlantı kablosu

* **Ölçüler (px):**
  * Düğüm başlık dolgusu `8px 12px`, gövde dolgusu `10px 12px` (içerideki girdiler kenardan en az `8px` uzakta); port (soket) görsel çapı `8px – 10px`, **görünmez tıklama/dokunma hedef alanı (hitbox) en az `16px – 20px`**; bağlantı kablosu kalınlığı `2px – 3px`; arka plan nokta ızgarası `20px – 30px` aralıklıdır .
* **Köşe (`border-radius`):**
  * Sıkı teknik geometri: **`6px – 8px`** (çok yuvarlak düğümler oyuncak/şema gibi durur); portlar yuvarlak veya yumuşatılmış kare (`rounded-full` / `3px`) .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Varsayılan düğüm: `border: 1px solid rgba(255, 255, 255, 0.1)`.
  * Seçili düğüm: vurgu rengi kenarlığı (`#3574F0`) + çift katmanlı gölge/hale:
    ```css
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.5), 0 0 0 2px rgba(53, 116, 240, 0.6);
    ```
    Portlarda düğüm gövde renginde `2px` ayırıcı çerçeve (`border: 2px solid #17171a`) bulunur .
* **Arka plan bulanıklığı:**
  * Yakınlaştırma/kaydırma performansını (60fps) bozacağından düğümlerde canlı blur **kullanılmaz**; opak katmanlı yüzeyler (`#17171a` gövde, `#202024` başlık) tercih edilir .
* **Açılış/kapanış animasyonu:**
  * Hover/seçim kenar rengi `150ms ease`; port hover büyümesi `transform: scale(1.25)` (`transform-origin: center`); kablo sürüklerken uyumlu hedef portlar vurgulanıp uyumsuz portlar soluklaştırılır; kesikli akan kablo animasyonu (`stroke-dasharray`) **yalnızca** canlı çalışan/önizlenen akış yolunda kullanılır .
* **Klavye davranışı:**
  * `Arrow` tuşları seçili düğümü kaydırır, `Delete`/`Backspace` seçili düğüm veya kabloyu siler, `Space` + sürükleme veya orta tuş kanvası kaydırır, `Ctrl/Cmd+D` çoğaltır, `F` seçime odaklanır (*Rowl çıkarımı*).
* **Karanlık temada nasıl yapılır:**
  * Kanvas `#121214` veya `#18181b`; ızgara noktaları `rgba(255, 255, 255, 0.07)`; başlık `#202024` (üstte kategori renginde `3px` şerit), gövde `#17171a`, metin `#ededef` / `#90909a`. Veri tiplerine göre semantik port ve kübik Bezier kablo renk geçişi (akış: `#F4D06F`, mantıksal/bool: `#FF4F5E`, sayı: `#59E3A7`, metin/diyalog: `#B159E3`) .
* **Ucuz görünme hataları:**
  * `8px` porta tıklamak için kullanıcıyı piksel avcılığına zorlamak (geniş görünmez hitbox koymamak); tüm kabloları sürekli hareketli kesikli çizgi yapıp göz yormak; `1px` incecik kablonun ızgarada kaybolması veya `5px` kalın kablonun çizgi film gibi durması; `16–20px` aşırı yuvarlak köşeler .

---

## 17. Durum çubuğu

* **Ölçüler (px):**
  * VS Code `22px`, Zed `24px`, Figma `24px – 28px`, Linear etkileşimli araç çubuğu `28px`; yazı boyutu `11px – 12px` (`12–13px` Linear), öğeler arası boşluk `16px` veya `6–8px` iç dolgu (`0 5px` VS Code, `0 12px` Zed/Linear) .
* **Köşe (`border-radius`):**
  * Çubuğun kendisi `0px` (pencere tabanına tam oturur); içindeki tıklanabilir durum öğeleri hover'da `4px – 6px` hap arka planı alır .
* **Kenar/gölge katmanları (CSS değerleriyle):**
  * Üstte `border-top: 1px solid rgba(255, 255, 255, 0.06)`, gölgesiz .
* **Arka plan bulanıklığı:**
  * Yok; alttaki panelleri temiz kapatmak için düz koyu zemin `#0d0d0d` kullanılır .
* **Açılış/kapanış animasyonu:**
  * Çubuğun kendisi sabittir; içindeki tıklanabilir düğmelerde `100ms ease` hover tonu ve hata/uyarı sayacı değişiminde sayısal zıplamayı önlemek için sabit genişlikli rakamlar (`tabular-nums`) kullanılır (*Rowl çıkarımı*).
* **Klavye davranışı:**
  * Panelleri açıp kapatan hızlı tetikleyiciler (ör. Konsol, Önizleme), yakınlaştırma yüzdesi veya hata sayacı tıklanabilir ve `Tab` ile erişilebilir olur; klavyeyle etkinleştirildiğinde ilgili panel veya menüyü açar .
* **Karanlık temada nasıl yapılır:**
  * Pencere tabanı `#0d0d0d` (ana içerikten hafifçe koyu), metin `#71717a`, hata/uyarı sayıları yalnızca sorun `> 0` olduğunda renklenir .
* **Ucuz görünme hataları:**
  * Durum çubuğunu parlak mavi/mor renkle boyayıp yazarın dikkatini hikâye sahnesinden çalmak; telefonda dar ekranda alt çubuğu 10 bilgiyle doldurup metinleri üst üste bindirmek.

---

## Rowl editörü için uygulanabilir 15-25 somut kural

*(Bu bölüm, yukarıdaki kaynaklardan elde edilen ölçülerin Rowl Engine — C# Avalonia 12, masaüstü + tablet + telefon, kod bilmeyen yazar, 6 panel — bağlamına uygulanmış ölçülebilir tasarım sözleşmesidir.)*

1. **Koyu zemin hiyerarşisi ("No Pure Black"):** Ana pencere tabanı `#0B0C0E`, kenar çubukları (Hiyerarşi, Varlıklar) `#0F1012`, çalışma kanvası (Düğüm grafiği, Oyun önizlemesi) `#141519` ve yüzen katmanlar (Açılır menü, Komut paleti, Popover) `#1B1D22` olarak tanımlanacak; `#000000` saf siyah hiçbir yüzeyde kullanılmayacaktır .
2. **Kenetli panel disiplini (Figma UI3 dersi):** Hiyerarşi, Denetçi, Varlıklar, Konsol ve Oyun önizlemesi masaüstünde `0px` dış köşe yarıçapı ile pencere kenarına kenetli (`Docked`) çalışacak ve aralarında `1px` saç teli ayırıcı (`rgba(255,255,255,0.08)`) kullanacaktır; yalnızca geçici yüzen pencereler (`12px`) yuvarlatılacaktır ([Figma UI3](https://www.figma.com/blog/our-approach-to-designing-ui3/)).
3. **Eşmerkezli köşe yarıçapı formülü:** Dış kabı `12px` `CornerRadius` olan her menü, komut paleti ve popover içinde satırların/öğelerin köşe yarıçapı dış yarıçaptan iç boşluk çıkarılarak (`12px - 4px = 8px`) hesaplanacaktır .
4. **Avalonia `BoxShadows` çok katmanlı sınır standardı:** Tüm yüzen katmanlarda düz kenarlık yerine Avalonia `BoxShadow` içine `0 0 0 1` (`rgba(255,255,255,0.14)` koyu / `rgba(0,0,0,0.08)` açık) ince çevre halkası ve en az 2 derinlik gölgesi (`0 4 8 -4`, `0 16 24 -8`) tanımlanacaktır .
5. **Canlı akrilik sınırı:** `ExperimentalAcrylicBorder` yalnızca komut paleti arka perdesi, bağlam menüleri ve macOS yan çubuğunda kullanılacak; Düğüm grafiği düğümleri, Konsol log satırları ve Oyun önizlemesi üzerinde sıfır bulanıklık (`0px`) uygulanarak 60fps korunacaktır .
6. **"Asla `scale(0)` yok" ve `transform-origin` kuralı:** Açılır menü, sağ tık menüsü, popover ve araç ipucu en küçük `scale(0.95)` ve `opacity: 0` değerinden `150ms` `cubic-bezier(0.16, 1, 0.3, 1)` ile tetikleyicinin yönüne sabit `RenderTransformOrigin` üzerinden açılacaktır; yalnızca ortalanmış Dialog `center` orijinli olacaktır .
7. **Sekme geçiş hızı sınırı:** Panel sekmeleri (ör. Hiyerarşi ↔ Varlıklar veya sahne sekmeleri) masaüstünde `36px` yüksekliğe ve `≤ 60ms` geçiş süresine sahip olacak; içerik kaydırıcı veya ağır animasyon konulmayacaktır .
8. **Uyarlanabilir dokunma ve masaüstü yoğunluğu (Avalonia çoklu form faktörü):** Masaüstünde Hiyerarşi ve Denetçi satırları `28px` yükseklik ve `12–13px` yazı tipi kullanırken, tablet ve telefon moduna geçildiğinde tüm tıklanabilir satırlar, sekme başlıkları ve düğmeler minimum `44px` dokunma hedefine genişleyecektir (*Rowl çıkarımı*).
9. **Düğüm grafiği port hitbox garantisi:** Hikâye düğümlerinin görsel port dairesi `10px` çapında, tıklama/sürükleme algılama alanı (hitbox) masaüstünde minimum `20x20px`, tablet/telefonda `32x32px` olacaktır; düğüm köşeleri `8px` olarak sabitlenecektir .
10. **Kod bilmeyen yazar için sade kablo ve düğüm semantiği:** Düğüm grafiği en fazla 4 temel semantik port rengi (Akış, Seçenek, Değişken, Sahne/Medya) ve `2.5px` kübik Bezier kablo kullanacak; akan kesikli kablo animasyonu yalnızca Oyun önizlemesi çalışırken aktif dalda görünecektir .
11. **Kutu içinde kutu yasağı (Anti-AI-slop):** Denetçi panelindeki özellik grupları her alanı ayrı `1px` çerçeveli kart içine almak yerine, `16px` dikey boşluk ve `11px` büyük harfli grup başlığı (`#6a6a75`) ile ayrılacaktır .
12. **Neon ve AI gradyan yasağı:** Editör arayüzünde dekoratif mor-mavi gradyanlar, neon hale (glow) efektleri ve rastgele renkli rozetler yasaklanacak; tek bir ana vurgu rengi (ör. seçili düğüm/aktif sekme) ve düşük doygunluklu semantik durum renkleri kullanılacaktır .
13. **Hiyerarşi ağacı tek Tab durağı ve ok kuralları:** Hiyerarşi paneli WAI-ARIA TreeView klavye sözleşmesini birebir uygulayacak (`Tab` ile tek giriş, `ArrowRight` aç/çocuğa in, `ArrowLeft` kapat/ebeveyne çık, `Home`/`End`, harf yazarak atlama); seviye başına girinti `16px` olacaktır .
14. **Gecikmeli ve anlık grup ipucu kuralı:** İlk araç ipucu `500ms` gecikme ve `6px` ofset ile açılacak; ancak kullanıcı araç çubuğunda bir ipucunu açtıktan sonra `300ms` içinde komşu düğmeye geçerse sonraki ipucu `0ms` gecikmesiz görünecektir .
15. **Kesilebilir Sonner tarzı bildirim yığını:** Kaydetme/dışa aktarma bildirimleri masaüstünde `356px` genişlikte sağ alttan, mobilde üstten `400ms cubic-bezier(0.16, 1, 0.3, 1)` kesilebilir geçişle açılacak; arka kartlar index başına `%5` (`0.05`) küçülecek ve fare üzerindeyken veya `Alt+T` ile odaklanınca sayaç duracaktır .
16. **Seçili satırda ağırlık zıplamama garantisi:** Hiyerarşi ve Varlıklar listelerinde seçili satır `rgba(255,255,255,0.08)` dolgu alacak ve yazı kalınlığı `400` → `500` ile sınırlanacak (asla `700` bold yapılmayacak), böylece metin genişleyip yanındaki rozeti itmeyecektir .
17. **İnce kaydırma çubuğu ve Konsol tanı işaretleri:** Tüm panellerde `6px` genişlikte `transparent` raylı üst üste binen (overlay) kaydırma çubuğu (`rgba(255,255,255,0.15)` → hover `0.30`) kullanılacak; yalnızca Konsol panelinin çubuk oluğu hata/uyarı satır konumlarını ince renkli çizgilerle gösterecektir .
18. **Tek eylemli ve bağlam duyarlı boş durum:** Düğüm grafiği, Varlıklar ve Konsol boşken en fazla 1 ana düğme (`"+ İlk sahneyi ekle"`, `"Dosya içe aktar"`) gösterecek; Konsol'un boş durumu korkutucu boşluk yerine `"Sorun bulunamadı — hikâye akışı temiz"` olumlu ifadesini kullanacaktır .
19. **Düşük kontrastlı iskelet ve 150ms eşik kuralı:** Varlıklar küçük resimleri yüklenirken `150ms`'den kısa süren yerel okumalarda iskelet gösterilmeyecek; aşarsa `#27272a` → `#3f3f46` arasında `1.5s linear` shimmer kullanılacak ve sistemde hareket azaltma açıksa durdurulacaktır .
20. **Durum çubuğu ve kısayol görünürlük bütçesi:** Masaüstü durum çubuğu `24px` yükseklikte (`#0D0D0F`, üst `1px` sınır), `11.5px` yazı tipinde olacak ve yalnızca 4 öğe (Aktif Sahne, Yakınlaştırma %, Hata/Uyarı Sayacı, Hızlı Önizleme Tetikleyicisi) barındıracak; `<kbd>` kısayolları (`20px` yükseklik, `4px` köşe) yalnızca masaüstünde ve satır hover/komut paleti içinde görünecektir .
