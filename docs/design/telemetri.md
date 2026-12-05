# K11: Telemetri ve olay toplama

- **Durum:** **Kabul edildi (Chaple, 2026-12-06).** Deneme `spikes/runtime/` (§9).
- **Tarih:** 2026-11-29
- **Kural (Chaple):** "Motorda olan her türlü aktivite geliştirme aşamasında bir veridir; sürekli toplanıp bize ulaşmalı."

## 1. Amaç
Geliştirme sırasında motorun ve editörün yaptığı her şey yapılandırılmış olay olarak kaydedilir ve geliştiriciye ulaşır: Chaple'a ve ajanlara. Bu kayıtlarla iki iş yapılır:
- **Önceden görmek:** Yavaşlayan sahne geçişleri, artan yükleme süreleri, sık görülen uyarılar, betik hataları.
- **Hata olunca nedenini bulmak:** Çökmeden önceki son olaylar kaybolmaz.

## 2. Ne toplanır (olay katalogu, ilk sürüm)

| Alan | Olay | Veri |
|---|---|---|
| Yaşam döngüsü | `app.start`, `app.suspend`, `app.resume`, `app.exit` | platform, sürüm, cihaz sınıfı, açılış süresi |
| Sahne | `scene.enter`, `scene.exit` | sahne kimliği, yükleme / ilk kare süresi |
| Kare | `frame.stats` (saniyede 1 özet) | ortalama / p99 kare süresi, takılma sayısı |
| Varlık | `asset.load` | tür, boyut, süre, önbellekten mi |
| Ses | `audio.start`, `audio.underrun` | gecikme, kanal |
| Betik | `script.error`, `script.slow` | dosya:satır, mesaj, süre |
| Kayıt | `save.write`, `save.load`, `save.fallback` | süre, boyut, geri dönülen sahne |
| Hata | `error`, `warn`, `panic` | modül, kod, mesaj, yığın izi |
| Editör | `editor.action` | eylem adı, süre (Denetçi ve Hiyerarşi yenileme süreleri dahil) |
| Mod | `mod.load`, `mod.error` | mod kimliği, sürüm |

**Toplanmayanlar:**
- Oyuncunun yazdığı metin, dosya içerikleri, kişisel bilgi.
- Kimlik yerine rastgele bir oturum numarası kullanılır.

## 3. Nasıl (önerilen mimari)

```
motor (Rust, rowl-telemetry crate)
  └─ tracing olayları ──► halka tampon (bellekte, son N olay; çökmede diske dökülür)
                         ├─► yerel JSONL dosyası (dönen, boyut sınırlı)
                         └─► canlı akış: geliştirici toplayıcısı (yerel ağ / adb ileri yönlendirme)
editör (C#) ── aynı olay biçimi ──► aynı toplayıcı
toplayıcı ── özet + uyarı ──► Chaple / ajan (RowlEye üzerinden okunabilir)
```

