# K57: Vitrin oyunu

- **Durum:** Öneri, Chaple onayı bekliyor (2026-12-06).
- **Tarih:** 2026-12-06
- **Dayandığı kararlar:**
  - K57, K40, K51, K52, K55 ve §7 dikey dilim / §10 faz haritası (`docs/design/faz0-yol-haritasi.md`).
  - K1 veri modeli ve proje düzeni (`docs/design/veri-modeli.md`).
  - K22 mevcut özellik envanteri (`docs/design/ozellik-envanteri.md`).
  - K26 hedef cihaz alt sınırı ve bütçeler (`docs/design/butceler.md`).
  - K31 kod düzeni (`docs/design/kod-duzeni.md`) ve K32 motor modülleri (`docs/design/motor-modulleri.md`).
  - K11 telemetri (`docs/design/telemetri.md`) ve K37 ajan test altyapısı (`docs/design/ajan-test-altyapisi.md`).
  - K10/K36 editör modülleri ve çekirdeği (`docs/design/editor-modulleri.md`, `docs/design/editor-cekirdegi.md`).
  - K7, K25, K33, K34, K35, K46 (`docs/adr/0007-betik.md`, `docs/design/ios-magaza-kisitlari.md`, `docs/design/mod-api.md`, `docs/design/paket-guvenligi.md`, `docs/design/zengin-metin.md`).

## 1. Amaç ve rol ayrımı

Vitrin oyunu, Rowl ile yapılmış kısa ama gerçek kalitede bir örnek oyundur. Motorun çalıştığını kanıtlar, K55 tanıtım malzemelerine kaynak olur ve 1.0.0 sonrası K40 video serisinde kullanılır.

Depoda örneklerin rolleri şöyle ayrılır:
- **`samples/first_light`:** Dönüştürücü ve en küçük çekirdek testi (3 sahnelik başlangıç doğrulaması).
- **`samples/second_signal`:** Küçük altın sözleşme testi (4 sahnelik ses, betik, kayıt, geri sarma doğrulaması).
- **Vitrin oyunu (K57):** Yeni motorun tüm sistemlerini ve editörü gerçek yazar gözüyle sınayan, tanıtımda gösterilebilecek nitelikte örnek oyun.

## 2. Eski motorda bugün ne var

Eski motorda `VP-20` (`docs/design/ozellik-envanteri.md`) altında üç örnek proje bulunur:
- **`samples/first_light/`:** `project.rowlproj`, `Assets/json/full_story_graph.json`, `Assets/fonts/default.ttf`; 3 düğüm, 2 seçenek. `tests/test_demo_first_light.cpp` ile CI'da başsız çalışır.
- **`samples/second_signal/`:** `project.rowlproj`, `golden_project.json`, `Assets/locales/en.json` ve `tr.json`, sentetik sesler (`signal_tone.wav`, `long_signal_60s.wav`); 4 düğüm, Lua değişken/koşul, kamera, geçiş, kaydet/yükle/geri sarma. `tests/test_demo_second_signal.cpp` ve `tests/test_demo_packaged.py` ile doğrulanır.
- **`samples/kayip_tablo/`:** `project.rowlproj`, `README.md`, `CREDITS.md`, `Assets/locales/tr.json`, `Assets/scripts/hoca.lua`; 184 düğüm, 11 seçim, 4 son, yaklaşık 10 dakikalık Türkçe demo. Görselleri Wikimedia Commons'tan kamu malı, müzikleri CC0, yazı tipi `Liberation Sans` (`SIL OFL 1.1`).

Eski örneklerin vitrin oyunu için eksikleri:
- `kayip_tablo` eski düzleştirilmiş `StoryNode` modelinde yazılmıştır (sahne başına dosya, çoklu nesne/katmanlı karakter ve K1 değişken türleri yoktur).
- `kayip_tablo` tek dillidir (`tr`), `tests/` altında otomatik uçtan uca oynatma testi yoktur (`first_light` ve `second_signal` için vardır).
- Galeri, müzik odası, başarım, bölüm seçme (`OY-27`–`OY-31`) ve özelleştirilmiş başlık/duraklatma menüleri (`OY-42`) eski motorda olmadığı için hiçbir örnekte kullanılmamıştır.
- Yazı tipi lisans ve karakter kapsamı denetimi yalnızca eski Python betiğinde (`tests/test_font_license_glyph.py`) vardır; genel varlık lisans denetimi (K51) yoktur.

## 3. Önerilen tasarım

### 3.1 Kuruluş seçenekleri

