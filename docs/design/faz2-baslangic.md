# Faz 2: sistemler

- **Çıkış ölçütü** (`faz0-yol-haritasi.md` §10): oyuncu uygulaması Linux ve Android'de, K22 "oyuncu" listesinde eski motorla eşit.
- Liste `ozellik-envanteri.md` içindeki Faz 2 satırlarıdır. Aşağıdaki durumlar 2026-12-23'te `rowl2` kodundan okundu.
- Çalışma sırası Faz 1 ile aynı: sınama, kod, mutasyon, ikinci göz, `rowl2/check.sh`, commit.
- Windows ve macOS'ta deneyecek makine yok. İkisi yalnız derlenir; çalıştığı söylenmez.

## 1. Bugün ne var

| Alan | Var | Eksik |
|---|---|---|
| Diyalog, seçim | Kutu, daktilo, blip, koşullu ve kilitli seçenek, stil dosyası (OY-01, 02, 03, 05, 07, 08) | Kutu ve düğmeleri `rowl-stage` çizer; `rowl-ui`'ye taşınacak |
| İlerletme | Okundu kaydı (OY-11), otomatik ilerleme, atlama (OY-09, 10; iş 54) | Ekranda düğme |
| Menüler | Hızlı kayıt (OY-19), kayıt listesi verisi | Başlık, duraklatma, kayıt yuvaları, tercihler, geçmiş (OY-13, 17, 18, 20–23), devam et (OY-21) |
| Profil | Dosya, okunanlar, kalıcı değişkenler, ayarlar (iş 55–56) | Ayar ekranı, dil (OY-23, 25) |
| Sahne | Arka plan, sprite, kamera konumu ve yakınlığı, paralaks (OY-43, 44) | Geçişler, sarsıntı, flaş, renk tonu, vinyet, kamera süresi (OY-48, 49, 51, 52); katman ve ifade (OY-45, 46), sprite sayfası (OY-47) |
| Metin | Zengin metin, şekillendirme, yedek yazı tipi (OY-54, 54b, 55, 57) | Yazı ölçeği, yüksek karşıtlık (OY-33, 34) |
| Ses | Müzik geçişi, SFX, filtre, bastırma, cihaz değişimi, kanal sesleri (OY-59–61, 63, 64, 66), satır seslendirmesi | Ortam yatağı (OY-62), uzun müzikte bellek ölçümü (OY-65) |
| Dil | — | Hepsi (OY-41, 58) |
| Betik | Koşul, `on_enter`, `on_line`, `on_exit`, değişkenler (HK-06, 07, 09) | Sahne ve ses çağrıları (HK-08), rastgele sayı, `rowl.on` |

`rowl-ui`, `rowl-anim`, `rowl-l10n`, `rowl-a11y` ve `rowl-video` bugün boş crate'tir. Video (OY-68) envanterde Faz 6'dır. Yazarın isteği (2026-12-24): dışarıda hazırlanmış 3B sahnenin 2B çıktısı arka plan, ara sahne ve **karakter animasyonu** olarak konabilmeli; bu yüzden videoda saydamlık da aranır. O gelene kadar yol, saydam kare dizisidir (iş 68).

## 2. Dalgalar

| Dalga | İşler | Kapı |
|---|---|---|
| E1 İlerletme ve ayar | 54–56 | Okunmamış satır atlanmaz; ayar kapanıp açılınca kalır |
| E2 Oyuncu ekranları | 57–62 | Fare, klavye ve dokunmayla başlıktan oyuna, kayda ve geri dönülür |
| E3 Hareket | 63–68 | Geçişler altın karelerle; dururken 0 çizim korunur |
| E4 Dil ve erişilebilirlik | 69–71 | Dil oyun sırasında değişir; eksik çeviri asıl metne düşer |
| E5 Ses ve betik | 72–74 | Kaydet, yükle ve geri sar betik çağrılarıyla da aynı sonucu verir |
| E6 Eşitlik | 75 | Envanterin her Faz 2 satırı Linux ve Android'de tek tek denenir |

## 3. İşler

