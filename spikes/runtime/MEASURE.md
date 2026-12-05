# K11 + K19 deneme ölçümleri (2026-12-06)

Ham çıktılar: `results/pc-telemetry.txt`, `results/pc-loop.txt`, `results/honor-telemetry.txt`, `results/honor-loop.txt`.

**Cihazlar:**
- **PC:** Ryzen 9 8940HX, Linux. İşlemci 1,7 GHz'e sınırlıydı (`scaling_max_freq`; donanım üst sınırı 5,4 GHz). Bu yüzden PC sayıları yavaş bir masaüstü gibi okunmalı.
- **Honor:** aarch64, Android. Başsız ikili `adb shell` ile çalıştı, telefon boştayken.

Komutlar:
```
cargo build --release
./target/release/telemetry bench|crashtest|query <dizin>
./target/release/looptest ecs|pacing|determinism|idle [saniye]
```

## K11 — telemetri

`src/telemetry.rs`, bir `tracing` katmanıdır:
- Her kayıt çağıran iş parçacığında bir kez JSON'a çevrilir.
- Sonra iki yere kopyalanır:
  1. **mmap halka dosyası** (`ring.bin`, 4 MB): süreç ölünce çekirdek sayfaları dosyaya yazar. Sinyal işleyici gerekmez.
  2. **Bekleyen tampon:** yazıcı iş parçacığı bunu 20 ms'de bir `events-NNN.jsonl` dosyasına yazar (50 MB'ta döner, son 4 dosya tutulur).

| Ölçü | Eşik | PC | Honor |
|---|---|---|---|
| Kapalı seviye (filtrelenen olay) | ölçülemeyecek kadar küçük | 1,3 ns | 0,8 ns |
| Açık olay, 3 alan | < 1 µs | 650–680 ns | 504 ns |
| Span + içinde 1 olay (kayıt başına) | < 1 µs | 715–780 ns | 531 ns |
| 8 iş parçacığı aynı anda (olay başına) | — | 550–750 ns | 533 ns |
| Patlama sonrası kayıp kayıt | 0 | 0 | 0 |
| Sürekli 10 000 olay/sn, işlemci | — | %0,8–1,6 | %6,8 |
| Çökme: panic / abort / segfault, son 1000 olay sağlam | kayıp yok | 3/3 | 3/3 |
| SQLite'a aktarım (80 000 kayıt) | — | 358 ms (4,5 µs/kayıt) | 266 ms (3,3 µs/kayıt) |
| Ajan sorguları (en yavaş sahne, hatalar, sahne geçmişi) | — | 0,1–30 ms | 0,2–23 ms |

**Olay başına maliyetin dağılımı** (PC):
- `tracing` dağıtımı: 25 ns.
- Saat okuma: 70–80 ns. Bu makinede `SystemTime::now` 80 ns, Honor'da 73 ns.
- Ad, hedef ve alanların JSON'a yazımı: ~400 ns.
- Halka ve tampon kopyası: < 10 ns. Bunlar kapatılınca ölçülen süre değişmedi.

İlk sürüm 940 ns idi. Şu iki değişiklikle 650 ns'ye indi:
- `fmt` yerine `itoa` / `ryu` ile sayı yazımı,
- `String` ayırmadan doğrudan kaçışlı metin yazımı.

**Daha da gerekirse:** Sıcak yolda yalnız ikili alanları kopyalayıp JSON'u yazıcı iş parçacığında üretmek. Ölçülmedi; şimdilik gerek yok.

**Çökme:**
- Panic'te JSONL dosyası da tamdır (5002 satır).
- abort/segfault'ta PC'de JSONL'nin son 20 ms'si eksik kalır (35–70 satır yazılmıştı). Halka dosyasında 5001 kaydın hepsi duruyordu.
- Honor'da ikisi de tamdı.
- Sonuç: Bir sonraki açılış `ring.bin`'i okuyup eksik kayıtları kurtarır (`recover`, `seq` ile sıralar ve tekilleştirir).

