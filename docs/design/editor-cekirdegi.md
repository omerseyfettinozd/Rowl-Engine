# K36: Editör çekirdeği

- **Durum:** Öneri, Chaple onayı bekliyor (2026-12-06).
- **Deneme:** `spikes/history/src/lib.rs`, `spikes/history/src/bin/hist.rs`. Ham sayılar: `spikes/history/results/pc.txt`, `spikes/history/results/honor.txt`.
- **İlgili:** K1 (`docs/design/veri-modeli.md`), K3 ve K23 (`docs/adr/0003-kopru-ve-surec.md`), K10, K11 (`docs/design/telemetri.md`), K19 (`docs/design/oyun-dongusu.md`), K24, K28, K29, K31 (`docs/design/kod-duzeni.md`), K32 (`docs/design/motor-modulleri.md`), K37 (`docs/design/ajan-test-altyapisi.md`), K43, K45, `docs/design/faz0-yol-haritasi.md` §5b.

## 1. Sorun

Bugünkü eski editörde durum kırılgandır:
- Denetçi alan değişiklikleri geri alınamıyor (`docs/design/faz0-yol-haritasi.md` K36).
- Geri alma yalnız bellekte tutuluyor ve en fazla 50 adımla (`MaxHistory = 50`) sınırlı; editör kapanınca yığın kayboluyor.
- Her eylem için `IUndoAction` arayüzünü uygulayan 19 ayrı sınıf elle yazılmış durumda.
- Otomatik kayıt ve çökme kurtarma editör tarafında ayrı bir parça olarak duruyor; "kaydedilmemiş değişiklik" uyarısı riskini koruyor.

Yeni editörde her değişiklik tek bir komut yolundan geçer ve kalıcı geçmiş deposuna yazılır.

## 2. Komut sistemi

- **Her değişiklik bir komut:** Sahne ekleme/silme, nesne taşıma, bileşen ekleme/çıkarma ve şemadaki herhangi bir alanın değiştirilmesi aynı komut arayüzünden geçer. Her alan geri alınabilir.
- **Çoklu dosya desteği:** Bir komut birden çok dosyaya dokunabilir (`writes`: yol + yeni içerik ya da silme işareti). Örneğin sahne adı, yönlendirme dosyası ve proje bildirimi tek komutta güncellenir.
- **Komutların birleştirilmesi:** Aynı alana art arda yapılan hızlı yazmalar (örneğin yazı yazarken her tuş vuruşu ya da kaydırıcı sürükleme adımları) etkileşim oturumu ya da kısa bir bekleme penceresi içinde tek komutta birleştirilir. Yazar geri alınca harf harf değil anlamlı adım geri alınır.
- **Toplu komut:** Çoklu nesne silme, sürüm geri döndürme veya dönüştürme gibi işlemler tek komut olarak kaydedilir ve tek adımda geri alınır/yinelenir.
- **Yapay zekâ ve MCP yolu (K45):** Editör içi yardımcı ile dış ajanlar (Claude Code, Gemini CLI vb.) projeyi MCP sunucusu üzerinden okur ve **aynı komut yolundan** değiştirir. Böylece ajanın yaptığı her işlem doğrulanır ve yazar tarafından tek tıkla geri alınabilir. Riskli toplu ajan değişikliklerinden önce otomatik kayıt noktası alınır.

## 3. Kalıcı geçmiş deposu (`<proje>/.rowl/history/`)

Sahne başına tek dosya düzenine (`docs/design/veri-modeli.md` §13.1) uygun olarak geçmiş proje içinde `.rowl/history/` klasöründe tutulur:

```text
<proje>/.rowl/history/
  journal.log           # eklemeli işlem günlüğü (satır başına JSON)
  objects/<2h>/<62h>    # blake3 özetli, zstd sıkıştırmalı içerik nesneleri
  tmp/                  # nesne yazımları için tek geçici klasör
```

