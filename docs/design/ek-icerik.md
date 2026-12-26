# K42: Ek içerik ve kilit açma

- **Durum:** Kabul edildi (Chaple, 2026-12-06).
- **Tarih:** 2026-12-06
- **Dayandığı kararlar:**
  - K1 (`docs/design/veri-modeli.md`, `docs/adr/0001-veri-bicimi.md`): `extras/` dizini, `chapters/` yapısı, `persistent` değişkenler, kalıcı UUID v7, değiştirilmiş kayıtta başarımların kapanması (karar 17).
  - K13 (`docs/design/faz0-yol-haritasi.md` kural 6, karar 7): Yazar özelleştirir; oyuncu arayüzü koda gömülmez.
  - K18 (`docs/design/faz0-yol-haritasi.md` K18): `content_id` ile yerelleştirme katalogları.
  - K22 (`docs/design/ozellik-envanteri.md`): OY-27 (galeri), OY-28 (müzik odası), OY-29 (başarımlar), OY-30/31 (bölümler ve bölüm seçme), OY-42 (arayüz özelleştirme), HK-01 (çoklu sonlar).
  - K25 / K7 (`docs/design/ios-magaza-kisitlari.md`, `docs/adr/0007-betik.md`): Basit `when` koşulları motorun Rust değerlendiricisiyle çalışır.
  - K32 (`docs/design/motor-modulleri.md`): Crate sınırları (`rowl-story`, `rowl-save`, `rowl-ui`, `rowl-audio`), olay yolu, katman 1 hizmet arayüzleri.
  - K33 (`docs/design/mod-api.md`): Modlarda `persistent_vars` izni ve kayıt/başarım uyumu.
  - K36 / K37 (`docs/design/editor-cekirdegi.md`, `docs/design/ajan-test-altyapisi.md`): Editör komut yolu, `rowl-storybot` ile `persistent` yeniden başlatma.
  - K38 (`docs/design/faz0-yol-haritasi.md` K38): Steam, Google Play ve Game Center başarımları.

## 1. Amaç ve kapsam

Görsel romanlarda oyunun tekrar oynanmasını sağlayan beş ek içerik alanı vardır: **galeri**, **müzik odası**, **başarımlar**, **açılan sonlar** ve **bölüm seçme**. Bu belge:
- Yazarın bu beş alanı `extras/`, `chapters/` ve `persistent` değişkenlerle nasıl tanımlayacağını,
- Oyuncunun gördüğü ekranların koda gömülmeden yazar tarafından nasıl değiştirileceğini (K13),
- Tekrar oynama ve bölüm seçmede mevcut oyun kayıtlarının nasıl korunacağını,
- Başarımların platform mağazalarıyla (K38) nasıl eşleneceğini belirler.

Performans ve bellek değerleri bu aşamada **ölçülmedi**; uygulama aşamalarında `docs/design/butceler.md` eşikleri esas alınacaktır.

## 2. Eski motorda bugün ne var

K22 envanterinde (`docs/design/ozellik-envanteri.md`) ek içerik maddelerinin çoğu "yalnız belgede" işaretlidir. Kod ve belgelerdeki gerçek durum şöyledir:

- **Galeri, müzik odası ve başarımlar (OY-27, OY-28, OY-29):** Yalnız yol haritası ve ürün belgelerinde geçer (`README.md`, `docs/PRODUCTIZATION_BASELINE.md`, `docs/DEVELOPMENT_ROADMAP_2026-10-04.md` D07). Motor ve editör kodunda hiçbir tanım dosyası, kilit açma kuralı veya ekran yoktur. Yalnız `player-profile.json` v1 içinde ileriye dönük ayrılmış boş bir `unlocks` dizisi bulunur; hem C++ motor hem C# editör bu alanı yorumlamadan olduğu gibi korur (`engine/src/state/player_profile.cpp`, `engine/include/rowl/state/player_profile.hpp`, `editor/Services/PlayerProfile.cs`, `editor/Services/PlayerProfileStore.cs`, `editor/Tests/EditorPlayerProfilePerGameTests.cs`, `docs/DATA_FORMATS_AND_MIGRATION.md` §9).
- **Bölümler ve bölüm seçme (OY-30, OY-31):** Çalışma zamanında `chapter_id`, bölüm sınırları ve tembel yükleme kodda vardır (`engine/src/core/chapter_loader.cpp`, `engine/src/core/story_graph_vnext.cpp`, `editor/Services/ChapterStorageService.cs`, `docs/PREFETCH_AND_CHAPTERS_CONTRACT.md`). Ancak oyuncunun bölümleri listeden seçtiği bir **bölüm seçme ekranı** kodda yoktur.
- **Çoklu sonlar (HK-01):** Hikâye grafiği birden çok bitiş düğümünü destekler (ör. `samples/kayip_tablo`, `README.md`). Editörde yalnız ajan anlama servisi çıkan kenarı olmayan düğümleri "son" sayar (`editor/Tools/RowlEye/Ai/RowlEyeComprehensionService.cs`); oyuncuya dönük açılan sonlar listesi yoktur.
- **Arayüz görünümü (OY-42):** Native menüler sabit koyu renkte ve aksansız Türkçe metinlerle koda gömülüdür (`engine/src/core/engine_title_menu.cpp`, `engine/src/render/window_pause_overlay.cpp`); yazar özelleştiremez.

## 3. Önerilen tasarım

### 3.1 Kilit açma modeli (seçenekler ve karar)

| Ölçüt | A: Yalnız sabit `unlocks` listesi | B: `extras/` tanımları + `persistent` değişkenler | C: Tamamen Luau betiği |
|---|---|---|---|
| Kod bilmeyen yazar (K27) | Komut ezberi gerekir | Editörde tek tıkla kilit ve koşul seçer | Kod yazmak zorunda kalır |
| Veri bütünlüğü (K1) | Düz metin dizisi, şemasız | UUID kimlikli, JSON Schema ile doğrulanır | Dağınık betik dosyaları |
| Tekrar oynama ve bot (K37) | İkinci oyun mantığı kapalı | `rowl-storybot` `persistent` durumla otomatik test eder | Bot betik içine bakamaz |
| iOS kuralı (K25) | Sorun yok | Basit `when` koşulları betiksiz çalışır | Betikli paket iOS'ta kısıtlanır |

**Seçilen: B — `extras/` tanımları + `persistent` değişkenler.**

- **Tek gerçek kaynak:** Bir öğenin açılması ya `variables.json` içindeki `scope: "persistent"` bir değişkene bağlı `when` koşulundan hesaplanır ya da oyun içi olayla (ör. sahneye giriş, parça çalma) motor tarafından kalıcı profile kaydedilir.
- **İki düzeyde yazar kolaylığı:** Basit kipte yazar "bu sahne açıldığında bu görseli aç" kutusunu işaretler; editör arka planda gerekli kilidi veya `persistent` değişkeni otomatik oluşturur. İleri kipte yazar `when` koşulu (`ending_a_seen and trust >= 5`) veya `rowl.set_variables` kullanır.
- **Kilitli görünüm kuralı (K1 §13.3 ile uyumlu):** Her öğede `if_locked: "hidden" | "locked"` alanı bulunur. `locked` seçilirse yazarın verdiği kilit ipucu (`locked_hint`, çevrilebilir `content_id`) ve isteğe bağlı kilitli kapak resmi gösterilir.

### 3.2 Beş ek içerik özelliği

1. **Galeri (`extras/gallery.json`):**
   - Her girdi bir veya birden çok görseli (`variants[]`, aynı sahnenin farklı ifade/ışık çeşitlemeleri) gruplar.
   - Açılma: `when` koşulu ve/veya `unlock_on_scenes[]` (belirtilen sahneye ilk ulaşıldığında otomatik açılır).
   - Oyuncu arayüzünde ızgara görünümü, tam ekran inceleme, yakınlaştırma ve varyantlar arası geçiş sunulur.
   - **Gerçekleşen (iş 130):** görseller `images[]`; koşul ve `always` yoksa öğe, resmi hikâyede görülünce açılır, sahne listesi gerekmez. Yakınlaştırma yok.
