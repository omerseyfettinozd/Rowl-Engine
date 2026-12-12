# K12 — Mobil yaratıcı uygulama kalıpları ve Rowl için taslaklar

- **Tarih:** 2026-12-12
- **Kapsam:** Yalnız araştırma raporu. Kod yok.
- **Dayanaklar:** `docs/design/faz0-yol-haritasi.md` §2, K9 ve K12 satırları; `docs/design/editor-modulleri.md`; `docs/adr/0006-editor-arayuz-dili.md`; `docs/design/editor-cekirdegi.md`.
- **Kural (§2, karar 3):** Editör PC ve tablette baştan tam gelir. Telefonda önce sade kip gelir: metin, seçim, sınama.
- **K9 inge:** K12 satırı ayrıca kalıp ister: alttan açılan sayfa, seçime göre araç çubuğu, kenar çekmecesi, çalışma kipleri, komut paleti, tablette bölme.
- **İşaretleme:** "Model bilgisi, doğrulanmadı" satırı, kaynak bulunamayan ya da ikinci el anlatıma dayanan bilgidir. Uydurma URL kullanılmadı.

## 1. Uygulama başına tablo

Kısaltma: **—** = kaynakta yok. **D** = doğrulanmadı.

| Uygulama | Hedef cihaz | Panel düzeni | Araç çubuğu | Çalışma kipleri | Komut paleti / arama | Sürükle-bırak | Geri al | Klavye / kalem | Proje dosyası ve eşitleme |
|---|---|---|---|---|---|---|---|---|---|
| GDevelop mobil | Telefon + tablet, iOS ve Android. Resmî blog: iPhone ve Android telefonda oyunun her parçası düzenlenebilir. | D: ayrıntılı düzen doğrulanmadı. | D | D | D | D: nesne ve olay düzenleme var, ayrıntısı D. | D | D | Bulut projeler. Açıklama: mobilde başlanan proje masaüstünde sürer, tersi de öyle. |
| Construct 3 (tarayıcı) | Telefon + tablet. Resmî kılavuz: telefonda olur, büyük tablet rahattır. | Mobil arayüz otomatik seçilir. Tablet ve klavye varsa ayar ile masaüstü arayüzü zorlanır. | Masaüstü arayüzünün dokunmatik karşılığı. | D | D | Dokunmatik karşılıklar: dokun = tıklama, çift dokun = çift tıklama, basılı tut = sağ tıklama. | D | Klavye + fare birincil geliştirme için önerilir. | Tarayıcı tabanlı, hesap ve bulut dosyası. Ayrıntı D. |
| Pocket Code / Catrobat | Android telefon + tablet. | Tek tuval: bloklar yapışarak dizilir. Kategori listesi. | Kategoriye göre değişen blok listesi. | — | Blok arama fikri 2021 GSoC sayfasında öneri olarak geçer, yayımlandığı doğrulanmadı. | Blokları sürükleyip yapıştırma işin özüdür. | D | Klavye gerekmez, blokla yazılır. Kalem D. | Cihaz içi proje. Toplulukla paylaşma ve yeniden karıştırma var. Masaüstü eşitleme D. |
| Godot Android editörü | Android tablet, katlanır, büyük telefon ve Chromebook. Resmî belge: telefon biçimine göre uyarlanmadı. | Masaüstü editörün aynısı. Dar alanda sıkışık. | Masaüstü araç çubukları aynen gelir. | Oyun penceresi küçük pencere (PiP) olabilir. | Masaüstü kısayolların hepsi çalışır. | Sahne ağacından düğüm yolu sürükleme desteklenir. | Masaüstü davranışı, D: dokunmatik ayrıntı. | Bluetooth klavye ve fare kesin önerilir. Uzun bas = sağ tıklama. Çift dokun sürükle = yakınlaştırma, iki parmak = döndürme ve yakınlaştırma. | "Tüm dosyalara erişim" izni ile proje her klasörde olur. İzinsiz yalnız sınırlı erişim. Android Go için Documents ya da Downloads önerilir. Eşitleme Git ile, ayrıca Termux ister. |
| Tyrano Builder | Mobil editör **yok**. Editör Windows ve Mac içindir. | — | — | — | — | Masaüstü sürükle-bırak. | D | Masaüstü. | Oyun Android ve iOS için dışa aktarılır, üçüncü kişi sarıcı gerekir. |
| Ren'Py | Mobil editör **yok** (resmî). | — | — | — | — | — | — | — | Çalıştırıcı masaüstüdür. Android ekranı telefon ve tablet taklidiyle oyun sınar. Resmî olmayan Android başlatıcı limanları var, doğrulanmadı ve resmî değil. |
| Procreate | iPad. iPhone için ayrı Procreate Pocket vardır, bu raporda ayrıntısı yoktur. | Tam ekran tuval. Yan kaydırıcılar ve Katmanlar paneli üstüne biner. | Araç seçimine göre yan çubuk. QuickMenu yüzen menüsü vardır. | Dört parmak dokun = tam ekran kip. | — | Katmanlar sıkıştır = birleştir. Katmanı tut = içeriğini seç. | İki parmak dokun = geri al, basılı tut = hızlı geri sar. Üç parmak dokun = yinele. En çok 250 adım. Galeriye dönünce geri al geçmişi silinir. | Apple Pencil basınç ve eğim duyarlı. Yanına çift dokun ve sıkma hareketleri atanabilir. Klavye kısayolları vardır. | Uygulama içi galeri. Paylaşma ve dışa aktarma ile taşınır. Masaüstü sürümü ve eşitleme yok. |
| Krita Android | Tablet ve Chromebook odaklı. Telefon hedef değildir. Sürüm beta, üretim işi için hazır değildir. | Masaüstü çalışma alanı limanı: tuval çevresinde yerleştirilebilir kutular. Tuval-only kip. | Araç kutusu ve açılır palet tuvalin üstünde açılır. | Tuval-only kip: kaydırma çubukları ve araçlar gizlenir. | D | D | D | Basınca duyarlı kalem ana girdidir. Parmakla çizim kapatılabilir. Bluetooth klavye kısayolları tam çalışır. | `.kra` dosyaları. Paylaşılan klasörde masaüstüyle aynı dosya açılır (model bilgisi, doğrulanmadı). |
| ibis Paint X | Telefon + tablet, Android ve iOS. Windows ve Mac sürümü de vardır. | Telefonda sıkışık. Tablet ve kalem önerilir. Katman penceresi yanda ya da altta açılır. | Üstte araç seçici. Araç Özellikleri geçerli aracın ayarını gösterir. Seçime göre değişir. | D | D | Katman sıralama D. | Üst çubukta Geri Al ve Yinele düğmeleri. | Parmakla çizim olur. Kalem destek ayrıntısı D. | Bulut depolama vardır, bazı özellikleri Premium ister (ikinci el kaynak, D). |
| LumaFusion | iPhone + iPad. Android ve ChromeOS sürümü ikinci el kaynakta geçer, D. | Önizleme üstte, zaman çizelgesi altta, medya kaynak listesi sol üstte. Uçan paneller. | Zaman çizelgesi çubuğu seçime göre değişir: klip seçili değilse bazı araçlar kapalıdır. | Uçan paneller ile kip değişimi. | Komut paleti yok, D. Klavye kısayol listesi vardır. | Klipler zaman çizelgesinde sürüklenir. Kırpma tutamaçları sürüklenir. | D: düğme ve hareket doğrulanmadı. | Cmd tuşu basılı tut = kısayol listesi (iPad). Dış klavye desteklenir. İki parmak sıkıştır = zaman çizelgesi yakınlaştır. | Proje paketi dışa aktarılır. XML ile masaüstü kurgu programına giden paket vardır. |
| CapCut (mobil) | Telefon öncelikli. | Önizleme üstte, zaman çizelgesi altta. Tek panel. | Alt çubuk yatay kayar. Klip seçilince çubuk klip araçlarına döner. | Seçim kipine girince alt çubuk değişir. | D | Klip sürüklenir, kenar tutamaçları sürüklenerek kırpılır. | Önizleme yanında Geri Al ve Yinele düğmeleri. (İkinci el kaynak, D.) | Dokunmatik birincil. Klavye D. | Telefon galerisinden beslenir. Masaüstü sürümü vardır, eşitleme ayrıntısı D. |
| KineMaster | Telefon + tablet. | Önizleme ortada ya da sol üstte. Zaman çizelgesi ekranın alt yarısı. | Sağ üstte dairesel medya tekerleği. Klip seçilince tekerlek bağlam araçlarıyla değişir. | Seçime göre araç değişimi. | D | Katman sürüklenir, kırpma tutamaçları sürüklenir. | Sol çubukta Geri Al ve Yinele. (İkinci el kaynak, D.) | Dokunmatik birincil. Kalem D. | Katmanlı zaman çizelgesi proje dosyası. Masaüstü sürümü yok (model bilgisi, doğrulanmadı). |
| Nomad Sculpt | Tablet en iyisi. Basınca duyarlı kalem: Apple Pencil ya da Galaxy Tab kalemi. Telefond da çalışır. | Tuval tam ekran. Üst menüler küçük ekranda birleşir. Sol çubuk, alt çubuk ve kayan Araç Kutusu. | Sol çubuk seçili araca göre kaydırıcı ve bağlam düğmesi gösterir. Alt çubuk sık kullanılan kısayollar. | D | D | D | İki parmak dokun = geri al. Sol altta Geri Al düğmesi ve Geçmiş menüsü. | Kalem ana girdidir. Parmak ve kalem girdisi einzeln ayrılabilir. İki parmak kaydır = döndür, iki parmak basılı sürükle = kaydır, sıkıştır = yakınlaştır. | İçe ve dışa aktarma ile dosya taşınır. Masaüstü sürümü vardır (kılavuzda geçer), eşitleme biçimi D. |
| Obsidian mobil | Telefon + tablet. | Küçük tablet ve telefonda yan çubuklar kapalı, kenardan kaydırarak açılır. Büyük tablette ve masaüstünde sabit kenar çubuğu. | Mobil araç çubuğu özelleştirilebilir, komut eklenebilir. | Kenar çekmece ile tek panel görünümü. | Komut paletinde "Sol kenarı aç/kapat" ve "Sağ kenarı aç/kapat" komutları var. | Masaüstünde not yan çubuğa sürüklenir. Mobil D. | D | Ekran klavyesi ana girdir. | Kasa, cihazda bir klasördür. Masaüstü ile aynı klasör açılır. Eşitleme ayrı katmandır: Obsidian Sync ya da üçüncü kişi araç (model bilgisi, doğrulanmadı). |
| Notion mobil | Telefon + tablet, bulut tabanlı. | Kenar çubuğu mobilde üstüne biner (model bilgisi, doğrulanmadı). | D | D | Arama penceresi ve Cmd/Ctrl+K komut araması masaüstü yardımında belgelenir. Mobil eşdeğeri D. | D | D | Ekran klavyesi. | Bulut çalışma alanı. Eşitleme otomatic, hesapla. |
| Acode | Android telefon + tablet. | Kod alanı tam ekran. Dosya sekmeleri üstte. | D: ekran üstü ek klavye satırı ve kısayollar. | D | Komut paleti Ctrl+Shift+P. Dosya arama Ctrl+P. Proje genelinde arama ve değiştirme beta olarak geçer. | D | D: metin düzenleyici geri alısı, ayrıntı D. | Dokunmatik dokunarak seçim, dış klavye kısayolları tam çalışır. | Cihaz klasörleri ve SAF ile proje açılır. Git, GitHub, FTP ve SFTP ile eşitleme vardır. |
| Spck Editor | Android telefon. | Tek dosya düzenleyici, önizleme ayrı sekme ya da görünüm (model bilgisi, doğrulanmadı). | Ekran üstü ek kod klavyesi ve hızlı parçacık tuşları. | — | Proje ve dosya arama vardır. | D | D | Ekran üstü kod klavyesi tuş vuruşlarını azaltır. | Git istemcisi ile depo eşitlenir. Zip ile dışa ve içe aktarma vardır. Uyarı: silmeden önce yedekle, yoksa veri kaybolur; yani proje uygulama alanında kalabilir. |
| EveryCircuit | Telefon + tablet + web. | Devre tuvali tam ekran. Panel yok denecek kadar az. | Bileşen ekleme (+) üstte. Bileşen seçince bilgi ve değer görünümü açılır. | Çalıştırma kipi: oynat düğmesi simülasyonu tuvalin üstünde canlandırır. | D | Bileşen tuvale sürüklenir ve telle bağlanır (model bilgisi, doğrulanmadı). | D | Parmakla çizim ve dokunma ana girdidir. Klavye gerekmez. | Tek satın alma tüm platformları açar. Çevrimiçi ve mobil uygulama aynı üründür. Dosya yeri biçimi D. |