| No | İş | Bağlı | Bitti sayılır |
|---|---|---|---|
| 54 | Otomatik ilerleme ve atlama | — | Menü ve hikâye sonu durdurur; yalnız okunmuş satır atlanır |
| 55 | Oyuncu ayarları: profil `settings`, sürümlü ve bilinmeyeni koruyan | — | Bozuk değer varsayılana düşer, dosya korunur |
| 56 | Ayarların uygulanması: metin hızı, otomatik bekleme, atlama kipi, kanal sesleri | 55 | Her ayar çalışırken etki eder |
| 57 | `rowl-ui` çekirdeği: ekran verisi, taffy yerleşimi, odak ve olay | — | Bir ekran yalnız veriden çizilir; klavyeyle her öğeye gidilir |
| 58 | Diyalog kutusu ve seçimin `rowl-ui`'ye taşınması | 57 | Altın kareler değişmez |
| 59 | Başlık ve duraklatma, devam et, iki adımlı çıkış | 57 | En yeni sağlam kayıt açılır, bozuk olan atlanır |
| 60 | Kayıt ekranı: küçük resim, tarih, sayfa, silme onayı | 57 | Bozuk yuva oyunu durdurmaz, nedeni görünür |
| 61 | Tercihler ekranı | 56, 57 | 56'daki her ayar buradan değişir |
| 62 | Geçmiş ekranı | 57 | Kaydırılır; geri sarınca kısalır |
| 63 | `rowl-anim`: alanları zamana göre değiştirme, eğriler | — | Aynı adımlar aynı değerleri verir; kayıt ortasında da |
| 64 | Kamera süresi ve sarsıntı | 63 | Beş eğri; azaltılmış harekette sarsıntı yok |
| 65 | Sahne geçişleri | 63 | Eski motorun 13 türü altın karelerle |
| 66 | Flaş, renk tonu, vinyet | 63 | Azaltılmış harekette flaş yok |
| 67 | Karakter: yazarın adlandırdığı sınırsız katman ve ifade, konuşan vurgusu, ağız hareketi | 63 | Dönüşen eski proje aynı görünür |
| 68 | Sprite sayfası ve kare dizisi animasyonu (Blender gibi araçlardan saydam PNG kareleri dahil) | 63 | Görünmeyen animasyon kare çizdirmez |
| 69 | `rowl-l10n`: katalog, yedek dil zinciri, çoğul | — | Bozuk satır atlanır ve bildirilir |
| 70 | Menü metinleri katalogdan; dil seçimi | 61, 69 | Koda gömülü oyuncu metni kalmaz |
| 71 | Yazı ölçeği, yüksek karşıtlık, azaltılmış hareket, arayüzde ad ve rol | 61, 64 | Büyük yazı kutudan taşmaz |
| 72 | Ortam yatağı ve uzun müzik ölçümü | 56 | Bir saatlik müziğin belleği ölçülür |
| 73 | Betik: sahne, kamera, ses çağrıları, `rowl.on` | 63 | Yükleme ve geri sarma yan etki üretmez |
| 74 | Kayıtla uyumlu rastgele sayı | 73 | Yükleyince aynı sayı gelir |
| 75 | Eşitlik turu | hepsi | Fark listesi boş ya da her satırı gerekçeli |

- **Ekranlar yazarındır (K13):** Hazır gelen başlık, duraklatma ve kayıt ekranları da veri dosyasıdır. Yazar değiştirir, siler, yenisini ekler. Kodda sabit ekran olmaz.
- **Riskli iş önce:** 57. Ekran biçimi sonradan değişirse 58–62 yeniden yazılır; bu yüzden biçim, kod yazılmadan önce bir başlık ve bir kayıt ekranıyla denenir.

## 4. İlerleme

### İş 54: otomatik ilerleme ve atlama (2026-12-23)

- **Tuşlar (geçici):** `A` otomatik, `Tab` okunmuşları atla, `Ctrl` basılıyken atla; bırakınca otomatik mod açıksa geri gelir. Atlarken başka tuş ya da dokunma yalnız durdurur. Yazar `auto` ve `skip` işleriyle düğme koyabilir (iş 59); okunmamışları da atlama seçeneğini iş 61 getirir.
- **Otomatik bekleme:** harfler bitince 1,5 sn ve harf başına 0,04 sn, en çok 30 sn. Yazarın satıra koyduğu süre önceliklidir.
- **Atlama:** satır başına 50 ms. Menü, okunmamış satır ve hikâye sonu bitirir. Pencere odağı gidince de durur.
- **Okundu bilgisi:** satır gösterilmeden önceki duruma bakılır; bir satır kendini okunmuş göstermez.
- Seslendirilen satırda sesin bitmesi iş 56 ile geldi.

### İş 55 ve 56: oyuncu ayarları (2026-12-24)

- **Yer:** `player-profile.json` içindeki `settings`. Bütün kayıtlar için ortaktır; kayıtla, oyunun sonunda ve pencere kapanırken yazılır.
- **Adlar:**

| Ad | Değer | Etki |
|---|---|---|
| `text_speed` | 0,25–8, olağan 1 | Yazarın harf hızının katı; süren satırı değiştirmez |
| `text_at_once` | evet/hayır | Satır bir anda gelir |
| `auto_wait` | 0,25–4, olağan 1 | Otomatik moddaki beklemenin katı; yazarın verdiği süreye dokunmaz |
| `skip_unread` | evet/hayır | Atlama okunmamış satırda durmaz |
| `volume` | 0–1 | Her şeyin sesi |
| `volume_music`, `_sound`, `_voice`, `_ambience`, `_ui` | 0–1 | Kanalın sesi |

