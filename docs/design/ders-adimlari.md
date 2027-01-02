# Derslerin adımları

- **Durum:** Bütün yollar yazıldı (2027-01-02). Son hâlleri `LessonBook.cs` içindedir; ayrıldıkları yerde o geçerlidir. Bu sayfa [ders-plani.md](ders-plani.md) belgesinin eki ve yazılırken izlenen taslaktır. Başlıca farklar:
  - A4'te iki ana kare kendiliğinden gelir, araya bir kare eklenir; A7'de süzgeç sahnenin denetçisindedir.
  - C1'de “sahne sürer” adımı yoktur. D1'de iki başarım vardır, ikincisi gizlidir. D5 oyunun kenar boşluklarına göre yeniden yazıldı; D6'nın son hedefi telefonu yan tutmaktır.
  - E2'ye kapsam ve sayaç adımları eklendi; E4'te kaydet/yükle yerine bir adım geri gidilir; E9 satırın yazısını da değiştirir.
  - F3'te tablo adımı okunur; F5 ve F6'da dışa aktarma isteğe bağlıdır.
  - G derslerinde arkadaşın yerini editörün kendisi tutar (Deniz).
  - H1–H3 küçük bir liman oyununun hazır modunda geçer, modu kişi başlatmaz; H4 yalnız ana oyundaki koşulu yaptırır, paketi çıkarmayı anlatır.
- Adım türleri: **Bak** okunur, **Tahmin** iki üç seçenekli puansız soru, **Yap** kişinin işi, **Bul** nedeni kişinin aradığı iş.
- **Önce** satırı gereken dersleri söyler. Ders yine de açılabilir; gereken şeyler hazır projede gelir.
- **Yeni** satırı derste ilk kez geçen kavramlardır; bir derste en çok iki tane olur.
- **Görür** satırı, adımın bittiğini anlamak için dersin neye bakacağıdır. ★ bugün görülemeyen, eklenecek şeydir.

## Yol 1: İlk oyunun

### 1.7 Görev: Üçüncü yol
Önce: 1.6
Yeni: –
Hedef: Seçime üçüncü bir seçenek ekle; yeni bir sahneye gitsin ve orada yeni biri konuşsun.
Bitti listesi: üç seçenek · yeni seçeneğin gittiği sahnede en az iki satır · satırlardan birini yeni karakter söylüyor · o yoldan sona kadar oynandı · oyun yeniden dışa aktarıldı
İpuçları: seçenek → 1.4, sahne → 1.3, karakter → 1.2, dışa aktarma → 1.6
Görür: seçenek, sahne, karakter, oyunun bittiği sahne

## Yol 2: Oyununu bitir

### 2.1 Panellerin arasında
Önce: 1.5
Yeni: çalışma alanı, rehber
Bugünkü adımlar kalır; sona bir adım eklenir:
1. **Yap** Takıldığın panelde F1'e bas; rehber o panelin sayfasını açar.
Görür: rehber panelinin açılması

### 2.5 Oyun hatırlasın
Önce: 1.4
Yeni: değişken
1. **Bak** Oyuncu kapıyı açtı. Üç sahne sonra oyun bunu nereden bilecek? Değişken, oyunun aklında tuttuğu bir şeydir.
2. **Yap** Değişkenler panelinde “Evet ya da hayır” türünde `kapi_acik` ekle.
3. **Yap** Kapının açıldığı sahnede konuşma kutusunu seç, bileşen ekle: Değişken ata.
4. **Yap** `kapi_acik` doğru olsun.
5. **Tahmin** Öteki seçeneği seçersen değer ne olur? (doğru / yanlış / hata verir)
6. **Yap** Oyna ve değişkenleri göster. Kapıyı aç, değerin değiştiğini gör.
Kendin dene: Kaç kez seçim yapıldığını sayan bir tam sayı ekle.
Görür: değişken, bileşen, oynarken değişkenin değeri

### 2.6 Koşul koy
Önce: 2.5
Yeni: koşul, kilitli seçenek
1. **Bak** Koşul, “yalnız şu doğruysa” demektir.
2. **Yap** Kapıdan sonraki bir sahnede seçime “İçeri gir” seçeneğini ekle.
3. **Yap** Seçeneğin menüsünden koşul ekle: `kapi_acik`.
4. **Tahmin** Kapıyı açmadan oraya gelirsen ne görürsün?
5. **Yap** İki yolu da oyna.
6. **Yap** Denetçide “Koşul tutmazsa” ayarını Kilitli yap, ipucu yaz: “Kapı kapalı.”
7. **Bak** Gizli seçenek sürpriz saklar, kilitli seçenek merak uyandırır.
Kendin dene: “Değilse” ile tersini kur: kapı kapalıyken görünen bir seçenek.
Görür: koşul, kilit ayarı ★, iki ayrı seçenek listesi oynarken