Notlar:
- Unity mobil editörü görev gereği incelenmedi.
- Satırların çoğu "model bilgisi, doğrulanmadı" kalanları §4'te topludur.
- PhonePanelBehavior eşlemesi `editor-modulleri.md` §5'ten gelir:
  `PrimaryTab` ana sekme, `BottomSheet` alttan sayfa,
  `ModeOnly` yalnız ilgili kipte görünür, `DesktopTabletOnly` telefonda gizlenir.

## 2. Ortak kalıplar ve karşıtlar

### Ortak kalıplar

1. **Birincil yüzey tam ekran kalır.** Video uygulamalarında önizleme ve zaman çizelgesi, çizimde tuval, heykelde model, devrede tuval hiç bırakılmaz. Paneller üstüne biner ya da kaybolur.
2. **Seçime göre değişen alt çubuk baskındır.** CapCut, KineMaster ve LumaFusion'da klip seçince alt çubuk değişir. Nomad'da sol çubuk aracın ayarlarını gösterir. Procreate QuickMenu aynı işi yüzen menüyle yapar.
3. **Telefonda kenar çekmece, tablette sabit bölme.** Obsidian resmi yardımında kenar çubukları küçük ekranda kapalıdır, kenardan kaydırarak açılır. Büyük tablette ve masaüstünde sabittir.
4. **Küçük ekran üst menüleri birleştirir.** Nomad kılavuzu bunu açıkça söyler. Rowl için de üst menü telefon kipinde tek menü düğmesine inmelidir.
5. **Uzun bas = sağ tıklama.** Godot ve Construct resmi belgelerinde bu karşılık yazılır.
6. **Geri al hem düğme hem hareket olur.** Procreate iki parmak dokunur, Nomad iki parmak dokunur. KineMaster ve ibis düğme kullanır.
7. **Yakınlaştırma hareketi bütün ailelerde ortaktır.** İki parmak sıkıştır = yakınlaştır, iki parmak sürükle = kaydır. Video zaman çizelgesi de sıkıştırmayla yakınlaştırılır.
8. **Arama ve komut paleti kod ve not ailelerinde şarttır.** Acode'da Ctrl+Shift+P ve Ctrl+P, Obsidian'da komut paleti, Notion'da komut araması vardır.
9. **Ekstra klavye tuşları telefon kod editörlerinde ortaktır.** Spck ekran üstü kod klavyesi verir. Rowl yazar editörüdür, kod klavyesi gerekmez ama imleç tuşları gerekebilir (D).

