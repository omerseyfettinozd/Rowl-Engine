# Faz 1'in ilk adımları

- Bu belge Faz 0 bulgu ve kararlarını iş satırlarına çevirir. Faz 1 çekirdek kapsamı `faz0-yol-haritasi.md:329` satırındadır.
- Ürün kodu deneme kodundan taşınmaz. Kurallara uyarak yeniden yazılır (`dikey-dilim.md:6-7`).
- Premium, çevrim içi hizmet ve ödeme işi yoktur. Yalnız K58 kancaları vardır (`cevrimici-temel.md:9-11`).
- Ölçülmeyenler "ölçülmedi" diye kalır. Sayı uydurulmaz.

## 1. İskelet

| # | İş | Neden (kaynak belge:satır) | Bağımlı | Büyüklük (S/M/L) | Bitti ölçütü |
|---|---|---|---|---|---|
| 1 | `rowl2/` ağacını boş crate'lerle kur. `apps/`, `schemas/`, `tests/golden/`, `fuzz/`, `benches/` yerlerini aç | `kod-duzeni.md:34-82`; `motor-modulleri.md:567` | — | M | Boş çalışma alanı derlenir. Ağaçta platform, çekirdek, sistem, köprü, araç ve uygulama yerleri görünür |
| 2 | Araç zincirini ve lisans denetimini sabitle. `rust-toolchain.toml`, `deny.toml`, kilit dosyaları | `kod-duzeni.md:36-38,131-132`; `faz0-yol-haritasi.md:213-220` | 1 | S | Yasak lisans veya bozuk kilit yerel kapıda kırmızı verir |
| 3 | `layers.toml` ve `cargo xtask check-layers` kur. Önce kurallar 1-5, 7 ve 9 | `kod-duzeni.md:130-132`; `motor-modulleri.md:109-117,568` | 1, 2 | M | Yukarı ya da yan bağlantı kırmızı verir. `unsafe` yalnız listeli modülde kalır |
| 4 | CI'siz yerel test betiği yaz. Aynı kapıyı tek komutla yerelde koş | `motor-modulleri.md:565-568`; `kod-duzeni.md:152` | 3 | S | CI yokken de katman denetimi ve testler koşar. Çıkış kodu doğru olur |

## 2. Veri biçimi