### 2.7 Onar: Bu oyun takılıyor
Önce: 1.3, 2.6
Yeni: Sorunlar paneli
Proje: hazır bozuk proje; üç hatası var.
1. **Bak** Oyunlar bozulur, herkesinki. Sorunlar paneli nedenini söyler, satıra basınca yerine götürür.
2. **Bul** Silinmiş sahneye giden yol. Başka sahneye bağla.
3. **Bul** Olmayan resim. Yerine başkasını seç.
4. **Bul** Yanlış yazılmış değişken adı (`kapi_acki`). Koşulu düzelt.
5. **Yap** Panel “Sorun yok” diyene kadar bak, sonra baştan sona oyna.
Kendin dene: Kendi oyununda bu paneli aç.
Görür: kalan sorun sayısı ★, oyunun bitmesi

### 2.10 Sonlar
Önce: 1.4
Yeni: son
1. **Bak** Oyuncu kaç son olduğunu bilirse yeniden oynar.
2. **Yap** Sonlar panelinde artıya bas; oyunun bittiği sahnelerden ikisini ekle.
3. **Yap** İkisine ad ver, birine kapalıyken okunacak ipucu yaz.
4. **Yap** Oyna, bir sona var.
5. **Yap** Ekstralar'dan Sonlar ekranını aç: biri açık, biri kapalı.
Kendin dene: Üçüncü sonu yalnız bir koşulla açılacak biçimde ekle.
Görür: son sayısı ★, açılan oyun ekranı

### 2.11 Görev: Kısa oyunun
Önce: 2.10
Yeni: –
Hedef: Beş dakikada biten kendi oyununu yap ve başka birine oynat.
Bitti listesi: en az 3 sahne · bir arka plan · bir müzik · sonradan işe yarayan 1 seçim · 2 son · Sorunlar'da hata yok · dışa aktarıldı
İpuçları: resim → 2.2, müzik → 2.4, hatırlama → 2.5 ve 2.6, sonlar → 2.10, dışa aktarma → 1.6
Görür: hepsi sayılabilir; “başka birine oynattım” kutusunu kişi kendisi işaretler

## Yol A: Sahne canlansın

### A2 Canlı karakter
Önce: A1
Yeni: ağız ve göz kareleri, öne çıkma
1. **Bak** Kıpırdamayan yüz fotoğraf gibidir. Üç küçük şey onu canlandırır.
2. **Yap** Ağız katmanına iki kare ekle: kapalı, açık.
3. **Yap** Göz katmanına kırpma karesi ekle, aralığını seç.
4. **Yap** “Başkası konuşurken” bölümünde büyüklüğü ve opaklığı azalt.
5. **Yap** İki kişinin konuştuğu sahneyi oyna.
Kendin dene: Boşta hafif sallanma ver.
Görür: karakterin değişen ayarları, oyunun çalışması

### A4 Kendi animasyonun
Önce: A3
Yeni: ana kare, hız eğrisi
1. **Bak** Ana kare, “şu anda burada ol” demektir. Arasını motor doldurur.
2. **Yap** Bir nesne seç, yatay yer satırı ekle.
3. **Yap** 0. saniyeye ana kare koy: −600.
4. **Yap** 1. saniyeye ana kare koy: 0.
5. **Tahmin** Nesne nerede duracak? (ekranın solunda / sahnede koyduğun yerde / ortada)
6. **Yap** Oynat.
7. **Yap** Hız eğrisini değiştir, farkı gör.
Kendin dene: Aynı ana opaklık ekle, hem kaysın hem belirsin.
Görür: ana kare sayısı, eğri

### A5 Sahne geçişi
Önce: 1.3
Yeni: geçiş, geliş ve gidiş
1. **Bak** Kesme hızlıdır, belirme zaman geçtiğini anlatır. Her sahneye efekt gerekmez.
2. **Yap** İkinci sahneye geçiş ekle.
3. **Yap** Efektini ve süresini seç.
4. **Yap** Bir nesneye geliş efekti ver.
5. **Yap** Önceki sahneden başlayarak oyna.
Kendin dene: Gece geçişi için rengi siyah, süreyi uzun yap.
Görür: geçiş bileşeni, nesnenin gelişi ★

### A6 Kamera
Önce: 2.3
Yeni: kamera, derinlik
1. **Bak** Kamera oyuncuya nereye bakacağını söyler.
2. **Yap** Sahneye kamera ekle, yaklaştır.
3. **Yap** Konumu bir nesneye getir, kayma süresi ver.
4. **Yap** Arka planın derinlik kaymasını azalt: uzak şey az kayar.
5. **Yap** Kısa bir sarsıntı ekle ve oyna.
6. **Bak** Oyuncu hareketi azaltırsa sarsıntı oynamaz. Hikâye ona bağlı olmasın.
Kendin dene: Kalp atışı gibi sarsıntıyı dene.
Görür: kamera alanları, derinlik değeri

