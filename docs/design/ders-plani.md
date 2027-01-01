# Ders planı: motorda yapılabilen her şey, adım adım

- **Durum:** ÖNERİ (2027-01-01). Chaple onaylamadan ders yazılmaz.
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

Ayrıca oyunlaştırılmış AutoCAD dersinde kişiler sonraki işleri %20–76 daha hızlı yaptı ([GamiCAD](https://www.research.autodesk.com/?p=1483)). Puan ve rozet önermiyorum; oradan yalnız anında geri bildirim ve açık hedefi alıyoruz.

## 2. Dört ders türü

| Tür | Nasıl | Nerede |
|---|---|---|
| **Ders** | Neden → yap → gör. 4–8 adım, tek konu | Her yerde |
| **Onar** | Küçük proje bozuk gelir; kişi nedenini bulur | 3 yerde |
| **İncele** | Sessiz Frekans'ın bir parçası açılır; önce tahmin, sonra içine bakış, sonra tek değişiklik | 4 yerde |
| **Görev** | Yalnız hedef ve bitti listesi vardır. Takılan “İpucu” ister; ipucu ilgili derse götürür | Yol 1, 2 ve A–F'nin sonunda |

## 3. Öğrenme eğrisi

1. **İlk 5 dakika:** yazdığı satırı oyunda görür.
2. **Yaklaşık yarım saat:** dallanan, oynanan bir oyunu olur (Yol 1).
3. **Yaklaşık iki saat:** resimli, sesli, seçimi hatırlayan ve dışa aktarılmış kısa oyunu olur (Yol 2).
4. **Sonrası:** sıra yoktur. “Ne yapmak istiyorsun?” sorusuna göre yol seçer. Her yol tek başına bitirilebilir; gereken önceki ders kartta yazar.

Yol 1 ve 2 aynı küçük projeyi büyütür. Yardım yol içinde azalır: önce nereye basılacağı gösterilir, sonra yalnız iş söylenir, Görev'de yalnız hedef kalır. Sonraki yollarda her ders kendi küçük projesinde de açılabilir.

Ders projelerinde hazır hikâye ve yapay zekâ resmi bulunmaz; kişi kendi yazısını, kendi resmini ya da düz yer tutucuyu kullanır.

## 4. Dersler

“Var” = bugünkü ders kalır, “değişir” = elden geçer, “yeni” = yazılacak.

### Yol 1: İlk oyunun

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| İlk satırın (`first`) | Yazdığını oyunda görür | 5 | var |
| Karakter konuşsun (`character`) | Adı ve rengi olan biri konuşur | 5 | var |
| İkinci sahne (`scenes`) | İki sahne bağlanır | 6 | var |
| Oyuncu seçsin (`choice`) | Hikâye ikiye ayrılır | 6 | var |
| Oyna, düzelt, geri al (`play`) | Baştan sona oynar, hatadan döner | 5 | var |
| **Görev:** Üçüncü yol | Yeni seçenek, yeni sahne, yeni karakter | 6 | yeni |

### Yol 2: Oyununu bitir

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| Panellerin arasında (`panels`) | Çalışma alanı değiştirir, `Ctrl+K` ile bulur | 4 | var, buraya taşınır |
| Arka plan (`assets`) | Sahnenin resmi olur | 5 | var |
| Sahneyi kur (`stage`) | Taşır, boyutlandırır, sıralar, bağlar | 6 | var |
| Ses ve müzik (`sound`) | Müzik ve efekt çalar | 6 | var |
| Oyun hatırlasın (`variables`, ilk yarısı) | Seçim bir değişkene yazılır, metinde görünür | 5 | değişir: bugün 8 dk, ikiye bölünür |
| Koşul koy (`variables`, ikinci yarısı) | Seçenek yalnız hak edene açılır ya da kilitli görünür | 5 | yeni |
| **Onar:** Bu oyun takılıyor | Kopuk yol, eksik dosya ve yanlış koşul Sorunlar panelinden düzelir | 5 | yeni |
| Oyunun görünüşü (`screens`) | Başlık ekranı ve konuşma kutusu kendisinindir | 6 | var |
| Oyuncu kaydetsin (`saves`) | Kaydeder, yükler | 5 | var |
| Sonlar | İki son işaretlenir, oyuncu topladığını görür | 4 | yeni |
| Dışa aktar (`export`) | Oyun dosyası çıkar, tarayıcıda denenir | 6 | var |
| **Görev:** Kısa oyunun | 3 sahne, resim, müzik, hatırlanan 1 seçim, 2 son, dışa aktarılmış | 15 | yeni |

### Yol A: Sahne canlansın

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| İfadeler (`expressions`) | Yüz satıra göre değişir | 5 | var |
| Canlı karakter | Ağız, göz kırpma, konuşan öne çıkar | 6 | yeni |
| Hareket (`motion`) | Hazır animasyon | 6 | var |
| Kendi animasyonun | Ana kare, hız eğrisi, tekrar | 7 | yeni |
| Sahne geçişi (`transition`) | Geçiş ve yönü, geliş ve gidiş | 5 | değişir: kamera ayrılır |
| Kamera | Kaydırma, yaklaşma, sarsıntı, derinlik | 6 | yeni |
| Hava ve ışık | Yağmur, kar, sis, kendi parçacığın; filtre, kenar karartma, parlama | 6 | yeni |
| Video ve kare kare resim | Ara sahne, hareketli resim, kare dizisi | 6 | yeni |
| **Görev:** Açılış sahnesi | Konuşma olmadan 20 saniyede yeri anlatan sahne | 10 | yeni |

### Yol B: Daha iyi anlat

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| Yazıyı süsle (`richtext`) | Renk, dalga, titreme, bekleme, okunuş | 4 | var |
| Yazı oyuncuya göre değişsin | Metinde değer ve sayıya göre cümle | 5 | yeni |
| Süreli seçim | Süre, süre bitince olan, kilit ipucu | 6 | yeni |
| Sesli konuşma | Satırın sesi, konuşma tıkırtısı, kendiliğinden ilerleme | 5 | yeni |
| Ses dengesi (`mixer`) | Ortam sesi, karıştırıcı, telefon ve su altı süzgeci | 5 | değişir: süzgeç eklenir |
| Kutunun stili | Hazır stil, yazı tipi, yalnız bir sahnede başka kutu | 5 | yeni |
| Büyük hikâyeyi topla | Bölüm, grup, not, renk, sahne şablonu, koşullu çıkış | 7 | yeni |
| **İncele:** Sessiz Frekans (`template`) | 45 sahnelik haritada bir seçimin izini sürer, oynar, bir satır değiştirir | 8 | değişir: bkz. §6 |
| **Görev:** Gerilimli an | Süreli seçim, ses ve yazıyla tek sahne | 10 | yeni |

### Yol C: Başka oyun türleri

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| Odayı ara | Tıklanabilir alan, gizli alan, sahne sürerken arama | 6 | yeni |
| Eşya ve çanta | Bulur, taşır, kapıda kullanır, eşya biter | 7 | yeni |
| Harita | Yer seçilen ekran, açılan yerler, gidilen yeri hatırlama | 6 | yeni |
| Telefonda mesaj | Mesajlaşma, resimli mesaj, seçimle cevap | 6 | yeni |
| Yakınlık ve gösterge | Puan birikir, çubukta görünür, sonu değiştirir | 6 | yeni |
| Zar ve şans | Beceri denemesi; yeniden yükleyince zar değişmez | 5 | yeni |
| **İncele:** Radyo ayarı | Sessiz Frekans'taki radyo mini oyunu: tahmin, bakış, değişiklik | 7 | yeni |
| **İncele:** Harf bulmacası | Aynı yöntemle sıralı şifre | 6 | yeni |
| **Görev:** Kilitli oda | Arama, eşya, şifre ve kaçış | 15 | yeni |

### Yol D: Menüler ve ödüller

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| Başarımlar | Koşullu, sayılan ve gizli başarım | 5 | yeni |
| Galeri ve müzik odası | Görülen resim, duyulan müzik saklanır | 5 | yeni |
| Bölüm seçme | Oyuncu bölümü yeniden izler | 4 | yeni |
| Kendi ekranın | Yeni ekran, açan düğme, ekranda değer, durumlar | 7 | yeni |
| Her ekrana sığsın | Telefon, tablet, geniş ekran; yüzde boyut, büyük yazı | 6 | yeni |
| **Görev:** Durum ekranı | Çanta, puan ve başarıma giden düğmeyi gösteren ekran | 10 | yeni |

### Yol E: Kendi kuralların

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| Liste tut (`list`) | Görülenler listelenir, sayılır, koşulda kullanılır | 6 | var |
| Tablo ve kalıcı bilgi | İsim isim puan; yeni oyunda silinmeyen değişken | 6 | yeni |
| Bloklarla kural (`script`) | Sahneye girince çalışan blok betik | 6 | var |
| Aynı kural kodla | Tahmin, çalıştır, değiştir; blok ve kod yan yana | 7 | yeni |
| Sahneyi betikle değiştir | Satırda ışık söner, seçimde ses çalar, nesne kayar | 7 | yeni |
| **Onar:** Betik neden çalışmıyor | Yanlış ad, boş değer, süre sınırı; Günlük ve Değişkenler | 6 | yeni |
| **Görev:** Küçük mini oyun | Kendi kuralı olan, kazanılan ve kaybedilen sahne | 15 | yeni |

### Yol F: Herkes oynasın

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| Oyuncu gibi dene (`tryout`) | Hız, durma işareti, başka ekranlar | 5 | var |
| Başka dile çevir (`translate`) | İkinci dil | 6 | var |
| Çevirmenle çalış | Tablo ver ve al, deneme dili, dile özel resim | 6 | yeni |
| Herkes oynayabilsin | Resim betimi, alan adı, parlama, renge bağlamama | 6 | yeni |
| Telefona çıkar | APK ve AAB, simge, kimlik, **anahtarın yedeği** | 7 | yeni |
| Güncelleme ver | Sürüm artırma, küçük güncelleme dosyası, süren kayıt | 5 | yeni |
| **Görev:** Çıkış listesi | Oyun başka birine oynatılır ve üç sorunu düzeltilir | 15 | yeni |

### Yol G: Rahat çalış

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| Geçmişe dön (`history`) | Ana ad verir, tek şeyi geri getirir, “Bir şey dene” | 5 | değişir: son ikisi eklenir |
| Hatanın izini sür | Değişkenleri izler, değiştirir, satırda durdurur, günlüğe bakar | 6 | yeni |
| Dosyaları toparla | Klasör, kullanılmayanlar, başka dosyayla değiştirme | 4 | yeni |
| Editör sana uysun (`settings`) | Tema, ölçek, kısayol, kendi çalışma alanı | 4 | var |
| Birlikte yazın | Ortak yer, Al, Gönder | 7 | yeni |
| **Onar:** İkiniz de değiştirdiniz | Hazır çakışmada seçim yapar | 5 | yeni |

### Yol H: Mod ve ek paket

| Ders | Sonunda | dk | Durum |
|---|---|---|---|
| **İncele:** Örnek mod | `samples/signal` açılır, ne eklediği görülür | 6 | yeni |
| Mod yap | Bir oyuna yeni sahne ekleyen mod çıkar | 8 | yeni |
| Modda betik | Her sahnede çalışan betik, çakışmayan adlar | 6 | yeni |
| Kendi oyununa ek paket | Sonradan eklenen bölüm | 6 | yeni |

### Toplam

| Yol | Ders | Dakika | Yeni |
|---|---|---|---|
| Yol 1: İlk oyunun | 6 | 33 | 1 |
| Yol 2: Oyununu bitir | 12 | 72 | 4 |
| Yol A: Sahne canlansın | 9 | 57 | 6 |
| Yol B: Daha iyi anlat | 9 | 55 | 6 |
| Yol C: Başka oyun türleri | 9 | 64 | 9 |
| Yol D: Menüler ve ödüller | 6 | 37 | 6 |
| Yol E: Kendi kuralların | 7 | 53 | 5 |
| Yol F: Herkes oynasın | 7 | 50 | 5 |
| Yol G: Rahat çalış | 6 | 31 | 4 |
| Yol H: Mod ve ek paket | 4 | 26 | 4 |
| **Hepsi** | **75** | **478** | **50** |

Bugünkü 25 dersin hiçbiri atılmaz: 20 kalır, 5 elden geçer.

## 5. Ders yazılmayacaklar

Rehberde kalır; ders kartı bu sayfalara bağlanır:

- **WebAssembly eklentisi, editör eklentisi:** yalnız programcıya, editörün dışında yazılır.
- **Oyuncu tarafı** (tuşlar, kumanda, ekran okuyucu, mod kurma, komut satırı): oyuncu rehberi.
- **Başlangıç tuşlarını dosyadan değiştirme**, betikteki bütün işlevler, bütün alan ve etiket listeleri: başvuru sayfaları.
- **macOS ve iPhone çıktısı:** hiçbir Apple cihazında denenmedi; denenmeden öğretilmez.
- **Telefonda editör:** ayrı ders yok; aynı dersler telefonda da yürümeli.

Plan çıkarırken görülen eksik: ekran parçaları arasında **yazı kutusu yok**, yani oyuncuya adını yazdırmak yapılamıyor. Prototip planında bunun dersi vardı. Önce özelliğin kendisi gerekir; bu planın dışındadır.

## 6. Bugünkü derslerde düzeltilecekler

1. **`template` bozuk:** hazır hikâyeler kaldırıldığı için boş yer tutucu açılıyor, “üç son” diyor ve sona varılmasını bekliyor. Sessiz Frekans'ı açacak; “sona var” adımı “bir seçim yap” olacak (45 sahne, 4 son tek derste bitmez).
2. **`variables`** en uzun ders (8 dk): ikiye bölünür.
3. **`transition`** hem geçiş hem kamera anlatıyor: ayrılır.
4. Seviye adları (Temel, Orta, Usta, Oyun türleri) yerine yukarıdaki yol adları gelir.

## 7. Derslerin dışında gereken işler

| İş | Neden |
|---|---|
| Yol, tür ve önkoşul bilgisi; ders listesinin yollara göre görünmesi | 60'ı aşan ders düz listede kaybolur |
| Tahmin adımı (iki üç seçenekli, puansız) | PRIMM |
| Görev adımı: bitti listesi, istenince ipucu | Yardımın azalması |
| Hazır bozuk projeler | Onar dersleri |
| “Bunu biliyorum” ile geçme | Bilen kişi beklemesin |
| Yeni adımların görebileceği şeyler (`StorySight`): eşya, mesajlaşma, son, başarım, mod çıktısı | Adımın yapıldığını anlamak |

## 8. Yapım sırası

1. Bozuk `template` ve altyapı (yollar, görev, tahmin, ipucu).
2. Yol 1 ve 2 tam; **burada hiç kullanmamış 3–5 kişiyle denenir**. Takıldıkları yer planı değiştirir.
3. Yol C ve A (en çok eksik ve en çok istenen özellikler).
4. B, D, E.
5. F, G, H.

Bir ders şu durumda biter: Türkçe ve İngilizce metni var; gerçek pencerede baştan sona tıklanarak bitirildi; işaret kartı hedefi örtmüyor; her adımın sınaması var; telefon genişliğinde de yürüyor.

Denemede bakılacaklar: ilk oyuna kaç dakikada varıldığı, hangi adımda bırakıldığı, Görev'in ipucusuz bitip bitmediği.