- Oyun başka adlarla kendi ayarını ekleyebilir; motor onları olduğu gibi saklar. Anlamsız değer olağana döner, dosyadaki hâli silinmez.
- Sesler oyunun ilk sesinden önce ayarlanır.
- Kendi kendine ilerleyen satır, seslendirme bittikten yarım saniye sonra geçer. Atlayan oyuncu beklemez.
- Ayar ekranı iş 61 ile geldi.

### İş 57: ekran biçimi ve `rowl-ui` çekirdeği (2026-12-24)

- **Dosya:** `ui/<ad>.screen.json`, `root` altında iç içe parçalar. Parça türleri: `box`, `text`, `image`, `button`; iş 61'den beri `slider` ve `check`.
- **Bir parça:**

| Alan | Anlamı |
|---|---|
| `text` | Metin; `{ad}` bir değerin yerini tutar |
| `do`, `with` | Düğmenin işi ve ayrıntısı; `"{ad}"` değerin kendisidir |
| `when`, `enabled` | Parça ne zaman var, ne zaman kullanılabilir. Hikâyedeki koşul diliyle aynıdır |
| `each` | Bir listenin adı; parça her giriş için yinelenir, girişin alanları içeride kullanılır, sırası `number` adındadır |
| `layout` | `direction`, `wrap`, `gap`, `padding`, `align`, `align_self`, `justify`, `grow`, `shrink`, en ve boy (`width`, `min_width`, `max_width`…), `left/top/right/bottom` |
| `look` | Görünüş; aşağıda, iş 58a |

- Ölçüler projenin kendi çözünürlüğünde piksel ya da `"50%"`. `padding` tek sayı, `[yatay, dikey]` ya da `[sol, üst, sağ, alt]`.
- **Motor hiçbir ekranı tanımaz.** Başlık ve kayıt ekranı sınamada yalnız veriyle kuruldu.
- **Çalışmayan parça ekranı bozmaz:** yazara hangi parçada neyin yanlış olduğu söylenir, gerisi çalışır.
- **Odak:** ok tuşları aynı satır ya da sütunda gider ve uçtan başa döner; orada başka düğme yoksa o yöndeki en yakına geçer. `Sonraki/önceki` her düğmeye ulaşır.
- **Sınır:** bir ekranda en çok 10 bin parça; iç içe listeler motoru kilitlemez.
- **Eksik:** çizim ve diyalog kutusunun taşınması (iş 58), sürgü ve onay kutusu (iş 61), kaydırma (iş 62). 58b dışında hepsi geldi.

### İş 58a: ekranların çizimi (2026-12-24)

- `rowl-stage` `ScreenView`: bir ekranı değerlerle doldurur, sahnenin üstüne çizer, seçili düğmenin işini söyler.
- **`look` içinde:**

| Ad | Değer |
|---|---|
| `background`, `border`, `color`, `tint` | Renk; `color` yazının, `tint` resmin rengi |
| `border_width`, `radius`, `opacity` | Sayı |
| `font`, `size`, `line_height` | Yazı |
| `align` | `start`, `center`, `right`, `justify` |
| `vertical` | `start`, `center`, `end` |
| `image`, `fit` | Resim; `cover`, `contain`, `stretch` |
| `hover`, `disabled` | Seçiliyken ve kullanılamazken değişenler; yerleşimi oynatamaz |

- Yazı ayarları içerideki parçalara miras kalır, saydamlık çarpılır. Görünüşte de `"{ad}"` kullanılır: kayıt yuvasının resmi böyle gelir.
- Yazar `hover` ya da `disabled` vermezse seçili düğme hafif aydınlanır, kullanılamayan yarı saydam olur. Oyuncu nerede olduğunu her zaman görür.
- Altın kareler: `title`, `saves`. Eski `a` ve `b` değişmedi.
- **Eksik:** diyalog kutusu ve seçim hâlâ kendi koduyla çizilir (58b); ekranlar oyuncu penceresine iş 59'da bağlandı.

### İş 59: başlık ve duraklatma (2026-12-24)