| # | İş | Neden (kaynak belge:satır) | Bağımlı | Büyüklük (S/M/L) | Bitti ölçütü |
|---|---|---|---|---|---|
| 5 | Proje dizini biçimlerini tanımla. Proje, bölüm, sahne, karakter, stil, arayüz, ek içerik, değişken ve dil dosyaları | `veri-modeli.md:31-57,65` | 1 | M | Örnek proje açılır. Her dosyada `rowl.<tür>/1` biçimi vardır |
| 6 | Kimlikleri sabitle. Proje, bölüm, sahne, nesne, bileşen ve seçenek kimlikleri | `veri-modeli.md:69-76` | 5 | S | Dosyada UUID kalır. `content_id` eski değerle korunur |
| 7 | Eski kimlikleri belirlenimci çevir. UUIDv5 formülünü uygula | `veri-modeli.md:77-83,321` | 6 | S | Aynı girdi iki kez aynı baytı verir |
| 8 | Yerleşik bileşen şema dosyalarını yaz. Dönüşüm, çizim, karakter, konuşma, seçim, ses, değişken, betik, kamera ve geçiş | `veri-modeli.md:122-136`; `kod-duzeni.md:79`; `motor-modulleri.md:276-279` | 5 | M | Her bileşen `rowl2/schemas/` altında şemalıdır. Motor bileşen adını elle tanımaz |
| 9 | Şema alan biçimini sabitle. Alan türleri, Denetçi ipuçları, `saved`, `requires`, göç ve bilinmeyen alan koruma | `veri-modeli.md:143-167`; `0001-veri-bicimi.md:35-39` | 8 | M | JSON biçimi sabittir. Şemalar JSON Schema olarak yayınlanır. Bilinmeyen alan korunur |
| 10 | `variables.json` türlerini kur. `bool`, `int`, `float`, `string`, `list<T>`, `map<string,T>` ve kapsamlar | `veri-modeli.md:171-191` | 5 | M | Liste ve sözlük değişkeni okunur. `push`, `remove`, `set_key` işleri tanımlı olur |
| 11 | Kayıt biçimini ve hikâye değişince yükleme yedeğini tanımla. `redirects.json`, sonra `trail`, sonra bölüm başı | `veri-modeli.md:193-215,230-242,369-378` | 6 | M | Silinen sahne ve satır için yakın nokta bulunur. Giriş etkileri ikinci kez çalışmaz |
| 12 | Seçim koşulu davranışını tanımla. `if_false: hidden/locked`, kilit ipucu ve hepsi yanlışsa yedek | `veri-modeli.md:129,392-398` | 8 | S | Yazar gizli ya da kilitli seçer. Hepsi yanlışsa yedek yol çalışır ve olay düşer |
| 13 | Geri sarma fark kaydını ve kayıt imzasını tanımla. Varsayılan imzasız JSON | `veri-modeli.md:244-251`; `faz0-yol-haritasi.md:357-358` | 11 | M | Kayıt yüklenince geri sarma sürer. İmzalı değişmiş kayıt işaretlenir |
| 14 | K58 alanlarını ekle. `save_id`, `device_id`, `profile_id` ve `project_uuid` alan adı | `veri-modeli.md:198-199,215`; `cevrimici-temel.md:26,29-32` | 11 | S | Alanlar yazılır. `device_id` donanımdan türetilmez |
| 15 | Sync kuralını yaz. Durum `.rowl/sync/` altında durur. Hesap kimliği dosyalara yazılmaz | `cevrimici-temel.md:28,31,34` | 14 | S | Eşitleme durumu içerik dosyasını kirletmez. Git'e girmez |

## 3. Çekirdek

