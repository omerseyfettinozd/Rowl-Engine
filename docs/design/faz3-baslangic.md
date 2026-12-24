# Faz 3: editör

- **Durum:** bitti (2026-12-24).
- **Hedef:** Yazar kod yazmadan bir oyunu baştan sona yapıp dışa aktarabilsin. Editör PC, tablet ve telefonda çalışsın.
- **Ölçüt:** onaylı web prototipleri (döşeme: karar 38, görünüm ve düzeltme listesi: karar 43) ve `ozellik-envanteri.md` içindeki Faz 3 satırları.
- **Dayandığı belgeler:** `editor-modulleri.md` (K10), `editor-cekirdegi.md` (K36), tasarım dili kasadaki `ornek-rowl/DESIGN.md`.

## 1. Bugün ne var

Faz 1'den: Avalonia 12 kabuğu, beş panel (Sahneler, Nesneler, Sahne görünümü, Denetçi, Sorunlar), taşınabilir yerleşim modeli, şemadan kurulan alanlar, tek alan değiştirme, geri al/yinele (bellekte), dosyayı bozmadan düzenleme, Android sürümü. Rust tarafı `rowl-editor-core` (proje, düzenleme, sahne resmi) ve `rowl-ffi`.

## 2. Kurallar

1. Projeyi değiştiren her şey **komuttur**: Rust'ta çalışır, tek adımda geri alınır, bitince diske yazılmıştır. "Kaydedilmemiş değişiklik" yoktur.
2. Köprüde her iş için ayrı işlev açılmaz. `rowl_run` bir komutu, `rowl_ask` bir soruyu JSON olarak alır; ileride dış ajanlar da aynı yolu kullanır.
3. Paneller birbirini tanımaz; seçim, olay ve komutla konuşur. Her panel her yere taşınır.
4. Hiçbir metin koda gömülmez. Yeni bir editör dili tek dosyayla eklenir; sağdan sola dillerde düzen de döner.
5. Renkler yalnız temadan gelir; temadaki her rengi kullanıcı değiştirebilir.
6. Yazarın yapabildikleri sabit listelerle sınırlanmaz (ifade, katman, animasyon, ekran, dil, klasör).
7. Arayüz iş parçacığı hiçbir zaman motoru ya da diski beklemez.

## 3. Dalgalar ve işler

| Dalga | İş | Ne | Bitti sayılır |
|---|---|---|---|
| **F1 Çekirdek** | 76 | Kalıcı geçmiş deposu (`rowl-history`) | Kapat-aç sonrası geri alma sürer; ani kapanmada bozulma yok |
| | 77 | Çok dosyalı komutlar, `rowl_run` / `rowl_ask`, kayıt noktaları, deneme dalı, geri dönme | Her komut tek adımda geri alınır |
| | 78 | Hikâye komutları: sahne, bölüm, nesne, bileşen, satır, seçenek, bağ ekle / sil / taşı / çoğalt / yapıştır | Silinen sahnenin bağları kırık kalmaz |
| | 79 | Canlı denetim, arama, "nerede kullanılıyor" | 1000 sahnede arama ≤100 ms, denetim ≤200 ms |
| | 80 | Varlıklar: içe alma, yeniden adlandırma, taşıma, silme, küçük resim | Ad değişince başvurular da değişir |
| **F2 Kabuk** | 81 | Tema ve bileşenler (koyu, açık, her renk ayarlanır, yüksek karşıtlık, ölçek) | Prototiple yan yana görüntü |
| | 82 | Döşeme: çalışma alanları, sürükleme, yüzen panel, ayrı pencere, klavye | Döşeme sözleşmesinin her maddesi |
| | 83 | Komut listesi, kısayollar, ayarlar, editör dilleri ve sağdan sola düzen | Dil dosyası ekleyince yeni dil gelir |
| | 84 | Proje merkezi: yeni, aç, içe aktar, örnekler, son açılanlar | Boş projeden oynanan oyuna |
| **F3 Paneller** | 85 | Yaz | Yalnız klavyeyle bölüm yazılır |
| | 86 | Akış | 2000 sahnede akıcı |
| | 87 | Sahne: seç, sürükle, boyutla, döndür | Farede ve dokunmada |
| | 88 | Denetçi ve Nesneler: bütün alan türleri | Her şema alanı düzenlenir |
| | 89 | Varlıklar | Sürükleyip bırakınca projeye girer |
| | 90 | Karakterler, katmanlar, ifadeler | Sınırsız katman ve ifade |
| | 91 | Ses, karıştırıcı, ölçerler | Tepe ve ortalama düzey görünür |
| | 92 | Animasyon ve geçiş | Zaman çizgisi |
| | 93 | Oyuncu arayüzü: bütün ekranlar | Hazır her ekran değişir |
| | 94 | Değişkenler, stiller, yazı tipleri | |
| | 95 | Çeviri masası | CSV gidiş dönüşü kayıpsız |
| | 96 | Betik düzenleyici | Hata satırı işaretlenir |
| | 97 | Sorunlar, Günlük, telemetri | Bulguya tıklayınca yerine gider |
| | 98 | Geçmiş paneli | Tek sahne geri döner |
| **F4 Oyna ve çıkar** | 99 | Oyna: baştan, buradan, satırdan; canlı yenileme, değişken izleme, kesme noktası | |
| | 100 | Dışa aktarma: Linux, Windows, Android | Çıkan paket çalışır |
| **F5 Her cihaz** | 101 | Telefon ve tablet düzeni | Emülatörde bir sahne yazılıp oynanır |
| | 102 | Öğretici dersler | Prototipteki dersler |
| | 103 | Eşitlik turu | Envanterin Faz 3 satırları |