**Sorgu örneği** (ajan / MCP aracı aynı SQL'i kullanır):
```
-- en yavaş 5 sahne yüklemesi
   s070 | 155.0 µs
-- hata ve uyarılar
   ERROR | 5
   WARN  | 21
```

## K19 — oyun döngüsü ve iş parçacıkları

### bevy_ecs zamanlayıcı: tek iş parçacığı ↔ çok iş parçacığı
- 20 sistem; 8 farklı bileşen, bir kısmı zincirli.
- Kare başına süre, µs, p50 / p99.

| | PC tek | PC çok (havuz 4) | Honor tek | Honor çok (havuz 2) | Honor çok (havuz 8) |
|---|---|---|---|---|---|
| Boş dünya (0 varlık) | 1,2–1,7 | 55–86 | 5,4–6,7 | 89 | 195 |
| 500 varlık | 280 / 304 | 221 / 292 | 243 / 267 | 242 / 892 | 777 / 1421 |
| 5000 varlık | 2796 / 2917 | 1192 / 1461 | 2424 / 2465 | 1759 / 2442 | 3418 / 8208 |

- Çok iş parçacıklı zamanlayıcının sabit maliyeti 55–250 µs/kare. Bir görsel romanın tipik sahnesi (≤ 500 varlık) bundan kazanç sağlamaz.
- Telefonda havuz bütün çekirdekleri alınca **daha yavaş** ve çok daha dalgalı (p99 8 ms).

### 60 Hz kare temposu + arka planda PNG çözme
- Sahte kare: 2000 varlık + 2 ms çizim yerine bekleme.
- Arka plan: rayon havuzu sürekli 2048×2048 PNG çözüyor.
- Tablodaki "geç" sütunu, 2 ms'den fazla geç kalan kare sayısıdır (5 saniyede 300 kare).

| Havuz | PC p99 / geç / çözme/sn | Honor p99 / geç / çözme/sn |
|---|---|---|
| 0 | 16,67 / 0 / 0 | 16,87 / 0 / 0 |
| 2 | 16,67 / 0 / 20 | 17,02 / 1 / 33 |
| çekirdek/2 (PC 16, Honor 3) | 16,67 / 0 / 130 | **16,67 / 0 / 48** |
| çekirdek−1 | 18,25 / 1 / 199 | 23,5 / 17 / 70 |
| çekirdek | 19,32 / 7 / 199 | 20,64 / 14 / 72 |
| çekirdek+4 | 18,74 / 5 / 195 | 18,64 / 3 / 71 |
| çekirdek+4, düşük öncelik (nice 10) | 18,41 / 1 / 196 | 19,71 / 7 / 72 |

- **Havuz = çekirdek/2:** kare temposu bozulmuyor, çözme hızının %65–70'i alınıyor.
- **Havuz ≥ çekirdek−1:** ana döngü geç kalıyor.
- **nice:** Android'de yardımcı olmadı.
- Not: Android'de `available_parallelism` aynı oturumda 6 ile 8 arasında değişti (çekirdekler açılıp kapanıyor). Havuz boyutu açılışta bir kez belirlenmeli, en az 2 olmalı.

### Belirlenimcilik (sanal saat)
- Oyuncak hikâye: 12 sahne, sahne başına 3 varlık. Her varlık rastgele 0–39 ms gecikmeyle yükleniyor.
- Mantıksal olay günlüğünün özeti (hash) 12 çalıştırmada karşılaştırıldı:

| Kip | Farklı özet | Olay |
|---|---|---|
| Sanal saat + yükleme bitene kadar saat durur | **1 / 12** | 48 |
| Duvar saati (yükleme beklenmez) | 12 / 12 | 48 |

- PC ve Honor aynı sonucu verdi.
- Sonuç: Başsız / ajan oynatmada sanal saat yükleme bitene kadar durmalı. Böylece yükleme zamanlaması sonucu değiştirmez (K37 §2.3).

### Boşta işlemci (10 sn)

| Kip | PC | Honor |
|---|---|---|
| Sürekli 60 Hz döngü | %7,7 (590 kare) | %17,4 (516 kare) |
| Yalnız değişince çiz (imleç yanıp sönme + 2 sn'de bir giriş) | **%0,3** (24 kare) | **%0,8** (24 kare) |

## Ölçülmeyenler
- **Mobil askıya alma / geri dönme:** Gerçek uygulama döngüsü gerekir. Faz 1'de APK ile ölçülecek.
- Windows/macOS/iOS.
- `opentelemetry` crate'i ile karşılaştırma. Gerek görülmedi: veri modeli aynı, K11 §8.
- `PROBE` sayacı yalnız deneme içindir. Asıl crate'e girmez.
