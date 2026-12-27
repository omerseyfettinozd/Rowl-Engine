# Faz 6: cila ve geçiş

- **Durum:** işlerin hepsi bitti (2026-12-27). Kalan: Chaple'ın kararı (`eski-motor-emeklilik.md`).
- **Bağlı:** `ek-icerik.md` (K42), `gorsel-betik.md` (K43), K44 ve karar 36, K40, `vitrin-oyunu.md` (K57), K17, `faz0-yol-haritasi.md` §9–10.
- **Çıkış ölçütü:** Chaple onayı; eski motor emekli. Yazar, kod yazmadan ilk yayın listesindeki her mekaniği kullanan bir oyunu baştan sona yapıp çıkarabilir.

## 1. Bugün ne var (kodda arandı, 2026-12-26)

| Hazır | Eksik |
|---|---|
| Başarımlar: tanım, ekran, bildirim, mağaza arayüzü | Galeri ve müzik odasının yalnız dosya türü var; ekranı, kilidi, paneli yok |
| Bölümler hikâyede | Bölüm seçme ve açılan sonlar yok |
| Seçim, değişken, koşul | Zamanlı seçim, tıklanabilir alan, telefon/mesaj ekranı, envanter yok |
| Luau betiği ve kod editörü | Blok betik yok |
| Üç başlangıç şablonu, 25 ders, örnek oyun ve mod | Yeni motorun yazar ve oyuncu rehberi, vitrin oyunu yok |
| Klavye, yazı boyutu, renk ayarları | Ekran okuyucu ve ışığa duyarlılık denetimi yok (OY-36) |
| Oyunların lisans dosyası | Editörünki yok: libgit2 `COPYING` metni yanında gitmeli |

## 2. Kararlar

1. **Sıra:** önce oyunda eksik olan mekanikler, sonra ek içerik, sonra blok betik; belgeler ve vitrin oyunu bunları kullanacağı için sonda.
2. **Her mekanik veridir:** betik istemez, iOS'ta çalışır, hikâye botu gezer, kayda ve geri almaya girer, görünüşünü yazar değiştirir.
3. **Yapay zekâ yardımcısı (K45) bu fazda yapılmaz:** ilk çıkışta kapalı kararı var, ayrı güncellemeyle gelir.
4. **Eski motorun emekliliği** Chaple'ın onayını bekler; bu fazda yalnız hazırlığı yapılır, hiçbir şey silinmez.

## 3. İşler

| İş | Ne | Bitti sayılır |
|---|---|---|
| 126 ✓ | Zamanlı seçim | Süre bitince yazarın seçtiği yol açılır; duraklatınca ve menüde süre durur; oyuncu süreyi uzatabilir ya da kapatabilir; bot iki yolu da gezer |
| 127 ✓ | Tıklanabilir alanlar | Yazar sahnede alan çizer; fare, dokunma, klavye ve kumandayla seçilir; koşulla görünür |
| 128 ✓ | Envanter ekranı | Eşya listesi `list<string>` değişkeninde; çanta paneli, eşyayı nesneye sürükleme ve sürüklemeden aynı işi yapma |
| 129 ✓ | Telefon/mesaj ekranı | Konuşma mesaj balonlarıyla akar, seçimle cevap verilir, geçmiş kayıtta kalır |
| 130 ✓ | Galeri ve müzik odası | Tanım, kilit, ekran, editör paneli; mod kendi öğesini ekler |
| 131 ✓ | Açılan sonlar ve bölüm seçme | Yalıtılmış tekrar eski kayıtlara dokunmaz; bölümden yeni oyun başlar |
| 132 ✓ | Blok betik: çekirdek | Bloktan koşul, değişken işlemi ve Luau üretilir; geri alınır |
| 133 ✓ | Blok betik: panel | Koşul → eylem satırları, klavye ve dokunma; koda dönüştürme |
| 134 ✓ | Erişilebilirlik denetimi | Ekran okuyucu, altyazı konumu, ışık parlaması uyarısı; editörün klavye turu |
| 135 ✓ | Editör cilası | Sahnede yakınlaştırma ve çoklu seçim, ses aygıtı düşünce bildirim, editörün lisans dosyası |
| 136 ✓ | Rehberler | Yazar ve oyuncu rehberi, modcu API belgesi motordan üretilir; Türkçe ve İngilizce |
| 137 ✓ | Vitrin oyunu ve yeni şablonlar | `vitrin-oyunu.md` kapsamı; bot bütün sonları gezer, her platformda açılır |
| 138 ✓ | Geçiş hazırlığı | Dönüştürücünün son turu, eşitlik tablosu |
| 139 ✓ | Tuş değiştirme ve sesli geçmiş (OY-40, OY-14) | Oyuncu klavye ve kumanda düğmelerini ayarlardan değiştirir; geçmişteki satırın sesi yeniden dinlenir |
| 140 ✓ | Video (OY-68, K15) | Ara sahne, arka plan ve saydam karakter animasyonu; kayıt, geri alma, atlama ve bot çalışır; her sistemde |
| 141 ✓ | Parçacık ve ekran efektleri (OY-53, K4) | Yağmur, kar, toz gibi hazırlar ve yazarın kendi ayarları; az hareket açıkken durur |
| 142 ✓ | Emeklilik sayfası | Chaple'a tek sayfa: ne hazır, ne denenmedi, onaylarsa ne olur |