### Karşıtlar

1. **Masaüstü limanı ile mobil doğumlu ayrımı keskindir.** Godot ve Krita masaüstü düzenini aynen taşır. Godot belgesi telefon biçiminin uyarlanmadığını söyler. Buna karşılık Godot ve Construct klavye ve fare bağlamayı önerir. Pocket Code, CapCut ve Obsidian mobil doğumludur, klavyesiz çalışır.
2. **Kalem iki ayrı iş görür.** Procreate, Nomad ve Krita'da kalem basınç girdisidir. Telefon uygulamalarında kalem yalnız dokunmadır. Rowl'da kalem yalnız seçim ve hassas dokunma içindir, basınç gerekmez.
3. **Proje yeri üçe ayrılır:**
   - Paylaşılan klasör: Godot (tüm dosyalara erişim izni), Obsidian kasası, Acode SAF ve Git.
   - Uygulama içi alan: Procreate galerisi, Spck uyarısı bunu gösterir.
   - Bulut: GDevelop, Notion, Construct.
   Rowl kararı K39'dadır: "Telefonda proje paylaşılan klasörde (uygulama silinince kaybolmasın)."
4. **Klavye gerçekten şarttır diyenler vardır.** Godot resmi belgesi Bluetooth klavye ve fare önerir. Construct klavye ile masaüstü arayüzüne geçme seçeneği sunar. Video ve blok aileleri klavyesiz tam çalışır.
5. **Geri al geçmişi kalıcı değildir diyenler de vardır.** Procreate galeriye dönünce geçmişi siler. Rowl'da K36 kalıcı geçmiş ister. Yani Rowl burada mobil kalıbın karşıtıdır, bilerek.
6. **Tam özellik iddiası ile sade kip ayrılır.** GDevelop mobilde her parçanın düzenlenebildiğini söyler. Rowl §2 kuralı telefonda önce sade kip ister. Taslak A bu yüzden bilerek yarımdır.