| Ölçüt | A: Yeni modelle sıfırdan kısa oyun (önerilen) | B: `kayip_tablo` projesini dönüştürüp büyütme | C: `second_signal` projesini büyütme |
|---|---|---|---|
| K1 ve K22 vitrin gücü | Çoklu karakter, katman, `extras/` ve K1 değişkenleri baştan doğal kurulur | Eski 184 düğümün tek karakter yapısını sonradan parçalamak gerekir | Küçük test kimliği ile tanıtım tonu çatışır |
| Dönüştürücü testi | `first_light` + `second_signal` zaten bunu görür | Dönüştürücüye iyi stres testi olur | Fazladan katkı sınırlı |
| K40/K55 tanıtım kalitesi | Video derslerine ve mağaza görsellerine göre sahnelenir | Mevcut kamu malı tablolar hazır | Sentetik ses/görseller vitrinlik değil |
| Bakım yükü | Küçük, odaklı (~25–35 sahne); editörle büyür | 184 düğüm eski mirası taşır | Sürüm kapısı testlerini şişirir |

**Öneri — Seçenek A:** Vitrin oyunu `rowl2/` yeni modeline (K1) göre temizden kurulur. Böylece ilk günden çoklu nesne, katmanlı karakter, türlü değişkenler ve `extras/` üzerine oturur. Eski `samples/kayip_tablo/` bakım modundaki eski motorda kalır; istenirse Faz 1'de dönüştürücü için ek altın test girdisi olarak kullanılır.

### 3.2 Kapsam önerisi

Bu değerler tasarım hedefidir; henüz oyun üretilmediği için süre, sahne yükü ve bellek **ölçülmedi**.
- **Oynama süresi:** Tek koşuda 10–15 dakika; tüm sonları görmek için ~20–25 dakika.
- **Boyut:** 2–3 bölüm (`chapters/`), toplam 25–35 sahne (`*.scene.json`), 3–4 son, 2–3 ana karakter + 1 yan karakter.
- **Diller:** Türkçe (`tr`) ve İngilizce (`en`) tam eşlik; `ED-12` sahte yerel ayar (`qps-ploc`) ile taşma kontrolü.

**Kullanılacak K22 özellikleri (`docs/design/ozellik-envanteri.md`):**
- **Oyuncu arayüzü ve akış:** `OY-01`–`OY-02` (diyalog kutusu, daktilo), `OY-05` (koşullu seçimler), `OY-09`–`OY-13` (otomatik mod, atla, okundu takibi, backlog ekranı), `OY-15`–`OY-17` (geri sarma, kayıt yuvaları ve küçük resim), `OY-20`–`OY-23` (başlık, devam et, duraklatma, tercihler), `OY-41`–`OY-42` (yerelleştirilmiş ve yazar temalı menüler).
- **Ek içerik (K42):** `OY-27`–`OY-31` (galeri, müzik odası, başarımlar, bölüm sınırları, bölüm seçme).
- **Görsel, kamera ve metin:** `OY-43`–`OY-45` (paralakslı arka plan, 4 katmanlı ifadeli karakter), `OY-48`–`OY-52` (kamera yakınlaşma/kaydırma, sarsıntı, sahne geçişleri, flaş/vinyet), `OY-54`–`OY-55` (zengin metin ve şekillendirme; K35 `<font>`, `<link>`, `{değişken}`).
- **Ses:** `OY-03` (karaktere özel blip sesi), `OY-59`–`OY-65` (BGM çapraz geçişi, çok sesli SFX, ortam sesi yatağı, en az 1 DSP filtre, kısa seslendirmede ses bastırma, akışlı uzun müzik).
- **Erişilebilirlik ve girdi:** `OY-33`–`OY-38` (yazı ölçeği, yüksek karşıtlık, azaltılmış hareket, ekran okuyucu etiketleri, klavye/fare + dokunma), `OY-58` (çalışma anı dil değişimi).
- **Hikâye, betik ve mod:** `HK-01`–`HK-03`, `HK-05`–`HK-07` (Luau koşulları ve en az 1 sahne içi küçük mekanik betiği), `HK-12`–`HK-16`, `HK-18` (geri sarmada yan etki koruması), `VP-05`–`VP-06` (K33: 1 küçük örnek mod).

**Motorun özellikle zorlanması gereken noktalar:**
1. **Çoklu nesne ve karakter hiyerarşisi:** Aynı sahnede 2–3 karakter, `parent` bağlı alt nesneler ve katmanlı ifade değişimi.
2. **Duraksız ses ve ortam:** Akışlı müzik + ortam yatağı + blip/SFX aynı anda çalarken `audio.underrun == 0` korunması (K6, K26).
3. **Sürüm güncellemesine dayanıklı kayıt:** `redirects.json` + `trail` yedeği ve geri sarma (`rollback`) sınırlarının gerçek çok bölümlü projede sınanması.
4. **Yazar özelleştirmeli arayüz (K13):** Masaüstü 16:9, dikey/yatay telefon ve web tarayıcı ekranlarında taşmayan `taffy` düzeni, `extras/` ekranları.
5. **Alt sınır cihaz bütçesi (K26):** 3 GB RAM / GLES 3.0 cihazda ≤ 33,3 ms kare süresi ve ≤ 200 MB toplam bellek altında kalmak (**ölçülmedi**).

