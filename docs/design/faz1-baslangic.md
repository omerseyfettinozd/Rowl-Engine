# Faz 1'in ilk adımları

- Bu belge Faz 0 bulgu ve kararlarını iş satırlarına çevirir. Faz 1 çekirdek kapsamı `faz0-yol-haritasi.md:329` satırındadır.
- Ürün kodu deneme kodundan taşınmaz. Kurallara uyarak yeniden yazılır (`dikey-dilim.md:6-7`).
- Premium, çevrim içi hizmet ve ödeme işi yoktur. Yalnız K58 kancaları vardır (`cevrimici-temel.md:9-11`).
- Ölçülmeyenler "ölçülmedi" diye kalır. Sayı uydurulmaz.

## 0. Çalışma planı (2026-12-23)

Aşağıdaki 53 iş, bağımlılıklarına göre sekiz dalgaya ayrıldı. Bir dalga, kapısı yeşil olmadan bitmiş sayılmaz.

### 0.1 Dalgalar

| Dalga | İşler | Ne çıkar | Kapı |
|---|---|---|---|
| D0 İskelet | 1, 2, 3, 4, 18 | Boş `rowl2/` ağacı, katman ve lisans denetimi, tek komutluk yerel kapı | Bilerek konan yasak bağlantı ve yasak lisans kırmızı verir; temiz ağaç yeşil |
| D1 Veri ve temel | 5, 6, 7, 16, 17, 19 | Proje biçimi, kimlikler, telemetri, dosya erişimi | Örnek proje okunur; kimlik çevirisi iki koşuda bayt bayt aynı; telemetri p99 bütçede |
| D2 Şema ve paket | 8, 9, 10, 11, 12, 14, 15, 20, 22 | Bileşen şemaları, değişkenler, kayıt biçimi, imzalı paket | Bilinmeyen alan korunur; bozuk paket reddedilir; fuzz temiz |
| D3 Çalışan çekirdek | 13, 23, 24, 25, 31 | Sahne, modül düzeni, başsız çalışma anı, geri sarma kaydı | Aynı girdi aynı olay sırasını verir; bevy türü dışarı sızmaz; Miri sonucu yazılır |
| D4 Hikâye | 26, 27, 28, 29, 30 | Konuşma, seçim, koşul, kayıt, dönüştürücü, bot | **Kapı A:** `first_light` dönüşür, bot bütün dalları gezer, kaydet/yükle geçer |
| D5 Oyuncu (masaüstü) | 32, 33, 36, 37, 38, 39, 40, 41, 42, 43 | Pencere, çizim, metin, ses, betik | Linux'ta oynanır; altın kareler tolerans içinde |
| D6 Oyuncu (Android) | 21, 34, 35, 44 | Android arka ucu, askı dönüşü | **Kapı B:** iş 44'ün ölçümleri. Telefon gerekince Chaple'a sorulur |
| D7 Editör temeli | 45, 46, 47, 48, 49, 50, 51, 52, 53 | Köprü, boş kabuk, tek alan düzenleme, önizleme | **Kapı C:** bir satır değişir, git farkı tek alan, önizleme 33 ms içinde yenilenir |

- **D0 bitti (2026-12-23).** 32 crate, kural 0–5, 7, 9 ve 18 (ağ yasağı), 12 kabul testi. Yerel kapı: `rowl2/check.sh`. Yasak bağlantı, GPL lisansı, bozuk kilit ve eksik araç denendi, dördü de kırmızı verdi. Kural 6 ve 8, ilgili crate'ler dolunca eklenir (D2–D3).
- **D1 bitti (2026-12-23).** İş 5, 6, 7, 16, 17, 19.
  - `rowl-util`: kimlik (UUID v7, eski projeler için UUIDv5), `ShortId`, hata kodu ve ciddiyet. UUIDv5 sonuçları Python'un `uuid` modülüyle karşılaştırıldı.
  - `rowl-platform`: taşınabilir yol ve klasör deposu. Yazma atomiktir; proje klasörünün dışına çıkan bağlantı reddedilir. Android SAF ölçülmedi.
  - `rowl-telemetry`: olay, dönen JSONL dosyası ve çökme halkası. Olay p99 0,55 µs (PC, 200 bin olay; bütçe 1 µs). Dosyaya yazma yalnız `flush` çağrısında olur.
  - `rowl-schema`: 14 dosya türü, örnek proje `rowl2/tests/projects/minimal`. 10 bin sahne (13 MB) 0,23 sn'de açılır.
  - **Kapı genişledi:** `check.sh` bu dört crate'i Windows, Android, macOS ve web hedeflerinde de derler (çalıştırmaz). `rowl2/hooks/pre-push` kapıyı her push'tan önce koşar.
  - **Yeni adım:** Testler `cargo mutants` ile sınanır; kaçan mutant ya testle kapatılır ya da neden zararsız olduğu bilinir.
