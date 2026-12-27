# K22 — Eski motor + editör özellik envanteri

- **Durum:** **Kabul edildi (Chaple, 2026-12-06)**; satır satır doğrulandı. Eski kod ve belgeler bir Sonnet ajanıyla tarandı; şef örnekleme yaparak doğruladı (2026-11-29).
  - Doğrulanan iddialar: `condition` bileşenini motor işlemiyor; `parity_presenter` hiçbir yerden çağrılmıyor; oyun kumandası kodu yok.
  - **Satır satır doğrulama (2026-12-06):**
    - Kontrol edilen: 6 bölümün 181 tablo satırı (§7 özeti satır sayımına göre düzeltildi: önce 183 / kısmi 37 yazıyordu). İşçi modeller (9router/bedava) her satırın kanıt dosyasını açıp durum ve iddiayı kodla karşılaştırdı.
    - Şef örneklemesi: rastgele 6 "doğru" satır yerinde doğrulandı, hepsi tuttu.
    - İtiraz edilen 6 satırın şef incelemesi:
      - **PL-08:** kanıt satırı kaymış, düzeltildi.
      - **PL-11, ED-02:** işçi yanıldı; tablo zaten "kısmi" diyor ve doğru.
      - **ED-03:** işçi "ters seçim yok" dedi; `EditorSelectionCoordinator.InvertNodeSelection` ve testi var, tablo doğru.
      - **GT-01:** ses telemetrisi var (tabloda yazılı), genel olay telemetrisi yok; "yalnız belgede" korunur.
    - Faz sonu kontrollerinde bu liste esas alınır.
- **Tarih:** 2026-11-29 (taranan kod: `cd899fb` + Faz 0 dalı)
- **Kural:** Yeni motorda hiçbir özellik sessizce kaybolmaz. Bir özellik bilerek bırakılacaksa burada "bırakıldı + neden" yazılır.

## 0. Bu envanterden çıkan yeni kararlar
"Yeni motorda karşılığı belirsiz kalanlar" (§8) için yol haritasına yeni K satırları açıldı:
- **K42 Ek içerik ve kilit açma:** galeri, müzik odası, başarımlar, açılan sonlar, bölüm seçme ekranı. Yazar tanımı (`extras/`) + kilit açma modeli (`persistent` değişkenler).
- **K43 Görsel (blok) betik:** Kod bilmeyen yazar için Luau'ya derlenen blok editörü.
- **K44 Oyun mekaniği genişletmeleri:** zamanlı seçim, noktala-tıkla, mini oyunlar. Yerleşik mi, mod mu?
- **K45 Editörde yapay zekâ yardımcısı + öğreticiler ve başlangıç şablonları.**
- Gölgelendirici, art-işlem ve parçacık **K4 kapsamına** eklendi.
- `condition` bileşeni K1'de zaten kaldırıldı; yerini `when` aldı (veri-modeli §5).
- Varlık mağazası §12 (iş modeli) + K33 + K38 altında.

Okuma kılavuzu:
- **Durum:** `tam` = kodda var ve teste/kapıya bağlı; `kısmi` = bir kısmı var (hangi kısmı eksik, "Kısaca" sütununda yazılı); `yalnız belgede` = belgede/README yol haritasında geçiyor ya da kod yalnız tablo/yer tutucu, kullanıcıya dönük karşılığı yok.
- **Kanıt:** `dosya:satır` kod, `belge` = yalnız belge. Yollar repo köküne göredir (`engine/src/...`, `editor/...`, `docs/...`).
- **Faz:** 1 çekirdek, 2 sistemler, 3 editör, 4 çıktı/platform, 5 mod, 6 cila.
- Belgeler kodla çeliştiğinde **kod** esas alındı; çelişkiler en sonda ("Belge–kod çelişkileri").

## 1. Oyuncu (oyun içi)