### 3.1 Yazma sırası ve çökme güvenliği
1. **İçerik nesneleri:** Değişen dosyaların önceki (henüz yoksa) ve yeni içerikleri `objects/` altına yazılır. Her yazım `tmp/` altında geçici dosya + `fsync` + yeniden adlandırma + dizin `fsync` ile atomik yapılır.
2. **Önce günlük (write-ahead log):** `journal.log` sonuna komut satırı eklenir ve `sync_data` (`fsync`) çağrılır.
3. **Atomik dosya değiştirme:** Proje dosyaları yanındaki `.rowltmp` geçici dosyasına yazılıp `fsync` + yeniden adlandırma + dizin `fsync` ile değiştirilir (silmede dosya kaldırılıp dizin `fsync` edilir).
4. **Açılışta kurtarma:**
   - Proje klasöründeki ve `history/tmp/` altındaki yarım kalmış `.rowltmp` dosyaları silinir (nesne deposu taranmaz).
   - `journal.log` sonundaki satır sonu (`\n`) ile bitmeyen yırtık kuyruk kesilip `fsync` edilir.
   - Günlükteki son kayıt diskte yarım uygulanmış olabileceğinden disk durumu son kaydın hedef durumuna ileri sarılır (`rolled_forward`). Dışarıdan elle değişmiş dosya varsa üzerine yazılmaz, dış değişiklik olarak işaretlenir.

### 3.2 İçerik adresli nesneler ve delta sıkıştırma
- **Özet:** Ham baytların `blake3` özeti alınır; değişmeyen sahne ve görseller yinelenmez. Okuma sırasında `blake3` özeti yeniden doğrulanır.
- **Biçim:**
  - `F` (tam): tür baytı + ham boyut (`u32 LE`) + `zstd` (seviye 3) verisi.
  - `D` (delta): tür baytı + ham boyut (`u32 LE`) + zincir derinliği (`u8`, sınır `max_depth = 32`) + 64 baytlık taban özeti + taban dosyanın önceki sürümünü ham sözlük (raw dictionary) olarak kullanan `zstd` verisi.
- **Ağaç bildirimi:** Anlık görüntülerdeki dosya-özet haritası (`Tree`) da nesne olarak ve bir önceki ağaç bildirimine göre delta biçiminde saklanır.

### 3.3 Geri al/yinele, noktalar, geri döndürme ve deneme dalı
- **Kalıcı geri al/yinele yığını:** Açılışta `journal.log` okunarak (`Checkpoint`, `Cmd`, `Undo`, `Redo`) geri al ve yinele yığınları yeniden kurulur. Geri alma ve yineleme editör kapanınca kaybolmaz; her `Undo`/`Redo` da günlüğe yazılır.
- **Otomatik ve isimli noktalar (`Point`):**
  - "Kaydedilmemiş değişiklik" kavramı kalkar; her değişiklik komutla hemen diske yazılır. Elle kayıt, **isimli kayıt noktası** oluşturmaktır (ör. "bölüm 3 bitti").
  - Otomatik noktalar çalışırken birkaç dakikada bir, kapanışta ve riskli işlemlerden önce (sahne silme, mod kurma, ajan değişikliği, dönüştürme) alınır.
- **Geri döndürme (`revert_to`):** Yazar geçmiş zaman çizelgesinden tüm projeyi ya da **yalnız tek bir sahneyi/dosyayı** seçilen bir noktaya döndürebilir. Önce fark önizlemesi gösterilir; geri dönüşün kendisi de geri alınabilir bir komut olarak kaydedilir.
- **Deneme dalı (§5b):** "Deneme başlat" (`TrialBegin`) mevcut ağacı işaretler. Yazar özgürce deneme yapar. "Kabul et" değişiklikleri projede bırakır; "Vazgeç" (`TrialEnd`) tek tıkla başlangıç ağacına döner ve bu geri dönüş de tek adımda geri alınabilir. Yazar Git bilmek zorunda değildir.

### 3.4 Saklama kuralı ve çöp toplama
- **Saklama:**
  - Son **1 gün**: her değişiklik ayrıntılı tutulur.
  - **1–7 gün**: saatlik son durum.
  - **7–30 gün**: günlük son durum.
  - **30 gün öncesi**: tek bir taban noktaya (`Checkpoint`) katlanır.
  - **İsimli noktalar**: sonsuza dek korunur, hiç silinmez.
  - Toplam boyut sınırı ayarlanabilir (telefonda daha düşük).