139–141, iş 138'in eşitlik turunda bulundu: envanterde Faz 6'ya yazılmışlardı, bu listeye girmemişlerdi.

## 4. İlerleme

| İş | Commit | Ne oldu |
|---|---|---|
| 126 | `a7a0702`, `ec1665a` | Zamanlı seçim, `meter` parçası; kapı 17/17 |
| 127 | `cae159e` | Tıklanabilir alanlar |
| 128 | `dbca6a1` | Eşyalar, çanta, hep duran ekran (`hud`); 127 ile birlikte kapı 17/17 |
| 129 | `0288cd1` | Telefon/mesaj ekranı; kapı 17/17 |
| 130 | `f935ba8` | Galeri ve müzik odası; kapı 17/17 |
| 131 | `2031f80` | Açılan sonlar ve bölüm seçme; kapı 17/17 |
| 132 | `681ee1f` | Blok betik çekirdeği, `rowl.var_change`; kapı 17/17 |
| 133 | `6caa195` | Blok paneli, bloklarla koşul; kapı 17/17 |
| 134 | `1a5e048` | Erişilebilirlik: ekran okuyucu, parlama uyarısı, yazıların yeri, editörde klavye turu; kapı 17/17 |
| 135 | `4e828aa` | Editör cilası: yakınlaştırma, çoklu seçim, ses aygıtı bildirimi, lisans listesi |
| 136 | `6b236bd` | Rehberler: yazar, oyuncu, modcu ve başvuru sayfaları; editörde F1 ve `rowl2/guide/` klasöründe; iki dil |
| 137 | `1d561ef` | Örnek oyun "Sessiz Frekans", telefon ve oda şablonları, bot betiklerin okuduğu değişkenleri bilir |
| 138 | `4665b6a` | Eşitlik tablosu `ozellik-envanteri.md` §13; dönüştürücü varsayılan müzik geçişini de taşır |
| 139 | `8655729` | Oyuncu klavye ve kumanda tuşlarını değiştirir; geçmişte sesi olan satır yeniden dinlenir |
| 140 | `3e4865e` | Video: ara sahne, hareketli resim, saydam karakter; editör her videoyu çevirerek alır |
| 141 | `d566059` | Parçacıklar (on hazır tür, yazarın resmi ve ayarları) ve bütün sahneye filtre |
| 142 | (bu commit) | `eski-motor-emeklilik.md`: karar sayfası. Android'de sıkıştırılmış resmi desteklediğini söyleyip reddeden sürücülerde siyah kalan resimler düzeldi |

### İş 126: zamanlı seçim (2026-12-26)