## 3. Rowl için 3 taslak

### Ortak kurallar (üç taslağa da uygulanır)

- Dokunma hedefi en az 44 px (`faz0-yol-haritasi.md` §6).
- Her değişiklik komut yolundan geçer. Geri al, kapatıp açınca da sürer (K36).
- Disk yazımı arayüz iş parçacığında olmaz. Honor ölçümü: `fsync` açıkken p50 13,3 ms, p99 25,8 ms. Arayüz komutu belleğe hemen uygulanır, yazıcı iş parçacı kuyruğa yazar (K36 §5).
- Uzun diyalog metni Android'de yerel `EditText` ile düzenlenir, masaüstünde AvaloniaEdit (ADR 0006 Ek).
- Sahne görünümü Android'de `NativeSceneView` (SurfaceView) kullanır. Kaydırılan listenin içine gömülmez (ADR 0008, `editor-modulleri.md` §5).
- Panel davranışı `PhonePanelBehavior` ile kayıt defterinde tanımlanır. Kabuk paneli somut sınıfıyla tanımaz.

K9 panel listesi (`editor-modulleri.md` §3.2 ve §5):
Hiyerarşi, Denetçi, Sahne Görünümü, Hikâye Grafiği, Varlıklar,
Konsol/Çıktı Günlüğü, Sorunlar, Yerelleştirme/Çeviri Masası, Genel Arama,
Geçmiş Zaman Çizelgesi, Betik ve Blok Editörü, Oyna ve Hata Ayıklayıcı,
Yapay Zekâ Yardımcısı.

---

### Taslak A — Telefon sade kip

**Amaç:** Yazar sahne yazar, konuşma ekler, seçim yazar ve anında sınar.
**Kural:** Tek panel + alt sekme çubuğu. Kenar bölme yok. Dock telefonda gizlenir.

~~~
┌──────────────────────────────┐
│ Rowl  Proje adı      [?] [▶] │
├──────────────────────────────┤
│                              │
│  BİRİNCİL PANEL              │
│  (Sahne / Yazma / Oyna)      │
│                              │
│  Sahne önizlemesi ya da      │
│  diyalog satırları listesi   │
│                              │
├──────────────────────────────┤
│ [Sahne][Yazma][Seçim][Sına]  │
└──────────────────────────────┘
   Seçim olunca üstte ince
   alttan sayfa tutamacı belirir
~~~

~~~
Alttan sayfa açıkken (Denetçi):
┌──────────────────────────────┐
│ Sahne önizlemesi (küçük)     │
├──────────────────────────────┤
│ ────── sürükleme tutamacı ── │
│ Denetçi: seçili nesne        │
│  Konuşmacı [Alan        ▾]   │
│  Metin    [EditText      ]   │
│  Koşul    [Alan        ▾]   │
│              [Uygula] [Geri] │
└──────────────────────────────┘
~~~

**Panel eşlemesi (gereksinim gereği seçim):**

| K9 paneli | Telefonda A | Davranış |
|---|---|---|
| Sahne Görünümü | `PrimaryTab` | Alt sekmenin birincisi. Tam genişlik, kaydırılmaz. Oyna için tam ekran olur (§5b: telefonda tam ekran). |
| Hikâye Grafiği | `PrimaryTab` (liste biçimi) | Düğüm tuvali telefonda çizilmez. Satır listesi: konuşma, seçim, sahne geçişi satırları. Satır seç = düzenle. |
| Hiyerarşi | `BottomSheet` | Sahne sekmesinde tutamacı çekince açılır. Nesne listesi. |
| Denetçi | `BottomSheet` | Nesne ya da satır seçilince kendiliğinden yarı sayfa açılır. Alan kartları tek sütun. |
| Varlıklar | `BottomSheet` (seçici biçimi) | Yalnız resim ve ses seçme sayfası. Tam varlık yöneticisi telefonda gizli. |
| Genel Arama | Üst palet (tam ekran sayfa) | Proje adı, sahne ve konuşma araması. Seçince ilgili sekme ve satır. |
| Sorunlar | Sekme rozeti + sayfa | Alt sekmede sayaç. Dokununca liste, satır dokununca odağa git. |
| Konsol | `BottomSheet` | Hata ve betik hataları listesi. |
| Geçmiş Zaman Çizelgesi | `BottomSheet` (sade liste) | İsimli ve otomatik noktalar listesi. Fark önizlemesi tek sahneyle sınırlı. |
| Oyna ve Hata Ayıklayıcı | Sına sekmesi | Başlat, bu sahneden başlat, seçili satırdan başlat. Kesme noktası telefonda yok. |
| Yerelleştirme Masası | `DesktopTabletOnly` | Telefonda gizli. Çeviri masaüstünde yapılır. |
| Betik ve Blok Editörü | `DesktopTabletOnly` | Blok editörü telefonda gizli. Luau satırı tek alan olarak Denetçi içinde kalır. |
| Yapay Zekâ Yardımcısı | `DesktopTabletOnly` | Telefonda gizli (K45 ilk çıkışta kapalı zaten). |