- Oyun başlıkla açılır: **Devam et** (yalnız sağlam kayıt varsa), **Yeni oyun**, **Çıkış**. Oyunda `Esc`, `P`, sağ tık ve telefonun geri tuşu duraklatır; aynı tuşlar menüyü kapatır. Duraklatmada: oyuna dön, bir adım geri, ana menü, çıkış.
- Çıkış ve ana menü önce sorar. Çıkarken, ana menüye dönerken ve pencere kapanırken yer `auto` yuvasına kaydedilir.
- **Devam et** en yeni sağlam kaydı açar; bozuk ya da başka oyunun kaydı atlanır. Aynı saniyede yazılanlarda sonraki kayıt kazanır.
- Menü açıkken yazı, otomatik ilerleme ve atlama durur. Kapanınca satır kaldığı harften sürer.
- **Dört hazır ekran yalnız veridir** (`rowl-stage/screens/`: `title`, `pause`, `quit`, `leave`). Yazar aynı adla ekran koyarsa o kullanılır; `project.rowl.json` içinde `screens` başka bir ekranı seçer, `null` ekranı kaldırır (başlıksız oyun doğrudan başlar).
- Ekranın `height` alanı, ölçülerin hangi yükseklik için verildiğini söyler; motor ekranı projenin çözünürlüğüne ölçekler.
- Düğme işleri: `start`, `continue`, `load {slot}`, `back`, `open {screen}`, `close`, `set {name, value}`, `title`, `quit`, `auto`, `skip`. Bilinmeyen iş günlüğe yazılır, oyunu bozmaz.
- Ekranların gördüğü değerler: `title`, `version`, `has_title`, `playing`, `can_continue`, `has_problem`, `problem`, oyuncu ayarları, hazır sözcükler (`word_…`; ilk dil Türkçe ise Türkçe).
- `--scene` ve `--trial` başlığı atlar.
- **Eksik:** hazır sözcüklerin çeviri dosyasına taşınması (iş 70), hikâye değişkenlerinin ekranlarda görünmesi.

### İş 60: kayıt ekranı (2026-12-24)

- Tek ekran (`saves`) hem kaydeder hem yükler; hangisi olduğunu açan düğme `mode` ile söyler. Sayfalıdır, yuvalar `1`den başlar. Otomatik ve hızlı kayıt yükleme tarafında üsttedir.
- Dolu yuva: sahnenin küçük resmi, adı ve oyuncunun yerel saatiyle tarihi. **Bozuk, başka oyunun ya da yeni sürümün kaydı nedeni yazılı görünür;** yüklenemez ama silinebilir. Listeye bakmak bozuk dosyayı yerinden oynatmaz; üstüne yazılırsa eski dosya kenara alınır.
- Üstüne yazma ve silme önce sorar (`overwrite`, `delete` ekranları).
- **Küçük resim** kaydın yanında `picture-<kayıt kimliği>.png` dosyasıdır; yazısız sahnedir. Kayıt değişince ya da silinince gider, başka kaydın resmi hiç görünmez. Resim yazılamazsa kayıt yine geçerlidir.
- **Ekranın kendi değerleri:** ekran dosyasında `values`; `open` düğmesinin `with` içindekileri onların üstüne yazar. Kayıt ekranında `per_page` ve `pages` yazarındır. Sekme gibi şeyler de bununla kurulur.
- Yeni düğme işleri: `save {slot, ask}` (`ask`: yuva doluysa önce açılacak ekran), `delete {slot}`, `turn {by}`, `change {name, value}` (ekranın kendi değeri). `close: true` iş başarılınca ekranı kapatır.
- Yeni değerler: `slots` ve `kept` listeleri (`slot`, `number`, `empty`, `bad`, `problem`, `chapter`, `scene`, `line`, `time`, `played`, `picture`), `page`, `pages`, `has_saves`.
- Yeni bağımlılık: `jiff` (yalnız yerel saat için).

### İş 61: ayarlar ekranı (2026-12-24)

- Başlıktan ve duraklatmadan açılır (`preferences`). İş 56'daki **her ayar** buradan değişir ve değişir değişmez duyulur ya da görünür. "Varsayılana dön" yalnız motorun ayarlarını sıfırlar; oyunun kendi ayarları kalır. Tam ekran düğmesi telefonda yoktur.
- **İki yeni parça türü:** `slider` (sayı) ve `check` (açık/kapalı). İkisi de düğme gibi seçilir; `do` işi yeni değeri `value` olarak alır: `{"type": "slider", "do": "set", "with": {"name": "volume", "value": "{volume}", "from": 0, "to": 1, "step": 0.05}}`. `do: "change"` ile ekranın kendi değerini de değiştirirler.
- Sürgü sürüklenir, dokunulur ya da sol/sağ okla adım adım gider.
- `look` ekleri: `track`, `fill`, `knob` (renk), `thickness`.
- Metinde `{volume%}` sayıyı yüzde yazar.
- Yeni düğme işleri: `reset`, `fullscreen`. Yeni değerler: motorun bütün ayarları her zaman, `has_window`.

### İş 62: geçmiş ekranı ve kaydırma (2026-12-24)