- **Çöp toplama (mark-and-sweep + yeniden paketleme):** Canlı günlük kayıtlarının işaret ettiği tüm ağaçlar ve nesneler işaretlenir. Tabanı ölmüş olan canlı delta nesneleri, zinciri koparmamak için aynı dosyanın bir önceki canlı sürümüne göre yeniden delta ya da tam nesne olarak paketlenir (`repacked`); ardından işaretlenmemiş ölü nesneler silinir.
- **Git (K29):** Yerel geçmiş Git olmadan çalışır (telefonda Git yoktur). Git, iş birliği ve paylaşım için isteğe bağlı ayrı katmandır.

## 4. Ölçümler

Test ortamı: PC Ryzen 9 8940HX, işlemci 1,7 GHz'e sınırlı, btrfs. Honor: aarch64, `adb shell`, `/data/local/tmp` (f2fs, `fsync_mode=nobarrier`), telefon boştayken.

| Ölçüm | PC | Honor | Sonuç / Not |
|---|---|---|---|
| `restart` (kapatıp açınca undo/redo) | geçti | geçti | Yığınlar ve dosya durumu korundu |
| `trial` (deneme dalı kabul/vazgeç) | geçti | geçti | Vazgeç geri alınabilir tek komut |
| `revert` (tüm proje / tek dosya) | geçti | geçti | Geri dönüş geri alınabilir |
| 100 `SIGKILL` çökme turu | bozulma 0, yırtık günlük 0, ileri sarılan 71 dosya | bozulma 0, yırtık günlük 0, ileri sarılan 34 dosya | Silinen `.rowltmp`: PC 35 / Honor 24; okunamayan nesne: 0 |
| Düzenleme gecikmesi (`fsync` açık) | p50 6,97 ms · p99 8,55 ms · max 142,9 ms | p50 13,3 ms · p99 25,8 ms · max 90,6 ms | 220 dosya, 6,7 MB proje; 10 bin düzenleme |
| Düzenleme gecikmesi (`fsync` kapalı) | p50 0,69 ms (p99 1,01 ms) | p50 0,27 ms (p99 2,52 ms) | Bellek + yazma çağrısı maliyeti |
| 10 bin düzenleme geçmiş boyutu | delta 17,3 MB · tam 26,0 MB | aynı | 47 görsel düzenlemesi, 10 222 nesne, günlük 2,6 MB |
| 10 bin düzenleme sahne geçmişi | delta 3,9 MB · tam 12,6 MB | aynı | ~3,2 kat küçülme |
| Proje açılışı | 21 ms | 22,9 ms | 220 dosya, 6,7 MB proje, 10 bin yığın |
| Nesne okuma (son 200 kayıt) | p50 0,456 ms · max 0,99 ms | p50 0,419 ms · max 0,83 ms | Delta zinciri çözme dahil |
| 40 gün GC (20 bin düzenleme) | 20 435 → 696 kayıt · 20/20 isimli nokta korundu · 5,5 sn | aynı sonuç · 4,8 sn | Nesne 20 241 → 9 928; 4 264 yeniden paketleme |

## 5. Ölçümden çıkan sonuçlar

- **Yazma arayüz iş parçacığında olmamalı:** `fsync` açıkken ortanca süre PC'de `6,97 ms`, Honor'da `13,3 ms` (p99 `25,8 ms`, kare bütçesini aşar); kapalıyken `0,69` / `0,27 ms`'dir. `60 Hz` kare bütçesi (`16,7 ms`) içinde arayüzün donmaması için arayüz komutu bellekteki modele hemen uygulanmalı, disk ve `fsync` yazımı ayrı bir **yazıcı iş parçacığına** kuyrukla aktarılmalıdır.
- **Seyrek takılmalar gizlenir:** Ölçülen `max 142,9 ms` gibi dosya sistemi `fsync` sıçramaları arka plan yazıcı iş parçacığında kaldığında arayüz akıcılığını etkilemez.
- **Delta sıkıştırma etkilidir:** Sahne geçmişi `12,6 MB`'tan `3,9 MB`'a düşmüştür; okuma maliyeti en kötü durumda `1 ms` altındadır (`0,99 ms`).
- **Çökme kurtarma kanıtlandı:** 100 rastgele `SIGKILL` turunda hiçbir veri ya da günlük kaydı bozulmamış, yarım kalan 71 dosya yazımı açılışta güvenle ileri sarılmıştır.
- **GC arka planda koşmalı:** 40 günlük temizlik `5,5 sn` sürmüştür; kullanıcıyı bekletmemek için boşta veya kapanışta arka planda çalıştırılmalıdır.