### 3.3 Konu seçenekleri (karar Chaple'da)

Hikâye kararı Chaple'a aittir; kapsamı karşılayan 3 kısa aday:
- **Seçenek 1 — "Saatçinin Defteri" (Gizem / Dönem Kurgu):** Kayıp bir emanetin izini süren kısa araştırma. İpuçları `list` değişkeninde, karakter güveni `map` sözlüğünde tutulur; `locked` ipuçlu seçimler ve çoklu sonla öne çıkar.
- **Seçenek 2 — "Sessiz Frekans" (Bilimkurgu / Gerilim):** Uzak bir dinleme istasyonunda gece vardiyası. Ortam sesi, `Telephone`/`CaveReverb` DSP filtreleri, kamera sarsıntısı ve gerilimli zamanlama geçişlerini doğal olarak öne çıkarır.
- **Seçenek 3 — "Kâğıt Fenerler" (Günlük Yaşam / Drama):** Küçük bir kasabada mektup ve anı toparlama hikâyesi. Çoklu karakter diyalogları, mektuplarda `<font>`/`<link>` zengin metni, gün-gece müzik geçişleri ve galeri/bölüm seçme akışını sergiler.

### 3.4 Varlık lisansı ve kökeni (K51)

- **İzinli lisanslar:** `faz0-yol-haritasi.md` §2.4 ile uyumlu olarak yalnız `CC0`, kamu malı (`Public domain`), `MIT`, `Apache-2.0`, `OFL-1.1` (yazı tipi) gibi ticari dağıtıma açık varlıklar kullanılır. `GPL`, `LGPL`, ticari olmayan (`NC`) ve türev yasak (`ND`) varlıklar kabul edilmez.
- **Şeffaf kayıt:** Vitrin oyunu K40 video serisinde kaynaklarıyla inceleneceği için her görsel, ses ve yazı tipinin kaynağı, sahibi, bağlantısı ve lisansı proje içindeki `CREDITS.md` dosyasında yer alır.
- **K51 otomatik denetim:** Eski `tests/test_font_license_glyph.py` yaklaşımı `rowl2/` içine genellenir; dışa aktarmada lisanssız ya da eksik kayıtlı varlık varsa paketleme uyarır/durur.
- **K46 koruma ayarı:** Vitrin oyunu açık örnek olarak dağıtılacağı için varsayılan olarak karıştırma (`chacha20`) kapalı tutulur; K46 yalnızca paketleme testlerinde doğrulanır.

## 4. Veri modeli ve dosya biçimi etkisi

Vitrin oyunu K1 şemasına (`docs/design/veri-modeli.md`) yeni bir alan eklemez; K1'in tüm dosya türlerini gerçek projede bir arada kullanan ilk referans olur:
- `project.rowl.json`, `redirects.json`, `variables.json` (`bool`, `int`, `string`, `list`, `map`, `persistent`).
- `chapters/<bölüm>/{chapter.json, *.scene.json}` ve `characters/*.character.json` (çoklu ifade/katman).
- `styles/*.style.json`, `ui/{title.screen.json, theme.json}`, `extras/{achievements.json, gallery.json, music-room.json}`.
- `scripts/*.luau`, `locales/{tr.json, en.json}`, `assets/`, `.rowl-editor/layout.json`.

Dönüştürücü ve K1 §13.2 kayıt kurtarma kuralını kanıtlamak için vitrin oyununun bir güncelleme testi sürümü (`redirects.json` ile silinmiş sahneyi yönlendiren küçük test yaması) ayrıca test paketinde tutulabilir.

## 5. Fazlara göre teslim planı (§10'a uygun)