| # | İş | Neden (kaynak belge:satır) | Bağımlı | Büyüklük (S/M/L) | Bitti ölçütü |
|---|---|---|---|---|---|
| 16 | `rowl-util` kur. UUID, `ShortId`, hata kodu ve ciddiyet | `motor-modulleri.md:55,569` | 6 | S | Kimlik ve hata türleri tek yerde olur |
| 17 | `rowl-telemetry` kur. En küçük JSONL `Sink` ve halka tampon. Yazıcı iş parçacığı denemesi (2026-12-12) bot p99'unu kötüleştirdi (0,18–0,41 → 0,41–5,4 µs). Sıçramanın kökü bulundu: 64 KB tampon boşaltması (~20 µs, olayların %0,13'ü); boşaltma kare sonuna/boşa alınır | `motor-modulleri.md:56,570`; `dikey-dilim.md:75`; `butceler.md:71` | 16 | M | Telemetri yazımı ana işi kilitlemez. Olay p99 bütçe altında kalır |
| 18 | Ağ yasağı testini katman denetimine ekle. Çekirdek crate'leri `rowl-online`'a bağlanamaz | `cevrimici-temel.md:14,64`; `motor-modulleri.md:80` | 3 | S | Çekirdekten ağ uygulamasına bağlantı kırmızı verir. Ağ uygulaması yazılmaz |
| 19 | `rowl-platform` dosya temelini kur. Dosya ve depo erişimi | `kod-duzeni.md:42`; `motor-modulleri.md:54`; `faz0-yol-haritasi.md:329` | 1 | M | Linux dosya yolu çalışır. Android SAF kanıtı: ölçülmedi |
| 20 | `rowl-vfs` ve paket katmanını kur. Dosya, `.rowlpkg` ve mod katmanları. İmza doğrulama | `kod-duzeni.md:46`; `motor-modulleri.md:57`; `veri-modeli.md:255-259`; `faz0-yol-haritasi.md:122` | 19 | M | İmzalı paket açılır. Bozuk paket reddedilir. Aynı UUID üst katmanda ezer |
| 21 | Android yazar anahtarını Keystore ile kur. Doğrudan Ed25519 ve eski cihazda AES-GCM sarma | `olcumler-2026-12-11.md:26,166` | 20 | M | Yanlış algoritma adı tuzağı testte yakalanır. Anahtar yalnız yoksa üretilir |
| 22 | `rowl-schema` kur. Şema kaydı, `ComponentTypeId`, `Field<T>`, `Value` ve JSON Schema üretimi | `motor-modulleri.md:58,571`; `kod-duzeni.md:47` | 16 | M | Şema kaydı çalışır. Yeni bileşen şema ile girer |
| 23 | `rowl-scene` kur. `bevy_ecs =0.20.1`, tek `dynamic.rs`, tek tek sahne varlığı silme | `0002-ecs.md:105-106,128-130`; `motor-modulleri.md:572`; `dikey-dilim.md:76` | 22 | L | Ekleme, okuma, değiştirme ve silme testleri geçer. Bevy türü dış API'ye sızmaz. Miri sonucu ADR 0002'ye yazılır (`motor-modulleri.md:561`) |
| 24 | `rowl-module` kur. `Module`, `Registrar`, dondurma denetimi ve olay yolu | `motor-modulleri.md:61,573` | 22, 23 | M | Yerleşik ve içerik modülü aynı kayıttan geçer. Aynı girdi aynı olay sırasını verir |
| 25 | `rowl-runtime` kur. Sıralı aşama çalıştırıcı, `RuntimeBuilder` ve başsız koşu | `motor-modulleri.md:574,352-367` | 24 | M | Başsız koşu çalışır. Aşama sırası sabittir |
| 26 | `rowl-story` ilk yerleşik modülünü kur. Konuşma, seçim ve değişken şemaları ile olaylar | `motor-modulleri.md:575,409-418` | 22, 24 | M | `scene.enter`, `story.line_shown` ve `story.choice_made` olayları düşer. Koşul arabirimi sahte uygulamayla çalışır |
| 27 | Koşul değerlendiricisini kur. `when` ifadeleri ürün kodunda yeniden yazılır | `faz0-yol-haritasi.md:113,125`; `dikey-dilim.md:25`; `motor-modulleri.md:285` | 26 | M | Koşul menü anında değerlendirilir. 60.000 ifadede Luau ile fark 0 testi yeşil olur |
| 28 | `rowl-save` çalışma anını kur. Atomik yazma, karantina, oturum geri alma, kayıt ve profil | `veri-modeli.md:222-226,244-251`; `motor-modulleri.md:63` | 25, 26 | M | Bozuk dosya karantinaya alınır. Yüklenemeyen oturum geri alınır. Ses konumu ve bileşen durumu kayda girer |
| 29 | Dönüştürücü ilk sürümünü yaz. Eski proje ve kayıtları yeni dizine çevir | `faz0-yol-haritasi.md:320,329`; `veri-modeli.md:319-327` | 8, 22 | L | `first_light` dönüşür. Rapor satır satır yazılır. Kaynağa dokunulmaz |
| 30 | `rowl-storybot` başsız yolunu motorda koş | `faz0-yol-haritasi.md:125,329`; `dikey-dilim.md:46-47` | 25, 27, 28 | M | Bot bütün dalları gezer. Kaydet, yükle ve hikâye değişti senaryoları geçer |
| 31 | ECS ölçümlerini `benches/` altına taşı ve runtime üzerinden sahne değişimini ölç | `motor-modulleri.md:577`; `0002-ecs.md:123-127` | 23, 25 | S | Ölçüm dosyaları güncellenir. Eşikler `butceler.md:57-62` ile karşılaştırılır |