- Duraklatmadan ya da `H` ile açılır, en yeni satırdan başlar. Geri sarınca kısalır, yüklenen kaydın geçmişi gelir. En çok 1000 satır; ekran `values` içinde `history_length` ile kaç tane istediğini söyler, bizimki 200.
- Her giriş: `speaker`, `text`, `has_speaker`, `scene`. Yazar bunlarla kendi geçmiş ekranını yapar.
- **Kaydırma her ekranda var:** bir `box` için `layout.scroll`: `true` baştan, `"end"` sondan başlar. İçindekiler küçülmez, kutunun dışında görünmez ve dışarıda tıklanamaz. İç içe olabilir.
- Tekerlek, parmak (bırakınca akar), çubuk, `Page Up/Down`, `Home/End`. Yukarı/aşağı ok, içinde düğme yoksa kaydırır; varsa düğmeler arasında gider ve seçileni görünür yere getirir.
- Çubuğun görünüşü: kutunun `look` içindeki `knob`, `track`, `thickness` (0 gizler).
- **Eksik:** metindeki değişkenler o anki değil şimdiki değerini gösterir; seçilen seçenekler yazılmaz; yatay kaydırma yok.

### İş 58b: konuşma ve seçim yazarın ekranında (2026-12-24)

- Projede `talk` adlı bir ekran varsa konuşma, seçenekler ve oyun içi düğmeler **tamamen ondan** çizilir. Yoksa stil dosyalarını izleyen eski kutular aynen kalır; altın kareler değişmedi.
- **Değerler:** `has_line`, `text`, `has_speaker`, `speaker`, `has_options`, `options` (`text`, `open`, `option`), `auto`, `skipping`, satırın stilindeki her alan `style_<ad>` adıyla, ve her ekrandaki ortak değerler.
- **Seçenek düğmesi:** `"do": "choose", "with": {"option": "{option}"}, "enabled": "open"`. Diğer düğmeler menülerdekiyle aynı işleri yapar (`auto`, `skip`, `back`, `open`…); telefonda oyun içinden menüye böyle gidilir. Hazır sözcükler: `word_play_auto`, `word_play_skip`, `word_history`.
- **`look` ekleri:** `typed` harf harf yazar; `waits` satır bitene kadar görünmez (devam işareti).
- Yalnız `{text}` olan bir parça yazarın biçimini (kalın, renk, yazı tipi, dalga) korur; geçmiş ekranı da artık böyle.
- **Karar:** varsayılan kutu veri dosyası değil, stilden çizilir. Böylece eski projeler piksel piksel aynı görünür.
- **Eksik:** yazarın ekranında uzun metin küçülmez; kutu metinle büyüsün ya da `scroll` kullanılsın.

### İş 63–66: hareket, geçişler, kamera, renk (2026-12-24)

- **Kural:** sahne yalnız her şeyin *varacağı* yeri bilir; hareket yalnız gösterimdir ve saatin saf fonksiyonudur. Kayıt hep hedefi yazar. Yükleme ve geri sarma sona atlar: geçiş, giriş ve sarsıntı yeniden oynamaz; sonsuz döngüler sürer.
- **`rowl.animation` (yeni bileşen):** yazar sınırsız iz ve anahtar kare koyar. İz: `x`, `y`, `scale`, `rotation`, `opacity`; tekrar: `once`, `again`, `back_and_forth`; ayrıca gecikme ve hız.
- **Eğriler:** `linear`, `ease_in`, `ease_out`, `ease_in_out`, `smooth_step`, `hold`, `back`, `elastic`, `bounce` ve yazarın kendi eğrisi `bezier(x1, y1, x2, y2)`. Kamera, geçiş, giriş/çıkış ve anahtar karelerde aynıdır.
- **Geçişler:** `fade`, `dissolve`, `wipe`, `iris`, `slide`, `push`, `uncover`, `blocks`, `shrink`, `flash`; yön, renk, süre, eğri seçilir. Nesnelerin `enter`/`exit` etkileri de aynı listeden. Geçiş varsa nesneler ayrıca çıkmaz.
- **Sıra:** sahne, ton, vinyet, geçiş, flaş, konuşma, menüler.
- **Eski projeler:** adı değişenler dönüştürülür (`dissolve` → `blocks`, `push_*` → `uncover`, `iris_out` → `shrink`, `heartbeat` sarsıntısı → `beats`). **Fark:** eski `iris_in` dikdörtgen açılırdı, yenisi yuvarlaktır.
- **`reduced_motion` ayarı:** sarsıntı, flaş, döngü ve kamera kayması yok; geçişler erimeye, giriş/çıkış solmaya döner; bir kerelik animasyon doğrudan sonunda durur. Ayarlar ekranındaki düğmesi iş 71'dedir.
- Hareket yokken çizim yok. Menü açıkken sahne saati durur. Atlarken hareket hemen biter.
- **Denetim:** `changes.png` her geçişi dört anda gösterir. `Studio::moment` herhangi bir anı çeker; editör önizlemesi bunu kullanacak.
- **Ek iş (sonra):** yazarın kendi geçiş deseni, siyah-beyaz bir resimle maskeli geçiş.

