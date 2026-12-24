# Faz 4: çıktı ve platformlar

- **Durum:** bütün işler bitti (2026-12-24). Açık kalan: gerçek Windows, Apple cihazları ve mağaza yüklemeleri denenmedi.
- **Hedef:** Yazar oyununu tek ekrandan her sisteme çıkarsın; oyuncu kolayca kursun, güncellesin, bozulursa neden bozulduğu anlaşılsın.
- **Ölçüt:** `ozellik-envanteri.md` içindeki Faz 4 satırları (OY-38, 39, 69, 70, 71; VP-03, 13–19; ED-34; PL-01–06; GT-09).
- **Dayandığı belgeler:** `derleme-dagitim.md` (K20), K38 (platform hizmetleri), K39 (güncelleme), `paket-guvenligi.md` (K34), `ek-icerik.md`.

## 1. Bugün ne var (iş 100, 101)

Dışa aktarma ekranı; Linux, Windows ve Android çıktısı; imzalı paket ve APK; denetim botu; lisans dosyası; telefondan çıkarma. iOS uygulaması boş iskelet (web, iş 104–105 ile yapıldı).

## 2. Bu bilgisayarda ne kanıtlanabilir

| Sistem | Kanıt | Yapılamayan |
|---|---|---|
| Linux | Gerçek pencere | — |
| Windows | Çapraz derleme + Wine | Gerçek Windows (Chaple: beklenmez) |
| Android | Emülatör | Mağaza yüklemesi; gerçek telefon gerekirse bildirim atılır |
| Web | Chrome ve Firefox | Safari |
| macOS, iOS | Yalnız "derleniyor" denetimi | Paket ve imza: Apple bilgisayarı ve hesabı yok |

Kanıtlanamayan hiçbir şey "çalışıyor" diye yazılmaz.

## 3. İşler

| İş | Ne | Bitti sayılır |
|---|---|---|
| 104 | Web oyuncusu | **Bitti.** Örnek proje Chrome ve Firefox'ta baştan sona oynanır; ses, dokunma ve kayıt çalışır |
| 105 | Web çıktısı | **Bitti.** Editör tek zip verir; içindekiler herhangi bir sunucuda açılır |
| 106 | Oyunun çökme kaydı ve sorun çıktısı | **Bitti.** Çöken oyun yanında okunur bir dosya bırakır; oyuncu tek düğmeyle paylaşabilir |
| 107 | Oyun kumandası, tam ekran ve komut satırı denetimi | **Bitti.** Envanterdeki satırlar sınamalı |
| 108 | Kurulum: Linux ve Windows | **Bitti.** Linux'ta menü kaydı; Windows'ta kurucu Wine'da kurar ve kaldırır |
| 109 | Google Play paketi (AAB) | **Bitti.** `bundletool` doğrular, emülatörde kurulur |
| 110 | Oyun güncellemesi (K39) | **Bitti.** Fark paketi uygulanır; bozuk paket reddedilir; eski kayıt açılır |
| 111 | Editörün kendi paketi ve güncellenmesi | **Bitti.** İki yuvalı kurulum; bozuk güncellemede eski sürüm açılır |
| 112 | Platform hizmetleri arayüzü (K38) | **Bitti.** Yerel başarım ortak arayüzden geçer; mağaza bağlantısı sonradan takılır |
| 113 | macOS ve iOS hazırlığı | **Bitti, denenmedi.** Paket yapısı ve betikler hazır; "denenmedi" diye işaretli |
| 114 | Eşitlik turu | **Bitti.** Envanterin Faz 4 satırları ve telefonda baştan sona deneme |

**Faz 4 dışında:** reklam ve satın alma (K53, ilk yayında yok), hesap ve sunucu (K58), mod dağıtımı (Faz 5).

## 4. İlerleme