- 45, 46 ve 49 yalnız D0–D2'ye bağlıdır; D3–D4 sürerken boş işçiyle öne alınabilir.
- Riskli işler dalganın başında denenir: 23 (`dynamic.rs`), 37 (daktilo, ruby, glifo ↔ wgpu atlası), 47 (panik sözleşmesi).

**D2 bitti (2026-12-23).** İş 8, 9, 10, 11, 12, 14, 15, 20, 22.
- **Şema:** 11 yerleşik bileşen `rowl2/schemas/` altında. Modla aynı kapıdan girer. JSON Schema çıktısı bağımsız bir doğrulayıcıyla karşılaştırılır.
- **Kayıt:** `rowl.save/1`, `rowl.player-profile/1`, değişken işlemleri, hikâye değişince devam noktası, seçim yedeği.
- **Paket:** `rowl-vfs`, paket v2 (blake3 + ed25519). İçerik her okumada doğrulanır. Bozuk katman alttakine düşmez, hata verir.
- **Ölçüm (tek iş parçacığı, 64 MB):** ham okuma 2150 MB/s, zstd okuma 255 MB/s (`ruzstd`; C zstd yalnız çözmede 1165 MB/s). 50 bin girişli paket 11 ms'de açılır.
- **Karar:** Çözücü saf Rust (`ruzstd`): C zstd beş hedefte çapraz derleyici ister. Görsel ve ses zaten sıkışıktır, ham saklanır. Android'de yükleme yavaş çıkarsa kapı B'de yeniden bakılır.
- **Doğrulanmadı:** Windows, macOS, Android ve web yalnız derlendi, çalıştırılmadı.

**D3 bitti (2026-12-23).** İş 13, 23, 24, 25, 31.
- **Sahne (`rowl-scene`):** Bileşenler yalnız şemadan gelir. bevy_ecs dışarı sızmaz. `unsafe` tek dosyada; Miri temiz (ADR 0002).
- **Modül (`rowl-module`):** Yerleşik parça, oyun ve mod aynı kapıdan girer. Ad alanı, yetki, eksik parça ve döngü açılışta raporlanır. Sistem yalnız bildirdiğine erişir.
- **Çalışma anı (`rowl-runtime`):** Penceresiz döngü. Aynı girdi aynı olay dizisini verir. Tekrar eden hata 1, 2, 4, 8... kez bildirilir; ağır hata oyunu durdurur.
- **Kayıt (`rowl-save`):** Geri sarma fark kaydı (yükledikten sonra da sürer) ve isteğe bağlı kayıt imzası.
- **Ölçüm (PC, `rowl-runtime/examples/bench_runtime.rs`):** 10 bin nesne taşıyan kare 1,0 ms. 2500 nesneli sahne (0,78 MB): okuma 5,7 ms, sahneyi değiştirme 3,9 ms, durum toplama 1,1 ms. 40 nesnelik sahne değişimi ve ilk kare 0,07 ms (görsel ve ses hariç).
- **Kapı genişledi:** kural 6 (`cargo xtask check-api`, rustdoc JSON) ve kural 8 (çekirdekte bileşen adı yok). Planlanan kuralların hepsi artık denetleniyor.
- **Doğrulanmadı:** Android'de hız ölçülmedi; Windows, macOS ve web yalnız derlendi.