### A7 Hava ve ışık
Önce: 2.3
Yeni: parçacık, sahne filtresi
1. **Yap** Nesne ekle: Yağmur, kar, toz.
2. **Yap** Türünü değiştir, miktarını azalt.
3. **Yap** Katmanını küçült; yağmur karakterin arkasında kalsın.
4. **Yap** Kendi resmini ver: yaprak, mektup, kalp.
5. **Yap** Geçiş bileşeninde filtreyi siyah beyaz yap, kenarları karart.
6. **Yap** Oyna.
Kendin dene: Yağmuru sonraki sahneye kopyala; kesilmeden sürdüğünü gör.
Görür: parçacık alanları, filtre değerleri

### A8 Video ve kare kare resim
Önce: 2.2
Yeni: kare dizisi, ara sahne
1. **Bak** İki yol var: küçük tekrar için kare dizisi, film için video.
2. **Yap** Hazır kare dizisini sahneye koy.
3. **Yap** Kaç sütun ve satır olduğunu yaz; oynadığını gör.
4. **Yap** Videoyu ara sahne olarak ekle.
5. **Yap** Oyna ve videoyu atla.
6. **Bak** Kendi videon için bilgisayarda ffmpeg gerekir. Önemli bilgiyi yalnız videoda verme.
Kendin dene: Aynı videoyu ara sahne değil, dönen arka plan yap.
Görür: kare dizisi alanı, video bileşeni

### A9 Görev: Açılış sahnesi
Önce: A5, A6, A7
Yeni: –
Hedef: Hiç konuşma olmadan, yirmi saniyede nerede olduğumuzu anlat.
Bitti listesi: konuşan satır yok · geçiş · kamera hareketi · parçacık ya da filtre · ortam sesi · sonraki sahneye bağlı
İpuçları: geçiş → A5, kamera → A6, hava → A7, ses → 2.4
Görür: bileşenler, yollar

## Yol B: Daha iyi anlat

### B2 Yazı oyuncuya göre değişsin
Önce: 2.5
Yeni: metinde değer
1. **Yap** Bir satıra `{para}` yaz; değişkeni yoksa ekle.
2. **Yap** Oyna, sayıyı gör.
3. **Bak** “0 liram var” kötü durur. Sayıya göre başka cümle yazılabilir.
4. **Yap** Hazır örneği satıra yapıştır: `{ $para -> [0] Hiç param yok. *[other] {$para} liram var. }`
5. **Tahmin** Para 0 iken hangisi çıkar?
6. **Yap** Oynarken değeri değiştirip iki hâlini gör.
Kendin dene: 1 için üçüncü bir cümle ekle.
Görür: metindeki işaret, oynarken değişkenin iki değeri

### B3 Süreli seçim
Önce: 2.6
Yeni: süre, geç kalma yolu
1. **Bak** Süre, oyuncuya düşünmeden karar verdirir. Her seçimde olursa yorar.
2. **Yap** Seçime 6 saniye ver.
3. **Yap** Bir seçeneğin “Süre bitince” ayarını seç: Bu seçilir.
4. **Yap** Oyna, hiçbir şeye basma.
5. **Yap** Yalnız süre bitince gidilen gizli bir yol ekle.
6. **Bak** Oyuncu süreyi uzatabilir ya da kapatabilir; oyun yine bitirilebilmeli.
Kendin dene: Kalan süre çubuğunun rengini değiştir.
Görür: süre, geç kalma ayarı

### B4 Sesli konuşma
Önce: 2.4
Yeni: seslendirme, konuşma tıkırtısı
1. **Yap** Bir satır seç, denetçiden sesini ver.
2. **Yap** Sessiz satırlar için konuşma sesi seç; perdesini değiştir.
3. **Tahmin** İkisi aynı satırda olursa hangisi duyulmalı?
4. **Yap** “Konuşurken müzik” kısılmasını ayarla.
5. **Yap** Oyna; sonra Geçmiş ekranında satırın sesini yeniden dinle.
Kendin dene: Bir karaktere kalın, ötekine ince perde ver.
Görür: satırın sesi ★, karıştırıcı ayarı

### B5 Ses dengesi
Önce: 2.4
Yeni: ortam sesi, süzgeç
Bugünkü adımlar kalır; sona iki adım eklenir:
1. **Yap** Müziğin süzgecini Telefon yap ve dinle.
2. **Bak** Gösterge kızarırsa ses taşıyordur; o dosyanın düzeyini düşür.
Kendin dene: Ortam sesine ad ver, sonraki sahnede aynı adla sustur.
Görür: süzgeç alanı

### B6 Kutunun stili
Önce: 2.8
Yeni: stil
1. **Bak** Stil, kutunun kıyafetidir. Bir kez yapılır, istenen yerde giyilir.
2. **Yap** Stiller panelinde hazır bir görünüş ekle.
3. **Yap** Kendi yazı tipi dosyanı ekle ya da motorunkini seç.
4. **Yap** Seçeneğin, oyuncu üzerindeyken rengini değiştir.
5. **Yap** Stili yalnız bu sahnede kullan, oyna.
6. **Yap** Beğendiysen bütün oyunda kullan.
Kendin dene: Rüya sahnesi için kutusuz bir stil yap.
Görür: stil sayısı ★, sahnede kullanılan stil