### İş 67–68: karakterler ve kare dizileri (2026-12-24)

**Karakter dosyası** (`characters/<ad>.character.json`). Katman ve ifade adları yazarındır, sayıları sınırsızdır:

```json
{"layers": [
   {"name": "gövde", "image": "asset:images/margot/govde.png"},
   {"name": "yüz", "image": "asset:images/margot/sakin.png", "shift": [0, -12],
    "talk": ["asset:…/agiz1.png", "asset:…/agiz2.png"], "talk_fps": 10,
    "blink": ["asset:…/kapali.png"], "blink_every": 4}],
 "expressions": {"mutlu": {"yüz": "asset:…/mutlu.png"}, "kışlık": {"palto": {"image": "…", "opacity": 0.9}}},
 "speaking": {"scale": 1.03, "bob": 4}, "quiet": {"opacity": 0.6, "tint": "#a0a0a0"},
 "turn": 0.2, "blend": 0.15}
```

- **Katman değeri** bir resim ya da `image`, `opacity`, `shift`, `talk`, `blink`, `flipbook` alanlı bir nesnedir; boşsa katman yoktur. İfade yalnız andığı katmanları değiştirir, o katmanın bütün değerini alır.
- **Birden çok ifade** virgülle: `kışlık, mutlu` (kıyafet ile yüz ayrı seçilir). Sahnede bileşenin `expression` alanı, konuşmada her satırın `expression` alanı; satırınki o karakterin başka ifadeli satırına kadar sürer.
- **Konuşan:** `speaking` konuşana, `quiet` başkası konuşurken ötekilere uygulanır. Anlatıcıda herkes olağandır. Verilmezse hiçbir şey değişmez; eski oyunlar aynı görünür.
- Ağız harfler gelirken oynar. Göz kırpma düzensizdir, iki karakter birlikte kırpmaz.
- **`rowl.sprite` içindeki `flipbook`:** `columns`×`rows` tek resmin hücreleridir. İkisi de 1 ise `count` kadar numaralı dosya: `yuru/0001.png`'den sonra `yuru/0002.png` (**Blender'ın saydam PNG çıktısı doğrudan konur**). `fps`, `repeat`, `start`. Karakter katmanlarında da vardır.
- Numaralı karelerin sekizi önden yüklenir. Ekran yalnız kare değişince çizilir; görünmeyen dizi çizdirmez.
- **Eski projeler:** `sheet_*` alanları `flipbook` olur. Eski ifade ön ayarları yalnız uyarıyla bildirilir, çünkü bağlanacak karakter dosyası yoktur.
- **Eksik:** yarı saydam bir karakterde alt katmanlar üsttekinin altından görünür. Uzun ve büyük kare dizileri ekranı oynatan iş parçacığında yüklenir; video işiyle (Faz 6) arka plana alınmalı. Ağız sese göre değil yazıya göre oynar.

### İş 69–71: dil ve erişilebilirlik (2026-12-24)

**Dil dosyası** (`locales/<dil>.json`); dil sayısı sınırsızdır, hepsi aynı pakette durur:

```json
{"format": "rowl.locale/1", "locale": "de", "name": "Deutsch",
 "entries": {"<kimlik>": {"text": "…", "speaker": "…", "alt_text": "…"}},
 "words": {"start": "Neues Spiel"}}
```

- **`entries`** kimlikle çalışır: satır, seçenek, soru, karakter, sahne, oyunun adı ve yazarın ekranındaki her parça. `alt_text` ekran okuyucu içindir.
- **`words`** hazır ekranların sözcükleridir (`{word_start}`). Yazar yenisini de ekler. Motorun Türkçesi ve İngilizcesi `rowl-stage/words/` içinde; başka dilde eksik kalan sözcük ana dilden gelir.
- **Sıra:** seçilen dil (`de-AT` → `de`) → projenin ilk dili → yazarın yazdığı metin. Bozuk satır atlanır ve `schema.bad_translation` ile bildirilir, dilin kalanı çalışır.
- **Sayıya göre değişen metin** Fluent biçimindedir (K18): `{ $para -> [0] Param yok [one] Bir liram var *[other] {$para} liram var }`. Tek satırda da yazılır. Her metin kendi dilinin çoğul kuralına uyar. Kesin sayı, çoğul türünden önce gelir. Biçim yalnız okunur, seçimi `rowl-l10n` yapar.
- **Dile özel resim, ses, yazı tipi:** `assets/locales/de/images/tabela.png`, Almancada `images/tabela.png` yerine geçer. Ayar gerekmez.
- **Seçim:** ilk açılışta cihazın dili, sonra oyuncunun seçtiği (`language` ayarı, `language` ekranı). Açık ekranlar o anda değişir. Tek dilli oyunda düğme görünmez.

