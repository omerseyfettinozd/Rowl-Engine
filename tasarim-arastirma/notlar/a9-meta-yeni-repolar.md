REPO https://github.com/meta/astryx
REPO https://github.com/meta/stylex
REPO https://github.com/facebook/meta-ray-ban-display-ui-toolkit-web
REPO https://github.com/meta-quest/agentic-tools
REPO https://github.com/vercel-labs/ui
REPO https://github.com/vercel-labs/skills
REPO https://github.com/google-labs-code/design.md
REPO https://github.com/anthropics/skills
REPO https://github.com/microsoft/coreai-design-system
REPO https://github.com/microsoft/fluentui
REPO https://github.com/microsoft/skills
REPO https://github.com/openai/apps-sdk-ui
REPO https://github.com/Shopify/polaris
REPO https://github.com/uber/baseweb
REPO https://github.com/airbnb/lunar
REPO https://github.com/stripe/ai
REPO https://github.com/VoltAgent/awesome-design-md

# Görev A9 Araştırma Raporu: Meta ve Büyük Şirketlerin Yeni Tasarım Repoları / AI Design Skill'leri (2026 Sonu)

## 1. Meta (2026 Kasım–Aralık) Durumu ve En Yakın Adaylar

* **Doğrudan 2026 Kasım–Aralık çıkışlı yeni bir Meta tasarım reposu, tasarım sistemi veya yapay zekâ tasarım skill'i bulamadım.** Meta'nın Aralık 2026 başında `facebookresearch` altında yayımladığı doğrulanan yeni repolar (`approval-decisions-replay` ve `ambient-authority-replay`) UI tasarımıyla değil, ajan güvenlik/politika kayıtlarının çevrimdışı tekrar oynatılmasıyla ilgilidir .
* Ancak **2026 sonuna kadar (`v0.7.x` sürümleriyle Kasım–Aralık 2026 dönemine dek aktif güncellenen)** Meta'nın ajan-hazır tasarım sistemi **Astryx** (`https://github.com/meta/astryx`) ile diğer yakın resmi Meta tasarım ve ajan kaynakları aşağıda listelenmiştir ([github.com](https://github.com/meta/astryx/releases), [betterstack.com]).