| Özellik | Kısaca ne yapar | Kanıt | Durum | Yeni motorda yeri | Faz |
|---|---|---|---|---|---|
| OY-01 Diyalog kutusu | Konuşmacı adı + metin; konum, boyut, ölçek, renk, yazı tipi, opaklık, kenarlık, köşe, özel kutu dokusu | `engine/src/core/engine.cpp:1123-1200,1336`; `editor/ViewModels/Components/DialogueComponentViewModel.cs` | tam | K13 | 2 |
| OY-02 Daktilo metin açılışı | Harf harf açılır; tıkla/Enter ile tamamlanır; hız çarpanı | `engine.cpp:538-600`; `docs/TEXT_SHAPING_PIPELINE_CONTRACT.md` §4 | tam | K5 | 2 |
| OY-03 Seslendirme "blip" sesi | Her N harfte kısa ses (perde, varyans, kadans, noktalama atla, kanal, ses düzeyi) | `engine/src/audio/audio_engine.cpp:2259`; `c_api.h:1141-1187`; `engine.cpp:3644` | tam | K6 | 2 |
| OY-04 Gerçek seslendirme kaydı | Satıra bağlı ses dosyası çalma, süresine göre otomatik ilerleme | kodda alan yok (`voice_clip` benzeri anahtar yok); `docs/SAVE_SLOTS_AND_SEMANTIC_INPUT.md`, `PLAYER_STATE_MACHINE_AND_DRIVERS.md` §2 "voice length no native query"; `PLAYER_RELEASE_PARITY.md` "Voice replay absent" | yalnız belgede | K6 + K13 | 2 |
| OY-05 Seçimler | Seçenek düğmeleri; koşullu devre dışı (Lua ifadesi); kararlı `option_id`; renk/boyut/kenarlık/yazı tipi/`normal_image` | `engine.cpp:1359-1392`; `c_api_story.cpp:505` | tam | K13 | 2 |
| OY-06 Seçim stili (editör alanları) | Editörde hover/pressed/disabled görsel, `layout`, `title`, `anchor`, `style_preset` alanları var ama motor okumuyor (yalnız `normal_image`) | `editor/ViewModels/Components/ChoiceComponentViewModel.cs:32-56,102-103,170`; `engine.cpp:1376-1389` | kısmi | K13 + K9/K10 | 2 |
| OY-07 Seçim varken ilerletmeme | Boşluk/Enter/tıklama seçim açıkken ilerletmez, yalnız seçenek yanıtlar | `engine.cpp:612-635`; `tests/test_choice_input_guard.cpp` | tam | K17 | 2 |
| OY-08 Düğüm başına otomatik ilerleme | `auto_advance` + gecikme (0–60 sn), duraklatmada donar | `engine.cpp:437,1159-1160`; `tests/test_autoadvance_freeze.cpp` | tam | K13 | 2 |
| OY-09 Genel Otomatik mod | Oyuncu "Auto" düğmesi: satır uzunluğu/ses süresine göre bekle, seçimde dur | `editor/Services/AutoPlayDriver.cs`; native oyuncuda yok (`docs/PLAYER_RELEASE_PARITY.md`) | kısmi | K13 + K17 | 2 |
| OY-10 Atla (skip) | Yalnız okunmuşları atla / hepsini atla; seçimde dur | `editor/Services/SkipDriver.cs`, `SkipGate.cs`, `PlayerProfileAutoSkipGate.cs`; native yok | kısmi | K13 + K17 | 2 |
| OY-11 Okundu takibi | Her diyalog `content_id` ile okundu işaretlenir; profile yazılır (üst sınır 1.000.000) | `engine.cpp:2626`; `engine/src/state/player_profile.cpp`; `docs/DATA_FORMATS_AND_MIGRATION.md` §9 | tam | K1 | 2 |
| OY-12 Geçmiş (backlog) verisi | Sınırlı diyalog geçmişi, C API JSON'u; kayda yazılır | `c_api.h:1203-1209`; `engine/src/state/game_state.cpp` (`dialogue_history`) | tam | K1 | 1 |
| OY-13 Geçmiş (backlog) ekranı | Kaydırmalı konuşmacı/metin listesi. Editör oyuncusunda var; dışa aktarılan native oyuncuda yok (sunum yardımcısı `parity_presenter` yazılmış ama hiçbir yere bağlı değil, yalnız testte) | `editor/Views/Player/PlayerBacklogView.axaml.cs`; `engine/src/core/engine_parity_presenter.cpp:82` (çağıran yok); `tests/test_p1_parity_presenter.cpp` | kısmi | K13 | 2 |
| OY-14 Sesli geçmiş tekrarı | Backlog'dan satırın sesini yeniden çalma | `docs/PLAYER_RELEASE_PARITY.md` "absent from both surfaces"; kod yok | yalnız belgede | K13 + K6 | 6 |
| OY-15 Geri sarma (rewind) | Bir adım geri (Backspace/Z); yan etkiler yeniden çalışmaz. RAM zinciri budanmaz (KI-07) | `engine.cpp:3190`; `engine/src/state/session_persistence.cpp:39`; `KNOWN_ISSUES.md` KI-07 | tam | K1 | 1 |
| OY-16 Kayıt yuvaları | Yuva 0–99, sürümlü v3 JSON, atomik `.tmp`→rename yazım, 4 MiB okuma sınırı, v1/v2 uyumu, bozuk dosya reddi | `engine.cpp:2870,2921`; `engine/src/state/save_durability.cpp:36`; `docs/DATA_FORMATS_AND_MIGRATION.md` §2 | tam | K1 | 1 |
| OY-17 Yuva üst verisi | Tarih, oynama süresi, bölüm, özet, 320 px küçük resim (kayda yazılır, ekranda gösterilir) | `engine/src/state/save_metadata.cpp`; `c_api.h:1260`; `docs/SAVE_SLOTS_AND_SEMANTIC_INPUT.md` §1-2 | tam | K1 + K13 | 2 |
| OY-18 Yuva sayfalama | Editör oyuncusu 12'li sayfa/100 yuva; native menü yalnız yuva 0–9 | `editor/ViewModels/Player/PlayerSaveSlotsViewModel.cs`; `engine/include/rowl/core/pause_menu.hpp` (`kPauseMenuQuickSlotMax = 9`); `docs/PLAYER_RELEASE_PARITY.md` | kısmi | K13 | 2 |
| OY-18b Proje yuva sayısı ayarı | Editörde "yuva sayısı" (1–100) ayarı `project.rowlproj`'a yazılır ve editör panelini boyar; motor `save_slot_count` anahtarını okumuyor, native menü hep 0–9 | `editor/ViewModels/SaveSlotsViewModel.cs:29`; `SettingsViewModel.cs:121`; `grep save_slot_count engine/src` boş | kısmi | K1 + K13 | 2 |
| OY-19 Hızlı kayıt/yükleme | F5/F9, 0–9 ile yuva seç, `--slot` | `engine.cpp:3146`; `engine/src/render/window_input.cpp:64-78` | tam | K17 | 2 |
| OY-20 Başlık ekranı | Yeni Oyun / Devam Et / Oyunu Yükle / Tercihler / Çıkış (iki adımlı onay) | `engine/src/core/engine_title_menu.cpp:110,299-326`; `editor/Views/Player/TitleScreenView.axaml.cs` | tam | K13 | 2 |
| OY-21 Devam Et | En yeni geçerli kaydı (`saved_at`) yükler; bozuk/boş yuvayı atlar | `engine_title_menu.cpp:158-193`; `docs/PLAYER_GUIDE.md` | tam | K1 + K13 | 2 |
| OY-22 Duraklatma menüsü | Devam, Kaydet, Yükle, ses/metin hızı, Ana Menü, Çıkış (iki adımlı onay); hikâye duraklar | `engine/src/core/engine_pause_menu.cpp:208-217`; `engine/src/render/window_pause_overlay.cpp` | tam | K13 | 2 |
| OY-23 Tercihler menüsü | Native: ana/müzik/SFX/seslendirme sesi + metin hızı. Editör oyuncusu ayrıca: dil, ortam/arayüz sesi, otomatik gecikme/kip, atlama kipi, yazı boyutu, yüksek karşıtlık, azaltılmış hareket | `engine_title_menu.cpp:284-295`; `editor/Views/Player/PlayerPreferencesView.axaml` | kısmi | K13 + K17 | 2 |
| OY-24 Oyuncu profili | `player-profile.json` v1: dil, okunanlar, sesler, hız, erişilebilirlik, atlama kipi, karışım eğrisi, SFX havuzu; atomik yazım, 2 sn gecikmeli, bozuk dosya karantinası, ileri sürüm salt-okunur | `engine/src/state/player_profile.cpp:7,255`; `c_api.h:251-287`; `docs/DATA_FORMATS_AND_MIGRATION.md` §9 | tam | K1 | 1 |
| OY-25 Profil → oyuncuya uygulama | Açılışta sesler/hız/erişilebilirlik/dil uygulanır; otomatik gecikme/otomatik mod/atlama kipi native'de uygulanmaz | `engine/src/player/main.cpp:159-190`; `docs/PLAYER_GUIDE.md` §3 | kısmi | K1 + K13 | 2 |
| OY-26 Oyun kimliği + veri dizini | `rowl/game.json` UUID; türetilmiş UUIDv5 yedeği; kayıt/profil oyuna göre ayrı dizinde; eski kayıtlar kopyalanır | `engine/src/platform/game_identity.cpp:23`; `engine/src/state/game_data_layout.cpp:39`; `user_data_directories.cpp:34` | tam | K1 + K38 | 1 |
| OY-27 Galeri (CG) | Görsel kilit açma/galeri ekranı | kodda yok; profilde yalnız ayrılmış `unlocks` dizisi; `docs/PRODUCTIZATION_BASELINE.md` "Missing"; README Roadmap | yalnız belgede | K42 (ana) + K13 + K1 | 6 |
| OY-28 Müzik odası | Açılan parçaları dinleme | aynı (kod yok) | yalnız belgede | K42 (ana) + K13 + K6 | 6 |
| OY-29 Başarımlar | Başarım tanımı/kilit açma/ekran | aynı (kod yok) | yalnız belgede | K42 (ana) + K13 + K1 | 6 |
| OY-30 Bölümler (çalışma zamanı) | Düğüme `chapter_id`; kayıt/backlog/ilerleme sınırı; bölüm dosyası tembel yükleme/boşaltma; bölüm sınırı sorgusu | `engine/src/core/chapter_loader.cpp:490`; `c_api.h:1564-1583`; `docs/PREFETCH_AND_CHAPTERS_CONTRACT.md` | tam | K1 + K14 | 2 |
| OY-31 Bölüm seçme ekranı | Oyuncunun bölüm listesinden girmesi | kodda ve belgede yok (yalnız veri var) | yalnız belgede | K42 + K13 | 6 |
| OY-32 Varlık önyükleme (prefetch) | Bölüm varlıklarını bütçeli (32 MiB, en çok 128) ve zaman dilimli (4 ms) yükler | `engine/src/core/prefetch.cpp:215`; `c_api.h:1593-1601` | tam | K14 | 2 |
| OY-33 Yazı ölçeği | 1.0 / 1.25 / 1.5 | `engine/src/c_api_accessibility.cpp`; `docs/ACCESSIBILITY_AND_FONT_VALIDATION_CONTRACT.md` | tam | K17 | 2 |
| OY-34 Yüksek karşıtlık | Harf çevresine koyu hale | aynı | tam | K17 | 2 |
| OY-35 Azaltılmış hareket | Kamera sarsıntısını ve ekran flaşını kapatır | `engine/src/render/camera2d.cpp`; `c_api_render.cpp` | tam | K17 | 2 |
| OY-36 Ekran okuyucu / altyazı konumu / ışığa duyarlılık sertifikası | Kapsam dışı ilan edilmiş (ama yerelleştirme kataloğunda `alt_text` alanı var, okuyucu yok) | `docs/ACCESSIBILITY_AND_FONT_VALIDATION_CONTRACT.md` §5 | yalnız belgede | K17 | 6 (Chaple, 2026-12-12: kapsam dışı değil, Faz 6'da yapılır) |
| OY-37 Klavye + fare girdisi | Boşluk/Enter/tık ilerler; Esc/P duraklat; yön tuşları menü; Backspace/Z geri | `engine/src/render/window_input.cpp:32-78` | tam | K17 | 2 |
| OY-38 Dokunma girdisi | Dokun = ilerle, kaydırma = ileri/geri; Android'de bir gerçek cihazda denendi (2026-10-23) | `engine/src/platform/mobile_input.cpp:14`; `window_input.cpp:178-212`; `docs/PLATFORM_SUPPORT.md` | kısmi | K17 | 4 |
| OY-39 Oyun kumandası | `PlayerInputMapper`'da konumsal tuş tablosu (Güney=ilerle vb.) var; ne native ne editör görünümü bağlıyor, SDL gamepad kodu yok | `editor/Services/PlayerInputMapper.cs`; `grep gamepad engine/` boş | yalnız belgede | K17 | 4 |
| OY-40 Tuş yeniden atama | `PlayerInputBindings` ile kod düzeyinde; arayüz yok ("Boundaries: remapping UI later") | `editor/Services/PlayerInputMapper.cs`; `docs/PLAYER_SHELL_AND_SCREENS.md` §3 | kısmi | K17 | 6 |
| OY-41 Menü metinleri / yerelleştirme | Native başlık/duraklatma/tercih metinleri koda gömülü, aksansız Türkçe ("Yeni Oyun", "Cikis"); yerelleştirilmiyor. Editör oyuncusu `editor.*.json` ile çevrilir | `engine_title_menu.cpp:299-326`; `engine_pause_menu.cpp:208-217` | kısmi | K13 + K18 | 2 |
| OY-42 Oyuncu arayüzünü özelleştirme (tema/kaplama) | Diyalog kutusu ve seçim düğmesi görünümü bileşen alanlarında yazar-ayarlı; başlık/duraklatma/tercih menüleri sabit koyu tema, yazar değiştiremez; "stil ön ayarı" (Neon) yalnız editör | `window_pause_overlay.cpp`; `ChoiceComponentViewModel.cs:32` | kısmi | K13 | 6 |
| OY-43 Arka plan | Doku, konum, ölçek, dönüş, opaklık, paralaks X/Y | `engine.cpp:931,1228-1250` | tam | K4 | 2 |
| OY-44 Karakter (tek sprite) | Konum, ölçek (X/Y), dönüş, opaklık, en-boy kilidi | `engine.cpp:1251-1335` | tam | K4 | 2 |
| OY-45 Karakter katmanları | 4 sabit yuva (gövde<yüz<kıyafet<aksesuar), ifade ön ayarı (editörde yazar zamanı çözülür), eski `sprite` uyumu | `engine/src/scene/character_layers.cpp:119`; `docs/CHARACTER_LAYERS_CONTRACT.md` | tam | K4 + K1 | 2 |
| OY-46 Karakter efektleri | Tween, konuşan vurgusu, dudak senkronu, ifade harmanı — yalnız C API'de; bileşen alanı ve editör arayüzü yok | `engine/src/c_api_character_fx.cpp`; `c_api.h:1064-1097`; editörde kullanan yok | kısmi | K16 | 2 |
| OY-47 Sprite sayfası animasyonu | `sheet_cols/rows/fps/loop/start` ile kare animasyonu; editör alanı yok | `engine.cpp:1265-1290`; `c_api.h:1645` | kısmi | K16 | 2 |
| OY-48 Kamera | Konum, yakınlaştırma, 5 yumuşatma eğrisi, süreler, sıfırlama | `engine/src/render/camera2d.cpp:54`; `engine.cpp:1419` | tam | K4 + K16 | 2 |
| OY-49 Kamera sarsıntısı | Ön ayarlar (Subtle/Earthquake/Explosion/Heartbeat) + özel profil (yoğunluk, süre, frekans, sönüm, yön) | `camera2d.cpp:150`; `c_api.h:1501-1512` | tam | K16 | 2 |
| OY-50 Kamera dönüşü | Alan var ama bilinçli no-op (hiçbir pikseli etkilemez, ABI için duruyor; editörde kapalı) | `docs/DATA_FORMATS_AND_MIGRATION.md` §8; `camera2d.cpp` | yalnız belgede | K4 | 6 |
| OY-51 Sahne geçişleri | 13 tür: crossfade, siyah/beyaz/renk solma, silme (sol/sağ), dissolve, itme (4 yön), iris içeri/dışarı | `engine/src/render/transition_manager.cpp:71-91`; `c_api.h:1445,1643` | tam | K16 | 2 |
| OY-52 Ekran efektleri | Flaş (renk, süre, yoğunluk), renk tonu, vinyet (yoğunluk, yarıçap, renk) | `engine/src/render/window.cpp:620,658,693`; `TransitionComponentViewModel.cs` | tam | K4 + K16 | 2 |
| OY-53 Genel gölgelendirici/art-işlem/parçacık | Genel materyal/efekt hattı, parçacık | `docs/PRODUCTIZATION_BASELINE.md` "Missing (Phase 9)"; kod yok | yalnız belgede | K4 | 6 |
| OY-54 Zengin metin: işlenenler | `<color>`, `<size>`, `<br>`, `<speed>`, `<pause>` ayrıştırılır ve çizilir/zamanlanır; bozuk etiket düz metin + uyarı; 256 KiB sınırı | `engine/src/text/markup_parser.cpp:1011`; `engine/src/render/font_renderer.cpp:394,417`; `docs/RICH_TEXT_MARKUP_CONTRACT.md` | tam | K35 | 2 |
| OY-54b Zengin metin: yalnız ayrıştırılanlar | `<b>`, `<i>`, `<u>`, `<shake>`, `<wave>` ayrıştırılıp token akışına yazılıyor ama çizim kodunda kalın/italik/altı çizgi/titreme/dalga karşılığı yok (yalnız renk ve boyut okunuyor) | `markup_parser.hpp` (alanlar var); `font_renderer.cpp:394-420` (okuyan yok); `grep style.bold engine/src` boş | kısmi | K35 | 2 |
| OY-55 Metin şekillendirme | HarfBuzz + FriBidi + libunibreak + FreeType: RTL, birleşik işaret, emoji ZWJ, CJK satır kırma; yoksa stb_truetype yedeği (BiDi/ligatür yok) | `engine/src/text/text_shaper.cpp:305`; `docs/TEXT_SHAPING_PIPELINE_CONTRACT.md` | tam | K5 | 2 |
| OY-56 GPU metin (MSDF) | İsteğe bağlı Vulkan/SPIR-V MSDF; yalnız Linux; kapalıyken CPU yedek | `engine/src/render/msdf_renderer.cpp:13`; `window_msdf_shaped.cpp`; `docs/PLATFORM_SUPPORT.md` "Renderer rule" | kısmi | K4 + K5 | 4 |
| OY-57 Yazı tipi çözümleme | Proje yazı tipi, sistem yazı tipi yedeği (Linux/Android), `.ttc` yüzleri, lisans/glif kapısı | `engine/src/render/window_font_resolve.cpp`; `tests/test_font_license_glyph.py` | tam | K5 | 2 |
| OY-58 Yerelleştirme (çalışma zamanı) | Manifest dilleri, `content_id → {speaker,text,alt_text}` katalogları, BCP 47 yedek zinciri, çoğul tabloları, `SetLocale`; bozuk satır atlanır | `engine/src/i18n/localization_manager.cpp:95,324`; `c_api.h:736-754` | tam | K18 | 2 |
| OY-59 Ses: BGM geçişleri | instant / fade / crossfade, süre, proje varsayılanı | `audio_engine.cpp:622`; `c_api.h:674` | tam | K6 | 2 |
| OY-60 Ses: SFX | Çok sesli havuz 1–16 (en eskiyi çal), arayüz sesi ayrı | `docs/AUDIO_MIXER_CONTRACT.md` §2; `audio_engine.cpp` | tam | K6 | 2 |
| OY-61 Ses karıştırıcı (mixer) | Master/BGM/ses/SFX/ortam/arayüz veriyolları, doğrusal/eşit-güç eğri. Oyuncu profili + C API'de; yazar Audio bileşeninde ortam yatağı yok | `engine/include/rowl/audio/stream_mixer.hpp`; `c_api.h:946-1003`; `AudioComponentViewModel.cs` (ortam yok) | kısmi | K6 | 2 |
| OY-62 Ortam yatağı (ambience) | İki yatak + yataklar arası çapraz geçiş; yalnız C API (hikâye bileşeni yok) | `c_api.h:993-999`; `docs/AUDIO_MIXER_CONTRACT.md` §4 | kısmi | K6 | 2 |
| OY-63 DSP filtreleri | Normal / CaveReverb / Telephone / UnderwaterLowPass (PCM üzerinde) | `audio_engine.cpp:743`; `audio_engine.hpp:40-42` | tam | K6 | 2 |
| OY-64 Ses bastırma (ducking) | Seslendirme sırasında BGM kısılır | `audio_engine.cpp:344`; `c_api.h:1102` | tam | K6 | 2 |
| OY-65 Uzun ses akışı | 64 MiB eşiğini aşan BGM OGG'den akıtılır; kısa sesler tam çözülür | `engine/src/audio/ogg_stream_source.cpp`; `docs/AUDIO_STREAMING_CONTRACT.md`, `LONG_AUDIO_CONTRACT.md` | tam | K6 | 2 |
| OY-66 Ses cihazı dayanıklılığı | Cihaz düşüp gelince akışlar yeniden kurulur; odak kaybında askıya alma; cihaz yok = hata değil | `audio_engine.cpp:709,1801`; `tests/test_audio_device_recovery.cpp` | tam | K6 + K38 | 2 |
| OY-67 Ses ölçümü | Kanal tepe/RMS, spektrum, BGM pompa süresi, düşen blok sayısı | `c_api.h:1130-1136,1000,1187`; `audio_engine.cpp:2251` | tam | K37 | 2 |
| OY-68 Video / sinematik kesit | Oyun içi video oynatma | kodda ve belgede yok (yeni karar K15) | yalnız belgede | K15 | 6 |
| OY-69 Oyuncu çökme günlüğü | `crash-logs/crash-<pid>-<n>.log`; sinyal-güvenli yazım; yalnız POSIX, Windows'ta boş saplama | `engine/src/platform/crash_handler.cpp:3-13`; `docs/CRASH_LOG_CONTRACT.md` | kısmi | K11 + K38 | 4 |
| OY-70 Oyuncu komut satırı | `--project --story --width --height --title --title-state --slot --no-vsync --print-game-identity` + CI smoke bayrakları | `engine/src/player/main.cpp:286-303,371`; `docs/PLAYER_GUIDE.md` §3 | tam | K38 | 4 |
| OY-71 Tam ekran / pencere ayarı | Pencere yeniden boyutlanır (en-boy koruyucu); oyuncu içinde tam ekran anahtarı yok (editörde F11 yalnız editör penceresi) | `engine/src/render/aspect_guardian.cpp`; `window.cpp:268`; `grep fullscreen engine/` boş | kısmi | K38 + K13 | 4 |

## 2. Hikâye / betik

| Özellik | Kısaca ne yapar | Kanıt | Durum | Yeni motorda yeri | Faz |
|---|---|---|---|---|---|
| HK-01 Hikâye grafiği | Düğüm + kenar + başlangıç düğümü; dallanma, çoklu son; v1–v5 okunur, v4/v5 yazılır; v1/v2 yapıları yukarı göçer | `engine/src/core/story_graph_parser.cpp:75`; `editor/Services/StoryGraphLoaderService.cs`, `StoryGraphSerializer.cs`; `docs/DATA_FORMATS_AND_MIGRATION.md` §1 | tam | K1 | 1 |
| HK-02 Nesne + bileşen modeli | Düğümün içinde nesneler (`id,name,is_active`), onların içinde bileşenler (`type,id,enabled,data`) | `engine/src/scene/game_object.cpp`; `component.cpp`; `tests/test_game_object_component_system.cpp` | tam | K1 | 1 |
| HK-03 Bileşen türleri | `dialogue`, `background`, `character`, `audio`, `choice`, `variable`, `condition`, `script`, `camera`, `transition` (+ eski takma adlar `speaker`, `dialogue_box`, `screen_fx`, `visual_fx`) | `editor/ViewModels/Components/ComponentRegistry.cs:13-24`; `engine.cpp:1204-1430` | kısmi | K1 | 1 |
| HK-04 `condition` bileşeni | Editörde "koşul + başarısızlık hedef düğümü" yazılır, aramada/linter'da görünür; motorun bileşen döngüsünde `condition` türü yok, hedefe atlama çalışmaz | `ConditionComponentViewModel.cs:15-37`; `ProjectLintService.cs:221`; `engine.cpp` (tür listesi: `type == "..."` satırları 1063-1430, `condition` yok) | yalnız belgede | K1 (`when`; `condition` kaldırıldı) + K7 (destek) | kaldırıldı |
| HK-05 Değişkenler | Anahtar→metin değer (anahtar ≤256 B, değer ≤64 KiB, harita ≤4 MiB); `set` ve sayısal `add`; Lua küresel değişkeni; kayda yazılır. Bool/liste/sözlük türü yok | `engine.cpp:1393-1417,3569`; `lua_sandbox.cpp:44-46`; `c_api.h:1340-1357` | tam | K1 + K7 | 1 |
| HK-06 Seçenek koşulu | Lua ifadesiyle seçenek açık/kapalı; ifade saflık korumalı; sandbox yoksa kapalı kalır (fail-closed) | `engine.cpp:599-602,1371-1375`; `engine/src/scripting/lua_condition_purity.cpp` | tam | K7 | 2 |
| HK-07 Düğüm betiği | `script` bileşeni: satır içi kod veya `Scripts/*.lua`; `on_enter/on_update/on_choice/on_exit`; her bileşen ayrı modül | `engine.cpp:717,2270,2533,2587`; `ScriptComponentViewModel.cs` | tam | K7 | 2 |
| HK-08 Lua API yüzeyi | Yalnız `rowl.var_get` / `rowl.var_set` + `math`/`string`/`table`. Sahne, ses, atlama, kamera çağrısı yok; `require/dofile/load` kapalı | `lua_sandbox.cpp:484-489,388-395`; `README.md` "Scripting with Lua" | kısmi | K7 | 2 |
| HK-09 Lua sandbox sınırları | 10 milyon talimat, 5 sn duvar süresi, 64 MiB bellek, betik ≤256 KiB, ≤128 modül; kaçış yolları süpürülür | `lua_sandbox.cpp:31-49,210`; `tests/test_lua_sandbox.cpp`, `test_lua_hardening.cpp`, `test_lua_sandbox_dos_probe.cpp` | tam | K7 + K34 | 2 |
| HK-10 Betik tanıları | Her bileşenin çalışma/hata durumu C API ve editörde görünür | `c_api.h:1193-1199`; `ScriptComponentViewModel.cs:25-30` | tam | K37 + K9/K10 | 2 |
| HK-11 Betik dosyası ön tarama | Boş/256 KB üstü uyarı; `require/dofile/loadfile` ile proje dışına kaçış hata | `ProjectLintService.cs`; `docs/PROJECT_LINTER_AND_AUTOSAVE_CONTRACT.md` §1 | tam | K36 | 3 |
| HK-12 Kararlı diyalog kimliği | `content_id` (UUID biçimi), yinelenen/bozuk kimlik derleme engeli | `docs/PLAYER_PROFILE_AND_CONTENT_ID.md`; `editor/Services/ContentIdService.cs`; `c_api.h:648` | tam | K1 | 1 |
| HK-13 Kararlı seçenek kimliği | `option_id` (12 karakter), `RowlEngine_SelectChoice` ile | `c_api_story.cpp:505`; `ChoiceComponentViewModel.cs:18` | tam | K1 | 1 |
| HK-14 İşlemli yükleme | Geçersiz grafik aktif hikâyeyi bozmaz; son hata sorgulanır; yükleme sınırları (düğüm, kenar, bayt) | `engine/src/core/story_runtime.cpp`; `story_graph_parser.cpp`; `c_api.h:586-600` | tam | K1 | 1 |
| HK-15 Sahne güncelleme geri alma | Bileşen doğrulaması başarısızsa sahne önceki duruma döner | `tests/test_scene_update_rollback.cpp`; `engine.cpp:1063-1100` | tam | K1 | 1 |
| HK-16 Grup / alt graf / bölüm (v5) | Grup = yalnız tuval çerçevesi; alt graf = tek giriş/çıkışlı ünite; bölüm = kayıt/yükleme sınırı | `engine/src/core/story_graph_vnext.cpp:148`; `docs/GRAPH_VNEXT_CONTRACT.md`; `docs/GROUPS_SUBGRAPHS_AND_CHAPTERS_CONTRACT.md` | tam | K1 + K36 | 1 |
| HK-17 Düğüm kitaplığı | Düğüm şablonu kaydet/ekle; değişken-hedef alanları temizlenir | `editor/Services/NodeLibrary/*`; `ViewModels/NodeLibraryViewModel.cs` | tam | K36 + K9/K10 | 3 |
| HK-18 Sahne geri yükleme yan etkisi koruması | Yükleme/geri sarmada `add`, betik, geçiş, kayıt yeniden çalışmaz | `engine.cpp:1393-1397`; `Rowl Engine Dökümantasyon Listesi/IMPLEMENTATION_STATUS.md` ("Save/load ve rewind sunumu…") | tam | K1 | 1 |
| HK-19 Görsel betik (blok) | Scratch tarzı blokla betik | yalnız `README.md` Roadmap; kod yok | yalnız belgede | K43 + K7 | 6 |
| HK-20 Noktala-tıkla / keşif oyunu araçları | Tıklanabilir sahne; envanter ekranı (çanta paneli, eşyayı nesneye sürükle-bırak; karar 36, 2026-12-13) | yalnız `README.md` Roadmap | yalnız belgede | K44 (ana) + K13 | 6 |
| HK-21 Editörde yapay zekâ yardımcısı | Soru sorma/sahne kurdurma | yalnız `README.md` Roadmap (kodda yalnız RowlEye'ın ajan telemetrisi var, bkz. GT-06) | yalnız belgede | K45 + K36 | 6 |
| HK-22 Sahne/ses/diyalog dışı kontrol akışı | Oyuncuya zamanlı seçim, mini oyun, sayaç | kod ve belge yok | yalnız belgede | K44 (ana) + K7 | 6 |

## 3. Varlık / paket

| Özellik | Kısaca ne yapar | Kanıt | Durum | Yeni motorda yeri | Faz |
|---|---|---|---|---|---|
| VP-01 Sanal dosya sistemi (VFS) | Salt-okunur akış; öncelik: `mods/` > `Assets` > paketler; tek VFS her çalışma örneğine | `engine/src/vfs/vfs.cpp:237-300,464-471`; `Rowl Engine Dökümantasyon Listesi/IMPLEMENTATION_STATUS.md` | tam | K14 | 1 |
| VP-02 `.rowlpkg` v1 | 18 B başlık, FNV dizin, zstd sıkıştırma, gömülü `rowl/manifest.json` (SHA-256), bayt-bayt aynı üretim | `engine/src/vfs/rowlpkg_reader.cpp:37`; `tools/package_assets.py`; `docs/DATA_FORMATS_AND_MIGRATION.md` §3 | tam | K14 | 1 |
| VP-03 Paket doğrulama | `package_assets.py verify`, `verify_release_package.py`: dizin↔manifest, şişirme oranı kapısı, sidecar özetleri; okuyucu ham ve sıkıştırılmış kayıt özetini ölçer | `tools/verify_release_package.py`; `rowlpkg_reader.cpp`; `docs/PACKAGE_THREAT_MODEL.md` §1 | tam | K34 | 4 |
| VP-04 Paket imzası | Manifest imzası + anahtar dağıtımı; zararlı kurcalamaya karşı koruma yok (yalnız kaza bozulması). `packer verify` zstd baytlarını yeniden hash'lemez (KI-11) | `docs/PACKAGE_THREAT_MODEL.md` §2 "tavan hükmü"; `KNOWN_ISSUES.md` KI-11 | yalnız belgede | K34 | 5 |
| VP-05 `mods/` klasörü | Aynı göreli yoldaki dosya paketi geçersiz kılar; yükleme sırasında oyun kimliği korunur | `vfs.cpp:290-300`; `README.md` "Simple modding" | kısmi | K33 | 5 |
| VP-06 Betik/WASM modları, mod yöneticisi | Mod listesi, sürüm, bağımlılık, etkin/pasif | kodda yok (yalnız dosya geçersiz kılma var) | yalnız belgede | K33 | 5 |
| VP-07 Medya biçim kapısı | Görsel png/jpg/jpeg/bmp/tga; ses wav/ogg; yazı tipi ttf/otf; ötekiler açık hatayla reddedilir; C# ve Python tabloları eşleşmek zorunda | `editor/Services/MediaFormatCatalog.cs`; `tools/package_assets.py:117-121`; `tests/test_media_format_gate.py` | tam | K14 | 1 |
| VP-08 Medya dönüştürücüler | MP3/FLAC → (ffmpeg/flac dış süreç) PCM → `rowl_oggenc` (OGG q4); WebP → `rowl_webp2png`; deterministik çıktı + `.rowlconv.json` sidecar | `tools/rowl_oggenc.c`, `rowl_webp2png.c`; `editor/Services/MediaConverterService.cs`; `EditorAssetImportService.cs:78-115`; `docs/MEDIA_CONVERTERS_CONTRACT.md` | tam | K14 | 1 |
| VP-09 Varlık kökeni (provenance) | Dönüştürülmüş dosyanın kaynak/çıktı özeti denetçide rozet olur | `engine/src/c_api_provenance.cpp`; `editor/Services/AssetProvenanceService.cs`; `c_api.h:1622` | tam | K14 | 2 |
| VP-10 Doku önbelleği | 64 MiB LRU, atlas sabit, kayıp yol önbelleği ≤512; bütçe C API'den ayarlanır | `engine/src/render/window_texture_cache.cpp:5`; `c_api.h:500-527` | tam | K14 | 1 |
| VP-11 Varlık varlığı yönetimi (editör) | Varlık tarama, sürükle-bırak, önizleme bitmap önbelleği, kullanılmayan varlık uyarısı | `editor/Services/AssetScanWorker.cs`, `AssetBitmapCache.cs`, `AssetDragData.cs`; `ProjectLintService.cs` kural 3 | tam | K14 + K36 | 3 |
| VP-12 Sprite sayfası / atlas | Karakter sprite sayfası (`sheet_*`) motorda var; ayrı atlas paketleyici yok (`LAYER_ATLAS_VERDICT.md` atlası reddetti) | `docs/LAYER_ATLAS_VERDICT.md`; `engine.cpp:1265` | kısmi | K14 + K16 | 2 |
| VP-13 Dışa aktarma: taşınabilir zip | Oyuncu + çalışma kitaplığı + `game.rowlpkg` + başlatıcılar + sürüm notu; deterministik | `tools/export_game.py:10-52`; `editor/Services/ProjectBuildService.cs:321-343` | tam | K14 + K38 | 4 |
| VP-14 Dışa aktarma: kendi kendini açan `.sh` | Doğrulamalı kurulum, makbuz, geri alma, kaldırma (yalnız Linux POSIX `sh`) | `tools/export_game.py:54-110,461-503`; `tests/test_self_extracting_installer.py` | kısmi | K38 | 4 |
| VP-15 Windows yükleyici (NSIS/WiX) | Windows kurulum paketi | `tools/export_game.py:52,101` "kapsam dışı"; yalnız `run_game.bat` var | yalnız belgede | K38 | 4 |
| VP-16 Android APK | NDK + aapt2/d8/apksigner betikleri, hata ayıklama imzalı APK; CI'da değil; `export_game.py android` APK üretmez | `packaging/android/build_apk.sh`, `build_deps.sh`; `tools/export_game.py:804`; `docs/PLATFORM_SUPPORT.md` | kısmi | K38 | 4 |
| VP-17 iOS / macOS paketi | IPA/imzalı uygulama; macOS paketi | `packaging/ios/build.sh` (yalnız iskelet, çalıştırılmamış); `docs/PLATFORM_SUPPORT.md` | yalnız belgede | K38 | 4 |
| VP-18 Sürüm betikleri | `run_game.sh/.bat` başlatıcıları: yalnız klasör değiştirir, veri dizinini yönlendirmez (denetim betiği var) | `tools/make_release_launchers.py`; `tools/launcher_contract.py`; `tests/test_packaged_game_isolation.py` | tam | K38 | 4 |
| VP-19 Üçüncü taraf lisans envanteri | Paketle gelen `THIRD_PARTY_NOTICES.md`, depo `THIRD_PARTY_LICENSES.md` | `THIRD_PARTY_LICENSES.md`; `packaging/THIRD_PARTY_NOTICES.md` | tam | K34 | 4 |
| VP-20 Örnek projeler | `first_light`, `kayip_tablo` (10 dk demo, kamu malı görseller), `second_signal` (altın proje, EN/TR) | `samples/*`; `tests/test_demo_*.cpp` | tam | K14 + K37 | 3 |

## 4. Editör

| Özellik | Kısaca ne yapar | Kanıt | Durum | Yeni motorda yeri | Faz |
|---|---|---|---|---|---|
| ED-01 Proje merkezi (Hub) | Proje oluştur / içe aktar / yeniden adlandır / kaldır / kapak / son açılanlar / örnek projeler; boş durum ekranı | `editor/ViewModels/ProjectHubViewModel.cs:122,156`; `Services/ProjectRegistryService.cs`; `Views/ProjectHubWindow.axaml.cs` | tam | K41 + K36 | 3 |
| ED-02 Proje oluşturma | Boş proje iskeleti (`project.rowlproj`, kimlik UUID'si, kayıt yuva sayısı, BGM geçiş varsayılanı); başlangıç şablonu seçimi yok | `editor/Services/ProjectFactory.cs`; `ProjectIdentityService.cs` | kısmi | K36 | 3 |
| ED-03 Düğüm grafiği tuvali | Sürükle, bağla, kablo kes, bağlantı eğrisi, çoklu seçim (tümü/ters/temizle), hizala/dağıt, kopyala/yapıştır/çoğalt, sil; yakınlaştır/kaydır/sığdır | `editor/ViewModels/MainWindowViewModel.cs` (komutlar), `NodeGraphViewModel.cs`; `Views/Panels/NodeGraphView.axaml.cs`; `Controls/BezierWireRenderer.cs` | tam | K9/K10 + K41 | 3 |
| ED-04 Tuval sanallaştırma | Yalnız görünen düğümler çizilir (512 px ızgara, 128 px pay); 2000 düğümde ölçüldü | `Services/CanvasSpatialIndex.cs`; `docs/CANVAS_PERFORMANCE_AND_CULLING_CONTRACT.md` | tam | K9/K10 | 3 |
| ED-05 Mini harita | Düğüm noktaları + grup arka planları, sürükleyerek gezinme | `Controls/MinimapControl.cs`, `MinimapProjection.cs` | tam | K9/K10 | 3 |
| ED-06 Hiyerarşi paneli | Seçili düğümün nesne/bileşen ağacı | `Views/Panels/NodeHierarchyView.axaml.cs`; `ViewModels/HierarchyViewModel.cs` | tam | K9/K10 | 3 |
| ED-07 Denetçi (inspector) | Şemadan üretilen alanlar (metin, aralık, aç/kapa, seçim, renk, varlık, bölüm); anında satır içi doğrulama rozeti; bölüm/grup atama | `Services/Inspector/*`; `Controls/RangedNumberControl.cs`, `ColorPickerControl.cs`, `AssetPickerControl.cs`, `FieldValidationBadge.cs`; `docs/ADVANCED_INSPECTOR_AND_VALIDATION_CONTRACT.md` | tam | K9/K10 | 3 |
| ED-08 Bileşen düzenleme | Ekle (menü), kaldır, yukarı/aşağı taşı; boyut/konum sıfırlama, ekrana sığdır, ortala, alta hizala, kare/standart diyalog kutusu, döndürmeyi sıfırla | `MainWindowViewModel.cs` (`AddComponentByType`, `MoveComponentUp`…, `FitBackgroundToScreen` …) | tam | K9/K10 | 3 |
| ED-09 Varlık tarayıcı + içe aktarma | Klasör taraması, ızgara/liste, sürükle-bırak, içe aktarma kartı, çakışma çözümü, dönüştürücüyü otomatik çağırma | `Views/Panels/ProjectAssetsView.axaml.cs`; `ViewModels/AssetBrowserViewModel.cs`, `AssetImportViewModel.cs`; `Services/EditorAssetImportService.cs` | tam | K9/K10 + K14 | 3 |
| ED-10 Varlık Mağazası | Panel iskeleti var, içeriği "yakında" yer tutucu | `Views/Panels/AssetStoreView.axaml:18` (`Store.ComingSoon`) | yalnız belgede | K33+K38 | 6 (Chaple, 2026-12-12) |
| ED-11 Çeviri masası | Kaynak/hedef dil, Tümü/Eksik/Değişmiş süzgeci, arama, satır düzenleme, atomik kayıt, durum çubuğu (çevrilmiş/eksik/değişmiş); `source_hash` ile bayat çeviri algısı | `Views/Localization/LocalizationDeskWindow.axaml.cs`; `Services/Localization/*`; `docs/LOCALIZATION_EDITOR_CONTRACT.md` | tam | K18 + K9/K10 | 3 |
| ED-12 Sahte yerel ayar | `qps-ploc` ile taşma testi verisi üretir | `Services/Localization/PseudoLocaleGenerator.cs` | tam | K18 | 3 |
| ED-13 Çeviri CSV/JSON alışverişi | RFC 4180 CSV (`content_id,speaker,source_text,translated_text,alt_text`) içe/dışa | `Services/Localization/TranslationExchangeService.cs` | tam | K18 | 3 |
| ED-14 Genel arama (Ctrl+F) | Alan önekli sorgu (`speaker:`, `tag:`, `asset:`…), sıralı sonuç + alıntı, düğüme git + vurgu; tür/konuşmacı/renk süzgeci | `Services/Search/*`; `ViewModels/SearchViewModel.cs`; `docs/GLOBAL_SEARCH_AND_TAGGING_CONTRACT.md` | tam | K36 | 3 |
| ED-15 Renk etiketi | 8 renk düğüm etiketi, süzgeçte kısma | `Services/Search/NodeColorTags.cs` | tam | K36 | 3 |
| ED-16 Proje linter + sorunlar paneli | Erişilebilirlik/uç/döngü, kimlik, varlık (yok/büyük-küçük harf/biçim), betik, çeviri kapsamı, glif, kullanılmayan varlık; hataya tıklayıp düğüme git; hata varsa derleme engellenir | `Services/ProjectLintService.cs`, `ProjectValidationService.cs`; `ViewModels/ProjectIssuesViewModel.cs`; `docs/PROJECT_LINTER_AND_AUTOSAVE_CONTRACT.md` | tam | K36 + K37 | 3 |
| ED-17 Otomatik kayıt + çökme kurtarma | Ayarlı aralıkla kayıt (60 sn), kirli işareti, günlük (journal), son iyi kopya, açılışta geri yükleme teklifi | `Services/CrashRecoveryService.cs:51-380`; `ViewModels/MainWindowViewModel.Recovery.cs`; `Views/Panels/RecoveryOfferCard.axaml.cs`; `SettingsViewModel.cs:27-30` | tam | K36 | 3 |
| ED-18 Geri al / yinele | Düğüm ekle/sil/taşı, kablo kesme, grup oluşturma, denetçi alan düzenlemesi için komut yığını (kapsamın tamamı belgelenmedi) | `Services/UndoRedoService.cs:17-198`; `Services/Inspector/InspectorEditUndoRecorder.cs:21-33` | kısmi | K36 | 3 |
| ED-19 Gruplar | Tuvalde renkli çerçeve; taşıyınca üyeler de gider; yeniden boyutlandır; üyelik denetçiden | `Services/GroupService.cs`; `ViewModels/CanvasGroupViewModel.cs` | tam | K9/K10 | 3 |
| ED-20 Alt graflar | Çift tıkla içine gir, ekmek kırıntısı çubuğu, kapsam süzgeci | `Services/SubgraphNavigationService.cs`; `MainWindowViewModel.cs` (`EnterSelectedSubgraph`, `ExitSubgraph`, `GoToScopeDepth`) | tam | K9/K10 | 3 |
| ED-21 Bölümler (editör) | Bölüm atama, bölüm süzgeci, bölümleri `chapters/` dosyalarına böl / birleştir | `Services/ChapterStorageService.cs`; `MainWindowViewModel.cs` (`SplitChaptersToFiles`, `MergeChaptersFromFiles`) | tam | K36 | 3 |
| ED-22 Canlı önizleme (Oyun paneli) | Motor editöre gömülü; düğüm seçince sahne anında güncellenir (sıcak yükleme); değişmeyen yük yeniden gönderilmez | `Views/EnginePreviewControl.axaml.cs`; `Services/EditorSceneSyncService.cs`; `Src/Native/EngineHost.cs` | tam | K24 + K41 | 3 |
| ED-23 Sahne düzenle paneli | Önizleme üzerinde nesne seç/sürükle/ölçekle/döndür (dönüşüm gizmo'su), sinematik kamera/ekran efekti denetçisi | `Views/LivePreviewControl.axaml.cs:46`; `ViewModels/LivePreviewViewModel.cs`; `Services/EditorBatchOperationService.cs` | tam | K9/K10 + K24 | 3 |
| ED-24 Oyna / Duraklat / Adım | Editör içinde standalone oynatma; hikâye ilerletme | `MainWindowViewModel.cs` (`TogglePlayStandalone`, `PauseStandalone`, `StepStandalone`); `Services/EditorPlayModeCoordinator.cs` | tam | K36 | 3 |
| ED-25 Oyuncu penceresi | Başlık → oyun → duraklat → kaydet/yükle → geri günlüğü → tercihler akışı; editörden "Oyuncu" düğmesi | `Views/Player/PlayerWindow.axaml.cs`; `ViewModels/Player/PlayerViewModel.cs`; `docs/PLAYER_SHELL_AND_SCREENS.md` | tam | K41 | 3 |
| ED-26 Backlog / Kayıt yuvaları / Günlük / Sorunlar sekmeleri | Alt şerit sekmeleri (Varlıklar, Günlük, Backlog, Kayıt Yuvaları, Sorunlar) | `Views/Panels/BacklogView.axaml.cs`, `SaveSlotsView.axaml.cs`, `OutputLogView.axaml.cs`, `ProjectIssuesView.axaml.cs`; `Services/Workspace/EditorWorkspaceState.cs:281-313` | tam | K9/K10 | 3 |
| ED-27 Lua düzenleyici | Betik dosyası aç/düzenle, söz dizimi renklendirme | `Views/Panels/LuaEditorView.axaml.cs`; `Services/Scripting/LuaHighlighting.cs`, `LuaScriptWorkspace.cs` | kısmi | K7 + K9/K10 | 3 |
| ED-28 Çalışma alanı (dock) | Sürüklenip yerleştirilen paneller; düzen ön ayarları; düzen/panel durumu kayıtlı; F6 odak sırası; yan yana/tek panel | `Views/Workspace/*`; `Services/Workspace/*`; `Services/EditorWorkspaceLayoutService.cs` | tam | K9 | 3 |
| ED-29 Kısayollar | 34 kısayol (Ctrl+Z/Y/S/N/A/C/V/D/B/F, F2/F5/F6/F11, Ctrl+1–9 panel, Tab düğüm gezme…) | `Services/EditorShortcutCatalog.cs:19-54` | tam | K41 | 3 |
| ED-30 Tema | İki tema: "Kemik Beyazı (Karanlık)" ve "Saf Siyah (OLED)"; açık tema yok | `ViewModels/SettingsViewModel.cs:19-22`; `Styles/ThemeStyles.axaml` | kısmi | K41 | 3 |
| ED-31 Arayüz ölçeği / yüksek karşıtlık / hareketi azalt | Ölçek sabit adımlara oturur; yüksek karşıtlık paleti | `Services/EditorUiScale.cs`; `EditorHighContrast.cs`; `SettingsViewModel.cs:61-98` | tam | K41 + K17 | 3 |
| ED-32 Editör arayüz dili (EN/TR) | ~1274 anahtarlı iki katalog; çalışma anında dil değişir; kaynak dil + çeviri; `{l:T}` işaretleme uzantısı | `editor/Assets/locales/editor.en.json`, `editor.tr.json`; `Services/Strings/EditorStrings.cs`, `TExtension.cs` | tam | K18 + K41 | 3 |
| ED-33 Ayarlar penceresi | Otomatik kayıt, ızgara boyutu, dil, hareket/karşıtlık/ölçek, proje yuva sayısı, varsayılan BGM geçişi, ses/metin hızı/otomatik gecikme, kısayol listesi, varsayılana sıfırla | `Views/Dialogs/SettingsDialog.axaml.cs`; `ViewModels/SettingsViewModel.cs`; `Services/EditorSettingsProfile.cs` | tam | K41 | 3 |
| ED-34 Dışa aktarma / derleme | Derle (Ctrl+B), paketle, iptal; derleme öncesi linter kapısı; ilerleme kartı | `MainWindowViewModel.cs` (`BuildGameAsync`, `BuildPackageAsync`, `CancelBuild`); `Services/EditorBuildCoordinator.cs`, `ProjectBuildService.cs`; `Views/Panels/OperationStatusCard.axaml.cs` | tam | K36 + K14 | 4 |
| ED-35 Farklı kaydet / Aç / Kaydet | Proje kaydet, farklı kaydet, klasör aç, kaydedilmemiş değişiklik uyarısı | `Services/ProjectSaveAsCoordinator.cs`, `ProjectOpenCoordinator.cs`; `Views/Dialogs/UnsavedChangesDialog.axaml.cs` | tam | K36 | 3 |
| ED-36 Ses önizleme / VU ölçer / DSP | Audio bileşeninde BGM/SFX önizleme, kanal tepe/RMS göstergesi, akış ve pompa rozetleri | `AudioComponentViewModel.cs:20-87`; `Services/MixerBadgeService.cs`, `AudioStreamingBadgeService.cs` | tam | K9/K10 + K6 | 3 |
| ED-37 Karakter katmanı / ifade yönetimi | 4 katman yolu, ifade ön ayarı seç/kaydet, çözülen katmanları düğüme yaz | `CharacterComponentViewModel.cs:90-114`; `Services/CharacterLayersService.cs` | tam | K9/K10 | 3 |
| ED-38 Bölüm önyükleme beslemesi | Editör bölüm dizinini motora iletir, ilerlemeyi izler | `Services/PrefetchChaptersService.cs`, `PrefetchChapterFeedService.cs` | tam | K36 | 3 |
| ED-39 Metin şekillendirme servisi | Editör metin ölçüsü/taşma uyarısı için motorun şekillendiricisini çağırır | `Services/TextShapingService.cs`; `MarkupParser.cs` (yönetilen ayna) | tam | K35 | 3 |
| ED-40 Wayland'de gömülü önizleme | Gömülü motor penceresi Wayland sürücüsünde bilerek reddedilir (X11 tutamacı gerekir) | `engine/src/render/window.cpp:413-418`; `docs/PLATFORM_SUPPORT.md` "Wayland explicitly unsupported" | kısmi | K24 + K41 | 3 |
| ED-41 Editör mobilde (telefon/tablet) | Düzen tasarlandı ama uygulama yok; yalnız masaüstü | `README.md` Roadmap; `docs/EDITOR_UI_PORT_PLAN.md` | yalnız belgede | K12 | 6 |
| ED-42 Başlangıç şablonları + öğreticiler | Yeni başlayan için şablon/öğretici | `README.md` Roadmap; kod yok (yalnız 3 örnek proje) | yalnız belgede | K45 + K36 | 6 |
| ED-43 İki dilli editör hata/bildirim | Toast bildirimleri, tanı yığını, çıktı günlüğü | `ViewModels/ToastService.cs`; `Services/EditorNotificationService.cs` | tam | K41 | 3 |
| ED-44 Ses cihazı gözlemcisi | Editör ses cihazı düşme/gelme durumunu izler ve tanı gösterir | `editor/Tests/EditorAudioDeviceTests.cs`; `Services/AudioStreamingService.cs`; `engine/src/audio/audio_engine.cpp:709` | tam | K6 + K41 | 3 |

## 5. Platform

| Özellik | Kısaca ne yapar | Kanıt | Durum | Yeni motorda yeri | Faz |
|---|---|---|---|---|---|
| PL-01 Linux x86_64 | Derleme+test+paket CI'da yeşil; gerçek ekranda (Wayland/XWayland) denendi; kabul belgesi 2026-10-21 | `docs/PLATFORM_SUPPORT.md`; `docs/LINUX_ACCEPTANCE_2026-10-21.md` | tam | K38 | 4 |
| PL-02 Linux arm64 | Yalnız derleme (CI: ELF AArch64 denetimi), cihaz kanıtı yok | `docs/PLATFORM_SUPPORT.md` | kısmi | K38 | 4 |
| PL-03 Windows x64 | CI derleme/test/paket yeşil; gerçek GUI/girdi/ses/Unicode kayıt kanıtı yok | `docs/PLATFORM_SUPPORT.md`; `KNOWN_ISSUES.md` KI-10 (CI borcu) | kısmi | K38 | 4 |
| PL-04 macOS arm64 | Yalnız derleme kapısı; paket/imza/cihaz yok; kullanıcı veri dizini kodlandı | `docs/PLATFORM_SUPPORT.md`; `user_data_directories.cpp`; `KNOWN_ISSUES.md` KI-09 | kısmi | K38 | 4 |
| PL-05 Android arm64 | Deneysel APK (NDK, Gradle'sız), tek gerçek cihaz (2026-10-23), kayıt/profil `<files>/data`; sürüm imzalı paket yok | `packaging/android/*`; `docs/PLATFORM_SUPPORT.md` | kısmi | K38 | 4 |
| PL-06 iOS | Yalnız `Info.plist` + betik iskeleti, hiç çalıştırılmadı | `packaging/ios/*`; `docs/PLATFORM_SUPPORT.md` | yalnız belgede | K38 | 4 |
| PL-07 Platform ana bilgisayarı soyutlaması | `PlatformHost`: varlık akışı, yazılabilir kayıt/profil yolu, yaşam döngüsü, girdi olayları, çizim yüzeyi, ses odağı; varsayılanlar masaüstü | `engine/src/platform/platform_host.cpp`; `engine/include/rowl/platform/platform_host.hpp`; `tests/test_platform_host.cpp` | tam | K38 | 1 |
| PL-08 Kullanıcı veri dizini | Linux `XDG_DATA_HOME`, Windows `LocalAppData`, macOS `Application Support`; oyun başına `games/<id>/{saves,profile}` | `engine/src/platform/user_data_directories.cpp:31-99`; `engine/src/state/game_data_layout.cpp:92-99,228-231` | tam | K38 + K1 | 1 |
| PL-09 Çok çalışma örneği | Aynı süreçte birden çok motor tutamacı; SDL video/ses kira yönetimi; pencere olayları kimliğe göre | `engine/src/platform/sdl_subsystem_lease.cpp`; `sdl_event_dispatcher.cpp`; `docs/PLATFORM_SUPPORT.md` "Multi-runtime" | tam | K24 + K38 | 2 |
| PL-10 Çizim yedek kuralı | SDL/CPU yazı çizimi temel; GPU-MSDF yalnız Linux, isteğe bağlı | `docs/PLATFORM_SUPPORT.md` "Renderer rule"; `CMakeLists.txt` | tam | K4 | 4 |
| PL-11 Düşük cihaz bütçesi | Kare/bellek/başlangıç ölçütü hedefleri belgelenmiş; ölçüm betikleri var; ölçülmüş eşik ve düşük cihaz kapısı yok | `docs/PLATFORM_SUPPORT.md` "Low-end performance rule"; `tools/run_native_benchmarks.sh` | kısmi | K37 + K38 | 2 (Chaple, 2026-12-12) |
| PL-12 Ekran en-boy koruması | 1920×1080 sanal tuval, pencere büyüklüğüne harf-kutusu/oran eşlemesi, fiziksel→sanal dokunma eşlemesi | `engine/src/render/aspect_guardian.cpp`; `window.cpp` (`ComposedFrame`) | tam | K4 + K17 | 2 |

## 6. Geliştirici araçları

| Özellik | Kısaca ne yapar | Kanıt | Durum | Yeni motorda yeri | Faz |
|---|---|---|---|---|---|
| GT-01 Telemetri (kullanım/olay verisi) | Geliştirmede her etkinliğin telemetri olarak toplanması | kod yok: motorda yalnız ses/kare ölçümü var (GT-03); `grep telemetry engine/ editor/` yalnız ses telemetrisi ve ajan telemetrisi | yalnız belgede | K11 | 2 |
| GT-02 Gözlemlenebilirlik C API'si | `QueryWorldJson` (sahne, diyalog, karakter dönüşümü, değişkenler, anomali), `InjectInputJson` (dokun/seçim/ilerle), `GetAudioStatsJson`, `QueryVfsStatusJson`, `GetRecentLogsJson`, `SetLogCallback` | `c_api.h:1653-1723`; `engine/src/c_api_observability.cpp`; `tests/test_observability_c_api.cpp` | tam | K37 | 2 |
| GT-03 Kare/bellek/doku ölçümü | Doku yükleme, metin rasterleştirme, çizim boşaltma ms; doku önbelleği sayaçları; kare özeti (FNV) ile aynı kareyi atlama | `c_api.h:500-521`; `window.cpp:48` | tam | K37 | 1 |
| GT-04 Karşılaştırma ölçümleri (benchmark) | Yerel `rowl_tests --benchmark-json`, editör headless benchmark; şema v2 (CPU modeli kimlikte); `compare_benchmarks.py` | `tools/run_native_benchmarks.sh`, `compare_benchmarks.py`, `run_editor_benchmarks.sh`, `compare_editor_benchmarks.py`; `editor/Services/EditorInteractionBenchmark.cs`, `EditorScaleBenchmark.cs` | tam | K37 | 2 |
| GT-05 Motor günlüğü | Seviyeli günlükçü, geri çağrı, son günlük satırları JSON | `engine/src/core/logger.cpp`; `c_api.h:1653-1654`; `tests/test_logger.cpp` | tam | K37 | 1 |
| GT-06 RowlEye (görsel denetim) | Başsız Avalonia ile panel/pencere PNG üretir, ViewModel + görsel ağaç mühürler, altın sürüm (golden) farkı, ısı haritası, maske bölgeleri, HTML rapor, yerel web denetçisi (`--serve`, 7070) | `editor/Tools/RowlEye/*` (5.7 bin satır); `docs/ROWL_EYE_VISUAL_INSPECTION_SYSTEM.md` | tam | K37 + K41 | 3 |
| GT-07 RowlEye ajan telemetri/anlama | Yapay zekâ ajanları için olay yayını (100 olay geçmişi) ve proje+canlı sahne+sağlık özeti JSON'u | `editor/Tools/RowlEye/Ai/AiTelemetryHub.cs`, `RowlEyeComprehensionService.cs` | tam | K37 + K11 | 3 |
| GT-08 Test kapıları | ~100 yerel C++/Python testi, editör 175 xUnit dosyası, sanitizer koşuları, ABI eklemeli kapısı (`check_abi_additive.py`), taşınabilirlik/eşlik betikleri, RC kapı raporu | `tests/CMakeLists.txt`; `editor/Tests/`; `tools/check_abi_additive.py`, `rc_gate_report.py`, `check_portability.sh` | tam | K37 | 1 |
| GT-09 Hata kopya özeti / sorun çıktısı | Çökme günlüğü, KNOWN_ISSUES listesi | `engine/src/platform/crash_handler.cpp`; `KNOWN_ISSUES.md` | kısmi | K11+K38 (çökme günlüğü); sorun listesi K37 altyapı | 4 |
| GT-10 IPC yan süreç köprüsü | Eski FlatBuffers boru protokolü; artık süreç içi kitaplık + P/Invoke (`ConnectIpcAsync` yalnız eski ad) | `shared/rowl_ipc.fbs` ("LEGACY ARCHIVE"); `MainWindowViewModel.cs:1223` | yalnız belgede | K3 | 1 |
| GT-11 C API (P/Invoke köprüsü) | ~255 dışa aktarılan sembol, sürümlü (1.0.0) ve yetenek bitli, çağıran tamponlu UTF-8; her çağrı istisna korumalı; sahip-iş parçacığı denetimi; editör ~80 giriş noktasını bağlar | `engine/include/rowl/c_api.h`; `editor/Src/Native/NativeBridge.cs`; `tools/abi_baseline.txt`; `docs/DATA_FORMATS_AND_MIGRATION.md` §5 | tam | K3 | 1 |
| GT-12 CI / dışa aktarma betikleri | `stress_test_engine.py`, `measure_ci_time.py`, `generate_editor_scale_fixture.py` | `tools/` | tam | K37 altyapı | kapsam dışı (ürün fazı yok) |


## 7. Özet

Toplam **183** özellik satırı: **tam 120 · kısmi 37 · yalnız belgede 26**.

| Grup | Toplam | tam | kısmi | yalnız belgede |
|---|---:|---:|---:|---:|
| Oyuncu (OY) | 73 | 42 | 20 | 11 |
| Hikâye/betik (HK) | 22 | 15 | 2 | 5 |
| Varlık/paket (VP) | 20 | 12 | 4 | 4 |
| Editör (ED) | 44 | 36 | 5 | 3 |
| Platform (PL) | 12 | 6 | 5 | 1 |
| Geliştirici araçları (GT) | 12 | 9 | 1 | 2 |
| **Toplam** | **183** | **120** | **37** | **26** |

Not: "tam" yalnız kodda var ve test/kapıya bağlı demektir. Gerçek cihaz/GUI kanıtı ayrıdır (Windows, macOS, Android satırlarında "kısmi" yazılı).

## 8. Yeni motorda karşılığı belirsiz kalanlar

K eşlemesinde açıkça sahibi olmayan veya birden çok K'ye yayılan satırlar. Karar turunda bir K'ye bağlanmalı:

- **Açılan içerik + galeri + müzik odası + başarım** (OY-27, OY-28, OY-29): arayüzü K13'e, veriyi K1'e yazdım ama "kilit açma (unlock) modeli + yazar tanımı" için K yok. Eski profilde yalnız ayrılmış boş `unlocks` dizisi var. → çözüldü 2026-12-12 (envanter-denetimi)
- **Bölüm seçme ekranı** (OY-31) ve **sesli geçmiş tekrarı** (OY-14): K13/K6 arasında; K15'te de değil. → çözüldü 2026-12-12 (envanter-denetimi)
- **Genel gölgelendirici / art-işlem / parçacık** (OY-53): K4 kapsamında mı belirsiz (eski belgede "Faz 9"). → çözüldü 2026-12-12 (envanter-denetimi)
- **Noktala-tıkla, zamanlı seçim, mini oyun** (HK-20, HK-22): K7/K13 sınırında; hiçbir K bunu üstlenmiyor. → çözüldü 2026-12-12 (envanter-denetimi)
- **Görsel (blok) betik** (HK-19): K7 yalnız betik dili; blok düzenleyici sahibi yok. → çözüldü 2026-12-12 (envanter-denetimi)
- **`condition` bileşeni / koşul düğümü** (HK-04): eski motorda yarım kalmış; yeni K1 veri modelinde mi K7 betiğinde mi karşılanacağı açık değil. → çözüldü 2026-12-12 (envanter-denetimi)
- **Editörde yapay zekâ yardımcısı** (HK-21), **başlangıç şablonları + öğreticiler** (ED-42): K36 çekirdek mi K41 arayüz mü belirsiz; yeni K yok. → çözüldü 2026-12-12 (envanter-denetimi)
- **Varlık Mağazası** (ED-10): K33 (mod) ile ilişkilendirdim ama mağaza/dağıtım modeli ayrı bir karar. → çözüldü 2026-12-12 (envanter-denetimi)
- **Editör mobilde** (ED-41): K12 var ama eski "tasarlandı" iddiası kodsuz. → çözüldü 2026-12-12 (envanter-denetimi)
- **CI ve betik araçları** (GT-12, GT-09 bir kısmı): ürün özelliği değil, altyapı; K37 altına yazdım. → çözüldü 2026-12-12 (envanter-denetimi)
- **Düşük cihaz bütçesi ölçütü** (PL-11): K37/K38 arası. → çözüldü 2026-12-12 (Chaple: K37 + K38, Faz 2)

## 9. Belge–kod çelişkileri (K22 için önemli)

Bunlar, eski belgelere güvenilirse yanlış envanter çıkaracak noktalar. Hepsi koddan doğrulandı.

1. **`docs/PRODUCTIZATION_BASELINE.md` bayat.** "Başlık/yeni/devam: Missing", "Unicode şekillendirme ve zengin metin: yalnız UTF-8, BiDi yok", "Linter: yalnız topoloji", "Karakter katmanları: Missing", "Uzun ses: tam PCM" diyor; kodda hepsi var (OY-20, OY-55, ED-16, OY-45, OY-65). `IMPLEMENTATION_STATUS.md` da son doğrulama tarihi 2026-09-12 ve birçok sonraki işi anmıyor.
2. **`docs/PLAYER_RELEASE_PARITY.md`**: "native başlık ekranı yok / profil bağlanmadı" kısmen güncel değil. Kodda native başlık + profil uygulaması var (OY-20, OY-25); backlog ve global auto/skip hâlâ native'de yok (OY-09, OY-10, OY-13).
3. **README "Features" 'Read-text tracking for skip and backlog' ve 'Roadmap: Player menus – title screen, load screen, auto-advance and skip, language settings'**: başlık/yükleme zaten kodda (OY-20, OY-22); auto/skip ve dil menüsü yalnız editör oyuncusunda.
4. **README "Platforms: Linux tested on real screens (Wayland, XWayland)"** ile **PLATFORM_SUPPORT "Wayland explicitly unsupported"** çelişir. Kod: gömülü editör önizlemesi Wayland'i reddeder (`window.cpp:413`), bağımsız oyuncu (`rowl_player`) SDL ile açılır.
5. **README "Rich-text markup"** vaadi: `<b> <i> <u> <shake> <wave>` ayrıştırılıyor ama çizilmiyor (OY-54b).
6. **Editörde `condition` bileşeni** yazılıyor, motor işlemiyor (HK-04). Seçim stilinin hover/pressed/disabled görselleri ve `layout/title/anchor` alanları da editör-yalnız (OY-06).
7. **Kamera dönüşü** alanı editörde kapalı, motorda no-op (OY-50).
8. **Android**: README "Experimental APK, runs on a real phone"; PLATFORM_SUPPORT'a göre CI'da değil, sürüm imzası yok. İki iddia da doğru ama "destekleniyor" demek değil.
9. **Windows çökme günlüğü** README/CRASH_LOG belgesinde genel anlatılıyor; Windows kodu boş saplama (OY-69).
10. **`docs/PLAYER_SHELL_AND_SCREENS.md`**: "Faz 2 kapanışı" diyor; ama sunum yardımcısı `engine_parity_presenter.cpp` hiçbir yerde çağrılmıyor (yetim kod, OY-13).
11. **Native menü yerelleştirmesi**: belgeler dil seçimini oyuncu özelliği sayar; native menü metinleri koda gömülü aksansız Türkçe (OY-41).

## 10. Yeni motora taşırken dikkat (kısa gözlemler)

- Eski değişken modeli yalnız metin; sayı işlemi Lua'ya dayanıyor (HK-05). Yeni K1 değişken türleri (liste/sözlük) eski kayıtlarla göç gerektirir (kayıt v1–v3 okunuyor, OY-16).
- Eski kayıt sürümü ve profil sürümü "ileri sürüm salt-okunur, bozuk karantina" kuralı yeni biçimde de korunmalı (OY-24, OY-16).
- Eski çalışma zamanı API'si kasıtlı olarak yalnız `rowl.var_get/var_set` veriyor; K7 betik API'si genişlerse sandbox sınırları (HK-09) taşınmalı.
- Paket güvenliği eski sürümde yalnız kaza bozulmasını kapsıyor (VP-04); K34 imza kararı bu açığı kapatmalı.
- Kayıt: rewind zinciri RAM'de budanmıyor (KI-07); yeni K1'de sınır konmalı.
- Eski `IPC (FlatBuffers)` boru protokolü arşivde (GT-10); yeni köprü (K3) için yalnız tarihsel başvuru.

## 11. Faz 3 eşitlik turu (2026-12-24, iş 103)

Faz 3 satırlarının yeni editördeki karşılığı. Buradaki "var", sınamayla korunan demektir.

| Eski satır | Yeni karşılığı |
|---|---|
| ED-01, 02 Proje merkezi, oluşturma | Var: ana ekran, kapaklar, üç başlangıç şablonu |
| ED-03, 04, 05 Tuval, sanallaştırma, mini harita | Var: Akış paneli |
| ED-06, 07, 08 Nesne ağacı, denetçi, bileşenler | Var: yukarı/aşağı alma ve "Ekranı kapla" bu işte eklendi |
| ED-09, VP-11 Varlıklar | Var. MP3, FLAC ve WebP artık dönüştürülmeden çalınır/çizilir; türü tanınmayan dosya içe alınırken geri çevrilir |
| ED-11, 12, 13 Çeviri masası, deneme dili, CSV | Var |
| ED-14, 15 Arama, renk | Var: Akış'taki arama bölüm ve renk adıyla da bulur |
| ED-16 Sorunlar | Var: hatalı metin etiketi, olmayan değişken ve yazı tipinde bulunmayan harf bu işte eklendi; her dilde bakılır ve satırına götürür |
| ED-17, 35 Otomatik kayıt, kurtarma, kaydet | Gerek kalmadı: her değişiklik anında diskte; Geçmiş paneli eski hâle döndürür |
| ED-18 Geri al | Var: her komut tek adım |
| ED-19 Gruplar | Var |
| ED-20 Alt graflar | **Yerine başka şey:** bölüme odaklanma (bir bölüm öne çıkar, kalanı solar) ve sahne şablonları. İç içe graf, yazarın hikâyenin bütününü görmesini engelliyordu |
| ED-21 Bölümler | Var: her bölüm zaten ayrı klasör, bölüp birleştirmeye gerek yok |
| ED-22, 23, 24, 25, 40 Önizleme, sahne düzenleme, oynatma | Var; aynı motor çizer. Ayrı pencere tutamacı gerekmediği için Wayland kısıtı da yok |
| ED-26, 43 Günlük, Sorunlar, bildirimler | Var |
| ED-27 Betik düzenleyici | Var (Luau) |
| ED-28, 29, 30, 31, 32, 33 Çalışma alanı, kısayol, tema, ölçek, dil, ayarlar | Var; açık tema ve her rengin seçilmesi yeni |
| ED-36, 37 Ses, karakter | Var |
| ED-38 Bölüm önyüklemesi | Motorun kendi işi |
| ED-39 Metin şekillendirme | Aynı motor çizdiği için ayrı servis yok |
| GT-06, 07 RowlEye | Ekransız arayüz sınamaları ve görüntüleri; ajanlar `rowl_ask` / `rowl_run` yolunu kullanır |
| ED-41, 42 Mobil editör, şablon ve öğreticiler | Erken geldi (iş 101, 102) |

**Bilerek sonraya kalanlar**

- Ses cihazı düşünce editörde bildirim (ED-44): motor cihazı kendisi yeniden arar, yazara henüz söylenmez → Faz 6 cila.
- Örnek oyunlar (VP-20): eski örnekler dönüştürülerek açılır; yeni motorun kendi örnek oyunu → Faz 6.
- Sahne görünümünde yakınlaştırma ve birden çok nesne seçme: eski motorda da yoktu → Faz 6 cila.

## 12. Faz 4 eşitlik turu (2026-12-24, iş 114)

| Eski satır | Yeni karşılığı |
|---|---|
| OY-38 Dokunma | Var: dokununca ilerler, sola kaydırınca ilerler, sağa kaydırınca bir adım geri döner. Kaydırma bu işte eklendi; öncesinde telefonda geri dönmenin yolu yoktu |
| OY-39 Oyun kumandası | Var (iş 107); gerçek kumandayla denenmedi |
| OY-56, PL-10 GPU metin, çizim yedeği | **Yerine başka şey:** bütün çizim GPU'da ve her sistemde aynı; Vulkan/Metal/DX12 yoksa OpenGL ya da WebGL |
| OY-69, GT-09 Çökme günlüğü, sorun çıktısı | Var, Windows ve web dahil (iş 106); sinyalle çökmede yığın izi yok |
| OY-70 Komut satırı | Var (iş 107); boyut, ad ve eski sınama bayrakları bilerek alınmadı |
| OY-71 Tam ekran | Var: F11 ve ayarlar ekranı |
| VP-03 Paket doğrulama | Var: ayrı araç yok, oyuncu her pakette imzayı ve okuduğu her girdinin özetini denetler |
| VP-13 Taşınabilir zip | Var: Linux ve Windows |
| VP-14 Kendini açan `.sh` | **Bırakıldı:** zip içindeki `install.sh` menüye ekler ve çıkarır; geri almayı güncelleme paketi (K39) karşılar |
| VP-15 Windows kurucusu | Var (iş 108); yalnız Wine'da denendi, imzasız |
| VP-16, PL-05 Android | Var: imzalı APK ve AAB, yazarın bilgisayarında Android araçları gerekmez; son sürümler yalnız emülatörde denendi |
| VP-17, PL-04, PL-06 macOS, iOS | Paket ve betikler hazır, **hiçbir cihazda denenmedi** (iş 113) |
| VP-18 Başlatıcı betikler | Gerek kalmadı: oyuncu yanındaki oyunu kendisi bulur |
| VP-19 Lisanslar | Var: `NOTICES.txt` her çıktıda |
| ED-34 Dışa aktarma | Var: denetim, ilerleme, durdurma, birden çok sistem birden |
| PL-01 Linux x86_64 | Var: gerçek pencerede denendi |
| PL-02 Linux arm64 | **Yok.** Oyuncu yalnız x86_64 için derlenir; istek olursa eklenir |
| PL-03 Windows x64 | Var; yalnız Wine'da denendi |

## 13. Geçiş eşitlik turu (2026-12-27, iş 138)

Yukarıdaki iki tabloda olmayan Faz 1, 2, 5 ve 6 satırları. "Var", sınamayla korunan demektir; Faz 2'nin elle oynanan turu `faz2-baslangic.md` "İş 75" altındadır.

| Eski satır | Yeni karşılığı |
|---|---|
| OY-01, 02, 03, 04 Konuşma, daktilo, ses taklidi, seslendirme | Var. Satırın kendi ses dosyası (eskide yoktu) ve otomatik modda sesin bitmesini bekleme dahil |
| OY-05, 06, 07 Seçimler | Var; üstüne gelince, basınca ve kapalıyken görünüş artık oyunda da çalışır (eskide yalnız editörde duruyordu) |
| OY-08, 09, 10, 11 Kendiliğinden ilerleme, otomatik mod, atlama, okundu | Var, çıkarılan oyunda da |
| OY-12, 13, 15 Geçmiş, geri sarma | Var; geri sarma belleği sınırlı |
| OY-14 Geçmişten sesi yeniden dinleme | Var (iş 139) |
| OY-16, 17, 18, 18b, 19, 21 Kayıtlar | Var. `0`–`9` ile yuva seçme ve proje yuva sayısı ayarı alınmadı: sayıyı yazarın `saves` ekranı söyler |
| OY-20, 22, 23, 25, 41, 42 Başlık, duraklatma, ayarlar, dil, tema | Var; hepsi yazarın değiştirebildiği ekranlardır, oyunun dilinde yazılır |
| OY-24, 26 Oyuncu profili, oyun kimliği | Var. Eski profildeki okundu bilgisi ve ses ayarları taşınmaz; eski kayıtlar taşınır |
| OY-27, 28, 29, 31 Galeri, müzik odası, başarımlar, sonlar ve bölüm seçme | Var (iş 109, 130, 131); eskide hiç yoktu |
| OY-30, 32 Bölümler, önyükleme | Var: sıradaki resimler oyuncu okurken tek tek hazırlanır ve sınırlı bir bellekte tutulur, büyük sesler akıtılır |
| OY-33, 34, 35 Yazı boyu, karşıtlık, az hareket | Var |
| OY-36 Ekran okuyucu, yazının yeri, parlama | Var (iş 134); gerçek okuyucularla denenmedi |
| OY-37 Klavye ve fare | Var |
| OY-40 Tuş değiştirme | Var (iş 139): klavye ve kumanda ayrı. Eskide oyuncuya açık değildi |
| OY-43, 44, 45, 46, 47 Arka plan, karakter, katman, vurgu, kare animasyonu | Var; katman sayısı sınırsız, konuşan vurgusu ve ağız oynatma artık veridir |
| OY-48, 49, 50, 51, 52 Kamera, sarsıntı, geçiş, ekran efekti | Var; kamera dönüşü artık gerçekten döndürür |
| OY-53 Parçacık ve genel efekt | **Var** (iş 141): parçacık ve ekran filtresi. Eskide yoktu. Yazarın kendi gölgelendiricisi yok |
| OY-54, 54b, 55, 57, 58 Zengin metin, şekillendirme, yazı tipi, çeviri | Var; kalın, italik, altı çizili, titreme ve dalga artık çizilir. Sistem yazı tipine düşme bilerek yok |
| OY-59, 60, 61, 62, 63, 64, 65, 66, 67 Ses | Var; ortam sesi artık bileşendir. Varsayılan müzik geçişi projede değil bileşendedir, dönüştürücü yazar |
| OY-68 Video | **Var** (iş 140). Eskide yoktu |
| HK-01, 02, 03, 05, 06, 12, 13, 14, 15, 16, 17, 18 Hikâye modeli, değişken, koşul, kimlik, yükleme, geri alma | Var; değişkenlerin türü var, liste ve sözlük de olur |
| HK-04 `condition` | Bilerek kaldırıldı; yerine `when`. Dönüştürücü çevirir ve söyler |
| HK-07, 08, 09, 10, 11 Betik | Var (Luau). `on_update` bilerek yok; yerine süreli değişiklik |
| HK-19, 20, 22 Blok betik, tıkla ve bul, zamanlı seçim, mini oyun | Var (iş 126–128, 132, 133); eskide yoktu |
| HK-21 Yapay zekâ yardımcısı | **Sonraya kararlı:** ilk çıkışta kapalı (K45) |
| VP-01, 02, 04, 05, 06 Dosya sistemi, paket, imza, modlar | Var; imza, izinli WASM modları ve mod ekranı yeni |
| VP-07, 08, 10, 12 Medya türleri, dönüştürme, bellek, kare sayfası | Var; MP3, FLAC, Opus ve WebP doğrudan okunur |
| VP-09 Dönüştürülmüş dosya rozeti | Gerek kalmadı: dosya dönüştürülmez |
| ED-10 Varlık mağazası | **Sonraya kararlı:** sunucu ister. Eskide yalnız boş paneldi |
| PL-07, 08, 09, 11, 12 Platform katmanı, veri klasörü, düşük cihaz, en-boy | Var. PL-11: `--trial` her cihazda hızı ölçer; zorunlu eşik yok |
| GT-01, 02, 03, 05, 08, 11 Telemetri, sorgu, ölçüm, günlük, kapı, köprü | Var |
| GT-04 Karşılaştırma ölçümleri | Kısmen: ölçen örnek programlar var (`examples/bench_*`), eski sonuçla kendiliğinden karşılaştıran kapı yok |
| GT-10, 12 Boru protokolü, eski CI betikleri | Bilerek bırakıldı |

**Sonuç:** eski motorda **çalışan** hiçbir özellik karşılıksız değil. Linux arm64 oyuncusu, `0`–`9` ile yuva seçme ve kendini açan `.sh` bilerek alınmadı. Eskide de olmayan ama Faz 6'ya yazılmış dört iş plana hiç girmemişti; iş 139, 140 ve 141 olarak eklendi.

**Dönüştürücünün son turu:** eski motorun okuduğu 163 alan adından dönüştürücüde geçmeyen 10'u profil ve hata alanıdır. Üç örnek ve Chaple'ın üç kendi projesi dönüştürülüp botla sonuna kadar oynandı, sorun 0, kaynaklar değişmedi. Bulunup düzeltilen: projenin varsayılan müzik geçişi kayboluyordu.