### B7 Büyük hikâyeyi topla
Önce: 2.6
Yeni: bölüm, koşullu çıkış
1. **Yap** Yeni bölüm aç, iki sahneyi taşı.
2. **Yap** Akış'ta sahneleri çerçeveye al ve ad ver.
3. **Yap** Bir kartı şablon olarak sakla, başka yere ekle.
4. **Yap** Seçimsiz bir sahneye iki çıkış ver; ilkine koşul koy.
5. **Tahmin** İki çıkışın da koşulu tutarsa hangisine gidilir?
6. **Bak** Koşulsuz çıkış en sonda durur. Yoksa hikâye takılabilir.
Kendin dene: Bir bölümü öne çıkar.
Görür: bölüm sayısı, koşullu çıkış, çerçeve ★

### B8 İncele: Sessiz Frekans
Önce: 1.4
Yeni: –
Proje: Sessiz Frekans'ın kopyası (dersin kendi klasöründe)
1. **Bak** 45 sahne, 4 son. Haritada kaybolmak olağan; bir yolu izleyelim.
2. **Yap** Aramayla ilk seçimin olduğu sahneye git.
3. **Tahmin** Bu seçim sonra neyi değiştirir?
4. **Yap** Oradan oyna, seçimi yap.
5. **Yap** Oynarken değişkenlere bak, hangisi değişti?
6. **Yap** Bir repliği kendi cümlenle değiştir ve oyunda gör.
7. **Bak** Beğendiğin her şeyi kopyalayıp kendi oyununa alabilirsin.
Kendin dene: Dört sondan birinin koşulunu bul.
Görür: açık sahne, oynama, değişken, metin

### B9 Görev: Gerilimli an
Önce: B1, B3, B5
Yeni: –
Hedef: Tek sahnede oyuncunun nefesini tutmasını sağla.
Bitti listesi: süreli seçim · geç kalınca gidilen yol · yazıda bekleme ya da titreme · en az iki ses türü
İpuçları: yazı → B1, süre → B3, ses → B5
Görür: etiketler, süre, ses bileşenleri

## Yol C: Başka oyun türleri

### C1 Odayı ara
Önce: 2.3
Yeni: tıklanabilir alan
1. **Bak** Burada oyuncu okumaz, arar.
2. **Yap** Sahneye tıklanabilir alan ekle, bir eşyanın üstüne getir.
3. **Yap** Ad ver ve gideceği sahneyi seç.
4. **Yap** İkinci bir alan ekle; “Sonra sahne sürer” açık olsun.
5. **Yap** Oyna, ikisine de bas.
6. **Yap** İkincisini görünmez yap.
7. **Bak** Oyuncu ayarlardan bütün alanları gösterebilir. Ad bu yüzden önemli.
Kendin dene: Alanı ayrı koymak yerine bileşeni resmin kendisine ekle.
Görür: alan sayısı, sürme ayarı, oynarken sahne

### C2 Eşya ve çanta
Önce: C1, 2.6
Yeni: eşya, çanta
1. **Yap** Eşyalar panelinde “Anahtar” ekle.
2. **Yap** Bir alanda “Burada bulunan eşya” olarak seç.
3. **Yap** Kapı alanına “Gereken eşya” ver, kilitliyken ipucu yaz.
4. **Tahmin** Kapıya anahtarsız basınca ne olur?
5. **Yap** Oyna: bul, çantadan al, kapıda kullan.
6. **Yap** “Kullanınca eşya biter” ayarını aç, yeniden dene.
Kendin dene: Eşya varsa görünen bir seçenek ekle: `has(inventory, "anahtar")`.
Görür: eşya sayısı ★, alanın eşya alanları, oynarken çanta

### C3 Harita
Önce: C1, 2.6
Yeni: –
1. **Bak** Harita, alanları olan bir sahnedir. Yeni bir özellik gerekmez.
2. **Yap** Harita resmini koy, üç yere alan ekle.
3. **Yap** Her yerin sahnesinden haritaya geri dön.
4. **Yap** Üçüncü yere koşul koy: ikinci yer görülmeden kilitli.
5. **Yap** İlk yeri bitince gizle.
6. **Yap** Oyna, üçünü de gez.
Kendin dene: Üç yer de gezilince haritadan çıkan bir yol ekle.
Görür: alanlar, koşullar, geri dönen yollar

### C4 Telefonda mesaj
Önce: 1.4
Yeni: mesajlaşma
1. **Yap** Bir satırda / yaz ve “Telefonda mesaj olsun” de.
2. **Yap** Mesajlaşmaya ad ver, oyuncunun kim olduğunu seç.
3. **Yap** İki taraftan birer mesaj daha yaz.
4. **Yap** Bir mesaja resim ekle.
5. **Yap** Seçim koy; seçilen, oyuncunun mesajı olur.
6. **Yap** “Artık mesaj olmasın” ile sahneye dön ve oyna.
Kendin dene: Konuşanı olmayan bir satırla saati yaz.
Görür: mesaj satırları, mesajlaşma sayısı ★, mesajdaki resim