## 6. Diğer çekirdek parçalar (kısa tasarım)

Bu parçaların depo dışındaki çalışma süreleri bu aşamada ölçülmemiştir.

### 6.1 Otomatik kayıt zamanlaması
- Her komut arka plan yazıcısıyla diske aktığı için klasik "kaydedilmemiş değişiklik" durumu yoktur.
- Otomatik kayıt noktaları (`Point { named: false }`) iki durumda üretilir: belirli aralıklarla (çalışırken birkaç dakikada bir) ve riskli işlemlerden önce (sahne silme, mod kurma, ajan değişikliği, dönüştürme) ile editör kapanışında.
- *Durum:* Depo yazma hızı ölçüldü; zamanlayıcı ve kapanış kuyruğu boşaltma kuralları ölçülmedi — tasarım, Faz 1'de yapılır.

### 6.2 Proje denetleyici (linter) ve K37 hikâye botu ilişkisi
- İki aşamalı doğrulama uygulanır:
  - **Anlık yapısal denetim:** kırık sahne bağlantısı, eksik ya da bozuk varlık, bilinmeyen değişken/karakter/stil referansı, `redirects.json` döngüsü, boş/tehlikeli betik, eksik çeviri anahtarı.
  - **Akış denetimi (`rowl-storybot`, K37):** kaydetme sonrasında arka planda çalışarak erişilemeyen sahneyi, hiç seçilemeyen seçeneği, bütün seçenekleri yanlış çıkan menüyü (`choice_all_false`) ve çıkışı olup koşulu tutmayan sahneyi bulur; her sorun için en kısa yeniden üretim yolunu üretir.
- Sorunlar editörde tek listede toplanır; tıklandığında ilgili sahne ve alana gider, bot bulgularında "yolu oynat" düğmesiyle doğrudan o noktaya yürünür. Hata düzeyindeki bulgular dışa aktarmayı (paketlemeyi) durdurur.
- *Durum:* Botun kendisi K37'de ölçüldü; editör içi canlı denetleyici (≤ 200 ms hedefi) ve tüm kural takımı ölçülmedi — tasarım, Faz 1'de yapılır.

### 6.3 Genel arama
- Proje içindeki sahne başlıkları, nesne/bileşen adları, şema alan değerleri, diyalog metinleri (`content_id` ve çeviri katalogu), karakterler ve değişkenler ortak bir dizinde aranır.
- Eski editördeki gibi alan önekli sorgular (`speaker:`, `asset:` vb.) ve süzgeçler desteklenir; sonuç seçildiğinde ilgili sahne, nesne ve alana odaklanılır.
- Hedef bütçe (`docs/design/butceler.md`, 1000 sahne): masaüstünde ≤ 100 ms, tablette ≤ 200 ms, orta Android'de ≤ 300 ms.
- *Durum:* Ölçülmedi — tasarım, Faz 1'de yapılır.

### 6.4 Hikâye hata ayıklayıcı (oyna modu §5b)
- **Aynı motor:** Editörde oynatılan oyun, oyuncu sürümüyle aynı motordur (`rowl-runtime`). Baştan, geçerli sahneden veya seçili satırdan başlatılabilir; başlangıç değişkenleri için test profili seçilebilir.
- **Oynarken düzenleme (K28):** Metin, görsel ve sahne değişiklikleri komut sistemiyle hemen projeye yazılır ve çalışan oyun o sahneyi canlı yeniler. Oyun durumu (değişkenler, ilerleme) ise Durdur'da atılır.
- **Hata ayıklama araçları:** Sahne/düğüme kesme noktası koyma, değişken izleme ve oynarken elle değiştirme, adım adım ilerleme, geri sarma (karar 18), hızlandırma ve okunanı atlama.
- **Telemetri bağlantısı (K11):** Akış ve koşul olayları (`scene.enter`, `story.line_shown`, `story.choice_made`, `choice.all_false`) telemetri yoluna düşer; yazar ve ajanlar "bu seçenek neden görünmedi?" sorusunu buradan inceler.
- *Durum:* Ölçülmedi — tasarım, Faz 1'de yapılır.