## 4. Oyuncu temeli

| # | İş | Neden (kaynak belge:satır) | Bağımlı | Büyüklük (S/M/L) | Bitti ölçütü |
|---|---|---|---|---|---|
| 32 | Çizim temelini kur. wgpu 31, winit ve parley sahiplerini ayır | `olcumler-2026-12-11.md:15`; `0004-cizim-metin.md:101-102`; `motor-modulleri.md:97-102` | 25 | M | Oyuncu temeli Linux'ta pencere açar. Dış kütüphane tek sahibe bağlı olur |
| 33 | GPU adaptörünü ekranı süren GPU'ya göre seç. Dilimde denendi (DRM bağlı ekran → PCI eşleşmesi, 2026-12-12) | `dikey-dilim.md:74` | 32 | S | MUX'suz dizüstünde siyah pencere testi geçer. Varsayılan `HighPerformance` kalır |
| 34 | Android arka ucunu kur. Önce yüzeysiz Vulkan yoklaması, sonra tek arka uç, hata olursa GL'e dönüş | `olcumler-2026-12-11.md:28,160`; `butceler.md:35-36` | 32 | M | Vulkan yoklaması ve GL geri dönüşü çalışır. API 28 runtime denetimi vardır |
| 35 | Cihazı tut, yalnız yüzeyi yenile. Uyumsuz yüzeyde tam kuruluma düş | `olcumler-2026-12-11.md:165,174` | 32, 34 | M | Askıdan dönüşte yüzey-yalnız yol çalışır. Tam kuruluma düşüş korunur |
| 36 | Giriş temelini kur. Dokunma, fare, klavye ve çok parmak davranışı | `kod-duzeni.md:42`; `dikey-dilim.md:48-49,78` | 19 | S | Çok parmak davranışı testle sabitlenir. Belirsiz bırakılmaz |
| 37 | Metin temelini kur. parley yerleşimi, paketle gelen yazı tipleri ve yedek listesi; önce daktilo, ruby ve wgpu atlası doğrulanır. Önce harf çizicisi ölçülür (swash ↔ glifo): `guncellik-taramasi-2026-12-23.md` Ek | `0004-cizim-metin.md:102`; `faz0-yol-haritasi.md:123` | 32 | M | Türkçe ve Arapça doğru dizilir. Eksik glif 0; Android sistem yazı tipleri yalnız açık yedek listesiyle kullanılır |
| 38 | COLRv1 emoji çizicisini tamamla | `olcumler-2026-12-11.md:25,177,191` | 37 | M | Honor sistem emojisi renkli çizilir. Eksik yollar testte görünür olur |
| 39 | Geniş ruby taşmasını düzelt | `faz0-yol-haritasi.md:123` | 37 | S | Geniş okunuş tabana sığar ya da sıkışır. Taşma testi geçer |
| 40 | KTX2 yazıcısını uygun hale getir. libktx uyumlu yazıcı ve PC BC7 dönüşüm önbelleği. Önce resim açıcı ölçülür (basis-universal ↔ basisu): `guncellik-taramasi-2026-12-23.md` Ek | `0009-varlik-hatti.md:80-82,98-100`; `olcumler-2026-12-11.md:94` | 32 | M | Üretilen dosya dış araçla açılır. UASTC, RDO ve zstd3 varsayılan olur. Arayüzde ETC1S kullanılmaz |
| 41 | Ses temelini kur. cpal `realtime`, kendi karıştırıcı, libopus ve lewton. Önce ses çözücü ölçülür (libopus ↔ saf Rust; lewton ↔ Symphonia): `guncellik-taramasi-2026-12-23.md` Ek | `0005-ses.md:78-82`; `motor-modulleri.md:66` | 19 | M | Efekt gecikmesi bütçe altında kalır (`butceler.md:64`). Biten müzik underrun sayılmaz (`dikey-dilim.md:78`) |
| 42 | Luau betik temelini kur. JIT kapalı, kota ve korumalı alan, kısa yazar betikleri | `0007-betik.md:78-90`; `dikey-dilim.md:77-78` | 27 | L | Seçime göre değişken yazan betik çalışır. Tam sayı ve ondalık dönüşümü ikisini de kabul eder. Zaman aşımı ve döngüsel tablo testi geçer |
| 43 | Oyuncu tercihlerinde ses gecikmesi bilgisini göster | `dikey-dilim.md:80`; `faz0-yol-haritasi.md:274` | 41 | S | Çıkış gecikmesi büyükse uyarı görünür |
| 44 | Oyuncu doğrulama kapısını koş. Gerçek oturum, emülatör, altın kare ve askı dönüşü | `dikey-dilim.md:67-68,73`; `olcumler-2026-12-11.md:24,27`; `faz0-yol-haritasi.md:125` | 32, 34, 37, 41 | S | Gerçek Hyprland ilk karesi ölçülür. İzole oturum kanıt sayılmaz. 3 GB emülatörde ilk kare 3,5 sn ve girdi p99 50 ms bütçesi içinde kalır. Durağan ekranda 0 kare olur. Altın kare toleransı 8 ve %0,1 piksel olur. Android 9 imajı ve gerçek alt sınır cihazı: ölçülmedi |