**Teknoloji:**
- **Olay kaynağı:** `tracing` (MIT, Rust'ın yaygın standardı). Tüm platformlarda çalışır, kapalıyken ek yükü yok denecek kadar az.
- **Biçim:** Satır başına bir JSON nesnesi (JSONL). Ortak alanlar:
  - `ts`: zaman damgası,
  - `session`: oturum numarası,
  - `platform`: platform,
  - `build`: sürüm,
  - `kind`: olay türü,
  - `data`: olaya özgü veri.
- **Çökme:** Halka tampon bir **mmap dosyasıdır** (§9). Süreç panic, abort ya da segfault ile ölse de çekirdek sayfaları dosyaya yazar; sinyal işleyici gerekmez. Sonraki açılış halkayı okur, eksik kayıtları kurtarıp toplayıcıya gönderir. Yığın izi için panic kancası yine kurulur. Bugünkü `CRASH_LOG_CONTRACT.md` sözleşmesi temel alınır.
- **Mobil:** Olaylar uygulamanın kendi veri klasörüne yazılır. Geliştirmede `adb` ile çekilir ya da yerel ağ üzerinden canlı akar.
- **Yeniden kullanılacaklar:**
  - Bugünkü `engine/src/c_api_observability.cpp` uçları,
  - editörde `Tools/RowlEye/Ai/AiTelemetryHub.cs` (halka tampon ve yayın),
  - çökme günlüğü sözleşmesi.

## 4. Sürüm türüne göre

| Sürüm | Varsayılan | Nereye |
|---|---|---|
| Geliştirme (editör + oynatma) | **Açık, her şey** | Yerel dosya + toplayıcı |
| Test sürümü (test kullanıcıları) | Açık, bilgilendirmeyle | Toplayıcı sunucusu (ileride) |
| Oyuncu sürümü | **Kapalı.** Yalnız açık rızayla ve yalnız çökme ile performans özeti | Yazarın seçtiği sunucu |

Oyuncu verisi KVKK/GDPR kapsamındadır. Bu yüzden:
- rıza ekranı gösterilir,
- toplanan veri anonimdir,
- oyuncu ayarlardan kapatabilir.

Çıktı alma ekranı (Faz 4) bu ayarı yazara sorar.

## 5. Deneme ve eşikler
- **Adaylar:** `tracing` + kendi JSONL alıcısı · `opentelemetry` crate (daha ağır, sunucu tarafı hazır) · tamamen kendi sistemimiz.
- **Deneme görevleri:**
  - Saniyede 10 bin olay üretmek.
  - Çökme anında son 1000 olayın diske düştüğünü doğrulamak.
  - Android'de dosyaya yazıp `adb` ile çekmek.
- **Eşikler:**
  - Açıkken olay başına 1 µs'nin altında.
  - Kapalıyken ölçülemeyecek kadar küçük.
  - Çökmede veri kaybı yok.
  - Dosya boyutu sınırlı (varsayılan 50 MB, eskiler silinir).

## 6. Kararlar (Chaple, 2026-11-29)
1. **Şimdilik yerel.** Geliştirme yalnız bu bilgisayarda yapılıyor. Olaylar yerel JSONL dosyasına ve yerel toplayıcıya gider. Telefondaki olaylar `adb` ile çekilir. Ağ üzerinden dışarı hiçbir şey gönderilmez.
2. **İleride uzak sunucu kesin eklenecek.** Bu yüzden olay biçimi ve gönderici, uzak bir hedef eklenebilecek şekilde tasarlanır (`Sink` arayüzü: dosya / yerel / uzak). Uzak hedef ve gizlilik metni o zaman yazılır.
3. Test kullanıcılarından veri toplama konusu uzak sunucuyla birlikte ele alınacak.

## 7. Geliştirici telemetrisi ile yazarın oyuncu analitiği ayrı (3. tarama)
Bu belge **geliştirici telemetrisini** anlatır: motorun ve editörün sağlığı, bize (Chaple ve ajanlara) gelir. Yazarların isteyebileceği **oyuncu analitiği** ayrı bir konudur. Örnek: "oyuncuların yüzde kaçı A seçeneğini seçti".

| | Geliştirici telemetrisi | Yazarın oyuncu analitiği |
|---|---|---|
| Kim için | Rowl geliştiricileri | Oyunun yazarı |
| İçerik | Performans, hata, çökme, editör eylemleri | Seçim oranları, bölüm bitirme, oyun süresi |
| Varsayılan | Geliştirmede açık, oyuncu sürümünde kapalı | Kapalı; yazar açarsa oyuncudan ayrıca rıza alınır |
| Nereye | Rowl toplayıcısı (şimdilik yerel) | Yazarın seçtiği hedef (ileride) |

- İkisi aynı `tracing` olay biçimini ve `Sink` arayüzünü kullanabilir. Ancak **ayrı kanallardır**: bir kanalın verisi diğerine akmaz.
- Oyuncu analitiği K38 (platform hizmetleri) ve uzak sunucu kararıyla birlikte ele alınır. Faz 0'da yalnız bu ayrım kayda geçer.

## 8. Biçim kararı ve ajan erişimi (karar 4, 2026-11-29)
Chaple: "Her türlü veri çok lazım. Geliştirme için senin veriye ihtiyacın var; her şeyi görüp ona göre geliştirmen lazım." Bu yüzden seçilen yol en çok veriyi en kolay okunur hâlde tutar.

**Seçilen yol:** `tracing` → OpenTelemetry veri modelinde JSONL.
- **Üç tür kayıt:**
  - **Span:** başı ve sonu olan işler, iç içe süre ağacı. Ör. "sahne yükleme → görsel çözme → ses açma". Nerede yavaşladığı görülür.
  - **Olay:** tek anlık şeyler. Ör. hata, seçim, kayıt.
  - **Ölçü:** sayaç ve dağılımlar. Ör. kare süresi, bellek, sırada bekleyen iş.
- **Adlar:** OpenTelemetry standardı (`service.name`, `trace_id`, `span_id`, `code.filepath`…). Sunucu geldiğinde `tracing-opentelemetry` ile OTLP göndericisi Sink olarak takılır. Kod değişmez.
- **Geliştirme sürümünde her şey açık:**
  - en ayrıntılı seviye,
  - editörün her eylemi,
  - motorun her alt sistemi,
  - çökme ve yığın izi,
  - eşik aşılınca (ör. 50 ms'yi geçen kare) o anın ekran görüntüsü ve son 1000 olay.

**Ajan erişimi** (asıl amaç: ajanın her şeyi görmesi):
- **`rowl-telemetry` aracı:**
  - JSONL dosyalarını yerel bir veritabanına (SQLite) işler ve sorgu sunar.
  - Örnek sorgular: "son oturumdaki en yavaş 10 sahne", "bugünkü hatalar", "şu sahnenin yükleme süresi zaman içinde".
- **Ajan bağlantısı:** Aynı sorgular bir MCP sunucusu olarak açılır. Ajan veriyi dosya karıştırmadan, doğrudan sorarak okur. RowlEye'ın yeni karşılığı K37 de bunu kullanır.
- **Özet raporu:** Her oturum sonunda kısa bir rapor yazılır: süreler, eşik aşımları, yeni hatalar.

**Neden tam OpenTelemetry kütüphanesi değil:** Kütüphane ağır, telefonda ek yük getirir ve şu an sunucu yok. Veri modeli aynı olduğu için ileride geçiş maliyetsizdir.


## 9. Deneme sonuçları (2026-12-06)
Deneme: `spikes/runtime/` (`src/telemetry.rs`, `src/bin/telemetry.rs`). Ham sayılar: `spikes/runtime/MEASURE.md`.

**Yapı:**
- Kendi `tracing` katmanımız. Kayıt çağıran iş parçacığında bir kez JSON'a çevrilir.
- Sonra iki yere kopyalanır:
  1. 4 MB'lık mmap halka dosyası (`ring.bin`),
  2. yazıcı iş parçacığının 20 ms'de bir `events-NNN.jsonl` dosyasına yazdığı tampon (50 MB'ta döner).
- Her kaydın sırası `seq` alanında tutulur. Kurtarma bu alana göre sıralar ve tekilleştirir.

**Eşiklerle karşılaştırma:**

| Eşik (§5) | PC | Honor | Sonuç |
|---|---|---|---|
| Açık olay < 1 µs | 650–680 ns | 504 ns | ✅ |
| Kapalı olay ölçülemeyecek kadar küçük | 1,3 ns | 0,8 ns | ✅ |
| Saniyede 10 000 olay | %1 işlemci, kayıp 0 | %6,8 işlemci, kayıp 0 | ✅ |
| Çökmede son 1000 olay | panic / abort / segfault 3/3 | 3/3 | ✅ |
| Dosya boyutu sınırlı | 50 MB × 4 dosya | aynı | ✅ |
| Android'de dosyaya yazıp `adb` ile çekmek | — | `/data/local/tmp`'te çalıştı | ✅ |

- **Maliyet dağılımı** (PC):
  - dağıtım 25 ns,
  - saat okuma 70–80 ns,
  - JSON yazımı ~400 ns,
  - kopyalar < 10 ns.
- `itoa`/`ryu` ve ara `String`'siz kaçış ile 940 ns'den 650 ns'ye indi.
- **Gerekirse sonraki adım:** sıcak yolda yalnız ikili alanları kopyalayıp JSON'u yazıcı iş parçacığında üretmek.
- **SQLite aracı:**
  - 80 000 kayıt 270–360 ms'de aktarıldı.
  - Örnek ajan sorguları 0,1–30 ms sürdü. Sorgular: en yavaş sahneler, hata/uyarı sayıları, decode payı, bir sahnenin süre geçmişi.
  - MCP sunucusu bu sorguları aynen açar.
- **`opentelemetry` crate'i denenmedi.** Veri modeli zaten aynı. Eşikler kendi katmanımızla karşılandı.

**Öneri:**
- `rowl-telemetry` crate'i bu katmanla yazılır.
- Faz 1'de `rowl-telemetry-cli`: SQLite aktarımı, sorgular, MCP.