| İş | Commit | Ne oldu |
|---|---|---|
| 104, 105 | `883aa5c` | Web oyuncusu ve editörden web çıktısı; ayrıntı `derleme-dagitim.md` |
| 106, 107 | `4117c18` | Aşağıda |
| 108 | `b79c505` | Aşağıda |
| 109 | `9f867d3` | Aşağıda |
| 110 | `ddd256c` | Aşağıda |
| 111 | `adf1da8` | Aşağıda |
| 112 | `885ee74` | Aşağıda |
| 113 | `767b584` | Aşağıda |
| 114 | `391d21f` | Aşağıda |

### Çökme raporu (iş 106)

Oyun çalışırken günlüğünü `<durum klasörü>/rowl/reports/<oyun kimliği>/run-<zaman>.txt` dosyasına yazar ve düzgün bitince dosyayı siler. Çöken, sistemin öldürdüğü ya da donup kapatılan oyun dosyayı bırakır; sonraki açılış onu `stopped-<zaman>.txt` yapar ve `stopped` ekranını açar (yazar bu ekranı ötekiler gibi değiştirebilir ya da kapatabilir). "Raporu göster" bilgisayarda dosyayı açar, Android'de paylaşma menüsünü. Arka planda sistemin kapattığı telefon oyunu çökme sayılmaz. En çok 5 rapor ve dosya başına 512 KB; ev klasörünün adı yazılmaz; hiçbir şey kendiliğinden gönderilmez. Web'de rapor hata ekranındaki düğmeyle iner.

Denenen: Linux (gerçek pencere, `SIGKILL`), Android emülatörü (`am crash`, arka planda `am kill`, paylaşma menüsü), Chrome ve Firefox. Sinyalle çökmede yığın izi yoktur, yalnız son günlük satırları vardır.

### Oyun kumandası, tam ekran, komut satırı (iş 107)

Kumandanın düğmeleri konumlarıyla adlandırılır (`GamepadSouth` en alttaki), yön çaprazı ve sol çubuk ok tuşlarıdır ve basılı tutulunca yinelenir. Bilgisayarda ve tarayıcıda `gilrs` okur; Android'de düğmeler pencereye tuş olarak gelir.

| Düğme | Hikâyede | Ekranda |
|---|---|---|
| Güney (A, ✕) | İlerle, seçeneği seç | Seçili düğmeye bas; hiçbiri seçili değilse ilkini seç |
| Doğu (B, ○) | Duraklat | Kapat |
| Batı (X, □) | Otomatik | – |
| Kuzey (Y, △) | Atla | – |
| Sol omuz ve tetik | Bir adım geri | Yukarı sayfa |
| Sağ omuz ve tetik | Basılıyken atla | Aşağı sayfa |
| Start | Duraklat | Kapat |
| Select | Geçmiş | Geçmişi kapat |

Android'de çubuk ve çapraz için `android-activity` kitaplığının değiştirilmiş kopyası kullanılır (`vendor/android-activity/ROWL.md`). Tuşları oyuncunun ya da yazarın değiştirmesi yoktur (Faz 6 adayı).

Tam ekran F11 ve ayarlar ekranından açılıp kapanır, seçim saklanır (`fullscreen` ayarı; yazar projede ilk hâlini verebilir). `--window` her zaman pencerede açar. Komut satırında eski motordan `--width`, `--height`, `--title`, `--title-state`, `--no-vsync` ve `--print-game-identity` alınmadı: boyutu ve adı proje söyler, ötekiler eski sınama düzenine aitti.

Denenen: Linux'ta ve Android emülatöründe sanal kumanda aygıtı (`uinput`), Chrome ve Firefox'ta sahte `Gamepad`. Gerçek kumanda ve Windows denenmedi.

### Kurulum (iş 108)