### C5 Yakınlık ve gösterge
Önce: 2.5, 2.8
Yeni: gösterge
1. **Yap** `yakinlik` adında tam sayı ekle.
2. **Yap** İki ayrı sahnede artır ve azalt.
3. **Yap** “Hikâyenin üstünde hep duran” ekranını kendine al.
4. **Yap** Gösterge parçası ekle, değerine `{var_yakinlik}`, en çoğuna 5 yaz.
5. **Yap** Oyna, çubuğun değiştiğini gör.
6. **Yap** Son sahneye giden yola koşul koy: `yakinlik >= 3`.
7. **Bak** Sayıyı göstermek strateji, gizlemek merak yaratır.
Kendin dene: Göstergeyi yalnız 1'den büyükken göster.
Görür: değişken, ekran parçası, koşul

### C6 Görev: Kilitli oda
Önce: C2
Yeni: –
Hedef: Oyuncu odadan kendi bulduklarıyla çıksın.
Bitti listesi: en az 4 alan · bir eşya bulunuyor ve kullanılıyor · ikinci kilit bir koşulla açılıyor · kilitli yerlerde ipucu · çıkışa kadar oynandı
İpuçları: alan → C1, eşya → C2, koşul → 2.6
Görür: alanlar, eşya, değişken, son

## Yol D: Menüler ve ödüller

### D1 Başarımlar
Önce: 2.6
Yeni: başarım
1. **Yap** Başarım ekle; adını ve ne denileceğini yaz.
2. **Yap** Koşul ver: kapı açıldıysa.
3. **Yap** Oyna ve kazan.
4. **Yap** İkincisinde bir şeyi say: hedefi 3 olsun.
5. **Yap** Üçüncüsünü gizli yap.
Kendin dene: Kazanınca çıkan kartı Ekranlar'da değiştir.
Görür: başarımlar ★, oyunun açtığı kart

### D2 Galeri ve müzik odası
Önce: 2.2, 2.4
Yeni: galeri, müzik odası
1. **Yap** Galeriye, hikâyedeki resimlerden ikisini ekle.
2. **Yap** Müzik odasına bir parça ekle, adını yaz.
3. **Tahmin** Oyun hiç oynanmadan galeri açılırsa ne görünür?
4. **Yap** Oyna, resmi gör, galeriyi aç.
5. **Yap** Galerideki resme, açılınca okunacak bir yazı ver.
Kendin dene: Resimden sahneyi yeniden izlemeyi aç.
Görür: galeri ve parça sayısı ★, oyun ekranı

### D3 Bölüm seçme
Önce: 2.5
Yeni: bölüm
1. **Yap** Yeni bölüm aç, son iki sahneyi oraya taşı.
2. **Yap** Bölüme tıkla; “Oyuncu bu bölümü seçebilir”.
3. **Yap** Oradan başlayınca değişkenlerin ne olacağını yaz.
4. **Yap** Oyna, bölüme var, başlıktan Bölümler'i aç.
5. **Bak** Yeniden izlemek oyuncunun süren oyununa dokunmaz.
Kendin dene: Bölüme kapalıyken okunacak ipucu yaz.
Görür: bölümün ayarları ★

### D4 Kendi ekranın
Önce: 2.8
Yeni: yeni ekran, ekran durumu
1. **Yap** Yeni ekran yap: “Hakkında”.
2. **Yap** Yazı ve resim ekle; yazıya `{var_ad}` gibi bir değer koy.
3. **Yap** Kapatan düğme ekle.
4. **Yap** Başlık ekranını al, bu ekranı açan düğme koy.
5. **Yap** Düğmenin, oyuncu üzerindeyken rengini değiştir.
6. **Yap** Oyna, aç ve kapat.
Kendin dene: Düğmeyi yalnız oyun bir kez bitince göster.
Görür: ekran sayısı, düğmenin işi

### D5 Her ekrana sığsın
Önce: D4
Yeni: yüzde boyut
Proje: piksel boyutlu, telefonda taşan hazır ekran
1. **Yap** Oyun panelinde telefonu dik seç.
2. **Bul** Hangi parça taşıyor?
3. **Yap** Genişliğini yüzde yap.
4. **Yap** “Sığmayan alta geçer” ayarını aç.
5. **Yap** Yazı boyunu iki katına çıkar, kutunun büyüdüğünü gör.
6. **Yap** Tablet ve geniş ekranda da bak.
Kendin dene: Kendi ekranlarını aynı üç biçimde dene.
Görür: ekran parçasının boyutu, seçilen biçim ★

### D6 Görev: Durum ekranı
Önce: D1, D4
Yeni: –
Hedef: Oyuncu tek ekranda nerede olduğunu görsün.
Bitti listesi: yeni ekran · bir değer yazıyla · yalnız koşulu tutunca görünen bir parça · başarımlara giden düğme · hikâyenin üstünden açılıyor · dik telefonda taşmıyor
İpuçları: koşul → 2.6, başarım → D1, ekran → D4, sığma → D5
Görür: ekran parçaları ve düğme işleri; son maddeyi kişi işaretler