## 7. Rust / C# sınırı

- **Öneri:** Editör çekirdeğinin tüm iş mantığı — komut yürütme ve birleştirme, şema doğrulama, `.rowl/history/` deposu, arka plan yazıcı iş parçacığı, deneme dalı, proje denetleyicisi, genel arama dizini ve oyna modu/hata ayıklayıcı durumu — **`rowl-editor-core` (Rust)** crate'inde durur. `Rowl.Editor.Core` (C#) yalnızca ViewModel'leri, panel kayıt defterini (K9/K10), seçim/arayüz durumunu ve ince komut çağrılarını tutar.
- **Gerekçeler:**
  - **Düşük köprü maliyeti (K3 + K23):** `csbindgen` ile aynı süreçte köprü geçişi Linux'ta `4,7 ns`, Honor'da `94,4 ns` olup C# çöp toplayıcısına yük bindirmez (`docs/adr/0003-kopru-ve-surec.md`).
  - **Tek gerçek kaynak:** Proje okuyucu/yazıcı, `rowl-schema`, `rowl-story`, `rowl-storybot` ve `rowl-convert` Rust'tadır. Komut ve geçmiş katmanı Rust'ta olursa MCP ajanları ve CLI araçları da C# arayüzü olmadan aynı güvenli komut yolunu kullanır.
  - **Kod tekrarını önleme:** C# tarafında 19 ayrı `IUndoAction` sınıfı ve ikinci bir proje modeli tutma gereği ortadan kalkar; her alan şemadan doğrudan okunup yazılır.
  - **Taşınabilir yazıcı ve güvenlik:** `blake3`, `zstd`, `fsync` kuyruğu ve çökme kurtarma 5 platformda tek Rust koduyla çalışır.

## 8. Açık sorular ve kalanlar

- **Honor f2fs `nobarrier`:** Telefondaki `/data` bölümü `fsync_mode=nobarrier` ile bağlı. Süreç çökmesine karşı sağlam (100/100), ama ani güç kesilmesinde son birkaç kaydın kaybı olabilir. Elektrik kesme testi yapılamadı; Faz 1'de uygulama verisi klasöründe yeniden ölçülecek.
- **Windows / NTFS ve macOS / APFS:** `fsync` ve dizin senkronizasyonu maliyetleri ile atomik yeniden adlandırma davranışı Windows ve macOS'ta ölçülmedi.
- **Dış değişiklik algılama:** Git (`K29`) veya dış editörle değişen dosyaların (`external`) çalışma anında ve açılışta algılanıp kullanıcıya gösterilmesi ve geçmişe düzenli kaydedilmesi.
- **Komut birleştirme penceresi:** Ardışık yazma ve sürükleme işlemlerini tek komutta birleştirme sürelerinin gerçek yazar testiyle (`K52`) ayarlanması.
- **Arka plan yazıcı kuyruğu sözleşmesi:** Kapanışta kuyruğun boşaltılması, yazma hatasında arayüze geri bildirim ve panik sonrası yeniden kurulum (`ADR 0003`).
- **Mobil boyut sınırı:** Telefonlarda (K26) `.rowl/history/` için varsayılan disk kotası ve otomatik GC eşiği.
- **Faz 1 tasarımları:** Otomatik nokta zamanlayıcısı, canlı denetleyici, genel arama ve hikâye hata ayıklayıcı tasarımı ile bütçe ölçümleri.
- **Oyna modu süreci (K23 + K24):** Masaüstü ve Android'de ayrı süreç seçeneği kesinleşince "oynarken canlı yenileme" kanalının buna göre bağlanması.