**Windows:** editörün "Windows" çıktısı tek `…-setup.exe` dosyasıdır. Oyunu yalnız o kullanıcı için `%LOCALAPPDATA%\Programs\<ad>` klasörüne kurar (yönetici izni gerekmez), Başlat menüsüne ve istenirse masaüstüne koyar, Windows'un uygulama listesine yazar. Aynı dosyanın yenisi kurulu oyunu günceller; oyun açıkken güncellemez, söyler; yarıda kalan güncellemede eski oyun geri gelir. Kaldırınca yalnız kendi koyduğu dosyalar gider; oyuncunun klasöre koyduğu dosya ve kayıtlar kalır. `/S` soru sormaz. Pencerede ve exe'de oyunun simgesi, adı, sürümü görünür. Sözcükler projenin dillerindedir (`setup_*`), yazar değiştirebilir. Sınır 4 GB; üstünde "Windows, kurulumsuz" (zip) seçilir.

**Linux:** zip içindeki `install.sh` oyunu uygulama menüsüne ekler, `install.sh --uninstall` çıkarır; oyun açıldığı klasörde kalır.

Denenen: Wine'da kurma, oyunu açma, güncelleme, açıkken güncelleme ve kaldırma (pencereyle ve `/S` ile); Linux'ta menü kaydı ve gerçek pencere. Gerçek Windows denenmedi. Kurucu imzasızdır, Windows ilk açılışta uyarır; imza için yazarın kendi sertifikası gerekir. AppImage, Flatpak, deb ve rpm yok.

### Google Play paketi (iş 109)

Editörün "Google Play" çıktısı `.aab` dosyasıdır. Oyun, programla birlikte inen ayrı bir pakettir (`game`, install-time), böylece 200 MB'lık program sınırına takılmaz; sınır 1,5 GB. Oyuncular klasöründe `player.apk` yanında Play'e özgü biçimleri taşıyan 10 KB'lık `play.zip` durur, yazarın bilgisayarında Android araçları gerekmez.

Play yükleme anahtarı olarak yalnız RSA kabul eder. Bu anahtar da yazarın tek anahtar dosyasından türetilir; yedeklenecek ikinci dosya yoktur ve türetme bir sınamayla sabitlenmiştir. Telefona giden kurulumu Play kendi anahtarıyla imzalar, bu yüzden APK ile kurulan oyun Play'den güncellenmez (editör söyler).

Denenen: `bundletool validate`, `jarsigner -verify`, `bundletool` ile emülatöre parça parça kurulum ve oyunun açılması. Play Console'a yükleme denenmedi (hesap gerekir).

### Oyun güncellemesi (iş 110)

Editörde "Güncelleme" hedefi `<ad>-<sürüm>.rowlupdate` yapar. Eski sürümleri çıktı klasöründen kendisi bulur: kendi anahtarıyla imzalanmış, aynı kimlikli her zip, APK, kurucu ve `.rowlpkg` (oyun hepsinde sıkıştırılmadan durur, yerinde okunur). Dosyada yeni paketin imzalı başlığı ve dizini ile eskilerin en az birinde olmayan girdiler bulunur; bu yüzden ayrıca imzası yoktur ve klasördeki bütün eski sürümlere uyar. Hiç eski sürüm yoksa editör bunu söyler.

Oyuncu dosyayı oyunun klasörüne koyar (ya da `oyun <dosya>` ile verir). Oyun açılırken yeni paketi eskisinin yanına kurar, her girdinin özetini denetler, aynı oyun olduğuna, sürümün eskimediğine ve bu programın onu oynatabildiğine bakar; ancak ondan sonra adını değiştirir. Uymayan ya da bozuk dosya `.refused` olur, oyuna dokunulmaz ve nedeni oyuncunun dilinde gösterilir. Kayıtlar başka klasördedir ve satır kimlikleriyle sürer.

Yalnız `game.rowlpkg` yenilenir, oynatıcı programın kendisi yenilenmez; yeni motor isteyen sürüm eski programca reddedilir ve oyuncuya tam sürümü indirmesi söylenir. Telefonda ve sitede oyunun tamamı yenilenir (APK, Play, zip). Ölçüm: Kayıp Tablo'da tam zip 45,8 MB, güncelleme 22 KB.

### Editörün paketi ve güncellenmesi (iş 111)

