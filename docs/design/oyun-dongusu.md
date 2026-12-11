# K19: Oyun döngüsü, iş parçacıkları ve zamanlama

- **Durum:** **Kabul edildi (Chaple, 2026-12-06).**
- **Deneme:** `spikes/runtime/` (`looptest`). Ham sayılar: `spikes/runtime/MEASURE.md`.
- **İlgili:** K2 (bevy_ecs, `rowl-scene`), K3 (render), K11 (telemetri), K26 (bütçeler), K32 (modül aşamaları), K37 (başsız oynatma, sanal saat).

## 1. Karar önerisi
1. **Tek ana döngü, async yok.**
   - Oyun mantığı, hikâye, ECS ve çizim komutları ana iş parçacığında, sabit sırayla çalışır.
   - Motor çekirdeğinde `tokio` / async çalışma zamanı olmaz.
   - Ağ gibi gerçekten async iş gerekirse kendi iş parçacığında kalır ve sonucunu kanalla bildirir.
2. **ECS tek iş parçacıklı zamanlayıcıyla** (`SingleThreadedExecutor`).
   - Çok iş parçacıklı zamanlayıcının sabit maliyeti 55–250 µs/kare.
   - Görsel romanın tipik sahnesi (≤ 500 varlık) bundan kazanç sağlamıyor.
   - Telefonda havuz bütün çekirdekleri alınca kare süresi 2,4 ms'den 3,4 ms'ye çıktı, p99 8 ms'ye fırladı.
   - Büyük sahneler için çok iş parçacıklı kip ayar olarak açık kalır. bevy_ecs'te bu tek satırdır (`set_executor`).
3. **Ağır işler tek bir iş havuzunda (rayon).**
   - Bu işler: görsel/ses çözme, yazı tipi rasterleme, kayıt sıkıştırma, hikâye botu.
   - **Havuz boyutu:** açılışta bir kez belirlenir, `max(2, çekirdek / 2)`.
   - Bu boyutta 60 Hz kare temposu PC'de ve Honor'da hiç bozulmadı. Çözme hızının %65–70'i alındı.
   - Havuz ≥ çekirdek − 1 olunca ana döngü geç kaldı (Honor'da 300 karede 14–17 geç kare).
4. **İş → ana döngü iletişimi kanalla.**
   - İş, sonucu `crossbeam-channel` ile gönderir.
   - Ana döngü her karenin başında kanalı boşaltır (`try_recv`).
   - İşler dünyaya doğrudan dokunmaz. Böylece kilit gerekmez ve sıra belirlenimci kalır.
5. **Zaman:**
   - **Sanal saat:** Oyun mantığı yalnız sabit adımlı sanal saatle ilerler (`dt = 1/60`).
   - **Yükleme beklemesi:** Bir sahnenin varlıkları yüklenirken mantıksal saat durur. Ekranda yükleme göstergesi döner.
   - Denemede rastgele yükleme gecikmeleriyle 12 çalıştırmanın 12'si aynı olay günlüğünü verdi.
   - Duvar saatiyle 12 çalıştırmanın 12'si farklı çıktı.
   - Başsız/ajan oynatmada (K37) zaman dışarıdan verilir.
6. **"Yalnız değişince çiz" varsayılan.**
   - Ana döngü bir olay ya da bir sonraki animasyon zamanı gelene kadar uyur. Olay: giriş, iş sonucu, ses.
   - Animasyon, geçiş veya video varken 60 Hz'e geçer.
   - Boşta işlemci: sürekli döngüde %7,7 / %17,4 (PC / Honor), bu kipte %0,3 / %0,8.
   - Pil bütçesi (K26) için en etkili tek karar budur.
7. **Kare temposu:**
   - Ekranın yenileme hızına (vsync / `present` bekleme) bağlıdır.
   - Yazılım zamanlayıcısı yedektir: son 1 ms'ye kadar uyu, sonra kısa bekle.
   - Takılma `frame.stats` olayıyla telemetriye düşer (K11).

## 2. Kare sırası
```
1. Platform olaylarını al (giriş, yaşam döngüsü, boyut)
2. İş kanallarını boşalt (yüklenen varlıklar, çözülen sesler)
3. Sanal saati ilerlet (yükleme bekleniyorsa durdur)
4. Hikâye adımı (rowl-story) → ECS komutları
5. ECS zamanlayıcısı (animasyon, geçiş, düzen) — K32 aşamaları sırayla
6. Çizim listesini hazırla → render (K3) → present
7. Telemetri: kare özeti (saniyede 1), eşik aşımı varsa anlık olay
8. Bir şey değişmiyorsa: sonraki olay ya da zamanlayıcıya kadar uyu
```

## 3. Mobil askıya alma (ölçülmedi, Faz 1'de APK ile)
- **Android `onPause` / iOS `willResignActive`:**
  - döngüyü durdur,
  - sesi durdur,
  - otomatik kayıt yaz,
  - telemetri tamponunu boşalt.
- **Yüzey (surface) kaybı (`onDestroySurface`):**
  - wgpu yüzeyini bırak.
  - GPU kaynakları korunur. Android kaynakları silerse varlık önbelleğinden yeniden yüklenir.
- **Geri dönüş:** yüzeyi yeniden kur, sanal saati duraklamanın kaldığı yerden sürdür. Duvar saati farkı oyuna yansımaz.
- **İş havuzu:** askıdayken yeni iş almaz. Süren işler biter, sonuçları kanalda bekler.
- **Ölçülecekler:**
  - geri dönüşte ilk kareye kadar geçen süre (eşik ≤ 300 ms),
  - askıdayken işlemci kullanımı (eşik %0).

## 4. Telemetri ile bağlantı (K11)
- Kare, iş ve yükleme süreleri `tracing` span'leri olarak kaydedilir.
- Açık olay başına maliyet 500–680 ns. Saniyede birkaç yüz olayda kare bütçesinin %0,1'inden azdır.
- Kare başına olay değil, saniyede 1 özet yazılır. Ayrıntı yalnız eşik aşılınca kaydedilir.

## 5. Açık noktalar
- Askıya alma ölçümü (Faz 1, APK).
- Video çözme kendi iş parçacığında mı, havuzda mı: K-video kararıyla birlikte.
- Ses iş parçacığı zaten ayrı (cpal/oboe geri çağrısı); havuz sayısına katılmaz.