**Araç çubuğu:** Seçime göre alt sekme çubuğunun üstünde tek satır bağlam çubuğu.
- Hiçbir şey seçili değil: `+ Satır`, `+ Seçim`, `▶ Sına`.
- Konuşma satırı seçili: `Düzelt`, `Kopyala`, `Taşı`, `Sil`.
- Seçim satırı seçili: `Seçenek ekle`, `Koşul`, `Sil`.
Bu, CapCut ve KineMaster kalıbıdır. Amaç: telefonda menü gezme yoktur.

**Geri al, arama, sürükle-bırak:**
- Geri al: üst çubukta tek düğme + iki parmak dokun (Procreate, Nomad kalıbı). İki parmak hareketi Avalonia'da ölçülmelidir.
- Arama: üst çubukta büyüteç, tam ekran palet açar. Genel Arama paneli telefonda ayrı sekme olmaz.
- Sürükle-bırak: satırları yalnız dikey taşıma tutamacıyla kaydırılır. Serbest tuval sürüklemesi telefonda yoktur.

**Klavye ve kalem:**
- Ekran klavyesi açılınca alt sekme çubuğu klavyenin üstüne biner, birincil panel küçülür. Bu davranış ölçülmelidir.
- Kalem yalnız dokunma olarak çalışır. Basınç kullanılmaz.

**Avalonia 12 riskleri:**
1. **Bellek sınırı yakındır.** ADR 0006: Avalonia 12 PSS 384 MB, bütçe 400 MB. Honor üst-orta cihazda ölçüldü. 3 GB RAM alt sınır cihazı (K26) ölçülmedi.
2. **EditText üstüne Avalonia çizilemez.** ADR 0006 Ek: gömülü görünümün üstüne açılır menü çizilemez. Diyalog metni `EditText` ise seçim sayfası ve palet onun üstüne binemez. Çözüm: metin düzenlerken sayfa kapanır ya da `EditText` o an gizlenir. Ölçülmelidir.
3. **EditText erişilebilirlik ağacında görünmez.** Aynı ek: TalkBack ağacı `EditText`'i vermez. Odak hırsızlığı için `DescendantFocusability` düzeltmesi gerekir.
4. **Metin gecikmesi sınırdadır.** 60 Hz'de AvaloniaEdit ortanca 33,1 ms, bütçe 33 ms. `TextBox` 49 ile 130 ms arasıydı, elendi. Sade kipte konuşma metni `EditText` ile 6,4 ile 7,5 ms (120 Hz) ölçülmüştür. 60 Hz ve alt cihaz ölçümü yoktur.
5. **Alttan sayfa hazır bileşeni doğrulanmadı.** Avalonia 12'de yerleşik bottom sheet ve kenar çekmecesi varlığı bu raporlamada doğrulanmadı. Elle kurulursa jest çakışması ölçülmelidir.
6. **Sahne görünümü kaydırılamaz.** `NativeSceneView` kaydırılan listenin içine gömülmez. Alt sekme değişiminde sahne yüzeyi yeniden bağlanmalıdır. Döndürme ve arka plan denetimleri yalnız Honor'da geçti (ADR 0008).

**Ölçülmesi gerekenler (Taslak A):**
- Açılış süresi ≤ 4 sn, PSS ≤ 400 MB (ADR 0006 bütçeleri), 3 GB RAM emülatörde ve gerçek cihazda.
- Konuşma yazımında tuş → harf ≤ 33 ms, 60 Hz ve 120 Hz ayrı ayrı.
- Sekme geçişi, seçim → denetçi gecikmesi ≤ 80 ms.
- Ekran klavyesi açıkken panel küçültme ve alt sayfa davranışı.
- İki parmak geri al hareketinin grafik tuvalinde çakışıp çakışmadığı.
- TalkBack ile her sekmenin ve sayfanın duyurulması.
- Arka plana alıp dönünce sahne ve düzenleme yerinde duruyor mu.

---

### Taslak B — Tablet tam kip

**Amaç:** PC editörünün aynısı, bölmeli ve kalemli.
**Kural:** Dock.Avalonia bölmeleri tablette de kullanılır. Telefon davranışı tablette uygulanmaz.

~~~
Yatay (16:10):
┌─────────┬──────────────────┬─────────────┐
│ Hiyerarşi│ Hikâye Grafiği  │ Denetçi     │
│         │  + Sahne üstte   │             │
│ Nesne   │  sekmesi         │ Alan        │
│ listesi │                  │ kartları    │
├─────────┴──────────────────┴─────────────┤
│ Varlıklar | Konsol | Sorunlar | Geçmiş    │
└──────────────────────────────────────────┘