## Yol E: Kendi kuralların

### E2 Tablo ve kalıcı bilgi
Önce: E1
Yeni: tablo, kalıcı değişken
1. **Bak** Liste “neler var” der, tablo “hangisinden ne kadar”.
2. **Yap** `puanlar` tablosu ekle.
3. **Yap** Bir sahnede “Ada” için 1 yaz.
4. **Yap** Oyna, tabloyu izle.
5. **Yap** `bitirme_sayisi` ekle; “Bütün kayıtlarda ortak” açık olsun.
6. **Tahmin** Yeni oyun başlatınca hangisi sıfırlanır?
7. **Yap** Yeni oyun başlat ve bak.
Kendin dene: İkinci oynayışta açılan bir seçenek koy.
Görür: değişken türü ve ortaklığı ★, oynarken değerler

### E4 Zar ve şans
Önce: E3
Yeni: rastgele sayı
1. **Tahmin** Oyuncu kaydedip zarı yeniden atarsa ne olur? (yeni sayı / aynı sayı)
2. **Yap** Betikte zar bloğunu ekle: 1 ile 6 arası.
3. **Yap** Sonucu bir değişkene yaz.
4. **Yap** Sonraki sahnede koşul: 4 ve üstü başarır.
5. **Yap** Oyna; kaydet, yükle, yeniden bak.
6. **Bak** Aynı sayı gelir. Kaybetmek de bir yola çıkmalı, duvara değil.
Kendin dene: Oyuncunun becerisini zara ekle.
Görür: betikte rastgele sayı, oynarken değişken

### E5 Aynı kural kodla
Önce: E3
Yeni: kod görünümü
1. **Bak** Blok ve kod aynı metnin iki görünüşüdür.
2. **Tahmin** Üç satırlık kod gösterilir: bu ne yapar?
3. **Yap** Çalıştır, tahminini gör.
4. **Yap** Blokta bir sayıyı değiştir, kodda aynı yeri bul.
5. **Yap** Kodda sayıyı değiştir, bloklara dön.
6. **Yap** “Değilse” kısmını ekle ve oyna.
Kendin dene: Koşulu ters çevir.
Görür: betiğin metni, görünüm ★

### E6 Sahneyi betikle değiştir
Önce: E5
Yeni: an, nesneyi değiştirme
1. **Yap** Hazır kod ekle: her satırda.
2. **Yap** İkinci satırda lambayı 1,5 saniyede söndür.
3. **Yap** Oyna.
4. **Yap** Oyuncu seçince ses çaldır.
5. **Tahmin** Betik başka sahneye atlayabilir mi?
6. **Bak** Atlayamaz. Değişkeni değiştirir, yolu koşul seçer; böylece harita doğru kalır.
Kendin dene: Aynı betiği her sahnede çalıştır.
Görür: betikte an, nesne değişikliği, ses

### E7 Onar: Betik neden çalışmıyor
Önce: E6
Yeni: Günlük
Proje: üç betiği bozuk hazır proje
1. **Bul** Olmayan değişken adı. Panel söyler.
2. **Bul** Sahneye verilmemiş betik. Hata yoktur, hiç çalışmaz.
3. **Bul** Bitmeyen döngü. Günlükte yarıda kesildiği yazar.
4. **Yap** Oyna; üçü de çalışsın.
5. **Bak** Kalıcı olmasını istediğin şeyi değişkene yaz; betik unutur.
Kendin dene: Bir satıra `print` koy, Günlük'te bul.
Görür: betik hataları, kullanıldığı yer, oyun sorunları

### E8 İncele: Radyo ayarı
Önce: E3
Yeni: kendine dönen sahne
Proje: Sessiz Frekans, radyo sahnesi
1. **Yap** Radyo sahnesini oyna, sesi bul.
2. **Tahmin** Her basışta sahne mi değişiyor, yoksa bir sayı mı?
3. **Yap** Oynarken `dial` değişkenine bak.
4. **Bak** Seçim aynı sahneye döner; betik ibreyi sayıya göre yerleştirir.
5. **Yap** Betikteki 6'yı başka bir sayı yap; ses artık orada netleşir.
6. **Bul** Orada “dur ve dinle” neden çıkmıyor? Seçeneğin koşulu hâlâ `dial == 6`. Onu da düzelt ve oyna.
Kendin dene: Karıncalanmayı daha yavaş azalt.
Görür: betikteki sayı, değişken, sahne

### E9 İncele: Harf bulmacası
Önce: E8
Yeni: –
Proje: Sessiz Frekans, harf sahnesi
1. **Yap** Sahneyi oyna, bir harfi bilerek yanlış seç.
2. **Tahmin** Yanlışta ne oluyor?
3. **Yap** Betikte kaçıncı harfte olunduğunu tutan değişkeni bul.
4. **Yap** Kelimeyi ARAVA yap: aynı harfler, yine beş harf. Koşul beş harf sayar.
5. **Yap** Oyna ve çöz.
Kendin dene: Yanlışta baştan başlatmak yerine bir adım geri al.
Görür: betik metni, değişken