## 5. Editör

| # | İş | Neden (kaynak belge:satır) | Bağımlı | Büyüklük (S/M/L) | Bitti ölçütü |
|---|---|---|---|---|---|
| 45 | `rowl2/editor/` çözüm iskeletini kur. Bridge, Core, UI, Desktop ve Android. Avalonia 12 | `kod-duzeni.md:91-103`; `faz0-yol-haritasi.md:97`; `0006-editor-arayuz-dili.md:74-76` | 1 | M | Desktop boş kabuk Avalonia 12 ile açılır |
| 46 | C# katman denetimini kur. Core'da Avalonia yasak. Bridge dışında P/Invoke yasak. Yansıma testi | `kod-duzeni.md:112`; `editor-modulleri.md:115-131` | 3, 45 | M | Yasak referans kırmızı verir. Servisler ViewModel'lere bağlanamaz |
| 47 | `rowl-ffi` ve `Rowl.Bridge` kur. csbindgen üretimi repoda durur. Hata ve panik sözleşmesi | `kod-duzeni.md:113`; `0003-kopru-ve-surec.md:94,103-109`; `editor-modulleri.md:231` | 25, 45 | M | Panik sonrası köprü kapanır. Küçük tampon büyütme çalışır. Üretilen kod farkı yakalanır |
| 48 | Abonelik çıkışı yarışını kapat ve yaşam döngüsünü kur. Shutdown ve yeniden open | `0003-kopru-ve-surec.md:108,122-123` | 47 | M | Çıkış sonrası süren çağrıdan geri çağırma gelmez. Panik sonrası motor yeniden kurulur |
| 49 | Biçim koruyan yazımı kur. Alan sırası ve dosya biçimi bozulmaz. Dilimde denendi (`slice-core/src/json_edit.rs`, 2026-12-12) | `dikey-dilim.md:81`; `0001-veri-bicimi.md:39`; `faz0-yol-haritasi.md:277` | 5, 9 | L | Tek alan değişince git farkı yalnız o alanı gösterir |
| 50 | Tek alan düzenleme yolunu kur. `rowl-editor-core`, komut yolu ve atomik yazma | `kod-duzeni.md:65-66`; `editor-modulleri.md:107-109,181-187`; `dikey-dilim.md:50,66` | 47, 49 | M | Bir diyalog satırı değişir. Dosya atomik yazılır. Önizleme güncellenir |
| 51 | `ISceneView` masaüstü kopya kipini kur. Yalnız değişince çiz ve ekran görüntüsü | `0008-sahne-gomme.md:83-95`; `butceler.md:82` | 47 | M | Alan değişikliği masaüstünde 33 ms bütçesi içinde görünür. Görüntü `rowl_view_snapshot` ile alınır |
| 52 | Panel kaydını kur. `IPanelDescriptor` ve görünüm önbelleği | `editor-modulleri.md:137-146`; `olcumler-2026-12-11.md:176` | 45, 46 | M | Panel tek kayıttan kurulur. Düzen yükleme görünümleri baştan kurmaz |
| 53 | Uzun metin alanlarını platforma ayır. Masaüstünde AvaloniaEdit, Android'de EditText | `0006-editor-arayuz-dili.md:117-118`; `editor-modulleri.md:73-74` | 45 | M | Kod yalnız giriş noktalarında durur. Android IME ve odak açık işleri listede kalır |