2. **Müzik odası (`extras/music-room.json`):**
   - Parça kimliği, ses varlığı (`asset:audio`), ad, sanatçı ve not (`content_id`), başlangıçtan itibaren açılma veya `unlock_on_play: true` (oyunda ilk kez çalındığında otomatik açılır) ile `when` koşulu.
   - Çalma sırasında `rowl-audio` akışlı çözücüyü kullanır; menü müziği duraklatılır, müzik odasından çıkınca menü müziğine dönülür.
   - **Gerçekleşen (iş 130):** `unlock_on_play` yerine olağan kural budur: koşul ve `always` yoksa parça duyulunca açılır. Ayrıntı `faz6-baslangic.md`.
3. **Başarımlar (`extras/achievements.json`):**
   - Kimlik, ad, kilitli ve açık açıklamaları (`content_id`), simge (`asset:image`), `secret: bool` (gizli başarım kilitliyken ayrıntıyı gizler).
   - Açılma: `when` koşulu veya sayılan şey (`progress` ifadesi + `target`, ör. `#sonlar` ile "4 farklı son aç"); ikisi de varsa ikisi de tutmalı.
   - Başarım açıldığında `extra.unlocked` olayı yayınlanır; isteğe bağlı oyun içi bildirim kartı gösterilir.
   - K1 karar 17 gereği, değiştirilmiş kayıt yüklendiğinde o oturumda yeni başarım tetiklenmez.
4. **Açılan sonlar (`extras/endings.json`):**
   - Her son bir kimlik, ad, kısa özet (`content_id`), bağlı sahne kimliği (`scene_id`), isteğe bağlı küçük resim ve sıra numarası taşır.
   - Oyuncu bağlı sahneye ulaştığında (veya `when` koşulu sağlandığında) o son kalıcı profilde açılır; "açılan sonlar" ekranında toplam oran (ör. "2 / 4") ve açılma tarihi gösterilir.
   - İsteğe bağlı olarak açılan bir sondan "son sahneyi tekrar izle" düğmesi verilebilir.
   - **Gerçekleşen (iş 131):** sahne alanı `scene`; sıra numarası yok, dosyadaki sıra geçerlidir. `when` yazılırsa sahneye gelmek tek başına yetmez. Ayrıntı `faz6-baslangic.md`.
5. **Bölüm seçme (`chapters/<bölüm>/chapter.json`):**
   - Yazar her bölüm için `selectable: bool`, `unlock_when` koşulu (boşsa başlangıçtan açık; genelde bir önceki bölümün bitiş `persistent` değişkeni), küçük resim ve `default_vars` (bölümden doğrudan başlanırsa kullanılacak varsayılan `game` değişkenleri) tanımlar.
   - **Tekrar oynama yalıtımı (kritik kural):** Bölüm seçmeden (veya açılan son tekrarından) iki başlatma kipi desteklenir:
     - *Yalıtılmış tekrar:* Geçici değişken haritasıyla açılır; ana kayıt yuvalarına yazılmaz, otomatik kayıt tetiklenmez. Yalnız yazar izin verirse `persistent` kilitler ve okundu bilgisi profile işlenir.
     - *Bu bölümden yeni oyun:* Bölümün `default_vars` değerleriyle yeni bir oturum başlatır; oyuncu isterse yeni bir yuvaya kaydedebilir, eski yuvaların üzerine otomatik yazılmaz.
   - **Gerçekleşen (iş 131):** alan adları `always`, `when`, `values`, `image`. Oyuncu iki düğmeyi de görür: "Yeniden izle" ve "Buradan oyna"; yazar ekranı değiştirip birini kaldırabilir.

### 3.3 Yazar özelleştirir kuralı (K13)

- Eski motordaki koda gömülü menüler ve sabit renkler yeni motorda **yer almaz**.
- Beş ekranın tamamı (`ui/gallery.screen.json`, `ui/music-room.screen.json`, `ui/achievements.screen.json`, `ui/endings.screen.json`, `ui/chapters.screen.json`) `rowl-ui` (K13) düzen ve tema sisteminden çalışır.
- Yeni bir proje açıldığında editör bu ekranlar için hazır şablon dosyaları ve varsayılan `ui/theme.json` stillerini oluşturur (karar 7).
- Yazar editör içinden arka planı, kart yerleşimini, sütun sayısını, kilit simgesini, yazı tipini ve buton metinlerini değiştirebilir; kullanmadığı ekranı başlık menüsünden tek anahtarla gizleyebilir.
- Ekrandaki tüm metinler `content_id` üzerinden `locales/` kataloglarından gelir (K18); koda gömülü dil metni olmaz.