### E10 Görev: Küçük mini oyun
Önce: E6
Yeni: –
Hedef: Kazanılan ve kaybedilen, bir dakikadan kısa bir oyun.
Bitti listesi: betikte en az bir kural · sonucu tutan değişken · kazanma ve kaybetme yolu · yeniden deneme yolu · iki sonuç da oynandı
Başlangıç fikirleri: taş kâğıt makas, sayı tahmini, sıralı düğme
İpuçları: kural → E5, sahne → E6, hazır örnek → E8
Görür: betik, değişken, yollar

## Yol F: Herkes oynasın

### F3 Çevirmenle çalış
Önce: F2
Yeni: çeviri tablosu, deneme dili
1. **Yap** Çevirmene verilecek tabloyu kaydet.
2. **Yap** Hazır dolu tabloyu al; kaç çeviri geldiğini gör.
3. **Bul** Bozulan bir etiketi panel gösterir, düzelt.
4. **Yap** Deneme dili yap ve onunla oyna: sığmayan yazıyı bul.
5. **Yap** Aslını değiştir; çevirinin eskidiğini gör.
6. **Bak** Tabela gibi resimler için her dilin kendi dosyası olabilir.
Kendin dene: “Menü sözü” süzgeciyle hazır sözleri çevir.
Görür: çevrilen sayısı, dil sayısı

### F4 Herkes oynayabilsin
Önce: 2.8
Yeni: sesli betimleme
1. **Bak** Ekran okuyucu, yazı boyu ve süre uzatma hazır gelir. Sana düşen üç şey var.
2. **Yap** Önemli bir resmi bir cümleyle anlat.
3. **Yap** Yalnız klavyeyle baştan sona oyna.
4. **Yap** Hazır sahnede hızlı parlamayı oynat, uyarıyı gör, yavaşlat.
5. **Yap** Yalnız rengiyle ayrılan iki düğmeye yazı ekle.
6. **Bak** Parlama kalacaksa başlıktan önceki uyarı ekranını oyuna koy.
Kendin dene: Hareketi azalt ayarıyla oyna; hikâye hâlâ anlaşılıyor mu?
Görür: betimleme, parlama değeri, düğme yazısı; klavye maddesini kişi işaretler

### F5 Telefona çıkar
Önce: 1.6
Yeni: imza anahtarı, uygulama kimliği
1. **Yap** Simge seç, sürüm yaz.
2. **Yap** Telefondaki kimliğini yaz.
3. **Bak** Kimlik sonradan değişmez; telefon onu başka oyun sayar.
4. **Yap** Android çıktısını al.
5. **Yap** Anahtarın yedeğini başka bir yere kaydet.
6. **Bak** Anahtar kaybolursa telefondaki oyun bir daha güncellenemez.
Kendin dene: APK'yı telefonuna kur.
Görür: simge, kimlik, çıkan dosya, yedeğin kaydı ★

### F6 Güncelleme ver
Önce: 1.6
Yeni: güncelleme dosyası
1. **Bak** Oyun çıktı, bir yanlış gördün. Oyuncu kaydını kaybetmeden düzelecek.
2. **Yap** Bir repliği düzelt.
3. **Yap** Sürümü artır.
4. **Yap** Güncelleme çıktısını al.
5. **Bak** İki dosyanın boyunu karşılaştır. Telefonda ve web'de oyunun tamamı yenilenir.
Kendin dene: Bir satırı sil, eski kaydının yine açıldığını gör.
Görür: sürüm, çıkan iki dosya

### F7 Görev: Çıkış listesi
Önce: F1, F4, 1.6
Yeni: –
Hedef: Oyununu, senden yardım almadan oynayan birine ver.
Bitti listesi: hata yok · dik telefonda ve geniş ekranda bakıldı · resimler anlatıldı · dışa aktarıldı · biri sen konuşmadan oynadı · takıldığı üç yer düzeltildi
İpuçları: deneme → F1, erişim → F4, sorunlar → 2.7
Görür: hatalar, betimleme, çıktı; son ikisini kişi işaretler

## Yol G: Rahat çalış

### G1 Geçmişe dön
Önce: 1.5
Yeni: adlı an
Bugünkü adımlar kalır; sona iki adım eklenir:
1. **Yap** Projenin tamamını değil, yalnız tek bir şeyi geri getir.
2. **Yap** “Bir şey dene” ile dene ve vazgeç.
Görür: geri gelen tek değişiklik, deneme hâli ★