| Faz | Vitrin oyunu dilimi | Doğruladığı kapı |
|---|---|---|
| **Faz 0** | Konu onayı + dikey dilim (`faz0-yol-haritasi.md` §7: 1 sahne, 2 karakter, diyalog, seçim, müzik, kaydet/yükle, 1 Luau betiği) | Linux ve Android'de ilk kare, editörden 1 alan düzenleme, `rowl-storybot` geçişi |
| **Faz 1 — Çekirdek** | İlk 3–5 sahnelik başsız iskelet (`variables.json`, koşullar, çoklu son dalları, `redirects` yedeği) | `rowl-storybot` tam kapsam + `save/load/fallback` testleri |
| **Faz 2 — Sistemler** | Oyunun oynanabilir tam sürümü (görsel, katmanlı karakter, ses/karıştırıcı, tema, `extras/`, EN/TR, erişilebilirlik) | Linux, Android ve web'de K22 oyuncu eşitliği ve K26 bütçe ölçümü |
| **Faz 3 — Editör** | Oyunun yeni editör içinde düzenlenip cilalanması; 1 ek sahne/bölümün editörden yazılması | Editörde gerçek yazar iş akışı + K52 erken yazar denemesi referansı |
| **Faz 4 — Çıktı ve platformlar** | 5 platformda (Linux, Windows, macOS, Android, iOS) + web'de imzalı paketler (`.rowlpkg` v2, K34) | Mağaza/imzalama ve platform dosya erişimi (K38) kanıtı |
| **Faz 5 — Modlar** | Vitrin oyunu için 1 örnek içerik/betik modu (`.rowlmod`, K33) ve 1 WASM eklentisi (K8) | Tüm platformlarda mod çözümleme ve iOS "yalnız veri" kuralı (K25) |
| **Faz 6 — Cila ve geçiş** | Son cila, erişilebilirlik denetimi, K55 fragman/ekran görüntüleri ve 1.0.0 sonrası K40 video serisi | Chaple son onayı + tanıtım/öğretim yayını |

## 6. Hikâye botu (K37) ve telemetri (K11) ile test planı

- **Hikâye botu (`rowl-storybot`, K37):**
  - Her sahne değişikliğinde CI'da ve editörde arka planda koşar; 3–4 sonun tamamına ve `persistent` değişkenlerle ikinci oyunda açılan `extras/` girdilerine ulaşıldığını doğrular (`exhaustive: true`).
  - Hem `if_false: hidden` hem `locked` seçenekleri sınar; hiçbir sahnede `choice.all_false` oluşmadığını garanti eder.
  - Botun en kısa yolları `rowl-runtime` başsız oynatıcıda sanal saatle oynatılır; her sahnenin ilk karesi `rowl_view_snapshot` ile altın kare (`tests/golden/frames/vitrin/`) olarak saklanır (tolerans: en büyük kanal farkı ≤ 8, > 2 farklı piksel ≤ %0,1).
- **Telemetri (`rowl-telemetry`, K11) ve bütçe doğrulaması (K26):**
  - Başsız ve cihazlı koşularda `scene.enter`, `frame.stats`, `asset.load`, `audio.start`, `audio.underrun`, `script.slow`, `save.write`, `save.fallback` ve `error`/`warn` olayları toplanır.
  - `rowl-telemetry-cli` (SQLite + MCP) sorgularıyla K26 bütçeleri denetlenir (ör. `audio.underrun == 0`, sahne geçiş süresi, kare p99).
  - Ajan incelemesinde dosya karıştırılmaz; `storybot.run`, `play.path`, `frame.snapshot`, `golden.compare` ve `telemetry.query` MCP araçları kullanılır.
- **Mevcut durum:** Vitrin oyunu henüz üretilmediği için bu testler ve K26 cihaz ölçümleri **ölçülmedi**.

## 7. Açık sorular ve Kalan listesi

### Açık sorular (Chaple'a)
1. **Konu seçimi:** Bölüm 3.3'teki 3 seçenekten hangisi tercih edilir (veya başka bir konu mu)?
2. **Ana yazım dili:** Oyun önce Türkçe yazılıp İngilizceye mi çevrilsin, yoksa çift dilli eş zamanlı mı yazılacak?
3. **Varlık üretimi:** Tüm görsel/sesler kamu malı/CC0 mı derlenecek, yoksa özel üretim/yapay zekâ varlığı kullanılacak mı (K47 Steam beyanı nedeniyle)?
4. **Başlangıç şablonu:** Vitrin oyunu editörde doğrudan "başlangıç şablonu" da olsun mu, yoksa şablon olarak daha sade ayrı bir örnek mi verilsin (K40, K45)?
5. **`samples/kayip_tablo` konumu:** Eski motorda bakım örneği olarak mı kalsın, yoksa dönüştürücü stres testi olarak yeni depoya da aktarılsın mı?

### Kalan listesi
- Chaple'ın konu, dil ve varlık kaynağı kararlarının alınması (Faz 0).
- Dikey dilim sahnesinin kurulup Linux ve Android'de `rowl-storybot` ve K11 telemetrisiyle ölçülmesi (Faz 0 çıkışı).
- K13, K14, K16, K17, K18, K42 ve K51 tasarım belgeleri yazıldıkça vitrin oyunu özellik listesinin ve lisans denetiminin güncellenmesi.
- Faz 1–6 dilimlerinin her faz çıkış ölçütünde gerçek cihazlarda doğrulanması (orta Android ve alt sınır 3 GB / GLES 3.0 cihaz dahil).