`release.sh <klasör> <sürüm> <anahtar> <oyuncular> linux windows` insanların indireceği dosyaları yapar: Linux için zip, Windows için kurucu (yönetici izni istemez), ikisi için de tam `.rowlupdate` ve klasörde eski sürümler varsa onlardan geçenler için küçük bir tane. .NET ve bütün oyuncular içindedir; başka bir şey kurulmaz.

Kurulu klasörde küçük bir başlatıcı (`rowl-start`) ve iki yuva (`a/`, `b/`) durur. Ayarlar → Güncelleme'de seçilen dosya öteki yuvaya kurulur; imzası kurulu editörünkiyle aynı olmalı, her dosyanın özeti denetlenir. Yeni sürüm editörün bir sonraki açılışında başlar. Penceresi gelmeden biterse başlatıcı eski sürümü hemen açar ve editör bunu söyler. Projelere dokunulmaz.

Linux'ta `rowl --install` menüye ekler, `--uninstall` çıkarır.

Ölçüm (Linux): zip 117 MB, tam güncelleme 97 MB, yalnız sürüm numarası değişen fark dosyası 30 KB, hazırlanması 1,2 sn.

Denendi (Wine 24 Ara 2026): kurucu sessiz kurar, editör açılır, 18 KB'lik fark dosyası 1,9 sn'de hazırlanır ve bir sonraki açılışta kalıcı olur, bozuk dosya reddedilir, üstüne yeni kurucu kurulur, kaldırınca ayarlar kalır. Wine'ın Direct3D'siyle pencere beyaz kaldı, Direct3D kapalıyken düzgün çizildi; gerçek Windows'ta bakılacak.

Bilerek olmayanlar:
- Güncelleme internetten kendisi inmez; indirilen dosya seçilir. Sunucu gelince (K49) aynı dosyayı kullanır.
- Başlatıcının kendisi güncellenmez; değişirse yeni zip ya da kurucu gerekir.
- Editörün simgesi henüz yok; menüde simgesiz görünür.
- İlk yayının anahtarını Chaple üretip yedeklemeli: kaybolursa kurulu editörler bir daha güncellenemez.

### Başarımlar ve mağaza arayüzü (iş 112)

Başarımlar `extras/achievements.json` dosyasındadır: ad, açıklama, kazanınca açıklama, resim, gizli olup olmadığı, koşul (`when`) ve sayılan şey (`progress` + `target`; örneğin `altin` 10 olunca ya da `#sonlar` 4 olunca). İkisi de yazılırsa ikisi de tutmalıdır. Koşullar oyundaki öbür koşullarla aynı dildedir; "bütün oyunlarda toplam" için kalıcı değişken kullanılır.

Kazanılan başarım aynı karede oyuncunun profiline, diske yazılır; hiçbir kayıt yüklemesi geri almaz. Değiştirilmiş kayıt yüklüyken yeni başarım verilmez. `rowl.extra.unlocked` olayı betiklere de gelir.

Oyuncu "Başarımlar" düğmesini oyunda en az bir başarım varsa başlıkta ve duraklatma menüsünde görür. Yenisi kazanılınca oyunu durdurmayan bir kart birkaç saniye görünür. İkisi de sıradan ekrandır (`achievements`, `unlocked`): yazar değiştirir ya da projede `null` yazarak kapatır; kartın süresi (`seconds`) ve sesi (`sound`) ekranın değerleridir.

Editörde "Başarımlar" paneli ekler, çoğaltır, sıralar, siler; ayrıntılar denetçidedir. Yazıları çeviri panelinde görünür. Hiçbir zaman kazanılamayacak olan Sorunlar'da çıkar.