**Erişilebilirlik** (ayarlar ekranında):

- `text_scale` 0,75–2. Yazı sığmıyorsa sığdığı en büyük boya iner; hazır ekranlar gerekirse kayar veya alt satıra geçer.
- `high_contrast`: harfler siyah ya da beyaz, zeminler dolu; resim üstündeki yazının arkasına siyah zemin gelir. Sınama hazır ekranlarda en az 4,5:1 ister.
- `reduced_motion` düğmesi (iş 64–66'daki ayar).
- `ScreenView::parts()` her parçanın adını, rolünü, değerini ve yerini verir; adı olmayan düğme için `label` alanı. Ekran okuyucuya bağlamak Faz 6 (OY-36). `crowded()` sığmayan metinleri yazara söyler.
- **Eksik:** kayıt yuvasındaki sahne adı kaydedildiği dilde kalır. Yazarın kendi ekranı büyük yazıda taşarsa yalnız küçültülür, kaymaz. Editörün kendi düzeninin sağdan sola çalışması Faz 3 planına girmeli.

**Derleme:** `profile.dev` yalnız satır bilgisi tutar. Sınama programı 448 MB'tan küçüldü, `target` 36 GB'tan birkaç GB'a indi.

### İş 72: uzun müzik ve ortam sesi (2026-12-24)

- **Uzun müzik:** 1 MB'tan büyük ses dosyası belleğe alınmaz, diskten ya da paketten parça parça okunur. Bir saatlik dosyada bellek artışı: ogg 2,2 MB, opus 1,1 MB, mp3 1,0 MB, flac 0,5 MB. Açılış 6 ms'nin altında; mp3'te ileri atlama 146 ms. Ölçüm: `hour_long_files_take_little_memory` (`ROWL_LONG` klasörü ister).
- **Ortam yatağı** (`rowl.ambience`): yağmur, kalabalık, rüzgâr. Aynı anda istenen sayıda yatak çalar; her birinin adı (`bed`), sesi, süzgeci ve geçiş süresi vardır. Yatak sahneler arasında sürer. Aynı adla yeni ses eskisinin yerine geçer, sessiz (`track` boş) olan yatağı bitirir. Kayıt ve geri sarma yatakları geri getirir.

### İş 73–74: betik sahneyi, sesi ve zarı kullanır (2026-12-24)

```lua
rowl.on("line", function(e)
  if e.line == 2 then
    rowl.set("Lamba", "sprite.opacity", 0, 1.5, "ease_out") -- 1,5 saniyede söner
    rowl.play("kapi.ogg", {gain = 0.8})
  end
end)
```

| Çağrı | Ne yapar |
|---|---|
| `rowl.set(nesne, alan, değer, saniye, eğri)` | Sahnedeki nesnenin alanını değiştirir. Süre ve eğri isteğe bağlı |
| `rowl.get(nesne, alan)`, `rowl.scene` | Alanın şimdiki değeri; sahnenin adı |
| `rowl.play(ses, {channel, bed, gain, pitch, delay, slot, seconds, loop, filter})` | Ses, müzik ya da ortam yatağı başlatır |
| `rowl.stop(kanal, {seconds, bed})` | Kanalı ya da tek yatağı susturur |
| `rowl.on("enter" / "line" / "choice" / "exit", işlev)` | Dinler; olayda `line`, `option` ve `id` bulunur |
| `math.random()`, `(m)`, `(m, n)` | Zar |

- **Değişebilen alanlar** şemada `saved` olanlardır: yer, boy, ölçek, dönüş, katman, resim, saydamlık, renk, kamera, sarsıntı, parlama, kenar kararması, animasyon. Yavaş yavaş değişenler: yer, ölçek, dönüş, saydamlık, renk ve kameranın yeri, yakınlığı, dönüşü. Kalanlar anında değişir.
- **Oyunun genel betiği:** `project.rowl.json` içindeki `script` her sahnede, sahnenin kendi betiklerinden önce koşar; çıkışta sonra.
- **Yükleme ve geri sarma** betiği yeniden çalıştırmaz. Değişen alanlar kayıttan gelir ve son hâlinde görünür, hareket baştan oynamaz. Tek seferlik ses yeniden çalmaz; müzik ve ortam sürer. Hata veren çağrı hiçbir iz bırakmaz.
- **Zar:** her yeni oyunun tohumu başkadır. Zarın durumu kayıttadır; yükleyince ve geri sarınca aynı sayılar gelir. `rowl.story.start`, `advance` ve `choose` olaylarına `seed` verilirse sonuç hep aynıdır (sınama için). Koşullarda zar ve `math.randomseed` kapalıdır.
- **Bot** zar atılan her adımı 64 tohumla dener, bulduğu yolu aynı tohumla gerçek motorda oynar. Az görülen sonucu kaçırabileceği için raporda "her şey görülmedi" der.
- **Bilerek yok:** betikten başka sahneye atlama. Yol, değişken ve koşulla seçilir; yoksa editördeki akış çizimi ve bot yolu göremez.
- `rowl.on` içindeki işlevler çağrılar arasında bir şey saklamaz; kalıcı olan yalnız değişkenlerdir.
- **Eksik:** genel betik API kaydı (`ScriptApiDesc`), şema göç betikleri, bu crate'in Android/web/iOS sınaması.

### İş 75: eşitlik turu (2026-12-24)

Envanterdeki Faz 2 satırları koddan tek tek yoklandı. `tests/tour/tour.py` oyuncunun özelliklerini gösteren üç sahnelik bir oyun üretir; Android 16 emülatöründe elle oynandı: ayarlar, dil değiştirme, zengin yazı, karakterler, geçiş, kamera, betik, zar, kilitli seçenek, kaydet/yükle, geri tuşu, arka plan.

**Bulunan ve düzeltilen hatalar:**

- Telefonda oyun arka plana gidince ses sürüyordu. Artık durur, dönünce kaldığı yerden sürer. Masaüstünde pencere arkada kalınca bilerek susmaz.
- Android'in geri tuşu yutuluyordu; artık `Esc` ile aynı işi yapar.
- Dil ekranındaki seçim işareti motorun yazı tiplerinde yoktu, kutu görünüyordu. Hazır ekranların bütün harflerini yoklayan sınama eklendi.
- Yanlış yazı etiketi ve hiçbir yazı tipinde olmayan harf yazara söylenmiyordu. `rowl_stage::proofread` bütün dillerdeki satırları, seçenekleri ve adları okur; `rowl-storybot` bunları `text` koduyla sayar. Oyuncu da eksik harfi günlüğe bir kez yazar.
- Geliştirme sırasında oyuncu olay kaydı yazmıyordu. Proje klasörü oynanınca `user_state/rowl/telemetry/player` altına yazılır; paketlenmiş oyunda kapalıdır. `--telemetry <klasör>` ile her zaman açılır. Kayıt bu bilgisayarda kalır.
- `--slot <ad>` oyunu bir kayıttan başlatır.
- Dönüştürücü, artık çağrılmayan `on_update` işlevi için uyarır.

**Bilerek farklı ya da sonraya kalan:**

| Satır | Durum |
|---|---|
| OY-18b yuva sayısı | Yazarın `saves` ekranındaki `per_page` ve `pages` değerleridir; eski ayar dönüştürme raporuna yazılır |
| OY-19 `0`–`9` ile yuva | Yok; yuva ok tuşlarıyla, fareyle ya da dokunarak seçilir |
| OY-30 bölümün tembel yüklenmesi | Yok; 5000 sahne 131 ms'de açılıyor |
| OY-57 sistem yazı tipi yedeği | Bilerek kapalı: oyun her cihazda aynı görünmeli. Çince, Japonca, Korece için yazar yazı tipi ekler; eksikse storybot söyler |
| OY-60 ses havuzu | Aynı anda en çok 64 ses |
| OY-67 ses ölçümü | Faz 3, karıştırıcı paneliyle |
| HK-07 `on_update` | Bilerek yok; yerine süreli `rowl.set` |
| VP-09 varlık kökeni | Faz 3, varlık paneliyle |
| GT-02 dünya sorgusu | Faz 3, editörün konsoluyla |
| OY-36 | Faz 6 |

**Denenmedi:** gerçek telefonda bu ekranlar (yalnız emülatör), Windows, macOS.

### Yazarın yazı tipleri (2026-12-24)

- Dosya `assets/fonts/` içine konur (`.ttf`, `.otf`, `.ttc`); sayısı sınırsızdır. **Dosyanın uzantısız adı yazı tipinin adıdır;** alt klasördeyse klasörüyle (`baslik/kalin`). Büyük-küçük harf önemlidir. Dosyadaki aile adı da kullanılabilir.
- Kullanım: tek kelime `<font=ad>…</font>`; konuşma kutusu ve düğme stilinde `font_family`, isim etiketinde `speaker_font_family`; ekranlarda `look.font`; bütün oyunda `project.rowl.json` içindeki `font`.
- Seçilen yazı tipinde olmayan harf motorun ya da projenin başka yazı tipinden gelir. Bozuk dosya oyunu durdurmaz, günlüğe yazılır.
- **Eksik:** editörde seçme alanı (Faz 3).