**D4 bitti, kapı A geçti (2026-12-23).** İş 26, 27, 28, 29, 30.
- **Koşul ve hikâye (`rowl-story`):** Koşullar 60 bin rastgele ifadede Luau ile aynı sonucu verdi (betik motorunun reddettiği hiçbir şey kabul edilmedi). Seçim menüsü oyuncuyu kilitlemez.
- **Kayıt (`rowl-save`):** Yaz, yükle, geri sar, profil. Bozuk dosya `.broken-N` adıyla saklanır; yeni sürümün ya da başka oyunun kaydına dokunulmaz.
- **Dönüştürücü (`rowl-convert`):** Üç eski örnek hatasız dönüşür. Kaynağa dokunulmaz, her kayıp raporda satır satır yazar.
- **Bot (`rowl-storybot`):** Bütün dalları gezer, bulduğu yolları gerçek motorda oynar, her yerde kaydedip yükler, sahne silip eski kaydı yükler.
- **Kapı A:** `check.sh` içindeki `samples` adımı. `first_light` 3/3 sahne ve 2/2 seçenek, sorun 0.
- **`kayip_tablo`:** 172/184 sahne. Kalan 12 sahne `hoca.lua` betiğinin verdiği ipucuna bağlıydı; iş 42 ile açıldı (184/184). Bağımsız bir arama iki sayıyı da doğruladı (betiksiz 172, betikle 184).
- **Ölçüm (PC, `rowl-storybot/examples/bench_storybot.rs`):** 1000 sahnelik tipik hikâye: yükleme 28 ms, gezme 15 ms. 5000 sahne: 131 ms ve 77 ms. 2^30 durumlu kötü örnek 6 sn'de örneklenir ve rapor bunu söyler.
- **Kayıt hızı (PC, `rowl-save/examples/bench_save.rs`, 233 KiB'lik uzun oyun):** diske yazma 3,7 ms (p99 7,7; bütçe 30), okuma 1,0 ms (bütçe 150).
- **Bilinen fark:** Eski motor `condition` bileşenini hiç çalıştırmıyordu; dönüşen oyunda çalışır ve yol değişebilir. Dönüştürücü bunu uyarır.
- **Doğrulanmadı:** Dönüşen oyunun görüntüsü (çizim D5'te); eski motorun yazdığı gerçek bir kayıt dosyası; Android hızı.

**D5 sürüyor (2026-12-23).**
- **İş 36, işaretçi hareketleri bitti (`rowl-platform::input`):** dokunma, uzun basma, sürükleme, iki parmak, fare, kalem, tekerlek, odak kaybı. İkinci parmak ilkinin işini bitirir; iki parmaktan sonra herkes kalkana kadar yeni hareket başlamaz. Fare uzun basmaz: yavaş tıklama da tıklamadır. **Kalan:** klavye ve gerçek pencere olayları (iş 32 ile).
- **İş 42, Luau betikleri bitti (`rowl-script`).**
  - **Ne zaman çalışır:** `on_enter` sahneye girince, değişken işlemlerinden sonra ve ilk satırla koşullardan önce. `on_line(n)` her yeni satırda, `on_exit` yol seçildikten sonra. Yükleme, geri sarma ve oyunun bitişi betik çalıştırmaz. Alan boşsa bu adlar kullanılır, doluysa yazarın verdiği ad.
  - **Neden hikâyenin içinde:** Taslaktaki `Script` aşaması geç kalırdı; koşullar girişte hesaplanır. Bu yüzden betiği `Story` çağırır, bot da aynı yoldan geçer.
  - **Hafıza:** Betik iki çağrı arasında hiçbir şey saklamaz, kalıcı olan yalnız değişkenlerdir. Kayıt ve geri sarma bu sayede doğru kalır. Hatalı çağrının değişiklikleri geri alınır.
  - **API:** `rowl.var_get`, `rowl.var_set`, `print` (`rowl.script.print` olayı, editör konsolu için) ve koşullarda `has`. Bilinmeyen ad ve kayıplı dönüşüm (2.5 → tam sayı) hatadır.
  - **Sınırlar:** 5 ms ve 64 MiB. 1000'den az kesme gören çağrı 50 ms'ye kadar bekler; yoksa bilgisayar meşgulken masum betik kesilirdi (ADR 0007'den sapma). Botta süre sınırı 100 ms.
  - **`kayip_tablo` 184/184 sahne**, `second_signal` 4/4, `first_light` 3/3, sorun 0. Dönüştürücü yalnız betiklerin kullandığı değişkenleri de bildirir.
  - **Ölçüm (PC, `rowl-script/examples/bench_script.rs`):** `on_enter` p99 15 µs, koşul p99 9 µs, yeni koşulu derlemek p99 35 µs.
  - **Eksik:** `math.random`, `rowl.on` ve sahne ile ses çağrıları Faz 2'de geldi (faz2-baslangic.md, iş 73–74). Genel betik API kaydı (`ScriptApiDesc`) ve şema göç betikleri yapılmadı. Android, web ve iOS'ta bu crate derlenmedi; kapı onu yalnız Linux'ta koşar.

### 0.1.1 D5 ve D6 sonucu: kapı B (2026-12-23)

`first_light` paketi, oyunun kendi kendine oynadığı ölçüm kipi (`rowl-player --trial <dosya>`; Android'de `TRIAL=1 build.sh`). 80 tuş, 1280×720 pencere ya da 640×320 emülatör.

| Ölçü | Gerçek Hyprland, RTX 5070, Vulkan | Emülatör: Android 16, 3 GB, yazılım GL | Bütçe (alt sınır) |
|---|---|---|---|
| Süreç başı → ilk kare | 405 ms | 0,40–0,93 sn | 1,0 sn / 3,5 sn |
| Tuş → kare p99 | 1,5 ms | 20,6 ms | 16 ms / 50 ms |
| Çizim p99 | 2,0 ms | 15,7 ms | 8 ms / 33,3 ms |
| Durağan 3 sn'de çizilen kare | 0 | 0 | 0 |
| Bellek tepe | 200 MB | 158 MB | 512 MB / 200 MB |

- "Tuş → kare" görüntünün ekran kartına verildiği andır; ekranın onu göstermesi (tarama) sayılmaz.
- Android 9 ve 16 emülatöründe açılış, dokunma, geri tuşu, üç kez arka plana gidip dönme çalıştı; dönüşte yalnız pencere yüzeyi yenilendi. Android 9'da Vulkan yok, 16'da yazılımla taklit; ikisinde de kendiliğinden GL'e geçti.
- **Altın kareler:** `apps/rowl-player/tests/golden.rs`, iki sahne. NVIDIA ile AMD arasında en büyük fark 2, farklı piksel 0 (sınır 8 ve %0,1). İlk koşu yuvarlak köşelerde 9 verdi; sınır yükseltilmedi, kenar yumuşatması düzeltildi.
- **Gerçek telefon (Honor DNY-NX9, Android 16, Adreno 720, Vulkan; 3 koşu, 2026-12-23):** ilk kare kurulumdan sonraki ilk açılışta 1,0 sn, sonra 0,27–0,31 sn; tuş→kare p50 4,4–4,9 ms, p99 6,2–8,9 ms; çizim p99 6,2–7,2 ms; dururken 0 çizim; en çok 197 MB.
- **Ölçülmedi:** gerçek alt sınır cihazı, tam kuruluma düşüş (uyumsuz yüzey elde edilemedi, yalnız kodda var).

**Plandan sapmalar**
- Yeni crate'ler: `rowl-game` (proje klasörü ya da paket okuma), `rowl-basis` (KTX2). `rowl-ui` sonraya kaldı; diyalog ve seçim kutusunu şimdilik oyuncu çizer.
- BC7 disk önbelleği yapılmadı (ADR 0009 eki).
- Android'de etkinlik bitince süreç de biter: winit aynı süreçte ikinci kez başlayamıyor.

### 0.1.2 D7 sonucu: kapı C (2026-12-23)

`first_light` projesi, editörün kendi kendini ölçtüğü kip (`rowl-editor <klasör> --trial <dosya>`): bir diyalog satırına 100 kez yazılır, yeni görüntünün çizildiği kareye kadar geçen süre ölçülür. RTX 5070, 1600×900 pencere, sahne 793×446.

| Ölçü | 3 sahne | 10 bin sahne | Bütçe |
|---|---|---|---|
| Harf → görüntü, ortanca | 12,4 ms | 12,3 ms | — |
| Harf → görüntü, p99 | 27,6 ms | 25,4 ms | 33 ms |
| En uzun (100 ölçümde 1) | 43,4 ms | 36,2 ms | — |
| Değişmeyen 1 sn'de çizilen görüntü | 0 | 0 | 0 |
| Bellek | 515 MB | 848 MB | — |

- Dosyada yalnız yazılan değer değişir; sıra, boşluk ve kaçışlar kalır (20 bin rastgele belgeyle de sınandı).
- Görüntü motordan kopyalanır (`CopySceneView`). Pencere görünmüyorken sistem saniyede bir kare verir; ölçüm görünür pencerede yapılmalı.
- Denemede çıkan ve düzeltilen hatalar: OpenGL araması Avalonia'nın yanında panik veriyordu (şimdi önce Vulkan); kapanışta motor iş parçacığı bitmeden süreç kapanıyordu; yarı görünen metne tıklamak satırın kalanını seçiyordu, yazınca siliniyordu.

**Plandan sapmalar**
- Yeni crate `rowl-stage`: penceresiz oyun ve resmi. Oyuncu ile editör aynı kodu kullanır.
- `Dock.Avalonia` kullanılmadı: yerleşim kendi modelimiz (`PanelLayout`), her panel her yere gidebilir. Sürükleyerek taşıma Faz 3'te.
- `include/rowl.h` üretilmez; C arayüzünün tek kullanıcısı C#. Üretilen dosyayı `build.rs` değil `cargo xtask bindings` yazar.
- Testler makinedeki .NET 11 çalışma zamanıyla koşar (hedef net10.0).
- **Android editörü (iş 45 ve 53'ün Android yarısı) yapıldı:** `Rowl.Editor.Android`, uzun metinde sistemin `EditText` kutusu. Android 9 ve 16 emülatöründe denendi: klasörden proje alma, sahne çizimi, yazma, geri alma, klavye payı, döndürme, süreç ölümünden dönme, projeyi klasöre geri verme (yalnız değişen satırlar farklı). Projeler uygulamanın kendi klasörüne kopyalanır, çünkü motor gerçek dosya ister; SAF ile yerinde açma K38. Honor'da (Android 16, 2026-12-23) proje alma, sahne, yazma, klavye payı, geri alma, süreç kapanınca dönme ve klasöre verme geçti; döndürme orada denenmedi. Çözümde değil, kapı onu derlemez: `editor/src/Rowl.Editor.Android/build.sh`.
- Editörün lisansı `rowl2/editor/LICENSE`: FSL-1.1-MIT, hak sahibi Ömer Seyfettin Özdemir (2026-12-23).

### 0.2 Kim ne yapar

| Rol | Model | İşler |
|---|---|---|
| Şef ve çekirdek yazarı | Opus 5.6 | Plan, arayüz ve test sözleşmesi, birleştirme, ölçüm, commit. Kendi yazdığı: 1, 2, 4, 9, 11, 13, 22, 23, 24, 25, 28, 47, 48 |
| Zor işçi (çok dosyalı, depoda gezen) | Sonnet 5.6, medium | 17, 20, 26, 27, 29, 30, 32–35, 37, 41, 42, 44, 49, 50, 51 |
| Ana işçi (yeni dosya, kalıplı iş, test verisi) | Muse Ember 1.1, max (opencode) | 3, 5–8, 10, 12, 14–16, 18, 19, 21, 31, 36, 38–40, 43, 45, 46, 52, 53 |
| Denetçi ve Ember'in yükseği | Gemini Helium, high | Bütün kodun ikinci göz denetimi; Ember'in geçemediği işler |

- Karar (Chaple, 2026-12-23): "veriye dayalı en mantıklı kararları ver". Ember max ile Helium high'ın kod ajanı puanı neredeyse aynı (45,9 ↔ 46,9). Ember ücretsiz, Helium haftalık kotalı. Bu yüzden hacimli iş Ember'e, dikkat isteyen iş Helium'a gider.
- Ember eski denemelerde istenmeden satır sildi. Bu yüzden ona yeni dosya yazdırılır, var olan dosyadaki farkı satır satır okunur.
- Hydrogen kullanılmaz (Chaple, 2026-12-23).
- Yazan model kendi kodunu denetlemez.

### 0.3 Bir işin yolu

1. Şef arayüzü ve kabul testlerini yazar. Testler işçiye gösterilirse mutasyon turu ve şefin ek testleri şarttır (§0.3.1).
2. İşçi dosyayı üretir. Dış modeller depoya yazmaz; çıktıyı şef uygular.
3. Şef derler, testleri ve katman denetimini koşar, farkı okur.
4. Başka bir model denetler. Bulgu ancak kodda doğrulanırsa düzeltilir.
5. İki denemede geçmeyen iş bir üst modele çıkar: Ember → Helium → Sonnet → Opus.
6. Kapı yeşilse commit ve push yapılır, bu tablo güncellenir.

- Aynı dosyaya iki işçi verilmez. Aynı anda en çok bir Sonnet ve üç dış işçi çalışır.
- Claude 5 saatlik kotası %85'e gelince yeni iş verilmez, ara sonuç kaydedilir.

### 0.3.1 D0–D5 başında orkestrasyon gerçekte nasıl işledi (2026-12-23)

Yeni oturum buradan aynı düzenle sürdürür. Sayılar oturum kaydından ve depodan (`407e96e`) çıkarıldı.

**Kim ne yazdı.** Pay, `rowl2` içindeki 19.475 satır test dışı Rust kodunda ilk yazana göre yaklaşıktır; şefin sonraki düzeltmeleri de o satırların içindedir.

| Model | Çağrı | Pay | Yazdığı | Sonuç |
|---|---|---|---|---|
| Opus 5.6 (şef) | bütün oturum | ~%53 | `rowl-schema` (Ember denemesinden sonra yeniden), `rowl-scene`, `rowl-module`, `rowl-runtime`, `rowl-save`, `rowl-story`, `rowl-storybot`; sözleşmeler, kabul testleri, bütün düzeltmeler | — |
| Sonnet 5.6 medium | 3 iş + 1 sınav | ~%30 | `rowl-telemetry`, `rowl-vfs` (imzalı paket), `rowl-convert` | Üçü de kullanıldı; denetim ve bot sonradan hata buldu, şef düzeltti |
| Muse Ember 1.1 max | 7 iş | ~%17 | katman denetimi, `rowl-util`, `rowl-platform`, 11 şema JSON'u, `gaps.rs` testleri, `input.rs`; proje biçimleri | 6'sı düzeltmeyle kullanıldı; proje biçimleri derlenmedi ve yeniden yazıldı |
| Gemini Helium high | 8 denetim | kod yok | D0, D1 (3), D2 (2), D3, D4 | Her denetimde gerçek hata çıktı; D3'te 8 bulgudan 7'si, D4'te 8'den 7'si düzeltildi |

- Plandan sapma: 26, 27 ve 30 Sonnet'e yazılmıştı, şef yazdı (kayıt çekirdeğiyle iç içeydi). D5'te 33, 37, 41, 42 plandaki gibi Sonnet'e verilebilir.
- `rowl-platform::input` Helium denetiminden geçmedi; iş 36 klavyeyle tamamlanınca denetlenir.

**Hangi iş kime.** Çekirdek, birbirine bağlı ya da karar isteyen: Opus. Kendi klasöründe kalan ama depoda gezmeyi isteyen, 1000 satırdan büyük iş: Sonnet. Sözleşmesi bir isteme sığan yeni dosya, test ya da veri: Ember. Hatayı arayan ikinci göz: Helium.

**Çağrılar.** `A=~/.claude/skills/ajan-orkestra`, `S` = oturumun scratchpad klasörü.

```bash
# Ember: yazar (3-7 dk). Arka planda koş.
$A/ajan.sh $S/is.md 'opencode/muse-ember-1.1-free#max' /tmp $S/is.prompt 1500
# Çıktıyı uygula. Kök, istemdeki yolların başladığı klasördür (rowl2/).
python3 $A/extract_files.py $S/is.md "$PWD"
# Helium: denetler (2-6 dk).
$A/ajan.sh $S/denetim.md gemini /tmp $S/denetim.prompt 840
# Mutasyon: testler gerçekten bir şey yakalıyor mu?
nice cargo mutants -p <crate> -f '**/<dosya>.rs' -j 4 --timeout 60 -o $S/mut
```

- Sonnet: Agent aracı, `model: sonnet`, `effort: medium`, yalnız tek klasöre yazma izni. O çalışırken şef başka klasörde sürer.
- Kısa döngü `rowl2/chk.sh <crate...>`; commit öncesi `rowl2/check.sh` (push'ta kendiliğinden koşar).

**İstem kalıbı.** Dış model depoyu görmez, her şey istemin içindedir.

- Yazan: rol ve "araç kullanma, dosya okuma"; yazılacak dosya yolu; madde madde sözleşme (sınır değerleri ve bozuk girdi dahil); yasaklar (`unsafe`, `unwrap`, yeni bağımlılık); ilgili kodun tamamı; çıktı biçimi `=== FILE: <yol> ===`.
- Denetleyen: "yalnız gerçek hata, üslup yok"; bağlam; sözleşme özeti; odak (veri kaybı, yanlış akış, panik, sessizce yutulan hata); en çok 10 bulgu (dosya + kopyalanmış satır, önem, güven, somut senaryo, düzeltme); "emin değilsen yazma"; kodun tamamı.

**Öğrenilenler**

- Ember var olmayan API uydurabilir (`Duration::saturating_duration_since`); derleyici yakalar, düzeltmesi küçüktür. Çok dosyalı büyük işte (proje biçimleri, 11 dosya) başarısız oldu: ona 1–4 dosyalık iş ver.
- Ember'e testleri de göstermek işe yaradı (iş 36: derlenince 8 testin hepsi geçti). Bedeli: işçi teste göre yazar. Bu yüzden ardından mutasyon koşulur ve şef testi genişletir (26 kaçak 4'e indi).
- Mutasyon ve Helium farklı hataları bulur, ikisi de gerekir: mutasyon testsiz satırı, Helium yanlış davranışı. İkisi aynı anda koşabilir.
- Bot üçüncü denetçidir: dönüştürücüdeki çift `set_variables` hatasını ne test ne Helium buldu.
- Helium bulgusu da kanıt değildir; her biri kodda doğrulanır.
- `cargo mutants` çalışma alanını kopyalar, `samples/` orada yoktur (`rowl-convert` için `-- --test mapping --test hostile --test save --test gaps`).
- Uzun sözleşmeli ve zor API'li işte (iş 42, `luau.rs`) Ember'in dosyası derlenmedi, var olmayan mlua çağrıları içeriyordu ve sınırın iki katı uzundu; şef yeniden yazdı. Kabul testleri olduğu gibi kaldı. Güvenlik sınırı ya da az bilinen kütüphane isteyen iş şefin.
- `extract_files.py` kod çiti ister; istemin sonunda çit içinde çıktı iste.
- Kota: Ember ücretsiz; Helium haftalık Gemini kotasından; Sonnet ve Opus aynı Claude 5 saatlik kotasından yer. %85'te yeni Claude işi verilmez, Ember işi sürebilir.

### 0.4 Rol seçiminin dayanağı

Artificial Analysis ham verisi, 2026-12-23. Kod ajanı puanı 100 üzerinden; maliyet iş başına.

| Model ve ayar | Kod ajanı puanı | Maliyet | Çıktı token'ı |
|---|---|---|---|
| Opus 5.6 medium | 57,6 | 1,64 $ | 26 bin |
| Sonnet 5.6 medium | 50,2 | 0,66 $ | 22 bin |
| DeepSeek V4.1 Flash 1214 max | 49,0 | 0,43 $ | 79 bin |
| Gemini Helium high | 46,9 | 1,27 $ | 52 bin |
| Muse Ember 1.1 max | 45,9 | 0,08 $ | 50 bin |
| GLM-5.3 max | 40,1 | 5,41 $ | 98 bin |
| Gemini Helium medium | 33,8 | 0,63 $ | 26 bin |

Kendi sınavımız: biçim koruyan JSON düzenleme (iş 49'un küçük hâli), tek deneme, 16 gizli test. Tek görev olduğu için yalnız eleme sayılır, sıralama kanıtı değildir.

| Model | Geçen test | Süre |
|---|---|---|
| Sonnet 5.6 medium | 16/16 | 39 sn |
| Gemini Helium medium | 16/16 | 47 sn |
| Muse Ember 1.1 (opencode varsayılan ayarı) | 16/16 | 120 sn |
| big-pickle (kimliği belirsiz) | 16/16 | 220 sn |
| SubQ Savant 1.4 | 16/16 | 258 sn |
| Hy4 Flash | 15/16 | 114 sn |
| Iceman | 16/16 | 457 sn |
| DeepSeek V4.1 Flash | kod yarıda kesildi, derlenmedi | 537 sn |
| MiMo V2.6 Flash, Nemotron 3.5 Super VL | 540 sn'de yanıt yok | — |

GLM-5.3 (OpenRouter ücretsiz) ve NVIDIA üstündeki Kimi ile GLM deneme çağrısına bile yanıt vermedi.

- Helium medium bu sınavı geçti, ama uzun ajan işinde high'ın 13 puan altında. Bu yüzden high kullanılır.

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
| 37 | Metin temelini kur. parley yerleşimi, paketle gelen yazı tipleri ve yedek listesi; önce daktilo, ruby ve wgpu atlası doğrulanır. Harf çizici glifo: `spikes/part-compare/MEASURE.md` | `0004-cizim-metin.md:102`; `faz0-yol-haritasi.md:123` | 32 | M | Türkçe ve Arapça doğru dizilir. Eksik glif 0; Android sistem yazı tipleri yalnız açık yedek listesiyle kullanılır |
| 38 | COLRv1 emoji çizicisini tamamla | `olcumler-2026-12-11.md:25,177,191` | 37 | M | Honor sistem emojisi renkli çizilir. Eksik yollar testte görünür olur |
| 39 | Geniş ruby taşmasını düzelt | `faz0-yol-haritasi.md:123` | 37 | S | Geniş okunuş tabana sığar ya da sıkışır. Taşma testi geçer |
| 40 | KTX2 yazıcısını uygun hale getir. libktx uyumlu yazıcı ve PC BC7 dönüşüm önbelleği. Resmî Basis Universal 2.5 bağı: `spikes/part-compare/MEASURE.md` | `0009-varlik-hatti.md:80-82,98-100`; `olcumler-2026-12-11.md:94` | 32 | M | Üretilen dosya dış araçla açılır. UASTC, RDO ve zstd3 varsayılan olur. Arayüzde ETC1S kullanılmaz |
| 41 | Ses temelini kur. cpal `realtime`, kendi karıştırıcı, libopus ve Symphonia. Ölçüm: `spikes/part-compare/MEASURE.md` | `0005-ses.md:78-82`; `motor-modulleri.md:66` | 19 | M | Efekt gecikmesi bütçe altında kalır (`butceler.md:64`). Biten müzik underrun sayılmaz (`dikey-dilim.md:78`) |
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
| K27 düzeltme listesi: geldi, prototipte yapıldı | Bekleten yok | `faz0-yol-haritasi.md` karar 43 |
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