### Aday 1: Meta Astryx (En Yakın Ana Tasarım Sistemi ve Ajan Entegrasyonu)
* **Adı ve URL:** **Astryx** — `https://github.com/meta/astryx` (sürüm notları: `https://github.com/meta/astryx/releases`) ([github.com](https://github.com/meta/astryx), [releases](https://github.com/meta/astryx/releases)).
* **Tarihi:** İlk açık kaynak beta yayını **18 Haziran 2026**; Meta içinde 8 yılda geliştirilip 13.000+ uygulamada kullanıldıktan sonra açılmıştır ve 2026 sonuna kadar `0.7.x` serisiyle güncellenmeye devam etmiştir ([atmeta.com], [releases](https://github.com/meta/astryx/releases)).
* **Lisansı:** **MIT License** (`Copyright (c) 2026 Meta Platforms, Inc.`) .
* **Ne İçerdiği:**
  * React 19+ ve StyleX tabanlı **150–190+ erişilebilir bileşen**, karanlık mod, sayfa/blok şablonları (dashboard, ayarlar, AI sohbet, giriş vb.) ve paketler (`@astryxdesign/core`, `@astryxdesign/cli`, `@astryxdesign/build`, `@astryxdesign/lab`, tema paketleri) .
  * **Ajan-hazır altyapı:** `npx @astryxdesign/cli init --features agents` veya `--agent claude` ile projeye **`AGENTS.md` / `CLAUDE.md`** talimat dosyaları yazar; her CLI komutunda yerleşik **MCP** araçları ve bileşen/token dizini sunar ([atmeta.com], [aiparabellum.com], [releases](https://github.com/meta/astryx/releases)).
  * `0.7.x` sürümlerinde telefon/tablet sanal klavyesi üzerinde `TextInput`/`TextArea`/`NumberInput` görünürlüğünü koruma, UIKit tarzı kaydırma hareketleri (`ListItem`), ve rol-metin kontrast iyileştirmeleri eklenmiştir ([releases](https://github.com/meta/astryx/releases)).
* **Temel Kuralları ve Somut Token Sayıları:**
  * **Boşluk ölçeği (`--spacing-*`):** **4px** taban birimine (`0.25rem` @ 16px kök) bağlı **15 adımlı** ölçek: `--spacing-0` (`0rem`/`0px`), `--spacing-0-5` (`0.125rem`/`2px`), `--spacing-1` (`0.25rem`/`4px`), `--spacing-2` (`0.5rem`/`8px`), `--spacing-3` (`0.75rem`/`12px`), `--spacing-4` (`1rem`/`16px`), `--spacing-8` (`2rem`/`32px`), `--spacing-12` (`3rem`/`48px`) .
  * **Köşe yuvarlaklığı (`--radius-*`) ve eşmerkezli kural:** `--radius-none` (`0px`), `--radius-inner` (`8px`), `--radius-element` (`12px`, buton/girdi), `--radius-container` (`16px`, kart/panel), `--radius-chat` (`28px`), `--radius-page` (`32px`), `--radius-full` (`9999px`) . İç içe öğelerde **eşmerkezli (concentric) radius formülü** zorunludur: `max(0px, calc(var(--radius-container) - var(--spacing-4)))` .
  * **Tipografi (`typeScale`):** Geometrik ölçek (`base × ratio^step`) ile tema yoğunluğu belirlenir: yoğun/işlevsel arayüzler için **`{ base: 12, ratio: 1.125 }`**, varsayılan için **`{ base: 14, ratio: 1.2 }`**, ferah/editoryal için **`{ base: 16, ratio: 1.25 }`**; ham boyutlar (`--font-size-xs` .. `--font-size-5xl`) semantik rollere (`--text-body-size`, `--text-label-size`, `--text-heading-1-size`) bağlanır .
  * **Renk ve tema:** Ham hex yerine semantik tokenlar (`--color-accent`, `--color-background-surface`, `--color-text-primary`, `--color-border-*`) kullanılır; `defineTheme({ color: { accent: '...' } })` tek ana renkten WCAG AA uyumlu açık/koyu palet üretir .

### Aday 2: Meta Ray-Ban Display UI Toolkit Web
* **Adı ve URL:** `https://github.com/facebook/meta-ray-ban-display-ui-toolkit-web` ([github.com](https://github.com/facebook/meta-ray-ban-display-ui-toolkit-web)).
* **Tarihi ve Lisansı:** **Eylül 2026** çıkışlı; ana kod **Apache License 2.0** (`@wearables-ui-toolkit/icons` paketi Meta Wearables Developer Terms altında, font dosyaları Apache lisansından hariç) .
* **İçerik ve Sayılar:** Akıllı gözlüklerin **600×600** simülasyon tuvaline uygun semantik renk/malzeme/hareket tokenları (`--uit-spacing-*`), tek odak halkalı 4 yönlü (yukarı/aşağı/sol/sağ) donanım navigasyonu ve saydam/eklemeli (additive) ekran için yüksek kontrast kuralları .

### Aday 3: Meta Quest Agentic Tools
* **Adı ve URL:** `https://github.com/meta-quest/agentic-tools` ([github.com](https://github.com/meta-quest/agentic-tools)).
* **Tarihi ve Lisansı:** **2026 ortası** yayını; **Apache License 2.0** .
* **İçeriği:** `SKILL.md` formatında ajan skill'leri ve 40+ MCP aracı içeren `metavr` CLI; girdi uyarlama, UI düzenleri ve panel tasarım gereksinimleri gibi Horizon OS geliştirme iş akışlarını kapsar .

### Aday 4: StyleX
* **Adı ve URL:** **StyleX** — `https://github.com/meta/stylex` (doküman: `https://stylexjs.com`) ([github.com](https://github.com/meta/stylex), [stylexjs.com](https://stylexjs.com)).
* **Lisansı ve Rolü:** **MIT License**; Meta'nın derleme zamanı atomik CSS-in-JS sistemi olup Astryx'in stil altyapısını oluşturur .

### Aday 5: Meta Horizon OS Design Guidelines
* **URL:** `https://developer.oculus.com/` (Meta geliştirici tasarım dokümanları) ([developer.oculus.com](https://developer.oculus.com/)).
* **Somut Kurallar ve Sayılar:**
  * **Dokunma / etkileşim hedefleri:** Minimum **`48dp × 48dp`**, birincil eylemler için en az **`60dp × 60dp`**, komşu etkileşimli öğeler arasında (bakış-ve-kıstırma / look-and-pinch için) en az **`16dp`** boşluk .
  * **Pencere boyutları:** Varsayılan yatay **`1024dp × 640dp`**, mobil dikey **`400dp × 640dp`**, minimum yeniden boyutlandırma **`320dp × 500dp`**, maksimum **`1600dp × 960dp`** .
  * **Tipografi:** Sistem yazı tipi **Inter** (veya wearable'larda **Noto Sans**); gövde ve etiketlerde ağırlıklı olarak **Regular** (Light/Thin ve **italik** yasak/kaçınılmalı), minimum okunabilirlik sınırı **`14px/sp`**, uzun/rahat okuma için **`18px+`**, saf `#FFFFFF` veya `#000000` yerine kırık beyaz/kömür tonları .

### Aday 6: Design at Meta & Kurumsal İlkeler
* **URL:** Meta tasarım portalı (`design.meta.com` / `meta.design`, `opensource.fb.com`, `engineering.fb.com`) ve klasik Facebook tasarım ilkeleri arşivi .
* **Temel ilkeler:** *Universal* (her cihaza/kullanıcıya ölçeklenen), *Human* (içeriği öne çıkarıp arayüzü geride tutan), *Clean* (yalın tuval) ve *Consistent* (tekrarlanabilir örüntüler) .

---

## 2. Son 2 Ayda (Ekim–Aralık 2026) ve Yakın Dönemde Diğer Büyük Şirketlerin Tasarım Repoları / Skill'leri

### Doğrudan Son 2 Ayda (Ekim–Aralık 2026) Yayımlanan / Kararlı Sürüme Çıkanlar
* **Vercel — Vercel UI SDK (`https://github.com/vercel-labs/ui`):**
  * **Tarih ve Lisans:** Repo **26 Ekim 2026**'da açıldı, açık kaynak beta **13 Kasım 2026**'da yayımlandı; **Apache License 2.0** .
  * **Ne içeriyor:** `@ui-sdk/core` içinde **50+ çerçeve-bağımsız etkileşim davranışı** (`createRovingFocus`, `createTypeahead`, `createPopup`, `createSelection`, `createFocusRecovery`, `createReorder`, `createResize`, `createVirtualizer`, `createListbox`), WCAG/ARIA uyumu, `npx skills@latest add vercel-labs/ui --skill ui-sdk` skill'i ve ekran görüntüsü olmadan UI durumunu yöneterek token/süreyi **%60–79** düşüren `createAgent` / WebMCP köprüsü .
* **Shopify — Polaris Web Components / Polaris 2.0 (`https://github.com/Shopify/polaris`):**
  * **Tarih:** RC sürümü 24 Eylül 2026, Shopify CDN (`polaris.js`) üzerinde tam kararlı sürüm **22 Ekim 2026** (Built for Shopify uyum son tarihi 1 Mayıs 2027) .
  * **Ne içeriyor:** Eski React paketinden çerçeve-bağımsız **Polaris Web Components** mimarisine, `polaris-tokens` ve katı paket boyutu bütçelerine geçiş ([github.com](https://github.com/Shopify/polaris), [infoq.com]).

### 2026 Ekosisteminde Aktif Referans Alınan Diğer Büyük Şirket Tasarım Repoları / Skill'leri (Daha Erken Çıkışlı)
* **Google Labs — `DESIGN.md` (`https://github.com/google-labs-code/design.md`):** **21 Nisan 2026**'da Stitch ile açık kaynak edildi; **Apache License 2.0**. Yapay zekâ kodlama ajanlarının tasarım tokenlarını ve kurallarını tek markdown+YAML dosyasında okumasını sağlar .
* **Anthropic — `frontend-design` Skill (`https://github.com/anthropics/skills`):** 16 Ekim 2025'te tanıtılan Agent Skills standardının temel tasarım becerisi; jenerik "AI slop" estetiğini engellemek için **4–6 hex renk**, **en fazla 2 font ailesi**, minimum **4.5:1 metin kontrastı**, **360px / 768px / 1280px** kırılım kontrolü ve önce tasarım planı çıkarma kuralı koyar .
* **Vercel — Skills CLI / Agent Skills (`https://github.com/vercel-labs/skills`):** Ocak 2026'da `skills.sh` ile tanıtılan, **MIT** lisanslı skill yönetim ekosistemi (`web-design-guidelines` dahil) ([vercel.com], [github.com](https://github.com/vercel-labs/skills)).
* **Microsoft — CoreAI Design System & Skills (`https://github.com/microsoft/coreai-design-system`, `https://github.com/microsoft/fluentui`, `https://github.com/microsoft/skills`):** CoreAI/Microsoft Foundry için Fluent UI v9 tabanlı insan-ajan arayüz sistemi (kod **MIT**, doküman **CC-BY-4.0**) ve Azure/Foundry için MIT lisanslı `microsoft/skills` ([github.com](https://github.com/microsoft/coreai-design-system), [github.com](https://github.com/microsoft/skills)).
* **OpenAI — Apps SDK UI (`https://github.com/openai/apps-sdk-ui`):** MIT lisanslı (2025 telif), Radix ve Tailwind tabanlı tasarım sistemi; 4px boşluk ölçeği, 12px girdi yarıçapı ve `#10a37f` vurgu tonu ile bilinir ([github.com](https://github.com/openai/apps-sdk-ui), [github.com]).
* **Apple, Airbnb, Uber, Stripe:** Son 2 ayda doğrudan bu şirketlerden yayımlanan yeni bir resmi tasarım sistemi/skill reposu doğrulanamadı. Mevcut resmi/referans repoları `https://developer.apple.com/design/resources/`, `https://github.com/airbnb/lunar`, `https://github.com/uber/baseweb` ve `https://github.com/stripe/ai` (MIT, API/MCP ajan entegrasyonu) olarak yer almakta; Stripe (`#533afd`, tabular rakamlar) ve Airbnb (`#ff385c`, 14–20px radius) görsel sistemleri ise topluluk `DESIGN.md` derlemelerinde (`https://github.com/VoltAgent/awesome-design-md`) ajan girdisi olarak kullanılmaktadır ([apple.com](https://developer.apple.com/design/resources/), [airbnb/lunar](https://github.com/airbnb/lunar), [uber/baseweb](https://github.com/uber/baseweb), [stripe/ai](https://github.com/stripe/ai), [VoltAgent/awesome-design-md](https://github.com/VoltAgent/awesome-design-md)).

---

## Rowl editörü için uygulanabilir 15-25 somut kural

Aşağıdaki **20 ölçülebilir kural**, Meta Astryx, Horizon OS, Anthropic `frontend-design`, Vercel UI SDK ve OpenAI/Stripe token disiplinlerinden damıtılarak **C# Avalonia 12** üzerinde çalışan, **kod bilmeyen yazar** odaklı **Rowl Engine** (masaüstü + tablet + telefon; paneller: *Hiyerarşi, Düğüm grafiği, Oyun önizlemesi, Denetçi, Varlıklar, Konsol*) için uyarlanmıştır:

1. **4px temel ızgara ölçeği (Astryx `--spacing-*`):** Avalonia `ResourceDictionary` içindeki tüm `Margin`, `Padding` ve `Spacing` değerleri yalnız **4dp** katları olmalıdır (`0, 2, 4, 8, 12, 16, 24, 32, 48`; `2dp` yalnız ince ayırıcı/rozet içi içindir).
2. **Eşmerkezli (concentric) köşe yarıçapı formülü (Astryx `--radius-*`):** İç içe kutularda `İçCornerRadius = Max(0, DışCornerRadius - İçPadding)` kuralını uygula; örneğin panel kartı `16dp` yarıçap ve `8dp` iç boşluk alıyorsa içindeki Denetçi/Varlık öğesi `8dp`, buton/girdi `12dp` sabit token kullanmalıdır.
3. **Sıkı renk bütçesi — maksimum 5 semantik rol (Anthropic `frontend-design` + Astryx):** Tüm editör temasında **en fazla 5 ana renk rolü** (Tuval, Yüzey, Yükseltilmiş Yüzey, Birincil Metin/Kenarlık, Tek Marka Vurgusu) ve 4 durum rengi (Bilgi, Başarı, Uyarı, Hata) tanımla; XAML içinde hiçbir kontrol doğrudan `#Hex` yazamaz, tümü `DynamicResource` semantik token bağlar.
4. **Saf siyah ve saf beyaz yasağı (Horizon OS):** Arka plan ve ana metinde `#000000` ve `#FFFFFF` kullanma; koyu temada tuval `#111317`–`#181A20`, yüzey `#1E2128`, metin `#ECEEF2` aralığında kalarak uzun süreli yazarlık seanslarında göz yorgunluğunu azalt.
5. **Minimum 4.5:1 metin kontrastı (Anthropic `frontend-design` + Astryx):** Denetçi etiketleri, Hiyerarşi ağaç düğümleri, Konsol satırları ve Düğüm grafiği başlıkları için normal metinde en az **4.5:1**, büyük başlık ve ikonlarda en az **3:1** WCAG AA kontrast oranını tema testinde otomatik doğrula.
6. **En fazla 2 yazı tipi ailesi + sabit tipografi ölçeği (Anthropic `frontend-design` + Astryx):** Editör arayüzünde yalnızca **1 okunaklı arayüz fontu** (örn. yüksek x-height'lı Inter) ve Konsol/zaman damgası için **1 monospace font** kullan; ölçeği editör panellerinde **`{ base: 12, ratio: 1.125 }`**, Oyun önizlemesi ve diyalog yazım alanlarında **`{ base: 14, ratio: 1.2 }`** olarak kilitle.
7. **Minimum 14sp diyalog/girdi metni ve italik kısıtı (Horizon OS):** Yazarın doğrudan metin yazdığı Denetçi diyalog kutusu ve Oyun önizlemesi alt yazısı hiçbir cihazda **14sp altına düşmemeli** (tercihen masaüstünde 14–16sp); editör etiketlerinde ince (Light/Thin < 400) ve dekoratif italik font kullanma.
8. **Tek vurgu rengi ve "AI slop" temizliği (Anthropic `frontend-design` + Stripe):** Editör chrome'unda mor-pembe gradyanlar, her karta aynı yumuşak gölge, sahte cam/neon parıltı ve her butonun yanına dekoratif `→` oku koyma; birincil vurgu rengini yalnız aktif seçim, "Oyunu Çalıştır" ve geçerli düğüm bağlantısında kullan.
9. **Dokunmatik/kalem hedef boyutu — min 44×44 / 48×48 dp (Horizon OS):** Tablet ve telefon modlarında tüm tıklanabilir kontroller (Düğüm portları, Hiyerarşi aç/kapa okları, araç çubuğu butonları) en az **48dp × 48dp**, birincil eylemler (Oynat, Düğüm Ekle) en az **60dp × 60dp** dokunma alanına (gerekirse görünmez `HitTest` padding ile) sahip olmalıdır; masaüstünde kompakt ikon `28–32dp` olsa bile mobil/tablet düzenine geçildiğinde `PointerType` / kırılıma göre otomatik **48dp**'ye büyütülmelidir.
10. **Komşu etkileşimli öğeler arası minimum boşluk (Horizon OS):** Tablet/telefon araç çubuklarında ve Düğüm grafiği bağlam menülerinde iki komşu tıklanabilir öğe arasında en az **8dp** (dokunmatik araç çubuğu/kıstırma modunda **16dp**) fiziksel boşluk bırak; yanlış silme/bağlantı koparmayı engelle.
11. **3 keskin kırılım noktası (Anthropic `frontend-design` + Horizon OS):** Avalonia düzenini en az **3 görünüm genişliğinde** test et: Telefon (**360–599dp**, tek aktif panel + alt sekme çubuğu), Tablet (**600–1023dp**, 2 yan yana panel + kaydırılabilir çekmece), Masaüstü (**≥1280dp**, 3 sütunlu kenetlenmiş çalışma alanı).
12. **Kod bilmeyen yazar için Konsol izolasyonu:** Konsol panelini varsayılan düzende **gizli/katlanmış (0px veya 32dp alt durum çubuğu)** tut; yalnız bir hikâye hatası (örn. "Kırık sahne bağlantısı" veya "Eksik karakter görseli") oluştuğunda kırmızı/kehribar **1 tek satırlık sade Türkçe özet** ve "Sorunlu düğüme git" butonu göster; ham C# stack trace'lerini varsayılan olarak gizle ("Teknik ayrıntı" açılır alanına koy).
13. **Hiyerarşi paneli maksimum derinlik ve satır yüksekliği:** Hiyerarşi ağacında her satır sabit **32dp** (dokunmatikte **48dp**) yüksekliğinde, girinti adımı **16dp** olmalı; **4 seviyenin** altındaki dallanmalarda yatay taşmayı önlemek için yatay kaydırma yerine breadcrumb/filtreleme sun.
14. **Düğüm grafiği okunabilirlik sınırı (AI slop önleme):** Her sahne/diyalog düğümü kartı varsayılan yakınlaştırmada en fazla **3 bilgi satırı** (Düğüm türü ikonu+başlık, konuşmacı/özet, çıkış seçimi) göstermelidir; düğüm genişliği **220–280dp** aralığında sabitlenmeli, giriş/çıkış portları birbirinden dikeyde en az **24dp** ayrı olmalıdır.
15. **Denetçi (Inspector) bilişsel yük sınırı:** Denetçi panelinde tek ekranda aynı anda en fazla **6–8 alan** göster; gelişmiş/nadir ayarları "Gelişmiş" akordeonu altında kapalı tut ve alan adlarını teknik terim yerine yazar dilinde yaz ("Değişken" yerine "Hikâye Hafızası / Bayrak").
16. **Oyun önizlemesi tuval önceliği (Meta "Human" ilkesi):** Oyun önizlemesi paneli aktifken kendi etrafındaki editör çerçevesi toplam panel alanının **%15'ini geçmemelidir**; önizleme penceresi tek tıkla 16:9 (masaüstü) ve 9:16 (telefon) oranlarını canlı simüle etmelidir.
17. **Varlıklar (Assets) paneli tutarlı oran ve etiketleme:** Karakter portreleri ve arka plan önizleme kartları tek tip **4:3 veya 1:1** kırpma oranında, en fazla **2 metin satırı** (Varlık adı + türü/boyutu) ile listelenmeli; sürükle-bırak hedefleri sürükleme sırasında **2dp** vurgulu kesikli çerçeve ile netleştirilmelidir.
18. **Sayısal alanlarda `TabularNums` (Stripe kuralı):** Oyun önizlemesi zaman çizelgesi, sahne sırası, ses düzeyi (dB/%), bekleme süresi (sn) ve Varlık dosya boyutlarında rakamların zıplamasını önlemek için monospace/tabular rakam (`FontFeature` `tnum`) zorunlu olmalıdır.
19. **Klavye ve odak kurtarma (Vercel UI SDK `createRovingFocus` / `createFocusRecovery`):** Hiyerarşi, Varlıklar ve Düğüm listelerinde ok tuşlarıyla dolaşım (`RovingFocus`), silinen/kapatılan düğüm veya modal sonrasında odağın bir önceki geçerli öğeye dönmesi (`FocusRecovery`) ve tüm seçili/odaklı öğelerde en az **2dp** net odak halkası zorunlu olmalıdır.
20. **Mobil sanal klavye ve durum geri bildirimi (Astryx `0.7.x` + WCAG):** Telefon ve tablette yazar Denetçi veya Düğüm metin kutusuna dokunduğunda aktif girdi alanı sanal klavyenin en az **16dp** üzerinde görünür kalmalı, klavye kapandığında kaydırma konumu eski haline dönmeli ve tüm etkileşimli bileşenler **6 durumun tamamını** (dinlenme, üzerine gelme, odak, basılı, devre dışı, yükleniyor/hata) tanımlı tokenlarla desteklemelidir.
