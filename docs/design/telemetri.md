# K11: Telemetri ve olay toplama (taslak)

- **Durum:** Taslak. Hedef kararı verildi (şimdilik yerel, §6); deneme yapılacak.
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
- **Çökme:** Rust tarafında panic kancası, C kütüphanelerinin çökmesi için sinyal işleyici. Çöken süreç halka tamponu diske yazar; sonraki açılışta toplayıcıya gönderilir. Bugünkü `CRASH_LOG_CONTRACT.md` sözleşmesi temel alınır.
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