### G2 Hatanın izini sür
Önce: 2.6
Yeni: durma işareti
Proje: çalışan ama yanlış sona giden hazır oyun; hata vermez
1. **Yap** Oyna, yanlış sona vardığını gör.
2. **Yap** Kuşkulandığın satıra işaret koy; oyun orada dursun.
3. **Bul** Değişkenlere bak: hangisi beklediğin gibi değil?
4. **Yap** Değeri oradan değiştirip sürdür; tahminin doğru mu?
5. **Yap** Asıl yerinde düzelt: artır yerine yap yazılmış.
6. **Yap** Baştan oyna.
Kendin dene: Değişkenleri koruyarak ortadaki bir sahneden başla.
Görür: işaret, oynarken değer, düzeltilen işlem

### G3 Dosyaları ve projeyi koru
Önce: 2.2
Yeni: –
1. **Yap** Klasör aç, resimleri taşı. Kullanıldıkları yerler bozulmaz.
2. **Yap** “Yalnız kullanılmayanlar” ile süz.
3. **Yap** Bir resmi başka dosyayla değiştir; her yerde yenilendiğini gör.
4. **Bak** Ana sayfada projenin kopyasını bir klasöre verebilirsin. Silinen proje 30 gün saklanır.
Kendin dene: Kendi oyununun bir kopyasını başka bir diske ver.
Görür: dosyanın yeri, süzgeç ★, değişen dosya

### G5 Birlikte yazın
Önce: 1.5
Yeni: ortak yer
Proje: internet ve hesap gerekmeden, iki yerel klasörle
1. **Bak** İkiniz aynı hikâyeyi yazarsınız; iki iş vardır: Al ve Gönder.
2. **Yap** Ortak yer olarak bir klasör seç.
3. **Yap** Bir satır yaz, ne yaptığını anlat, gönder.
4. **Yap** Hazır arkadaşının yazdığını al.
5. **Tahmin** İkiniz ayrı satırları değiştirirseniz ne olur?
6. **Bak** İkisi de kalır. Uzaktaki biri için GitHub gibi bir depo ve erişim belirteci gerekir; rehberde adım adım yazar.
Kendin dene: Alınanı tek adımda geri al.
Görür: bağlanma ★, gönderilen ve alınan paylaşım ★

### G6 Onar: İkiniz de değiştirdiniz
Önce: G5
Yeni: çakışma
Proje: aynı satırı değiştirmiş hazır arkadaş
1. **Yap** Al; iki hâli yan yana gör.
2. **Yap** Birinde seninkini seç.
3. **Yap** Ötekinde kendin yaz.
4. **Yap** Devam et ve gönder.
5. **Bak** Karar verene kadar hiçbir şey değişmez; acele yok.
Görür: kalan çakışma ★

## Yol H: Mod ve ek paket

### H1 İncele: Örnek mod
Önce: 1.6
Yeni: mod
1. **Bak** Mod, oyunun üstüne konan bir kattır; oyunun kendisi değişmez.
2. **Yap** Deniz Feneri örneğini modsuz oyna.
3. **Yap** Örnek modu aç ve yeniden oyna.
4. **Tahmin** Hangi sahne eklendi, hangisi değişti?
5. **Yap** Akış'ta bul.
Kendin dene: Modun eklediği bir repliği değiştir.
Görür: açık proje ★, oynama

### H2 Mod yap
Önce: H1
Yeni: mod paketi
1. **Yap** Ana sayfada bir oyunun menüsünden “Mod ya da ek paket yap” de.
2. **Yap** Yeni bir sahne ekle.
3. **Yap** Oyundan o sahneye giden bir yol aç.
4. **Yap** Oyna.
5. **Yap** Dışa aktar; listede yalnız değiştirdiğin dosyalar durur.
6. **Yap** Modu oyuna ekle ve aç.
7. **Bak** Çok değişen bir sahneyi baştan yazma, ondan ayrılan yenisini ekle.
Kendin dene: Modun açıklamasını iki dilde yaz.
Görür: mod projesi ★, çıkan dosya; 6. adımı kişi işaretler

### H3 Modda betik
Önce: H2, E6
Yeni: her sahnede çalışan mod betiği
1. **Yap** Betik yaz: bir sahnede gökyüzünün rengi değişsin.
2. **Yap** Modun betiği olarak seç.
3. **Tahmin** Oyunda da senin değişkenin adında bir değişken varsa?
4. **Yap** Değişkenine modunun adını ekle.
5. **Yap** Oyna ve çıkar.
6. **Bak** Betikli mod iPhone'da kurulmaz; kalıcı bilgiyi değiştirmek izin ister.
Görür: modun betiği ★, değişken adı

### H4 Kendi oyununa ek paket
Önce: H2
Yeni: –
1. **Bak** Kendi anahtarınla çıkardığın mod, ek pakettir; oyuncuya sorulmaz.
2. **Yap** Oyununa yeni bir bölüm ekleyen paket başlat.
3. **Yap** Bölümü yaz, ana oyuna bağla.
4. **Yap** Çıkar.
5. **Yap** Ana oyunda, paket varsa görünen bir seçenek koy: `has(installed_mods, "ada.gece")`.
6. **Bak** Satışı mağaza denetler, Rowl değil.
Görür: çıkan dosya, koşul