Dikey (3:4):
┌──────────────────────────────┐
│ Graf / Sahne (üst, büyük)    │
├──────────────┬───────────────┤
│ Hiyerarşi    │ Denetçi       │
├──────────────┴───────────────┤
│ Varlıklar | Konsol | Sorunlar│
└──────────────────────────────┘
~~~

**Panel eşlemesi:**

| K9 paneli | Tablette B |
|---|---|
| Hiyerarşi | Sol bölme, sabit. Sekme grubu olabilir. |
| Sahne Görünümü | Merkez üst sekmesi. Hikâye Grafiği ile sekme değiştirir. |
| Hikâye Grafiği | Merkez üst sekmesi. Kalemle düğüm sürükleme ve yakınlaştırma. |
| Denetçi | Sağ bölme, sabit. İki sütun alan kartı olabilir. |
| Varlıklar | Alt bölme sekmesi. Sürükle-bırak ile nesneye bağlama. |
| Konsol, Sorunlar | Alt bölme sekmesi. |
| Genel Arama | Komut paleti: Ctrl+K ya da üst çubuk düğmesi, tam ekran sayfa. |
| Geçmiş Zaman Çizelgesi | Sağ bölmede sekme. Fark önizleme yan yana. |
| Oyna ve Hata Ayıklayıcı | Merkez tam ekran ya da ayrı pencere (PiP benzeri küçük pencere, Godot kalıbı). |
| Yerelleştirme | Merkez sekmesi. İki dil yan yana. |
| Betik ve Blok Editörü | Merkez sekmesi. Dış klavye ile mouse modu. |
| Yapay Zekâ Yardımcısı | Sağ bölme sekmesi. |

**Araç çubuğu:** Üstte sabit. Çalışma kipleri (Taslak C) üstte sekmeler.
Sağ tıklama: uzun bas ve kalem yan düğmesi. Açılır menü Dock üstünde çizilir.
Kalem basıncı kullanılmaz, yalnız konumu kullanılır.

**Geri al, arama, sürükle-bırak:**
- Geri al: Ctrl+Z, üst düğme ve iki parmak dokun. Üçü de aynı komut yoluna gider.
- Arama: komut paleti ve Genel Arama paneli.
- Sürükle-bırak: varlık resmini sahneye çeken Varlıklar ile panel kayıt sistemi serbesttir (K9). Kenara bırak, kutu bölünür.

**Klavye ve kalem:**
- Dış klavye birincil kip sayılır. Godot ve Construct aynı savunmayı yapar.
- Kaydırma çubukları dokunma alanı ayarı ile büyütülür (Godot `increase_scrollbar_touch_area` kalıbı).

**Avalonia 12 riskleri:**
1. **Dock kalıcılık masaüstünde ölçüldü, tablette ölçülmedi.** K9: sekme taşıma p95 109 ms, yalıtılmış masaüstü. Gerçek ekranda ve tablette yeniden ölçülmelidir.
2. **NativeAOT ve Dock kırpma ayarı ister.** ADR 0006 ve `editor-modulleri.md` §9: System.Text.Json döngü hatası verir, Newtonsoft gerekir. Tablette ReadyToRun ya da tam AOT kararı ölçümü bekler.
3. **Kalem girdisi Avalonia Android'de ölçülmedi.** Basınç, eğim ve avuç reddi iddiası kurulamaz. Kalem yalnız dokunma sayılmalıdır, kanıt çıkana kadar.
4. **Ekran okuyucu tablette de eksiktir.** EditText ağaçta yok. Denetçi alanları `TextBox` ile ölçülüdür, tuş gecikmesi bütçeyi 500 karakterde aşar (60 Hz 49 ms). Tablet sade metin için EditText, çok alanlı denetçi için ayrı ölçüm gerekir.

**Ölçülmesi gerekenler (Taslak B):**
- Bölme sürükleme ve sekme bırakmanın kare süresi, gerçek tablette ve telefonda döndürülmüş hâlde.
- Kalemle düğüm sürükleme gecikmesi ve yanlış dokunma oranı.
- Döndürme ve bölünmüş ekran (Android çoklu pencere) altında Dock yerleşiminin korunması.
- İsimli yerleşim kaydedip geri yükleme ve varsayılana dönme.

---

### Taslak C — K9 isimli yerleşimlerin telefon karşılığı: çalışma kipleri

**Amaç:** Masaüstü "Yazma", "Test" gibi isimli yerleşimlerin telefonda karşılığı.
**Kural:** Kip, bölme değildir. Kip = 1 birincil panel + 1 alttan sayfa kümesi + 1 bağlam çubuğu kümesi.
Kip değişimi Dock yerleşimini değiştirmez, yalnız kabuğun telefon görünümünü değiştirir.

~~~
Kip seçici (üstte kayan şerit):
┌────────────────────────────────────────┐
│ [Yazma] [Sahne] [Denetim] [Sınama]    │
└────────────────────────────────────────┘

Yazma kipi:
┌──────────────────────────────┐
│ Hikâye satırları (liste)     │
│  1 Aylin: Merhaba...         │
│  2 Seçim: ... / ...          │
├──────────────────────────────┤
│ + Konuşma  + Seçim  + Sahne   │
└──────────────────────────────┘

Sahne kipi: Sahne görünümü tam ekran,
Denetçi alttan sayfa, Hiyerarşi kenar sayfa.

