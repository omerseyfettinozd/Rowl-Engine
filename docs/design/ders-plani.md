# Ders planı: motorda yapılabilen her şey, adım adım

- **Durum:** On yolun hepsi yazıldı (75 ders), 2027-01-02. Her ders üç pencere boyunda otomatik sınanır, çoğu gerçek pencerede elle de denendi. Henüz acemi kimse denemedi; süreler ve sözler o denemeden sonra düzeltilir. Aşağıdaki “yeni / var” sütunları plan günündeki hâli gösterir.
- **Kaynak:** yazar rehberi (`rowl2/guide/tr`), bileşen ve betik başvuru sayfaları, bugünkü 25 ders (`LessonBook.cs`), Sessiz Frekans örneği, 2026-12-18 tarihli prototip planı (V4).
- Süreler tahmindir; gerçek kişilerle denenince düzeltilir.

## 1. Araştırma ne diyor, biz ne yapıyoruz

| Bulgu | Kaynak | Dersteki karşılığı |
|---|---|---|
| Oyun yapma programında 1646 kişilik deneyde en iyi sonucu **yaparak ilerleyen** yardım verdi, video ona yakın çıktı; düz yazı yardımı hiç yardım olmamasından az farklıydı. Etkiler küçük-orta | [Kao 2020](https://arxiv.org/pdf/2006.03519) | Her derste kişi kendisi yapar. Okunacak adım en çok iki cümle |
| Aynı deneyde bütün yardımlar birden sunulunca fayda azaldı; yazarlar fazla seçeneğe bağlıyor | aynı | Her an **tek** önerilen sıradaki ders |
| Karmaşık oyunda yeri gelince verilen bilgi oynama süresini %29, baştan verilen %12 artırdı; basit oyunlarda fark çıkmadı | [Andersen 2012](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/chi2012.pdf) | Panel turu yok; panel, ilk gerektiği derste tanıtılır. Kendiliğinden anlaşılan şeye ders yazılmaz |
| Kişinin elini bağlayıp yalnız bir düğmeye izin vermek fayda göstermedi | aynı | Ders hiçbir şeyi kilitlemez; sonuca hangi yoldan varılırsa varılsın sayılır (bugün de böyle) |
| Karmaşık beceri, küçük ama **bütün** işlerle, kolaydan zora ve yardım azalarak öğretilir | [4C/ID](https://edutechwiki.unige.ch/en/4C-ID) | Her yolun sonunda oynanabilir bir şey çıkar |
| Adım adım örnek acemiye yarar, bilene yük olur; yardım yavaşça çekilmeli | [özet](https://en.wikipedia.org/wiki/Expertise_reversal_effect) | Yol sonunda adımsız **Görev**; bilen için “Bunu biliyorum” |
| Önce tahmin et, çalıştır, incele, değiştir, sonra kendin yap (PRIMM). Kanıt çoğunlukla öğretmen görüşü | [Raspberry Pi](https://static.raspberrypi.org/files/curriculum/quickreads/11-Pedagogy_Summary_PRIMM_V4_2023.pdf) | Değişken, koşul ve betik dersleri tahmin sorusuyla başlar |
| Hemen gerçek işe başlat, az okut, hatayı bulup düzeltmeyi de öğret | [Carroll, minimalizm](https://edutechwiki.unige.ch/en/Minimalist_instruction) | Bozuk projeyi düzelttiren **Onar** dersleri |
| Aralıklı tekrar kalıcılığı artırır (matematikte g = 0,28); başka işe aktarma kanıtı zayıf | [ERIC](https://eric.ed.gov/?id=EJ1478558), [PMC](https://pmc.ncbi.nlm.nih.gov/articles/PMC10950551) | Görevler önceki yolların becerisini de ister; ayrıca sınav yok |
| Çevrim içi ders videosunda ilgi 6 dakika civarında tavan yapıyor | [Guo 2014](https://www.cs.rochester.edu/hci/pubs/pdfs/edX-MOOC-video-production-and-engagement_LAS-2014.pdf) | Ders 4–8 dakika. Bu, videodan yapılmış bir benzetmedir, kanıt değil |

| Ücretsiz bir kodlama oyununda 5038 kişi izlendi: her bölümde ortalama %13,4 bıraktı. Yeni kavram getiren bölümlerde bırakma genelde daha yüksek, soru bölümlerinde daha düşüktü | [Yan 2017](https://faculty.washington.edu/ajko/papers/Yan2017GidgetAbandonment.pdf) | Derste en çok **iki** yeni kavram. Dışa aktarma Yol 1'e alındı: çoğu kişi sona varmayacaksa değer erken gelmeli |
| Önce deneyip sonra anlatılan, önce anlatılandan iyi sonuç verdi (53 çalışma, g = 0,36) | [Sinha ve Kapur 2021](https://www.x-mol.com/paper/1406031499744456704) | Görevler baştan açıktır; isteyen doğrudan dener |
| Kendi kendine açıklatan sorular öğrenmeyi artırdı (g = 0,55); matematikteki çözülmüş örneklere eklenince yarar görmeyen bir inceleme de var | [Bisra 2018](https://www.Gwern.net/doc/psychology/spaced-repetition/2018-bisra.pdf), [Barbieri 2023](https://link.springer.com/content/pdf/10.1007/s10648-023-09745-1.pdf) | Tahmin sorusu derste en çok bir kez, puansız |
| 3B tasarım programına yeni başlayan 26 kişide teknik olan ve olmayan başka türlü yardım aradı | [Kiani 2019](https://hci.cs.sfu.ca/KianiCHI2019.pdf) | İki giriş kapısı (§3) |

Ayrıca oyunlaştırılmış AutoCAD dersinde kişiler sonraki işleri %20–76 daha hızlı yaptı ([GamiCAD](https://www.research.autodesk.com/?p=1483)). Puan ve rozet önermiyorum; oradan yalnız anında geri bildirim ve açık hedefi alıyoruz.

## 2. Dört ders türü

| Tür | Nasıl | Nerede |
|---|---|---|
| **Ders** | Neden → yap → gör. 4–8 adım, tek konu | Her yerde |
| **Onar** | Küçük proje bozuk gelir; kişi nedenini bulur | 3 yerde |
| **İncele** | Hazır bir oyunun parçası açılır; önce tahmin, sonra içine bakış, sonra tek değişiklik | 4 yerde |
| **Görev** | Yalnız hedef ve bitti listesi vardır. Takılan “İpucu” ister; ipucu ilgili derse götürür | Yol 1, 2 ve A–F'nin sonunda |

## 3. Öğrenme eğrisi

1. **İlk 5 dakika:** yazdığı satırı oyunda görür.
2. **Yaklaşık 40 dakika:** dallanan oyununu dosya olarak birine gönderebilir (Yol 1).
3. **Yaklaşık iki saat:** resimli, sesli, seçimi hatırlayan, iki sonlu oyunu olur (Yol 2).
4. **Sonrası:** sıra yoktur. “Ne yapmak istiyorsun?” sorusuna göre yol seçer. A–G yolları Yol 1 ve 2'den başka yol istemez; tek istisna H3'tür (betik için E6). Gereken önceki ders kartta yazar.

**İki giriş kapısı.** İlk açılışta tek soru: “Daha önce oyun yaptın mı?” Yapmayan Yol 1'den başlar. Yapan kişiye Yol 1'in Görev'i ve Sessiz Frekans'ı inceleme dersi önerilir. Bir yolun Görev'ini ipucusuz bitirenin o yoldaki dersleri “biliyor” sayılır.

Yol 1 ve 2 aynı küçük projeyi büyütür. Yardım yol içinde azalır: önce nereye basılacağı gösterilir, sonra yalnız iş söylenir, Görev'de yalnız hedef kalır. Sonraki yollarda her ders kendi küçük projesinde de açılabilir.

Ders projelerinde hazır hikâye ve yapay zekâ resmi bulunmaz; kişi kendi yazısını, kendi resmini ya da düz yer tutucuyu kullanır.

## 4. Dersler

Adımların hepsi: [ders-adimlari.md](ders-adimlari.md).

“Var” = bugünkü ders kalır, “değişir” = elden geçer, “yeni” = yazılacak.

### Yol 1: İlk oyunun

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| 1.1 | İlk satırın (`first`) | Yazdığını oyunda görür | 5 | var |
| 1.2 | Karakter konuşsun (`character`) | Adı ve rengi olan biri konuşur | 5 | var |
| 1.3 | İkinci sahne (`scenes`) | İki sahne bağlanır | 6 | var |
| 1.4 | Oyuncu seçsin (`choice`) | Hikâye ikiye ayrılır | 6 | var |
| 1.5 | Oyna, düzelt, geri al (`play`) | Baştan sona oynar, hatadan döner | 5 | var |
| 1.6 | Arkadaşına gönder (`export`) | Oyunu tarayıcıda dener, dosyasını çıkarır | 6 | var, buraya taşınır |
| 1.7 | **Görev:** Üçüncü yol | Yeni seçenek, yeni sahne, yeni karakter | 6 | yeni |

### Yol 2: Oyununu bitir

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| 2.1 | Panellerin arasında (`panels`) | Çalışma alanı değiştirir, `Ctrl+K` ile bulur, `F1` ile rehberi açar | 5 | değişir: buraya taşınır, rehber adımı eklenir |
| 2.2 | Arka plan (`assets`) | Sahnenin resmi olur | 5 | var |
| 2.3 | Sahneyi kur (`stage`) | Taşır, boyutlandırır, sıralar, bağlar | 6 | var |
| 2.4 | Ses ve müzik (`sound`) | Müzik ve efekt çalar | 6 | var |
| 2.5 | Oyun hatırlasın (`variables`, ilk yarısı) | Seçim bir değişkene yazılır, metinde görünür | 5 | değişir: bugün 8 dk, ikiye bölünür |
| 2.6 | Koşul koy (`variables`, ikinci yarısı) | Seçenek yalnız hak edene açılır ya da kilitli görünür | 5 | yeni |
| 2.7 | **Onar:** Bu oyun takılıyor | Kopuk yol, eksik dosya ve yanlış koşul Sorunlar panelinden düzelir | 5 | yeni |
| 2.8 | Oyunun görünüşü (`screens`) | Başlık ekranı ve konuşma kutusu kendisinindir | 6 | var |
| 2.9 | Oyuncu kaydetsin (`saves`) | Kaydeder, yükler | 5 | var |
| 2.10 | Sonlar | İki son işaretlenir, oyuncu topladığını görür | 4 | yeni |
| 2.11 | **Görev:** Kısa oyunun | 3 sahne, resim, müzik, hatırlanan 1 seçim, 2 son, dışa aktarılmış | 15 | yeni |

### Yol A: Sahne canlansın

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| A1 | İfadeler (`expressions`) | Yüz satıra göre değişir | 5 | var |
| A2 | Canlı karakter | Ağız, göz kırpma, konuşan öne çıkar | 6 | yeni |
| A3 | Hareket (`motion`) | Hazır animasyon | 6 | var |
| A4 | Kendi animasyonun | Ana kare, hız eğrisi, tekrar | 7 | yeni |
| A5 | Sahne geçişi (`transition`) | Geçiş ve yönü, geliş ve gidiş | 5 | değişir: kamera ayrılır |
| A6 | Kamera | Kaydırma, yaklaşma, sarsıntı, derinlik | 6 | yeni |
| A7 | Hava ve ışık | Yağmur, kar, sis, kendi parçacığın; filtre, kenar karartma, parlama | 6 | yeni |
| A8 | Video ve kare kare resim | Ara sahne, hareketli resim, kare dizisi | 6 | yeni |
| A9 | **Görev:** Açılış sahnesi | Konuşma olmadan 20 saniyede yeri anlatan sahne | 10 | yeni |

### Yol B: Daha iyi anlat

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| B1 | Yazıyı süsle (`richtext`) | Renk, dalga, titreme, bekleme, okunuş | 4 | var |
| B2 | Yazı oyuncuya göre değişsin | Metinde değer ve sayıya göre cümle | 5 | yeni |
| B3 | Süreli seçim | Süre, süre bitince olan, kilit ipucu | 6 | yeni |
| B4 | Sesli konuşma | Satırın sesi, konuşma tıkırtısı, kendiliğinden ilerleme | 5 | yeni |
| B5 | Ses dengesi (`mixer`) | Ortam sesi, karıştırıcı, telefon ve su altı süzgeci | 5 | değişir: süzgeç eklenir |
| B6 | Kutunun stili | Hazır stil, yazı tipi, yalnız bir sahnede başka kutu | 5 | yeni |
| B7 | Büyük hikâyeyi topla | Bölüm, grup, not, renk, sahne şablonu, koşullu çıkış | 7 | yeni |
| B8 | **İncele:** Sessiz Frekans (`template`) | 45 sahnelik haritada bir seçimin izini sürer, oynar, bir satır değiştirir | 8 | değişir: bkz. §6 |
| B9 | **Görev:** Gerilimli an | Süreli seçim, ses ve yazıyla tek sahne | 10 | yeni |

### Yol C: Başka oyun türleri

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| C1 | Odayı ara | Tıklanabilir alan, gizli alan, sahne sürerken arama | 6 | yeni |
| C2 | Eşya ve çanta | Bulur, taşır, kapıda kullanır, eşya biter | 7 | yeni |
| C3 | Harita | Yer seçilen ekran, açılan yerler, gidilen yeri hatırlama | 6 | yeni |
| C4 | Telefonda mesaj | Mesajlaşma, resimli mesaj, seçimle cevap | 6 | yeni |
| C5 | Yakınlık ve gösterge | Puan birikir, çubukta görünür, sonu değiştirir | 6 | yeni |
| C6 | **Görev:** Kilitli oda | Arama, eşya, koşullu kilit ve kaçış | 15 | yeni |

### Yol D: Menüler ve ödüller

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| D1 | Başarımlar | Koşullu, sayılan ve gizli başarım | 5 | yeni |
| D2 | Galeri ve müzik odası | Görülen resim, duyulan müzik saklanır | 5 | yeni |
| D3 | Bölüm seçme | Oyuncu bölümü yeniden izler | 4 | yeni |
| D4 | Kendi ekranın | Yeni ekran, açan düğme, ekranda değer, durumlar | 7 | yeni |
| D5 | Her ekrana sığsın | Telefon, tablet, geniş ekran; yüzde boyut, büyük yazı | 6 | yeni |
| D6 | **Görev:** Durum ekranı | Değeri, koşullu parçayı ve başarımlara giden düğmeyi gösteren ekran | 10 | yeni |

### Yol E: Kendi kuralların

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| E1 | Liste tut (`list`) | Görülenler listelenir, sayılır, koşulda kullanılır | 6 | var |
| E2 | Tablo ve kalıcı bilgi | İsim isim puan; yeni oyunda silinmeyen değişken | 6 | yeni |
| E3 | Bloklarla kural (`script`) | Sahneye girince çalışan blok betik | 6 | var |
| E4 | Zar ve şans | Beceri denemesi; yeniden yükleyince zar değişmez | 5 | yeni |
| E5 | Aynı kural kodla | Tahmin, çalıştır, değiştir; blok ve kod yan yana | 7 | yeni |
| E6 | Sahneyi betikle değiştir | Satırda ışık söner, seçimde ses çalar, nesne kayar | 7 | yeni |
| E7 | **Onar:** Betik neden çalışmıyor | Yanlış ad, boş değer, süre sınırı; Günlük ve Değişkenler | 6 | yeni |
| E8 | **İncele:** Radyo ayarı | Sessiz Frekans'taki radyo mini oyunu: tahmin, bakış, değişiklik | 7 | yeni |
| E9 | **İncele:** Harf bulmacası | Aynı yöntemle sıralı şifre | 6 | yeni |
| E10 | **Görev:** Küçük mini oyun | Kendi kuralı olan, kazanılan ve kaybedilen sahne | 15 | yeni |

### Yol F: Herkes oynasın

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| F1 | Oyuncu gibi dene (`tryout`) | Hız, durma işareti, başka ekranlar | 5 | var |
| F2 | Başka dile çevir (`translate`) | İkinci dil | 6 | var |
| F3 | Çevirmenle çalış | Tablo ver ve al, deneme dili, dile özel resim | 6 | yeni |
| F4 | Herkes oynayabilsin | Resim betimi, alan adı, parlama, renge bağlamama | 6 | yeni |
| F5 | Telefona çıkar | APK ve AAB, simge, kimlik, **anahtarın yedeği** | 7 | yeni |
| F6 | Güncelleme ver | Sürüm artırma, küçük güncelleme dosyası, süren kayıt | 5 | yeni |
| F7 | **Görev:** Çıkış listesi | Oyun başka birine oynatılır ve üç sorunu düzeltilir | 15 | yeni |

### Yol G: Rahat çalış

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| G1 | Geçmişe dön (`history`) | Ana ad verir, tek şeyi geri getirir, “Bir şey dene” | 5 | değişir: son ikisi eklenir |
| G2 | Hatanın izini sür | Değişkenleri izler, değiştirir, satırda durdurur, günlüğe bakar | 6 | yeni |
| G3 | Dosyaları ve projeyi koru | Klasör, kullanılmayanlar, başka dosyayla değiştirme, projenin kopyası | 5 | yeni |
| G4 | Editör sana uysun (`settings`) | Tema, ölçek, kısayol, kendi çalışma alanı | 4 | var |
| G5 | Birlikte yazın | Ortak yer, Al, Gönder | 7 | yeni |
| G6 | **Onar:** İkiniz de değiştirdiniz | Hazır çakışmada seçim yapar | 5 | yeni |

### Yol H: Mod ve ek paket

| No | Ders | Sonunda | dk | Durum |
|---|---|---|---|---|
| H1 | **İncele:** Örnek mod | `samples/signal` açılır, ne eklediği görülür | 6 | yeni |
| H2 | Mod yap | Bir oyuna yeni sahne ekleyen mod çıkar | 8 | yeni |
| H3 | Modda betik | Her sahnede çalışan betik, çakışmayan adlar | 6 | yeni |
| H4 | Kendi oyununa ek paket | Sonradan eklenen bölüm | 6 | yeni |

### Toplam

| Yol | Ders | Dakika | Yeni |
|---|---|---|---|
| 1: İlk oyunun | 7 | 39 | 1 |
| 2: Oyununu bitir | 11 | 67 | 4 |
| A: Sahne canlansın | 9 | 57 | 6 |
| B: Daha iyi anlat | 9 | 55 | 6 |
| C: Başka oyun türleri | 6 | 46 | 6 |
| D: Menüler ve ödüller | 6 | 37 | 6 |
| E: Kendi kuralların | 10 | 71 | 8 |
| F: Herkes oynasın | 7 | 50 | 5 |
| G: Rahat çalış | 6 | 32 | 4 |
| H: Mod ve ek paket | 4 | 26 | 4 |
| **Hepsi** | **75** | **480** | **50** |

Bugünkü 25 dersin hiçbiri atılmaz: 19 kalır, 6 elden geçer.

## 5. Ders yazılmayacaklar

Rehberde kalır; ders kartı bu sayfalara bağlanır:

- **WebAssembly eklentisi, editör eklentisi:** yalnız programcıya, editörün dışında yazılır.
- **Oyuncu tarafı** (tuşlar, kumanda, ekran okuyucu, mod kurma, komut satırı): oyuncu rehberi.
- **Başlangıç tuşlarını dosyadan değiştirme**, betikteki bütün işlevler, bütün alan ve etiket listeleri: başvuru sayfaları.
- **macOS ve iPhone çıktısı:** hiçbir Apple cihazında denenmedi; denenmeden öğretilmez.
- **Telefonda editör:** ayrı ders yok; aynı dersler telefonda da yürümeli.

Plan çıkarırken görülen eksik: ekran parçaları arasında **yazı kutusu yok**, yani oyuncuya adını yazdırmak yapılamıyor. Prototip planında bunun dersi vardı. Önce özelliğin kendisi gerekir; bu planın dışındadır.

İkinci eksik: **oyunun çözünürlüğü** editörden seçilemiyor, yalnız `project.rowl.json` içinde yazıyor. Baştan dik telefon oyunu yapmak isteyen bunu bulamaz; ders yerine editöre bir ayar gerekir.

## 6. Bugünkü derslerde düzeltilecekler

1. **`template` yanıltıyor:** ders çalışıyor ve üç sona da varılıyor, ama “bitmiş küçük bir hikâye” diyor; hikâyeler kaldırıldığı için içinde yalnız yer tutucu cümleler var. Sessiz Frekans'ı açacak; “bir sona ulaş” adımı “bir seçim yap” olacak (45 sahne tek derste bitmez).
2. **`variables`** en uzun ders (8 dk): ikiye bölünür.
3. **`transition`** hem geçiş hem kamera anlatıyor: ayrılır.
4. Seviye adları (Temel, Orta, Usta, Oyun türleri) yerine yukarıdaki yol adları gelir.

## 7. Derslerin dışında gereken işler

| İş | Neden |
|---|---|
| Yol, tür ve önkoşul bilgisi; ders listesinin yollara göre görünmesi | 60'ı aşan ders düz listede kaybolur |
| Tahmin adımı (iki üç seçenekli, puansız) | PRIMM |
| İlk açılıştaki soru, Görev'i baştan deneme | İki giriş kapısı |
| Hazır arkadaş (G5, G6), hazır çeviri tablosu (F3), kare dizisi ve kısa video (A8) | Kişi dosya aramasın |
| Görev adımı: bitti listesi, istenince ipucu | Yardımın azalması |
| Hazır bozuk projeler | Onar dersleri |
| “Bunu biliyorum” ile geçme | Bilen kişi beklemesin |
| Yeni adımların görebileceği şeyler (`StorySight`): eşya, mesajlaşma, son, başarım, mod çıktısı | Adımın yapıldığını anlamak |

## 8. Yapım sırası

1. `template` ve altyapı (yollar, görev, tahmin, ipucu).
2. Yol 1 ve 2 tam; **burada hiç kullanmamış 3–5 kişiyle denenir**. Takıldıkları yer planı değiştirir.
3. Yol C ve A (en çok eksik ve en çok istenen özellikler).
4. B, D, E.
5. F, G, H.

Bir ders şu durumda biter: Türkçe ve İngilizce metni var; gerçek pencerede baştan sona tıklanarak bitirildi; işaret kartı hedefi örtmüyor; her adımın sınaması var; telefon genişliğinde de yürüyor.

### Acemi denemesi (Yol 1 ve 2)

**Kim:** oyun motoru kullanmamış 3–5 kişi, teker teker. **Nerede:** bilgisayar; en az biri dar pencerede. **Süre:** Yol 1 için bir oturum, Yol 2 için başka bir gün.

**Başlarken söylenecek tek şey:** “Seni değil programı deniyoruz. Dersler'i aç ve ilk dersten başla. Aklından geçeni sesli söyle.”

**Gözlemci yardım etmez.** Kişi bir adımda iki dakika takılırsa önce “Ne arıyorsun?” diye sorar, sonra gösterir ve adımı “yardımla” diye yazar.

| Her ders için yazılacak | Nasıl |
|---|---|
| Başlama ve bitiş saati | saat |
| Takıldığı adım | dersin adı ve kartta yazan “Adım 3/6” |
| İlk nereye bastı | mavi çerçeve dışındaysa neresi |
| Anlamadığı sözcük | kendi sözüyle |
| Sonuç | kendi bitirdi, yardımla bitirdi, bıraktı |

**Sonda sorulacaklar:** Ne yaptığını anlatır mısın? En çok nerede sıkıldın? Yarın kendi başına açsan ne yapardın?

**Kararlar (ilk öneri, denemede değişebilir):** aynı adımda iki kişi takılırsa adım düzeltilir. Görev'i çoğu kişi ipucusuz bitiremezse yolun dersleri elden geçer. İlk ders on dakikayı aşarsa bölünür. Düzelttikten sonra yeni biriyle yeniden bakılır; aynı kişi dersi artık bilir.

**Gizlilik:** ad yerine “1. kişi” yazılır, ses ve görüntü kaydı alınmaz.

## Ek: işlev ve ders eşlemesi

Listeler motorun kendi kaynaklarından (başvuru sayfaları, editörün panel ve ekran adları) betikle çıkarıldı; yani unutulan satır yoktur. Eşlemeyi ben yaptım: numara, işlevin **ilk öğretildiği ya da kullanıldığı** derstir. Alanların ve editör komutlarının hepsi tek tek eşlenmedi.

Derse girmeyenler: **R** yalnız rehberde, **H** hazır gelir ve yazarın işi yoktur, **O** oyuncu rehberinde, **Y** Apple cihazında denenmediği için öğretilmez.

Toplam 188 işlevin 140 tanesi derste geçiyor; R 16, H 26, O 4, Y 2.

**Bileşenler** (16): Ortam sesi B5, Animasyon A4, Kamera A6, Karakter 1.2, Seçim 1.4, Diyalog 1.1, Tıklanabilir alan C1, Müzik 2.4, Parçacıklar A7, Betik E3, Değişken ata 2.5, Ses 2.4, Resim 2.2, Yerleşim 2.3, Geçiş A5, Video A8.

**Paneller** (28): Sahneler 1.1, Nesneler 2.3, Yaz 1.1, Akış 1.3, Sahne 1.1, Denetçi 1.1, Sorunlar 2.7, Varlıklar 2.2, Karakterler 1.2, Ses 2.4, Animasyon A3, Ekranlar 2.8, Stiller B6, Değişkenler 2.5, Başarımlar D1, Eşyalar C2, Mesajlaşmalar C4, Galeri D2, Müzik odası D2, Sonlar 2.10, Çeviri F2, Betikler E3, Günlük E7, Geçmiş G1, Oyun 1.5, Dışa aktar 1.6, Birlikte G5, Rehber 2.1.

**Oyunun ekranları** (28): Başlık 2.8, Duraklatma 2.9, Geçmiş B4, Yeni başarım kartı D1, Başarımlar D1, Galeri D2, Galeriden bir resim D2, Müzik odası D2, Ekstralar D2, Bölümler D3, Sonlar 2.10, Çanta C2, Hikâyenin üstünde hep duran C5, Telefon mesajları C4, Dil H, Oyundan çıkış H, Başlığa dönüş H, Kayıtlar 2.9, Ayarlar F4, Tuşlar H, Üstüne yazma H, Kayıt silme H, Ani kapanma H, Modlar H2, Mod açma sorusu H, Mod silme H, Başlıktan önce uyarı F4, Konuşma ve seçenekler 2.8.

**Düğme işleri** (28): Yeni oyun başlatır D4, Kaldığı yerden sürdürür H, Kaydı açar 2.9, Kaydeder 2.9, Kaydı siler H, Sayfa çevirir H, Başka ekran açar D4, Ekranı kapatır D4, Bir satır geri gider H, Yeniden izlemeyi bitirir H, Bir ayarı değiştirir R, Ekranın bir değerini değiştirir R, Ayarları sıfırlar H, Bir tuş sorar ve ona iş verir R, Tam ekrana geçer H, Modu açar ya da kapatır H, Modu yapana güvenir ve açar H, Modun sırasını değiştirir H, Modu siler H, Başlığa döner H, Oyundan çıkar H, Son kapanmanın raporunu gösterir H, Kendiliğinden ilerletir H, Okunanları atlar H, Seçeneği seçer H, Eşyayı eline alır C2, Müzik odasında çalar D2, Satırın sesini yeniden çalar B4.

**Yazı etiketleri** (13): b B1, i B1, u R, color B1, size B1, font B6, speed B1, pause B1, br R, shake B1, wave B1, ruby B1, link R.

**Başlangıç şablonları** (6): Boş 1.1, Görsel roman A2, Seçimli hikâye 1.4, Telefon mesajları C4, Ara ve bul C1, Sessiz Frekans B8.

**Çıktılar** (10): Windows 1.6, Windows, kurulumsuz 1.6, Linux 1.6, Android F5, Google Play F5, Web 1.6, Güncelleme F6, Mod ya da ek paket H2, macOS Y, iPhone ve iPad Y.

**Betik işlevleri** (15): rowl.call R, rowl.get E6, rowl.on R, rowl.play E6, rowl.scene H3, rowl.set E6, rowl.stop R, rowl.var_change E5, rowl.var_get E5, rowl.var_set E5, has C2, on_enter E5, on_line E6, on_choice E6, on_exit R.

**Değişken türleri** (7): Evet ya da hayır 2.5, Tam sayı C5, Sayı R, Yazı B2, Liste E1, Tablo E2, Bütün kayıtlarda ortak E2.

**Rehber sayfaları** (37): Rehber 2.1, Karakterler A2, Editörü kullanmak 2.1, Editör eklentisi R, Yağmur, kar ve filtreler A7, Herkes oynayabilsin F4, Dışa aktarma 1.6, Ekstralar D1, Sahneler ve yollar B7, Mod yapmak H2, WebAssembly eklentisi R, Modda betik H3, Animasyon A4, Telefon mesajları C4, Tıklanabilir alanlar ve eşyalar C1, Oynamak O, Modlar ve güncellemeler O, Ayarlar ve kullanım kolaylığı O, Oyun açılmıyorsa O, Bileşenler R, Dosyalar R, Kısayollar R, Ekran parçaları D4, Betik işlevleri E6, Yazı etiketleri B1, Ekranlar ve stiller 2.8, Betikler E3, Ses 2.4, Sahneyi kurmak 2.3, Başlarken 1.1, Oynamak ve düzeltmek G2, Birlikte çalışmak G5, Çeviri F2, Bir şey ters giderse 2.7, Değişkenler ve koşullar 2.5, Video A8, Yazmak 1.1.

**Bu listelerin dışında kalanlar**

| İşlev | Yer |
|---|---|
| Koşullu, kilitli, süreli ve geç kalınca çıkan seçenek | 2.6, B3 |
| Geliş ve gidiş efekti, derinlik kayması, kare dizisi | A5, A6, A8 |
| Bölüm, çerçeve, not, sahne şablonu, koşullu çıkış | B7 |
| Nesneleri bağlama, toplu seçme, hizalama | 2.3 (Kendin dene bölümüne eklenecek) |
| Sahneden sahneye nesne kopyalama | A7 |
| Arama kutusu, çalışma alanı, panel taşıma, rehberi açma (F1) | 2.1 |
| Tema, ölçek, kısayol, editörün dili | G4 |
| Durma işareti, değişken izleme, hız, cihaz biçimi | G2, F1 |
| Projeyi kopyalama, silineni geri getirme | G3 |
| Dile özel resim ve ses, menü sözleri, çevirmen tablosu | F3 |
| Başlangıç tuşları, ekranların ortak teması, sahne yönlendirmeleri | R (dosyadan değişir) |
| Eski projeyi dönüştürme | H (kendiliğinden sorulur) |

## Ek: üç turda ne değişti

1. **Kapsam turu:** işlevler kaynaktan listelendi. Rehberin nasıl açıldığını hiçbir dersin söylemediği görüldü; 2.1'e eklendi. Projeyi kopyalama ve geri getirme G3'e girdi. Çözünürlük ayarının editörde olmadığı bulundu. `template` için “bozuk” demiştim, yanlıştı: ders çalışıyor, anlatımı yanıltıyor.
2. **Adım turu:** 50 yeni ve 6 değişen dersin adımları, önkoşulu, yeni kavramı ve neyle denetleneceği yazıldı.
3. **Acemi turu:** betikle denetlendi: eksik önkoşul, ikiden çok yeni kavram, sekizden çok adım, editörde olmayan düğme adı. Sonuçlar:
   - C yolundaki üç ders betik istiyordu; E'ye taşındı, C artık kod istemiyor.
   - Dışa aktarma iki saatten 40 dakikanın içine alındı.
   - Radyo dersinde 6 sayısının iki yerde durduğu görüldü; bu, dersin “bul” adımı oldu.
   - Harf bulmacasında yeni kelimenin aynı harflerle ve beş harfli olması gerekiyordu; ARAVA seçildi.

Kalan yolların yeni dersleri (C–H) gerçek pencerede denenmedi; Yol 1 ve 2'yi de henüz hiçbir acemi görmedi.