### 3.4 Platform başarımları eşlemesi (K38)

- Her başarım tanımında isteğe bağlı `platform_ids` nesnesi bulunur:
  - `steam`: Steam başarım API adı,
  - `google_play`: Google Play Games Services kimliği,
  - `game_center`: Apple Game Center kimliği.
- **Katman ayrımı (K32):** `rowl-story` ve `rowl-save` mağaza SDK'sı tanımaz. Katman 1'de `AchievementSink` arayüzü (trait) tanımlanır; K38 platform bağlayıcıları (Faz 4) bunu uygular ve `rowl-runtime` bağlar.
- **Çevrimdışı güvenlik:** Başarım önce yerel `player-profile.json` içine yazılır. Platform çağrısı çevrimdışıysa veya hata verirse başarım kimliği `pending_platform_sync` listesinde saklanır; sonraki bağlantıda yeniden denenir.
- **Hile / değiştirilmiş kayıt koruması:** İmzasız veya kurcalanmış kayıt oturumunda (K1 karar 17) platforma başarım bildirimi gönderilmez.
- **Test:** Editördeki "Oyna" kipinde gerçek mağazaya veri gitmez; sahte bağlayıcıyla başarım tetikleme ve sıfırlama denenir.

### 3.5 Modlar ve test (K33, K37)

- Modlar (`yazar.mod`) VFS katmanıyla kendi `extras/` öğelerini ve sonlarını ekleyebilir (kendi ad alanı ön ekiyle).
- Ana oyunun "%100 tamamlandı" ve son sayacı hesabında mod kaynaklı öğeler `source` alanıyla ayrılır; bir mod kaldırılırsa ana oyunun ilerlemesi bozulmaz (K33 §4).
- `rowl-storybot` (K37) bir sona ulaştığında `persistent` değişkenleri koruyarak yeniden başladığı için, birden çok oyun gerektiren ek içerik ve başarım koşullarının ulaşılabilir olup olmadığını otomatik denetleyebilir.

## 4. Veri modeli ve dosya biçimi etkisi (K1)

`docs/design/veri-modeli.md` §3 düzenine uyumlu olarak aşağıdaki dosya etkileri önerilir:

1. **Yeni dosya — `extras/endings.json`:** K1 §3'te `achievements.json`, `gallery.json` ve `music-room.json` listelenmiştir; açılan sonlar için `extras/endings.json` (`"format": "rowl.endings/1"`) eklenir.
2. **Ortak `extras/` şema alanları (`"format": "rowl.<tür>/1"`):** Her girdi kalıcı UUID v7 `id`, yerelleştirme için `content_id` alanları, isteğe bağlı `when` koşulu ve `if_locked: "hidden" | "locked"` taşır.
3. **`chapters/<bölüm>/chapter.json` eki:** Mevcut `id`, `title`, `start_scene`, `order` alanlarına isteğe bağlı `selectable`, `unlock_when`, `default_vars` ve `thumbnail` eklenir.
4. **`player-profile.json` genişlemesi (`rowl-save`):**
   - `persistent_vars`: `persistent` kapsamlı değişkenlerin `{ "<uuid>": değer }` haritası,
   - `unlocked_extras`: Olay/otomatik kilit açmalarının `{ "<uuid>": { "unlocked_at": "..." } }` kaydı,
   - `pending_platform_sync`: Henüz mağazaya iletilmemiş başarım kimlikleri.
5. **Eski projeden göç (`rowl-convert`):** Eski motordaki kullanılmayan boş `unlocks` dizisi yeni profile güvenli biçimde taşınır; eski `chapter_index.json` içindeki bölümler `selectable: false` varsayılanıyla yeni `chapter.json` dosyalarına çevrilir.
6. **Crate sınırı (K32):** Yeni crate açılmaz; veri ve koşul mantığı `rowl-story` ile `rowl-save` içinde, ekranlar `rowl-ui` içinde kalır.