Denetim kipi: Sorunlar listesi birincil,
Konsol ve Geçmiş alttan sayfa.

Sınama kipi: Sahne görünümü tam ekran,
Oyna çubuğu altta, hata ayıklayıcı gizli.
~~~

**Kip eşlemesi:**

| Kip | Birincil panel (`PrimaryTab`) | Alttan sayfa (`BottomSheet`) | Yalnız bu kipte (`ModeOnly`) | Gizli (`DesktopTabletOnly`) |
|---|---|---|---|---|
| Yazma | Hikâye Grafiği liste biçimi | Denetçi, Varlıklar seçicisi | Konuşma ve seçim ekleme çubuğu | Yerelleştirme, Blok Editörü |
| Sahne | Sahne Görünümü | Denetçi, Hiyerarşi | Nesne ekleme çubuğu | Yerelleştirme, Blok Editörü |
| Denetim | Sorunlar | Konsol, Geçmiş | Soruna git çubuğu | Hikâye Grafiği tuvali |
| Sınama | Sahne Görünümü (oyna) | Konsol | Başlat, adım, durdur çubuğu | Denetçi tam kartları |

**Kip değişiminde korunanlar:**
- Seçili sahne, seçili satır ve seçili nesne (seçim servisi, `editor-modulleri.md` §6.3).
- Geri al yığını (K36 kalıcı geçmiş, kip değişimi geçmişi sıfırlamaz).
- Metin imlecinin konumu. Kip değişimi `EditText` odağını çalmamalıdır.
- Aynı sahnenin her kipte aynı komutlarla düzenlenmesi.

**Kip seçici:** Üstte kayan şerit. Uzun bas = kipleri yeniden sırala.
Kip adları yerelleştirme kataloğundan gelir, koda gömülmez.

**Panel kaydı ilişkisi:** `PhonePanelBehavior.ModeOnly` değeri bu taslakla anlam kazanır.
Panel tanımlayıcıya hangi kiplerde görüneceği eklenmelidir. Bu, `IPanelDescriptor`
sözleşmesine alan ekler. K10 katman kuralına göre bu alan `Core` içindedir, Avalonia'ya bağımlı değildir.

**Avalonia 12 riskleri:**
1. **Kip değişimi odağı çalar (EditText).** ADR 0006 Ek: Avalonia odağı geri alır, `DescendantFocusability` düzeltmesi gerekir. Kip geçişinde metin kaybı ölçülmelidir.
2. **Dock yerleşimi ile kip durumu çakışır.** K9 yerleşimi Dock durumudur. Kip durumu ayrı saklanmalıdır; saklama yeri proje içinde mi oturumda mı kararı K12'de verilmelidir (bu rapor karar vermez, önerir: oturumda, projede yalnız kip adları).
3. **Sahne yüzeyi her kipte yeniden bağlanır.** Yazma kipinde sahne görünmez, Sahne kipinde görünür. `NativeSceneView` bağlama maliyeti ve z-sırası hatası riski taşır.
4. **Sekme ve kip şeridi çakışması.** Alt sekme çubuğu (Taslak A) ile üst kip şeridi aynı anda görünmemelidir. Klavye açıkken ikisi de gizlenir.

**Ölçülmesi gerekenler (Taslak C):**
- Kip geçiş süresi ve kare kaybı, sahne yüzeyi yeniden bağlanırken.
- Kip geçişinde imleç ve seçim kaybı sayısı (100 geçişte sıfır kayıp beklenir).
- Her kipte 1000 satırlı sahne listesinde kaydırma akıcılığı.
- Kip durumunun öldürülüp yeniden açılmada (uygulama arka planda öldürülünce) korunması.

## 4. Ölçülmedi / doğrulanmadı listesi

Bu liste, yukarıdaki tabloda "D" işaretli ya da kaynaksız kalan her iddiayı toplar.
Bu satırlar kanıt değildir. Taslak kararı için ayrıca ölçülmelidir.