## Açık Chaple kararları

### Faz 1'i bekletir

| Karar | Etki | Kaynak |
|---|---|---|
| JSON kararı onayı netleşmeli. ADR 0001 "onay Chaple'da" der, yol haritası onaylandı der | Veri biçimi satırları 5-15 netleşmeden başlamaz | `0001-veri-bicimi.md:3`; `faz0-yol-haritasi.md:89` |
| Dock kesin kararı ve Chaple'ın gerçek pencerede denemesi | Yalnız editör kabuğu bekler. İskelet ve çekirdek beklemez | `faz0-yol-haritasi.md:97` |
| Komut ve kalıcı geçmiş deposunun sahibi | Satır 50'nin kalıcı geçmiş kısmı bekler. Tek alan yolu beklemez | `editor-modulleri.md:242` |
| Gerçek orta ve alt sınır cihazı alımı | Satır 44 kalibrasyonu bekler. Emülatör işi beklemez | `butceler.md:108`; `faz0-yol-haritasi.md:114` |

### Faz 1'i bekletmez

| Karar | Etki | Kaynak |
|---|---|---|
| ED-10 fazı Faz 5 mi Faz 6 mı | Yeri `K33+K38` oldu. Fazı sonra seçilir | `envanter-denetimi-2026-12-12.md:49,68,74` |
| PL-11 sahibi ve fazı | Envanterde kalır. Faz 1 işlerini durdurmaz | `envanter-denetimi-2026-12-12.md:50,74` |
| OY-36 fazı kapsam dışı mı Faz 6 mı | Ekran okuyucu temeli Faz 1'i durdurmaz | `envanter-denetimi-2026-12-12.md:51,74` |
| §10'da K41 ve K42-K45 fazları ve 52 satırlık desen | Faz haritası zaten iş sırasını verir | `envanter-denetimi-2026-12-12.md:52,74` |
| 32 bit armeabi-v7a desteği | Ölçülmedi diye kalır. Android hedefi sonra kesinleşir | `butceler.md:38,110` |
| Şemada `transient: true` alanı | Öneri hazırdır. Şema işi beklemez | `motor-modulleri.md:549` |
| Olay adlarında tam ad kullanımı | Öneri hazırdır. Olay yolu beklemez | `motor-modulleri.md:558` |
| Panel başına proje mi ad alanı mı | Başlangıçta ad alanı önerilir. Faz 3'te kesinleşir | `editor-modulleri.md:241` |
| Telefon panel davranışları ve Android editör denemesi | Telefon işi Faz 1 ilk adımlarını durdurmaz | `editor-modulleri.md:245`; `faz0-yol-haritasi.md:100` |
| Oyna modu ayrı süreçte mi | `ISceneView` aynı kalır. İskelet beklemez | `kod-duzeni.md:158`; `editor-modulleri.md:248` |
| Steam hesabı ve DLC denemesi | Çıktı işidir. Faz 1'i durdurmaz | `olcumler-2026-12-11.md:30` |