**Mağaza (K38):** `AchievementSink` tek işlevli arayüzdür: başarımın o mağazadaki adını (`platform_ids`: `steam`, `google_play`, `game_center`) alır, mağazanın öğrenip öğrenmediğini söyler. Mağazaya ulaşılamazsa başarım profilde bekler ve sonra yeniden denenir (30 sn'de bir, oyun kapanırken ve açılırken). Şimdi yalnız bellekte tutan sınama sürümü var. Gerçek Steam, Google Play Games ve Game Center bağlantısı yapılmadı: her biri kendi SDK'sını ve geliştirici hesabını ister.

Sonraya kalan (şemada yeri var, ekranı yok): galeri, müzik odası, sonlar listesi, bölüm seçme (`ek-icerik.md`).

### macOS ve iOS hazırlığı (iş 113)

**Hiçbir Apple cihazında denenmedi.** Bu bilgisayarda kanıtlanan: `check-apple.sh` masaüstü oyuncusunun, köprünün ve iOS oyuncusunun bütün Rust kodunu Apple hedefleri için denetler (C kitaplıkları boş bir derleyiciyle geçilir, bağlama ve çalıştırma yoktur); paketlerin içeriği sınamalıdır.

| Adım | Nerede | Komut |
|---|---|---|
| Oyuncuyu derle | Mac + Xcode | `./players.sh <oyuncular> macos ios` |
| Oyunu paketle | Her bilgisayar | `rowl-pack … --for macos` ya da `ios`; editörde bu hedefler yalnız oyuncu varsa görünür |
| İmzala | Mac + Apple hesabı | `apps/rowl-player-ios/sign.sh` (ayrıntı oradaki `README.md`) |

macOS çıktısı `<ad>.app` içeren zip, iOS çıktısı imzasız IPA'dır. Betikler paketin içindedir (K25).

**Bilinen engel:** iOS 27 SDK'siyle derlenen uygulama `UIScene` düzenini kullanmıyorsa açılmaz ([TN3187](https://developer.apple.com/documentation/technotes/tn3187-migrating-to-the-uikit-scene-based-life-cycle)); winit 0.30.13'te bu düzen yok. `build.sh` bu yüzden Xcode 26 ister. Apple mağazada yeni SDK'yi zorunlu tutmadan önce winit yükseltilmeli ya da yama yazılmalı.

Yok: editörün Mac ve iPhone sürümü, dmg.

### Eşitlik turu (iş 114)

Envanterin Faz 4 satırları tek tek koda bakılarak geçildi: `ozellik-envanteri.md` §12. Bilerek alınmayan iki şey var: kendini açan `.sh` (yerine `install.sh`) ve Linux arm64 oyuncusu.

**Baştan sona telefonda (Android emülatörü, 320x640):** boş projeden başlandı, satırlar ve seçenekler yazıldı, APK ve Google Play dosyası telefonun kendisinde yaklaşık 20 saniyede çıktı, APK aynı telefona kuruldu ve oynandı. Bilgisayar hiç kullanılmadı. Google Play Console'a yükleme denenmedi.

Bu denemede bulunup düzeltilenler:

| Sorun | Şimdi |
|---|---|
| Dar ekranda yazı ikinci satıra geçince klavye kapanıyor, harfler kayboluyordu | Yazılan satır listede tutulur |
| Dar ekranda seçenek metnine bir harflik yer kalıyordu, ekleme listesinde açıklama adı eziyordu | Sığmayan yan parça alta iner; önce ad görünür |
| Geri tuşu açık menüyle birlikte editörü de kapatıyordu | Önce en son açılan kapanır |
| Bir seçenekle biten hikâyeye dışa aktarma denetimi "oyun burada bozuluyor" diyordu | Bot, sorunun yüklemeden sonra yeniden sorulmasını hata saymaz |
| Telefonda geri dönmek için hareket yoktu | Sağa kaydırınca bir adım geri, sola kaydırınca ileri |
| Bilgisayar için yazılmış harfler telefonda okunmuyordu | Elde tutulan küçük ekranda harfler 1,75 kata kadar büyür; oyuncunun ya da yazarın seçtiği boy (`text_scale`) buna üstün gelir. Seçenek düğmeleri de birlikte yükselir |