1. **GDevelop mobil:** Panel düzeni, araç çubuğu, komut paleti, geri al, klavye ve kalem desteği. Resmî blog 2023 tarihlidir, bugünki sürümle aynı olmayabilir.
2. **Construct 3 mobil:** Komut paleti, geri al hareketi, proje dosya yeri ve eşitleme biçimi. El kitabı masaüstü ağırlıklıdır.
3. **Pocket Code:** Geri al davranışı, blok arama özelliğinin yayımlanıp yayımlanmadığı, proje dosya yeri, masaüstü eşitleme, kalem desteği.
4. **Godot Android:** Geri al hareket eşdeğeri, telefon biçimi uyarlama durumu (belge "uyarlanmadı" der, bu kanıttır, D değildir).
5. **Tyrano Builder:** Mobil editör yoktur, bu kanıtlıdır. Masaüstü geri al ve dosya düzeni ölçülmedi.
6. **Ren'Py:** Resmî mobil editör yoktur, bu kanıtlıdır. Resmî olmayan limanlar doğrulanmadı.
7. **Procreate:** Komut paleti yoktur (kaynakta görünmez). Klavye kısayolları vardır, tam listesi ölçülmedi.
8. **Krita Android:** Geri al, komut paleti, sürükle-bırak ayrıntısı, dosya eşitleme biçimi, beta durumunun güncelliği.
9. **ibis Paint X:** Kaynak ikinci eldir. Bulut depolama ve Premium sınırları, kalem destek ayrıntısı doğrulanmadı.
10. **LumaFusion:** Geri al davranışı, Android sürümünün varlığı ve eşitliği ikinci el kaynaktan gelir.
11. **CapCut mobil:** Kaynak ikinci eldir. Geri al düğmeleri, masaüstü eşitleme, kalem ve klavye desteği doğrulanmadı.
12. **KineMaster:** Masaüstü sürümünün olmadığı model bilgisidir. Geri al düğmeleri ikinci el kaynaktan gelir.
13. **Nomad Sculpt:** Komut paleti, sürükle-bırak, masaüstü eşitleme biçimi doğrulanmadı.
14. **Obsidian mobil:** Mobil araç çubuğunun komut paletiyle ilişkisi, eşitleme biçimi (Sync ya da üçüncü kişi) doğrulanmadı. Kasa klasörünün cihazda tam yolu doğrulanmadı.
15. **Notion mobil:** Kenar çubuğu davranışı, mobil komut paleti, blok sürükleme doğrulanmadı. Masaüstü yardım belgelidir.
16. **Acode:** Geri al ayrıntısı, sürükle-bırak, ekran üstü klavye varlığı (üretici sayfası üzerinden, ikinci doğrulama yok).
17. **Spck:** Panel düzeni model bilgisidir. Uygulama alanı uyarısı mağaza metninden gelir, tam dosya yeri doğrulanmadı.
18. **EveryCircuit:** Araç çubuğu kalıbı, geri al, dosya yeri ve hesap eşitleme biçimi doğrulanmadı.
19. **Rowl tarafı:** 3 GB RAM cihazda PSS ve açılış, 60 Hz'de EditText gecikmesi, Redmi ölçümü, iOS editör derlemesi, Dock.tablet ölçümü, kalem basınç ve avuç reddi, alttan sayfa bileşeni varlığı, TalkBack ile EditText erişilebilirliği — hiçbiri ölçülmemiştir.
20. **Avalonia 12 mobil bileşenleri:** Alttan sayfa, kenar çekmecesi ve kaydırarak sekme değiştirme davranışlarının Avalonia'da hazır olup olmadığı bu raporlamada doğrulanmadı.

## 5. Kaynaklar

### Rowl belgeleri (yerel)

- `docs/design/faz0-yol-haritasi.md` — §2 kural 2, K9 satırı, K12 satırı, §5b, §6 mobil kuralları.
- `docs/design/editor-modulleri.md` — §3.2 panel listesi, §5 panel kaydı ve `PhonePanelBehavior`, §6 iletişim, §9 açık sorular.
- `docs/adr/0006-editor-arayuz-dili.md` — Avalonia 12 ölçümleri, Android tablosu, metin denetimi eki (2026-12-05).
- `docs/design/editor-cekirdegi.md` — K36 komut sistemi, kalıcı geçmiş, Honor ölçümleri (fsync p50 13,3 ms).

### Uygulama kaynakları (URL, döndürülenler)

- GDevelop mobil duyurusu: https://gdevelop.io/blog/gdevelop-ios-no-code-open-source-game-engine-mobile
- GDevelop başlarken belgesi: https://wiki.gdevelop.io/gdevelop5/getting_started
- Construct 3 resmî kılavuzu (mobil sayfaları): https://construct-static.com/downloads/v1743/manuals/1/2/636/construct-3.pdf
- Pocket Code nedir: https://catrobat.org/docs/getting-started/what-is-pocket-code
- Pocket Code sayfası: https://catrobat.org/pocket-code
- Godot Android editörü belgesi: https://docs.godotengine.org/en/stable/tutorials/editor/using_the_android_editor.html
- Godot Android indirme sayfası: https://godotengine.org/download/android
- Godot Android editörü yazısı: https://godotengine.org/article/android_godot_editor_play_store_beta_release
- TyranoBuilder SSS: https://tyranobuilder.com/faq
- Ren'Py Android belgesi: https://www.renpy.org/doc/html/android.html
- Procreate hareketler el kitabı: https://procreate.com/handbook/procreate/interface-gestures/gestures
- Krita tablet ayarları belgesi: https://docs.krita.org/fr/reference_manual/preferences/tablet_settings.html
- Krita Android beta durumu (ikinci el): https://kritapro.com/krita-android
- ibisPaint X kılavuzu (ikinci el): https://carbonfiberwireless.com/blog/ibispaint-x-drawing-app-layers-brushes-guide
- LumaFusion başvuru kılavuzu: https://luma-touch.com/wp-content/uploads/2020/07/LumaFusion-Reference-Guide.pdf
- CapCut arayüz anlatımı (ikinci el): https://www.creatorscollege.in/blog/capcut-interface-explained
- KineMaster çok katman özelliği: https://www.kinemaster.com/features/multi-layer
- Nomad Sculpt başlarken kılavuzu: https://nomadsculpt.com/manual/gettingstarted
- Obsidian kenar çubuğu yardımı: https://obsidian.md/help/User+interface/Sidebar
- Notion arama yardımı: https://www.notion.com/help/search
- Acode Android IDE sayfası: https://acode.app/android-ide
- Acode F-Droid sayfası: https://f-droid.org/en/packages/com.foxdebug.acode
- Spck Editor mağaza anlatımı (ikinci el): https://apkpure.com/spck-editor-git-client/io.spck
- EveryCircuit resmî sitesi: https://everycircuit.com