- **Yazar:** `rowl.choice` içinde `seconds` (0 = süresiz). Her seçeneğin `late` alanı süre bitince ne olacağını söyler: `no`, `too` (görünür, süre bitince de o seçilir), `only` (yalnız geç kalana; ekranda görünmez). Hiçbiri yazılmamışsa ilk açık seçenek alınır ve yazar uyarılır (`story.nobody_late`).
- **Süre durur:** menü açıkken, pencere görünmezken, sahne daha çizilmemişken. Kayıttan ya da geri dönünce soru baştan, tam süreyle sorulur.
- **Oyuncu** (oyunda süreli seçim varsa Ayarlar'da görünür): süre 1–10 kat uzar (`choice_time`) ya da hiç işlemez (`choice_forever`). WCAG 2.2.1 bunu ister. Süre işlemezken `only` seçenekler de listede görünür, yoksa o yola hiç girilemezdi. Ayar değişince soru tam süreyle yeniden başlar.
- **Görünüş:** stilde `option.timer_color`; yazarın `talk` ekranında `has_time`, `time_left` (1 → 0), `seconds_left`.
- **Yeni ekran parçası `meter`:** `{"type": "meter", "with": {"value": "{time_left}", "from": 0, "to": 1}}`. Yalnız gösterir; `{var_ad}` ile sevgi, can gibi değişkenleri de gösterir. Renkler `track` ve `fill`.
- **Bot** görünmeyen geç kalma yolunu da gezer. Hikâye saat tanımaz; süreyi oyuncu katmanı sayar.

### İş 127: tıklanabilir alanlar (2026-12-26)

- **Yazar:** sahneye "Tıklanabilir alan" koyar, sürükler, boyutlar, döndürür. Bileşen `rowl.hotspot`: `text` (adı), `to` (boşsa sahnenin kendi çıkışı), `when`, `if_false` (gizli / kilitli), `locked_hint`, `late` (süreli sahnede), `show` (üstüne gelince / hep / hiç), `color`, `radius`. Görselli bir nesneye eklenirse nesnenin kendisi tıklanır.
- **Her alan sahnenin sorusuna bir seçenektir** (seçenek kimliği = bileşen kimliği), menüden sonra gelir; menü yoksa soru yalnız alanlardan oluşur. Kayıt, geri alma, süre, kilit, akış haritası, çeviri ve bot bu yüzden ek iş istemez.
- **Yer:** çizimle aynı dönüşüm (kamera, paralaks, dönme, ölçek); tıklamada tersi alınır. Üst üste gelende öndeki seçilir. Kutu ve düğmeler her zaman öncedir.
- **Klavye ve kumanda** düğmelerle alanları birlikte gezer; `show: never` olan da klavyeyle gelince görünür, yoksa klavye kullanan onu hiç bulamazdı. Oyuncu ayarı `show_spots` hepsini adlarıyla gösterir (dokunmatikte üstüne gelme yoktur).
- **Yazarın `talk` ekranı:** `has_spot`, `spot` (üstüne gelinen alanın adı ya da kilit ipucu); `preferences` ekranında `has_spots`.

### İş 128: eşyalar ve çanta (2026-12-26)

- **Tanım:** `extras/items.json`: her eşyanın `name`, `text`, `icon` alanları ve `key` değeri (değişkende ve koşullarda duran kısa ad). Çanta bir `list<string>` değişkenidir; adı `variable` alanındadır, boşsa `inventory`. Editörde ilk eşya eklenince değişken de gelir. Koşul: `has(inventory, "anahtar")`. Mod kendi eşyasını ekler.
- **Alan (`rowl.hotspot`):** `item` (gereken eşya), `by_itself` (çantadan çıkarmadan kullanılır), `takes` (kullanınca biter), `gives` (burada bulunur; oyuncu taşırken alan görünmez), `stays` (sahne sürer, soru yeniden sorulur). Eşya kimlikle gösterilir (`ref:item`); adı ya da `key` değeri değişince bağ kopmaz.
- **Eşyası olmayan** alanı kilitli görür, `locked_hint` okunur. Hikâye yalnız çantaya bakar, bot bu yüzden yolu kendisi bulur; eşyayı eline alma zorunluluğu oyuncu katmanındadır.
- **Kullanma:** çantada eşyaya basılır ya da eşya sürüklenir; çanta kapanır, eşya elde kalır. Doğru yere basınca, bırakınca ya da klavyeyle seçip Enter'a basınca kullanılır. Boş yere basmak, sağ tık ve Escape eşyayı çantaya koyar. Dokunmada liste kayıyorsa sürüklemek kaydırır, basmak yine alır. Kısayol `I`, kumandada sol tetik.
- **Süre:** aynı sahnede bir şey almak süreyi yeniden başlatmaz.
- **Ekranlar:** `bag` (çanta) ve `hud` (hikâyenin üstünde hep duran, düğmeleri çalışan ekran; hazırında yalnız çanta düğmesi var). Yazar ikisini de değiştirir, `hud` için `null` yazarsa hiç çıkmaz. Veriler: `items`, `bag_count`, `can_use`, `has_items`; düğme işi `hold`. Bunlar `talk` ekranında da vardır, çanta çubuğu oraya da konabilir.
- **Uyarılar:** `story.unknown_item`, `story.no_bag`, `editor.same_item`.
- **Düzeltilen eski hata:** başarım kartının harfleri sahne geçişinin resmiyle aynı doku numarasındaydı; kart bir kare sonra yazısız kalıyordu.

### İş 129: telefon/mesaj ekranı (2026-12-26)

- **Tanım:** `extras/chats.json`: her mesajlaşmanın `name` (üstte yazan), `icon` ve `me` (oyuncunun karakteri) alanları. Mod kendi mesajlaşmasını ekler.
- **Yazar:** `rowl.dialogue` bileşeninde `chat` seçilir; satırları artık mesajdır. Satırın `picture` alanı mesajdaki resimdir. Yazı panelinde bir satırda `/` ile "Telefonda mesaj olsun" denince o satırdan sonrası mesaja döner (kutu ikiye bölünür), "Artık mesaj olmasın" geri çevirir.
- **Kimin mesajı:** `me` boşsa konuşanı olmayan satır oyuncunundur. `me` doluysa onun satırları oyuncunun, konuşanı olmayan satır ortada nottur ("Bugün 21:43").
- **Cevap:** mesajdan sonraki seçimde seçilen seçenek oyuncunun mesajı olarak kalır; seçeneğin `sends` alanı kapatılırsa gitmez ("Telefonu kapat", süre bitince gelen yol gibi).
- **Geçmiş:** ekran yalnız hikâyenin geçmişinden kurulur. Önceki sahnelerde yazılanlar orada durur, kayda girer, geri alınca gider; ayrı bir kayıt yoktur. En yeni 60 mesaj (`messages_length`, en çok 1000). Yazar kayıttan sonra sahnenin son satırını mesajlaşmadan çıkarırsa eski kayıttaki cevap görünmez.
- **Yazıyor…:** başkasının mesajı metin hızına göre, en çok 3 sn sonra bütün olarak gelir; basınca hemen gelir. Harf sesi çalmaz.
- **Kaydırma:** hikâye sırasında `talk`/`phone` ekranındaki kayan bölüm artık tekerlek, parmak ve çubukla kayar (önceden tekerlek hep geri alırdı). Yeni mesaj gelince sona döner. Bölümün dışında tekerlek yine geri alır.
- **Ekran:** `phone`. Veriler: `chat`, `chat_icon`, `messages` (`text`, `mine`, `theirs`, `note`, `first`, `speaker`, `color`, `picture`), `types`, `typing_speaker`; `talk` verileri de vardır. Yazar `phone` için `null` yazarsa mesajlar konuşma kutusunda çıkar.
- **Uyarı:** `story.unknown_chat`.

### İş 130: galeri ve müzik odası (2026-12-26)

- **Tanım:** `extras/gallery.json` (`name`, `text`, `images`) ve `extras/music-room.json` (`name`, `artist`, `text`, `track`, `icon`). İkisinde de `always`, `when`, `hidden`, `hint` vardır.
- **Ne zaman açılır:** `always` açıksa baştan. `when` doluysa koşul tutunca. İkisi de yoksa hikâyede görülünce ya da duyulunca; çok resimli öğede her resim ayrı açılır. Yazar olağan durumda hiçbir şey yazmaz.
- **Nerede durur:** oyuncu profilinde. Kayıt silinse, yeni oyun başlasa da kalır; elle değiştirilmiş kayıtla oynarken yenisi açılmaz.
- **Ekranlar:** `gallery` (sayfa başına 6), `picture` (tam ekran, önceki/sonraki, "Yalnız resim"), `music_room`. Başlık ve duraklatma menüsündeki düğmeler yalnız oyunda böyle bir içerik varsa görünür. Yazar üçünü de değiştirir. Yeni düğme işi `listen` (`track`, `by`); ekran değeri `then` parça bitince ne olacağını söyler (`next`, `again`, `stop`).
- **Ses:** oda çalarken hikâyenin müziği ve ortam sesleri bekler, oda kapanınca kaldığı yerden sürer.
- **Editör:** iki panel. "Ekle" menüsü, hikâyede kullanılan ama daha eklenmemiş dosyaları adlarıyla sunar.
- **Uyarılar:** `editor.no_picture`, `editor.no_track`; `never_seen` türünden erişilemezlik uyarısı daha yok.
- **Düzeltilen hata:** modun `extras/*.json` dosyası oyununkinin yerine geçiyordu. Artık öğeler kimlikleriyle birleşir (başarım, eşya, mesajlaşma, galeri, müzik); paketleme yalnız farkı koyar.
- **Sınır:** galeride serbest yakınlaştırma yok.

### İş 131: açılan sonlar ve bölüm seçme (2026-12-26)

- **Tanım:** `extras/endings.json` (`name`, `text`, `image`, `scene`, `when`, `hidden`, `hint`, `replay`) ve `chapter.json` ekleri (`selectable`, `text`, `image`, `always`, `when`, `hidden`, `hint`, `values`). `selectable` yazılmayan bölüm eskisi gibidir, oyuncu onu listede görmez.
- **Ne zaman açılır:** `when` yazılmamışsa son, sahnesine gelince; bölüm, içine ya da ilk sahnesine girilince. `when` doluysa yalnız koşula bakılır.
- **Yeniden izle:** süren oyun bellekte bekler. İzlerken okunan satır, kalıcı değişken, kilit ve başarım yazılmaz; otomatik kayıt bekleyen oyunu yazar. Bölüm ya da hikâye bitince veya "İzlemeyi bitir" denince oyuncu kaldığı satıra döner; bekleyen oyun yoksa geldiği listeye.
- **Buradan oyna:** bölümün ilk sahnesinden yeni oyun; değişkenler `values` içinden, kalanları olağan değerinden başlar. Süren oyun önce otomatik kayda yazılır. Sonlardan oyun başlatılmaz.
- **Ekranlar:** `chapters`, `endings` ve `extras`. Başlık ile duraklatmadaki galeri, müzik odası ve başarım düğmeleri tek "Ekstralar" düğmesinde toplandı. Yalnız gizli ve kapalı öğesi olan listenin düğmesi görünmez.
- **Yeni düğme işleri:** `start` artık `chapter` ya da `ending` ile `replay` alır; `return` izlemeyi bitirir.
- **Editör:** Sonlar paneli hikâyenin bittiği sahneleri önerir. Bölüm ayarları, Sahneler panelinde bölüme tıklayınca denetçide çıkar.
- **Uyarılar:** `editor.no_ending`, `editor.no_beginning`.
- **Sınır:** "Buradan oyna" ile yazılan otomatik kaydın resmi yoktur. Otomatik kayıt tektir: yeni oyun kaydedilince eskisinin yerine geçer ("Yeni oyun"daki gibi), elle alınan kayıtlar durur.

### İş 132: blok betik çekirdeği (2026-12-26)

- **Tek kaynak metin:** bloklar ayrı bir dosyada durmaz, Luau metninden okunur ve ona yazılır. Karar ve nedeni `gorsel-betik.md` başında.
- **Bloklar:** işlev (`on`), koşul (`if`, sınırsız "değilse" dalı), N kez (`repeat`), her biri için (`each`), yerel değer (`local`, `set`), çağrı (`call`), çık (`leave`), not (`note`), kod (`code`). Değerler: sayı, metin, doğru/yanlış, değişken, hesap, "hepsi", "herhangi biri", değil, sayısı, liste, tablo, işlev sonucu, kod.
- **Editör çekirdeği soruları:** `blocks` (metinden blok; `condition` ile koşul), `from_blocks` ve `from_condition` (bloktan metin). Yazma için yeni komut yok: `write_script` ve `set` kullanılır, bu yüzden geri alma ve geçmiş hazırdır.
- **Değişmeyen satır dokunulmadan kalır:** yazarın kendi yazışı (boşluk, tırnak, çok satırlı çağrı) yalnız o blok değişince yenilenir. Girintiler ve `;` düzene girer.
- **Betiksiz yol:** `ops`, betik yalnız sahne girişinde sabit değişken değişikliği yapıyorsa aynı işi gören `rowl.set_variables` satırlarını verir. `is_data`, koşulun betik motoru istemediğini söyler.
- **Yeni betik işlevi:** `rowl.var_change(ad, nasıl, değer?, anahtar?)`; `set`, `add`, `sub`, `toggle`, `push`, `remove`, `set_key`. "Değişken ayarla" bileşeniyle aynı kurallar.
- **Sınama:** 10.000'den fazla ifade ve 6.000 rastgele betik; anlam ve yorumlar korunur, okuma her girdide biter.
- **Sınır:** çok derin iç içe betik (12 koşuldan sonrası) kod bloğu olur; satır sonu (CRLF) LF'ye döner.

### İş 133: blok paneli (2026-12-26)

- **Görünüm:** Betikler paneli bloklarla açılır; yukarıdaki iki düğme bloklar ile kod arasında geçirir ve seçim hatırlanır. Metin bozuksa bloklar nedenini söyler, hataya gidilince kod açılır.
- **Cümle:** her blok yazarın dilinde bir cümledir; boşluklarına yazılır ya da aranabilir listeden seçilir. Değişken seçilince türüne uyan soru ve işlem hazır gelir.
- **Ekleme ve taşıma:** "Ekle…", satırdaki +, menü, sürükleme (parmakla basılı tutup), Ctrl+Shift+yukarı/aşağı. Kopyalanan blok düz Luau metnidir, yapıştırılan metin blok olur.
- **Klavye:** yukarı/aşağı satır, sağ/sol açıp kapatır, Enter satırın içine girer, Tab parçalar arasında gider ve sondan listeden çıkar, Esc satıra döner, Insert ekler, Delete siler.
- **Koşullar da blok:** seçenek, çıkış, başarım, ekstra ve ekran parçası koşulları (`when`, `enabled`) aynı cümleyle kurulur; yanındaki düğme metni açar. Boş yer varken oyuna yazılmaz.
- **Betiksiz yol:** sahnedeki betik yalnız değişken değiştiriyorsa panel tek tıkla "Değişken ayarla" bileşenine çevirmeyi önerir.
- **Motor:** `blocks` yanıtı her bloğun satırını da verir (`lines`); ortadaki "burada bitir" `do return end` yazılır; boş kod bloğu metne yazılmaz.
- **Sınama:** 40 tohumla rastgele blok işlemi her adımda geçerli betik verir (geliştirirken 400 tohum, 16.000 adım); fare, klavye ve telefon boyu arayüz sınamaları; gerçek pencerede deneme.
- **Sınır:** çalıştırılınca bozuk çıkacak blok kaydedilmez, neyin eksik olduğu söylenir ve düzelene kadar ekranda bekler. Dokunma yalnız öykünmeyle sınandı.

### İş 134: erişilebilirlik (2026-12-26)

- **Ekran okuyucu:** oyun ne gösteriyorsa sistemin okuyucusuna da anlatır: konuşma, seçenekler, menüler, tıklanabilir alanlar, resim açıklamaları. Yeni satır kendiliğinden okunur; okuyucuyla düğmeye basılır, kaydırgaç ayarlanır, sayfa ilerletilir. Kimse dinlemiyorsa hiçbir iş yapılmaz (tarayıcı bunu söylemez, orada hep hazır durur).
- **Yol:** `rowl-stage` (`aloud.rs`) anlatır, `rowl-platform` (`reader`) iletir. Masaüstü ve iOS AccessKit, Android AccessKit'in kendi köprüsü, tarayıcı ise tuvalin üstünde görünmeyen gerçek sayfa öğeleri.
- **Resme açıklama:** `rowl.sprite` içinde `about` (çevrilir). Boşsa resim okunmaz.
- **AccessKit yaması** (`vendor/accesskit_android`): Android 9'da oyun açılışta çöküyordu, çünkü gömülü sınıfın yükleyicisi sistem sınıflarını bulamıyordu. Okuyucu hiç açılamazsa oyun yine de sürer.
- **Parlama:** editörde oynanırken gösterilen kareler ölçülür (WCAG 2.2, 2.3.1: saniyede üçten çok parlama, doymuş kırmızı ayrı). Aşan sahnenin adı Oyun panelinde yazar, düzeltilince kalkar. Yazar içindir, sertifika değildir.
- **Uyarı ekranı:** hazır `warning` ekranı kendiliğinden gösterilmez. Yazar oyununa eklerse başlıktan önce, oyuncu kapatana kadar bir kez çıkar; içinden "Hareketi azalt" açılabilir.
- **Yazılar üstte:** oyuncu ayarı `text_on_top`. Konuşma kutusu üste geçer, altında kalacak seçenekler aşağı iner; yer yoksa yazarın düzeni bozulmaz. Yazarın kendi `talk` ekranını etkilemez.
- **Editör:** F6 ve Shift+F6 görünen paneller arasında gezer. Bütün panellere Tab ile girilip çıkılır; uzun metin kutusunda Tab artık yazı değil geçiştir, sahnede son nesneden sonra dışarı çıkar. Adsız arama kutuları adlandırıldı.
- **Sınama:** Linux'ta gerçek erişilebilirlik ağacından, Android 9 öykünücüsünde ve Chrome ile Firefox'ta oyun yalnız okuyucu arayüzüyle oynandı. Editör sınaması 27 panelin hepsini iki yönde Tab ile dolaşır.
- **Sınır:** gerçek Orca, TalkBack, NVDA ve VoiceOver ile denenmedi; Windows, macOS ve iOS yalnız derlendi. Android'de parmakla gezerek keşfetme çalışmayabilir, sırayla gezme çalışır. Betik kodu yazılırken Tab girinti yapar, dışarı F6 ile çıkılır.

### İş 135: editör cilası (2026-12-26)

- **Yakınlaştırma:** sahnede tekerlek imlecin durduğu yere yakınlaştırır (%25 ile 16 kat arası). Shift+tekerlek yana, orta ya da sağ tuşla sürükleme her yöne kaydırır; telefonda iki parmak. Soldaki yüzde düğmesi bütününe döndürür.
- **Çoklu seçim:** Shift ya da Ctrl ile tıklama, boş yerden kutu çizme, Ctrl+A; Nesneler panelinde Ctrl/Shift ile tıklama ve Shift+ok. Seçilenler tek resim gibi taşınır, boyutlanır, döner, hizalanır, aralıkları eşitlenir, kopyalanır, silinir. Her biri tek geri alma adımıdır.
- **Motor:** `many` komutu da `join` alır; ok tuşlarıyla art arda kaydırma tek adım olur.
- **Arka plan:** bütün ekranı kaplayan resim artık yalnız Alt ile sürüklenir, kutuyla seçilmez.
- **Ses aygıtı:** hoparlör ya da kulaklık yoksa Oyun ve Ses panelleri bunu söyler; takılınca ses kendiliğinden gelir (en geç 10 saniye, önceden 60 idi). `Speaker::silent`, oyun durumunda ve `now` yanıtında `silent`.
- **Lisanslar:** `cargo xtask notices <dosya> --editor <kitaplık listesi>` editördeki bütün Rust, .NET ve yazı tipi parçalarının koşullarını yazar (libgit2'nin `COPYING` metni içinde). `release.sh` bunu `NOTICES.txt`, editörün kendi lisansını `LICENSE.txt` olarak yanına koyar; Android'de uygulamanın içindedir. Ayarlar → Lisanslar'dan okunur. Lisansı bulunamayan parça yayını durdurur.
- **Düzeltme:** oyunların `NOTICES.txt` dosyasında yazı tiplerinin lisansı (OFL) eksikti; artık var.
- **Sınır:** iki parmak yalnız öykünmeyle sınandı. Aygıtı gerçekten çekip takma denenmedi; aygıtsız başlatma ve geri gelme sınandı.

### İş 136: rehberler (2026-12-27)

- **Nerede:** editörde Rehber paneli; F1 bulunulan panelin sayfasını açar, dersler Shift+F1'e geçti. Proje kapalıyken rehber ana ekranın önünde açılır. Aynı sayfalar `rowl2/guide/{tr,en}/` altında dosya olarak da durur.
- **Kaynak:** `editor/src/Rowl.Editor.Core/Guides/{tr,en}/*.md`. Düğme, panel ve tuş adları metne yazılmaz, `{{Panel.Scene}}`, `{{key:play}}`, `{{player:save}}` ile konur; adı değişen düğme rehberde de değişir, tuşlar yazarın seçtikleridir.
- **Üretilen sayfalar:** bileşenler, betik işlevleri, ekran parçaları, dosyalar ve kısayollar `api/rowl-api.json`, `schemas/` ve editörün eylemlerinden yapılır. Her birinin ne işe yaradığı `about.md` içindedir; motora eklenen bir şey orada anlatılmazsa sınama düşer.
- **Sınamalar (`GuideTests`):** olmayan ad, kırık bağlantı, iki dilin farklı yapısı, eski kalmış `rowl2/guide/` dosyası hata verir. Metin değişince `ROWL_BLESS=1` ile koşulur.
- **Arama:** sözcüğün başına bakar; Türkçe işaretler yazılmasa da bulur.
- **Dar ekranda** içindekiler ayrı açılır, üç ve daha çok sütunlu tablolar satır satır yazılır.
- **Düzeltme:** hiçbir şey seçili değilken tek başına basılan kısayollar (F1 gibi) çalışmıyordu.

### İş 137: örnek oyun ve yeni şablonlar (2026-12-27)

- **Sessiz Frekans** (`rowl2/samples/frequency`): dördüncü duvarı yıkan kısa bir gerilim; 45 sahne, 3 bölüm, 4 son, Türkçe ve İngilizce. Telefon, çanta, tıklanan yerler, süreli seçim, iki mini oyun (biri Luau ile), kalıcı değişken, galeri, müzik odası, başarımlar ve kendi ana ekranı vardır.
- **Kendi üretimimiz:** resimleri ve sesleri `samples/frequency-art` içindeki `art.py` ve `sound.py` yapar; dışarıdan parça yoktur. Künye `CREDITS.md`.
- **Editörde:** ana ekranda "Sessiz Frekans" seçilince oyunun bir kopyası proje olarak açılır. Editör Türkçe değilse oyunun ilk dili İngilizce olur, Türkçesi çeviriye geçer (`SampleWords`); nesne ve ifade adları `names.en.json`'dan gelir.
- **Yeni şablonlar:** `phone` (telefonda konuşma, resimli mesaj, iki son) ve `room` (tıklanan oda, çantaya giren anahtar, kilitli kapı).
- **Hikâye botu:** betiklerin hangi değişkenleri okuduğunu bilir, okunmayan değişken durum sayısını çoğaltmaz; örnek oyun 152 bin yerine 1101 durumda, eksiksiz gezilir. Ad düz yazılmamışsa bütün değişkenler canlı sayılır.
- **İsim rengi:** stil söylemezse konuşanın adı karakterin kendi rengindedir.
- **Rehber:** seçeneklerin stil alanları stil dosyasındaki gibi `option.` önekiyle yazılır.
- **Sınama:** `check.sh` örnek oyunu ve şablonları botla sonuna kadar oynatır; editör her şablonu iki dilde kurup uyarısız olduğuna bakar.

### İş 138: geçiş hazırlığı (2026-12-27)

- **Eşitlik:** eski motorda çalışan hiçbir özellik karşılıksız değil. Satır satır tablo: `ozellik-envanteri.md` §11–13.
- **Dönüştürücü:** projedeki varsayılan müzik geçişi ve süresi, geçiş söylemeyen her müzik bileşenine yazılır; eskisi gibi hiç söylenmemişse müzik hemen değişir. Eski editörün tarihleri, kurtarma kopyaları ve kullanılmayan yuva sayısı artık uyarı değildir.
- **Gerçek projeler:** Chaple'ın üç eski projesi ve üç örnek, 0 sorunla sonuna kadar oynandı.
- **Taşınmayan:** eski oyuncu profili (okundu bilgisi, ses ayarları).

### İş 139: tuş değiştirme ve sesli geçmiş (2026-12-27)

- **Tuşlar ekranı** (`keys`): ayarlardan açılır; on bir işin klavye ve kumanda tuşu ayrı ayrı değişir. Seçilen tuşun başka bir işi varsa oradan alınır. "Varsayılanlar" yalnız tuşları geri getirir.
- **Kilitlenme yok:** Escape, telefonun geri tuşu ve Start her zaman duraklatır; ekranların içindeki tuşlar değişmez.
- **Saklama:** oyuncu ayarı `key_<iş>` ve `pad_<iş>`, boşlukla ayrılmış web tuş adları. Yazar aynı adları projenin `settings` bölümüne yazarak başlangıç tuşlarını seçer. Harf, oyuncunun kendi klavye düzenindeki hâliyle gösterilir (`KeyQ:a`); bu ancak tuşa basılınca öğrenilir.
- **Kod:** `rowl-stage/src/keys.rs`; `player.rs` artık tuş adına değil işe bakar.
- **Geçmiş:** sesi olan satırda "Dinle" düğmesi vardır (`say`); ekran kapanınca ses susar.

### İş 140: video (2026-12-27)

- **Biçim:** WebM içinde AV1, sesi aynı dosyada Opus. Saydamlık karenin alt yarısındadır (`ROWL_ALPHA=below`). Her sistemde aynı dosya oynar.
- **Kullanım:** `image` olan her yere `.webm` konabilir (sessiz döngü). `rowl.video` bileşeni sesi, döngüyü, atlamayı ve bitince ne olacağını söyler. Aynı video birden çok yerdeyse eşzamanlı oynar.
- **Çözücü:** tarayıcıda tarayıcının kendisi; başka yerde `rav1d`, ayrı iş parçacığında. Lisansı BSD-2. ARM'de elle yazılmış hızlı kod açıktır (`vendor/rav1d/ROWL.md`). x86'da `nasm` özelliğiyle açılır, varsayılan kapalı; onsuz 1080p60 bu bilgisayarda 1,4–2 katı hızla çözülür.
- **Yavaş cihaz:** yetişilmeyen kareler atlanır, gerekirse sonraki anahtar kareye geçilir; saniyede en az on kare görünür. Açılamayan ara sahne beklenmeden geçilir.
- **Editör:** `FilmMaker` yazarın bilgisayarındaki `ffmpeg` ile çevirir; editöre ffmpeg konmadı.
- **Denendi:** Linux penceresi, Chrome, Firefox; çözücünün ARM kodu Android 16 emülatörünün çevirisinde. **Denenmedi:** gerçek telefonda hız, Safari, Windows, Mac.

### İş 141: parçacık ve ekran efektleri (2026-12-27)

- **Parçacık:** `rowl.particles` bileşeni, `rowl.sprite` olan nesneye konur. On hazır tür ve sade bir tür var. Resim, renk, saydamlık ve katman nesnenin kendisinden gelir; bu yüzden giriş/çıkış ve yavaş değişim de çalışır (giriş/çıkış efekti hep solmadır).
- **Yer:** boyu sıfır olan nesne bütün resme yayılır; boyu varsa kutusunda kalır ya da kutudan çıkıp dağılır.
- **Zamanın işlevi:** hiçbir şey saklanmaz (`rowl-anim/src/particles.rs`). Kayıt büyümez, geri almada ve aynı ayarlı sonraki sahnede kesilmez. Menüde durur. Az hareket açıkken görünür ama kıpırdamaz.
- **Filtre:** `rowl.transition.filter`: siyah beyaz, eski fotoğraf, bulanıklık, parlaklık, karşıtlık. Konuşma ve menü etkilenmez; geçiş süresince yavaşça gelir. Filtre yoksa ek geçiş ve bellek yoktur (`rowl-render/src/filter.rs`).
- **Sınır:** bir nesnede en çok 4000 parçacık. Yazarın kendi gölgelendiricisi yok.
- **Denendi:** Linux penceresi, Chrome, Firefox, Android 9 emülatörü; editöre ekleme ve tıklama otomatik sınamayla. **Denenmedi:** editörde elle kullanım, gerçek telefonda hız, Safari, Windows, Mac.

### İş 142: emeklilik sayfası (2026-12-27)

- **Karar sayfası:** `eski-motor-emeklilik.md`. Onay Chaple'da; hiçbir şey silinmedi.
- **Bulunan hata:** Android 9 emülatörünün sürücüsü ASTC'yi bildiğini söyler ama reddeder; paketlenmiş oyunun bütün resimleri siyahtı. Motor artık OpenGL'de biçimi beyaz bir blokla dener, çalışmazsa sonrakine geçer (`Painter::small_images`).
- **Denendi:** Sessiz Frekans'ın açılışı ve ilk satırları Android 9 emülatöründe ve Firefox'ta.