## 5. Hangi fazda yapılır (§10 faz haritası)

K22 envanterinde OY-27/28/29/31 geçmişte Faz 6'ya yazılmıştı; §10 faz haritasıyla uyumlu kademeli plan aşağıdadır:

| Faz | K42 kapsamı | İlgili crate / katman |
|---|---|---|
| **Faz 1 — Çekirdek** | `persistent` değişkenler (`rowl-story`), kalıcı kilit deposu (`rowl-save`), `extras/*.json` ve `chapter.json` ayrıştırma, tekrar oynama yalıtımı, `rowl-storybot` denetimi | `rowl-story`, `rowl-save`, `rowl-storybot`, `rowl-convert` |
| **Faz 2 — Sistemler** | Yazar tarafından özelleştirilebilen 5 varsayılan ekran ve başarım bildirimi (`rowl-ui`), müzik odası ses akışı (`rowl-audio`), yerelleştirme (`rowl-l10n`) | `rowl-ui`, `rowl-audio`, `rowl-l10n` |
| **Faz 3 — Editör** | Editörde Ek İçerik yönetim paneli, tek tıkla kilit değişkeni üretme, ekran şablonu düzenleme, Oyna kipinde kilit testi/sıfırlama | `rowl-editor-core`, `Rowl.Editor.*` |
| **Faz 4 — Çıktı ve platformlar** | Steam, Google Play Games ve Apple Game Center başarım eşleme bağlayıcıları ve kimlik doğrulaması | `rowl-platform`, K38 bağlayıcıları |
| **Faz 5 — Modlar** | Modların kendi ad alanında `extras/` öğesi eklemesi ve ayrılmış tamamlama hesabı | `rowl-vfs`, `rowl-story` |
| **Faz 6 — Cila ve geçiş** | Ek içerik ekranları için ek görsel tema şablonları, vitrin oyununda (K57) uçtan uca doğrulama | Şablonlar, belgeler |

## 6. Açık sorular (Chaple'a) ve kalan listesi

**Chaple'a açık sorular:**
1. **Faz yerleşimi:** K22'de Faz 6 görünen ek içerik ekranlarının çekirdek verisini Faz 1'de, ekranlarını Faz 2'de (K13 ile) ve editör arayüzünü Faz 3'te yapmak onaylanıyor mu? (Öneri: Evet; 1.0 sürümünde eksik kalmaz.)
2. **Bölüm seçme kipi:** Oyuncu bölüm seçerken "yalıtılmış tekrar" ve "buradan yeni oyun" seçeneklerinin ikisini de mi görsün, yoksa yazar proje ayarından birini mi seçsin? (Öneri: Yazar varsayılanı belirler, gerekirse iki düğme açar.)
3. **Başarım bildirimi (toast):** Ekrandaki bildirim kartının düzeni `ui/theme.json` ile mi ayarlansın, yoksa ayrı bir `ui/toast.screen.json` dosyası mı olsun?
4. **Sözlük / ansiklopedi bağlantısı (`<link=…>`, K35):** `docs/design/zengin-metin.md` §1'de anılan `<link=kimlik>` sözlük/ansiklopedi girdileri `extras/glossary.json` olarak K42'ye eklensin mi, yoksa ayrı küçük bir genişletme olarak Faz 2'de mi ele alınsın?

**Kalan listesi:**
- K13 belgesi yazılırken `ui/*.screen.json` şemasının ve ızgara/liste arayüz bileşenlerinin kesinleştirilmesi.
- K38 belgesi yazılırken mağaza başarım eşleme ve çevrimdışı kuyruk sözleşmesinin kesinleştirilmesi.
- `docs/design/veri-modeli.md` §3 listesine `extras/endings.json` ve `player-profile.json` ek alanlarının işlenmesi.
- Uygulama sonrası ölçüm: ek içerik dosyalarının açılış süresi, galeri küçük resim önbellek maliyeti ve profil yazma hızı (**ölçülmedi**; Faz 1–2'de `butceler.md` ile ölçülecek).