**Faz 3 dışında:** eklentiler, blok betik, yapay zekâ yardımcısı, varlık mağazası (Faz 6); web, iOS, macOS (Faz 4).

## 4. İlerleme

| İş | Commit | Ne oldu |
|---|---|---|
| 76 | `421a401` | Kalıcı geçmiş deposu (`rowl-history`): geri alma, editör kapanıp açılınca da sürer. |
| 77–79 | `539d225` | Komut çekirdeği (`rowl-editor-core`), köprüde tek komut ve tek soru kapısı, arama, kullanım yerleri, canlı denetim. 1000 sahnede: açılış 191 ms, bir değişiklik 0,5 ms, sorunlar ~150 ms, arama 18 ms. |
| 80 | `092aef0` | Varlıklar: içe alma, ad değiştirme, değiştirme, silme. Küçük resimler iş 89'da. |
| 81 | `702e96b` | Tema: 40 rengin her biri seçilir ve geri alınır, okunmayan renk söylenir; yüksek karşıtlık, ölçek, azaltılmış hareket. |
| 82 | `dce808b` | Döşeme: her panel sekmesinden, Alt ile her yerinden ya da klavyeyle taşınır; yüzen paneller, ayrı pencereler, çalışma alanları. Kurallar 30 bin rastgele adımla sınandı. |
| 83 | `22eaa40` | Ctrl+K listesi, seçilebilir kısayollar, dil dosyasıyla yeni editör dili, sağdan sola düzen. |
| 84 | `313752a` | Proje merkezi: başlangıçlar, kapaklar, içe alma, silip geri getirme. |
| 85 | `d0aaa12` | Yaz: bölüm yalnız klavyeyle yazılır. |
| 86 | `c2c328d` | Akış: sahneler kart, yollar kablo; fare, dokunma ve klavyeyle çizilir. |
| 87 | `d30fd56` | Sahne: seç, sürükle, boyutla, döndür, hizala; satır şeridi, ifade, nesne ekleme. Yakınlaştırma ve çoklu seçim yok. |
| 88 | `845d0e8` | Denetçi: 13 bileşenin 111 alanı düzenlenir, listeler, seçiciler, bileşen ekle/sil; Sahneler ve Nesneler ağaçları: sürükle, ad ver, gizle, kilitle. |
| 89 | `00494aa` | Varlıklar: ızgara/liste, küçük resimler, klasörler, arama, tür süzgeci; pencereye bırakılan dosya projeye girer, görsel sahneye ve Denetçi alanına sürüklenir; ad, taşıma, değiştirme, silme, nerede kullanıldığı. |
| 90 | `bf32995` | Karakterler: resim bırakınca karakter, katman ya da ifade olur; sayıları sınırsız. Önizleme konuşurken ağzı, göz kırpmayı ve kare dizisini oynatır. İfadede katman başka resim alır, gizlenir ya da her zamanki gibi kalır. Ad değişince satırlar da değişir. Değerler Denetçi'de. |
| 91 | `63f9684` | Ses: dosya dalga biçimiyle çalınır, süzgeç denenir; karıştırıcıda her kanalın tepe ve ortalama düzeyi görünür; sahne oyundaki gibi dinlenir. Fader'lar ve konuşmada kısılma oyunun başlangıç ayarını yazar. Yaz ve Denetçi'de hızlı yazarken son harfler artık kaybolmaz. |
| 92 | `a765999` | Animasyon: zaman çizgisinde ana kareler ve süreler sürüklenir, klavyeyle de olur; hız eğrisinin tutamakları çekilir. Sahne herhangi bir anında, bir önceki sahneden gelirken görünür ve oynar. Hareket, geçiş, ışık ve kamera “+” ile eklenir; dokuz hazır animasyon var. |
| 93 | `6fc2313` | Ekranlar: oyuncunun gördüğü on bir hazır ekranın hepsi projeye alınıp değiştirilir; konuşma ve seçenekler de bir ekran olabilir. Parçalar tuvalde taşınır ve boyutlanır, ağaçta sürüklenir; her değer Denetçi'de. Yeni ekran eklenir, oyunun başka durumları ve “üzerindeyken” görünüşü denenir. Ekrana sığmayan seçenekler kaydırılır. |
| 94 | `7bb29ef` | Değişkenler: tür, başlangıç, kapsam; ad değişince koşullar, betikler, `{ad}` yazan metinler, çeviriler ve ekranlar birlikte değişir. Ekranlar `var_<ad>` ile değişkeni gösterir (altın sayacı gibi). Stiller: kutu, yazı, konuşan ve bütün seçenekler canlı önizlemeyle; sahnede ya da bütün oyunda tek adımda kullanılır. Yazı tipi dosyadan gelir, oyunun genel yazı tipi seçilir, dosyanın adı değişince kullananlar bilir. |
| 95 | `84aa9b9` | Çeviri: oyuncunun okuduğu her metin (replik, seçenek, ad, menü sözü, ekran yazısı) tek masada; istenen her dil eklenir, uydurma diller de. Aslı değişen çeviri “eskimiş”, yazımı ya da değişkeni bozuk olan “hatalı” görünür. Masa açıkken sahne ve ekranlar o dilde çizilir. CSV tablosu kayıpsız gider gelir; deneme dili sığmayan yazıları gösterir. 10 bin satırda ve beş dilde masa 0,16 sn’de yenilenir. |
| 96 | `2370dcb` | Betikler: dosyalar ve sahnelerin içindeki kodlar tek panelde yazılır. Hatalı satır yazarken işaretlenir (yazım, olmayan değişken, olmayan işlev), altta Türkçe söylenir ve tıklayınca oraya gidilir. Değişken, ses ve işlev adları açıklamalarıyla önerilir; “hazır kod” listesi kod bilmeyene başlangıç verir. Betik bir sahnede ya da her sahnede çalıştırılır. Yaz’da motorun yanıtı gecikince klavye odağı artık kaybolmaz. |
| 97 | `d610b2f` | Sorunlar: her bulgu Türkçe söylenir ve tıklayınca yerine gidilir (Denetçi’deki alan, Yaz’daki satır, betiğin satırı, Akış, Ekranlar, Stiller, Karakterler, Çeviri). Önce hatalar gelir, sayısı üst çubukta durur; bitmemiş çeviri de söylenir. Günlük: motorun ve editörün yaptığı her iş, süresiyle canlı akar; süzülür, aranır, kopyalanır. Kayıt yalnız bu cihazda tutulur, Ayarlar’dan kapanır; ani kapanmanın son anları ayrı dosyada kalır. |
| 98 | `705f63b` | Geçmiş: yapılan her iş gün gün ve Türkçe sayılır; hepsi, yalnız bu sahne ya da yalnız adı olan anlar görülür. Bir an seçilince o günden beri neyin değiştiği “önce → şimdi” diye alan alan gösterilir, sahnenin o anki resmi de çizilir. Tek sahne, tek karakter ya da bütün proje o ana döner; silinen ya da taşınan sahne de geri gelir, dönüş geri alınabilir. Ctrl+S ana ad verir. “Bir şey dene” ile yapılanların hepsi tek tıkla bırakılır. |
| 99 | `74e677b` | Oyna: oyun editörün içinde, oyuncunun gördüğü gibi oynanır; baştan, seçili sahneden ya da satırdan başlar (F5, üst çubuktaki düğme, sahne ve satır menüleri). Oynarken yazılan her değişiklik oyuna yerini bozmadan geçer. Değişkenler canlı görünür ve elle değişir; seçenekler, koşulu tutmayanlarla birlikte listelenir. Satırın yanına tıklayınca oyun orada durur ve editör o satıra gider. Satır satır ileri geri, hız, ses, dil ve telefon/tablet ekran biçimi panelden seçilir. |
| 100 | `bda53c6` | Dışa aktar: oyun Windows, Linux ve Android için kendi başına çalışan bir dosya olur (Ctrl+E, üst çubuktaki düğme). Başka hiçbir şey kurmak gerekmez. Ad, sürüm, simge ve telefondaki kimlik panelden yazılır. Önce hikâye baştan sona kendi kendine oynanır; takıldığı yerler listelenir ve tıklayınca o sahneye gidilir, istenirse “Yine de çıkar” denir. İlerleme görünür, istendiğinde vazgeçilir; bitince dosyanın boyutu ve klasörü gösterilir. Bir görsel bir kez hazırlanır, sonraki çıkarışlar beklemez. |
| 101 | `3f14b9b` | Telefon ve tablet: telefonda bir panel ekranı kaplar; çalışma alanları altta (yan çevrilince solda), paneller adın yanındaki listede. Yazarken seçili satırın düğmeleri alttadır, klavye açılınca alt çubuk çekilir. Oyun oynanırken bütün ekran onundur; geri tuşu adım adım çıkarır ve yazar kaldığı yere döner. Tablet dikken dar kalan sütunlar ana panelin sekmesi olur, kayıtlı düzen değişmez. Telefondan APK, Windows ve Linux oyunu çıkar; “Kaydet” dosyayı istenen yere yazar, imza anahtarı yedeklenir ve başka cihazdan getirilir. Ses ve Karakterler'de dosya düğmeyle de seçilir. |
| 102 | `b8c6de4` | Öğretici dersler: 25 ders (Temel, Orta, Usta, Türler). Ders ekranın kendisinde geçer; kart ne yapılacağını söyler, halka düğmeyi gösterir, adım yapılınca kendiliğinden ilerler. Yanlış panele gidilirse “Paneli göster” geri getirir. Yarım kalan ders kaldığı yerden sürer; istenen adım atlanabilir. Dersler F1 ile, ana ekrandaki şeritten ya da Diğer menüsünden açılır; ders örnek bir projede geçer, yazarın projesine dokunmaz. Yeni açılan panel bir kez kendini tanıtır (ayarlardan kapanır). Sınama 25 dersin her adımını bilgisayar ve telefon genişliğinde baştan sona yapar. Özelliği henüz olmayan dersler (sahne şablonu, blok betik, git, yardımcı, müzik odası, envanter, harita, telefon mesajı, süreli seçim) o özellikle birlikte gelir. |
| 103 | bu commit | Eşitlik turu: envanterin Faz 3 satırları tek tek karşılaştırıldı (`ozellik-envanteri.md` §11). Eklenenler: sahne şablonları (saklanır, eklenir; arama ve silme onlara dokunmaz, değişken adı değişince onlar da değişir), Akış'ta bir bölümü öne çıkarma, bölüm ve renk adıyla arama, bileşen sırası, "Ekranı kapla", metin sorunları (hatalı etiket, olmayan değişken, yazı tipinde bulunmayan harf). Ders sınamasındaki kararsızlık giderildi: ders, adımın başlangıcını okumadan yapılan işi göremiyordu. |

Açık kalanlar: döşeme ve ayarlar Android emülatöründe denenmedi (APK iş 81'de derlendi); ayrı pencere gerçek
masaüstünde denenmedi, yalnız ekransız sınandı.
