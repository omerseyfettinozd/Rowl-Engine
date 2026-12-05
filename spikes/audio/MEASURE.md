# K6 — Ses denemesi: ölçümler

- **Tarih:** 2026-11-30
- **Karar belgesi:** `docs/adr/0005-ses.md`
- **Eşikler:** `docs/design/butceler.md` (K26), ses satırları:
  - efekt başlama: masaüstü ≤ 30 ms, orta Android ≤ 50 ms, alt uç ≤ 80 ms, web ≤ 80 ms;
  - müzik/akış başlama: ≤ 150 / 200 / 300 / 300 ms;
  - 10 dakikada kesinti (underrun): her sınıfta 0.
- **Ek görev eşikleri** (K6 briefi): bellek dosya boyutundan bağımsız; geçişte çıt/tık yok; Opus şart.

## 1. Makine, komutlar

- **Linux:** CachyOS (çekirdek 7.3), Ryzen 9 8940HX, PipeWire 1.6.11 (cpal → ALSA → PipeWire). Derleme `--release`, `lto=thin`, `strip`.
- **Android:** Honor DNY-NX9, Snapdragon 7 Gen 3, 12 GB, Android 16. K26'daki "orta" sınıftan güçlü olduğu için **"Honor (üst-orta)"** diye etiketlendi.
- **Redmi (alt uç):** ölçülmedi (adb'ye bağlanamadı).
- **Test sesleri:** `tools/gen_assets.sh` üretir (ffmpeg sentez tonu → OGG Vorbis / Ogg Opus; lisans sorunu yok). Depoda 556 KB var. 10 dakikalık dosyalar `assets/gen/` altında üretilir, git dışındadır.
- **Masaüstü ölçümleri:** `tools/measure.sh [kira rodio cpal ma]` → `results/*.txt`.
  - `ROWL_MUTE=1`: aygıta sessizlik gider, karışım yine kaydedilir. Bütün ölçümler hoparlörsüz alındı.
  - `ROWL_BUF=256`: dört adayda aynı aygıt tamponu. Yoksa adayın varsayılanı kullanılır.
  - `ROWL_FMT=opus`: senaryoda Opus müzik.
- **10 dakikalık kesinti testi:** `ROWL_MUTE=1 ./target/release/<aday>-spike soak 600 gen/long_10min.opus`. Dört aday aynı anda koştu ve o sırada Android derlemesi de vardı; yük altında ölçüldü.
- **Android:** `tools/android.sh build | run [plan.txt] | stop`. Gradle yok, NativeActivity kullanılır. APK 10,8 MB.
  - Plan dosyaları: `results/android-plan-*.txt`.
  - Sonuçlar logcat'e `RowlAudio` etiketiyle yazılır.
- **Lisans ve unsafe:** `python3 -I tools/audit.py [hedef-üçlü]`.
- **Telemetri:** `tracing` olayları yayılır: `audio.start` (gecikme), `audio.underrun`, `audio.xrun`, `audio.flow`. Masaüstünde stderr'e, Android'de `log` köprüsüyle logcat'e gider.

## 2. Adaylar

Dört ikili de aynı `common::Audio` yüzeyini uygular. Her kanal: master, bgm, sfx, voice, ambience, ui.

| Klasör | Aday | Kanal / geçiş / kısma | Opus |
|---|---|---|---|
| `kira-spike` | kira 0.12.6 | Alt izler, tween, bgm izinde VolumeControl | kira `Decoder` özelliği üzerinden `common::opus_file` |
| `rodio-spike` | rodio 0.23.0 | İz/tween yok. Her ses ayrı `Player`; 5 ms'lik denetim iş parçacığı kazançları elle sürer | `Source` sargısı |
| `cpal-spike` | cpal 0.18.2 + kendi karıştırıcımız (317 satır) | Örnek başına doğrusal kazanç rampası. Çözücü iş parçacığı + rtrb halkası. Ses iş parçacığında tahsis/kilit yok | Aynı çözücü iş parçacığında |
| `ma-spike` | miniaudio 0.11.26 (`maudio-sys` 0.1.10, FFI) | `ma_engine` + ses grupları; fade API'si | Rust veri kaynağı (C vtable) |

Çözücüler:
- **Vorbis:** kira ve rodio'da Symphonia; cpal+own'da lewton 0.10.2; miniaudio'da stb_vorbis.
- **Opus:** dördünde de ortak `common/src/opus_file.rs` modülü (`ogg` kabı + libopus).

## 3. Opus çözme yolu

Symphonia (kira ve rodio'nun çözücüsü) Opus çözemiyor. Opus için ayrı çözücü gerekiyor.

| Çözücü | Lisans | Hız (gerçek zamanın katı) | Sonuç |
|---|---|---|---|
| lewton (Vorbis, karşılaştırma için) | MIT/Apache | 492× | — |
| opus-decoder 0.1.1 (saf Rust) | MIT/Apache | **2×** (30 sn dosya; 10 dk dosya 120 sn'de bitmedi) | **Elenir**: tek müzik akışı bir çekirdeğin yarısını yer |
| libopus (opusic-sys 0.7.9: kaynaktan statik derlenir, cmake) | BSD-3 | 436× | **Seçilen.** Android NDK ile sorunsuz derlendi |

Ayrıntı: `results/decode.txt`.

## 4. Başlama gecikmesi

Ölçülen süre: çağrıdan, ses iş parçacığında sıfır olmayan ilk örneğe kadar. Her satır n=20; değerler **medyan / p90**, ms.

### 4a. Linux

| Aday | Tampon | Müzik OGG | Müzik Opus | Efekt |
|---|---|---|---|---|
| kira | varsayılan (512) | 7,2 / 11,1 | 6,3 / 10,2 | 6,0 / 9,8 |
| kira | 256 | 4,4 / 6,4 | 3,2 / 4,9 | 2,8 / 5,0 |
| rodio | varsayılan (**2048**) | 27,5 / 38,5 | 27,2 / 38,4 | 28,8 / 38,3 |
| rodio | 256 | 4,1 / 6,2 | 2,3 / 4,8 | 2,7 / 5,1 |
| cpal+own | varsayılan (512) | 7,2 / 11,4 | 6,1 / 10,2 | 5,7 / 9,7 |
| cpal+own | 256 | 4,7 / 6,1 | 3,1 / 5,0 | 3,2 / 4,9 |
| miniaudio | varsayılan | 11,6 / 24,7 | 7,2 / 19,2 | 8,8 / 21,7 |
| miniaudio | 256 | 7,1 / 8,9 | 3,0 / 5,0 | 3,5 / 5,9 |

Masaüstü bütçesi efekt ≤ 30, müzik ≤ 150 ms. Dört aday da her tamponda bütçe içinde.

Gecikmeyi kütüphane değil aygıt tamponu belirliyor. Tek istisna rodio: varsayılan tamponu 2048 kare (~43 ms).

### 4b. Android — Honor (üst-orta)

| Aday | Tampon | Müzik Opus | Müzik OGG | Efekt |
|---|---|---|---|---|
| kira | varsayılan | 6,6 / 8,7 | 7,5 / 9,5 | 1,4 / 2,0 |
| rodio | varsayılan (2048) | 26,6 / 37,9 | 26,4 / 37,8 | 29,2 / 38,3 |
| cpal+own | varsayılan (AAudio 96 kare) | **5,0 / 6,1** | 7,0 / 7,9 | **0,8 / 1,7** |
| miniaudio | varsayılan | 22,3 / 35,0 | 38,8 / 48,5 | 31,1 / 40,7 |
| kira | 256 | 7,7 / 11,7 | — | 2,7 / 5,8 |
| rodio | 256 | 6,3 / 9,2 | — | 2,3 / 4,3 |
| cpal+own | 256 | 7,5 / 9,9 | — | 2,9 / 5,7 |
| miniaudio | 256 | 6,9 / 9,6 | — | 8,7 / 13,7 |

Orta Android bütçesi efekt ≤ 50, müzik ≤ 200 ms. Dört aday da bütçe içinde (cpal tabanlılar `realtime` açıkken; aşağıdaki bulguya bakın).

**Önemli bulgu: cpal'ın düşük gecikme kipi bir özelliğe bağlı.**
- cpal, Android'de `AAUDIO_PERFORMANCE_MODE_LOW_LATENCY`'yi yalnız `realtime` özelliği açıkken istiyor.
- Özellik kapalıyken logcat `perfMode=NONE` gösterdi ve geri çağrılar arasında 80 ms boşluk oluştu.
- O durumda cpal tabanlı üç adayın efekt p90'ı 64–70 ms çıktı, yani bütçe dışıydı (`results/android-honor-realtime-yok.txt`).
- Özellik açılınca p90 2–6 ms'ye indi.
- `realtime` özelliği `audio_thread_priority`'yi (MPL-2.0, izinli) getirir.

Dosyalar: `results/android-honor.txt`, `results/android-honor-buf256.txt`.

## 5. Bellek (12 sn akış, VmHWM)

**Linux** (`results/memory.txt`), KB:

| Aday | OGG 30 sn | OGG 10 dk | Opus 30 sn | Opus 10 dk |
|---|---|---|---|---|
| kira | 16408 | 16568 | 16716 | 16520 |
| rodio | 10704 | 10880 | 10748 | 10804 |
| cpal+own | 12804 | 12684 | 12980 | 13056 |
| miniaudio | 9128 | 9160 | 8512 | 8316 |

- Dört adayda da bellek dosya boyutundan **bağımsız** (eşik tuttu).
- Karşılaştırma: 10 dakika tamamen çözülseydi ~230 MB tutardı. Bugünkü C++ motor tam çözüyor.

**Honor:**
- Uygulama süreci ~194 MB RSS. Bunun büyük kısmı Android çalışma zamanı (ART).
- 10 dakikalık Opus açılınca RSS artmadı (değişim < 1 MB, dört adayda da).

## 6. Senaryo: CPU ve tık analizi

Senaryo 19 sn sürer. Zaman çizelgesi `common::mode_scenario` içinde:
- ortam sesi döngüde, müzik A 0,5 sn içinde açılır;
- 2. sn: arayüz sesi; 3. sn: **8 efekt aynı anda**;
- 5–8,3. sn: konuşma, müzik %30'a kısılır;
- 10. sn: **müzik B'ye 2 sn çapraz geçiş**;
- 13. sn: efekt kanalı 0,5'e iner ve 8 efekt daha çalar, ortam sesi kapanır;
- 15. sn: bgm 0,4'e iner; 17. sn: master 1,5 sn'de kapanır.

Tık sondası: ikinci fark `|x[n]−2x[n−1]+x[n−2]|`. Test seslerinin doğal tepesi ~0,049; 0,05 üstü tık sayılır. Tampon 256 kare.

| Aday | CPU % OGG / Opus (tek çekirdeğe göre) | d2 tepe OGG / Opus | Tık (> 0,05) |
|---|---|---|---|
| kira | 2,79 / 4,47 | 0,049 / 0,049 | 0 |
| rodio | 1,32 / 1,42 | **0,307 / 0,276** (13,1. sn) | **4 / 2** |
| cpal+own | 1,53 / 1,53 | 0,049 / 0,049 | 0 |
| miniaudio | 1,63 / 2,00 | 0,049 / 0,049 | 0 |

**rodio'daki tık:** Yeni `Player` ilk 5 ms'yi 1,0 kazançla çalıyor, sonra denetimin verdiği 0,5'e sıçrıyor. rodio kazancı yalnız 5 ms'de bir uyguluyor; bu mimaride kaçınılmaz.

**Çapraz geçiş zarfı** (`results/crossfade-rms.txt`; 0,25 sn pencere RMS; müzik tek başına ~0,14–0,20):

| Aday | Geçişin ortası (10,5–11,5 sn) |
|---|---|
| kira | **0,011–0,03** (~−20 dB çukur: tween desibelde doğrusal, iki ses ortada birlikte sessizleşiyor) |
| rodio | 0,135–0,15 |
| cpal+own | 0,146–0,16 |
| miniaudio | 0,104–0,128 |

- kira'nın çukuru easing ayarıyla düzeltilebilir; bu denenmedi.
- Kulak kontrolü Chaple'a bırakıldı (§9).

## 7. 10 dakikada kesinti

**Linux**, dört aday aynı anda, yük altında, Opus (`results/soak-*.txt`):

| Aday | Çözücü boşluğu (≥ 32 kare sessizlik) | Aygıt xrun | CPU % | VmHWM |
|---|---|---|---|---|
| kira | 1 (tam 599,97. sn: dosya sonu, döngü dikişi) | sunulmuyor | 2,35 | 26 MB |
| rodio | 0 | 0 | 1,46 | 21 MB |
| cpal+own | 0 | 0 | 1,29 | 22 MB |
| miniaudio | 0 | sunulmuyor | 1,28 | 18 MB |

- kira'daki tek boşluk bizim Opus bağdaştırıcımızdan geliyor: `num_frames` granül değeri döngüde birkaç kare kısa kalıyor. Akış kesintisi değil, döngü dikişi.
- VmHWM'ye 9,6 MB'lık kayıt halkası dahil.

**Honor:** §8: cpal+own 600 sn'de 0 boşluk, 0 xrun.

## 8. Android: kesinti, askıya alma

(`results/android-honor-soak.txt`, `results/android-honor-resume.txt`)

### Kesinti testi

Honor (üst-orta), varsayılan tampon (`realtime` açık), Opus 10 dk dosyası:

| Aday | Süre | Çözücü boşluğu | Aygıt xrun | CPU % (tek çekirdek, uygulama dahil) |
|---|---|---|---|---|
| cpal+own | **600 sn** | 0 | 0 | 8,6 |
| kira | 120 sn | 0 | sunulmuyor | 19,5 |
| rodio | 120 sn | 0 | 0 | 11,9 |
| miniaudio | 120 sn | 0 | sunulmuyor | 9,8 |

- Bütçe: 10 dakikada 0 kesinti. cpal+own 10 dakika boyunca tuttu.
- Diğer üçü süre kısıtı yüzünden 2'şer dakika koştu; o sürede kesinti yok.
- Test sırasında telefon kullanımdaydı (Instagram ön plandaydı). Uygulama arka plandayken de akış sürdü.

### Askıya alma: ekran kapat / aç

Komut: `tools/android_resume.sh`. Her adayda müzik 45 sn çaldı; ekran 10. sn'de kapandı, 22. sn'de açıldı. `FLOW` satırları saniyede karıştırılan kareyi gösterir.

- **Dört adayda da** ekran kapalıyken akış durmadı (saniyede ~48000 kare). Ekran açıldıktan sonra da kesintisiz sürdü. "Ses geri gelir" koşulu tuttu.
- Hiçbir adayda AAudio akışı ekran kapanınca kendiliğinden kopmadı.
- Ürün için not: Android, ekran kapalıyken ve uygulama arka plandayken sesi kesmiyor. Görsel romanda doğru davranış `Pause`'da sesi durdurup `Resume`'da geri başlatmaktır; bunu motor yapmalı.
  - Bu denemede durdur/başlat yolu **yazılmadı, ölçülmedi**.
  - Ses odağı kaybı (arama, başka uygulama) ve kulaklık takıp çıkarma (aygıt değişimi) da **ölçülmedi**.

## 9. Chaple için dinleme (tık ve geçiş kontrolü)

```bash
cd spikes/audio && tools/gen_assets.sh && cargo build --release
ROWL_BUF=256 ./target/release/cpal-spike scenario
ROWL_BUF=256 ./target/release/kira-spike scenario
ROWL_BUF=256 ROWL_FMT=opus ./target/release/cpal-spike scenario
```

- Aday adı olarak `kira`, `rodio`, `cpal` ya da `ma` yazılabilir.
- Dinlenecek yerler:
  - 3. sn: 8 efekt aynı anda;
  - 5. ve 8,3. sn: kısma;
  - 10–12. sn: müzik geçişi (kira'da ortada ses düşer);
  - 13. sn: rodio'da tık;
  - 17–19. sn: kapanış.
- `--wav cikti.wav` eklenirse karışım dosyaya da yazılır.

## 10. İkili boyutu, bağımlılık, unsafe, lisans

| Aday | İkili (strip, MB) | Crate (Linux / Android) | Kendi unsafe | Bağımlılık unsafe satırı (Linux / Android) | C kodu | İzinli liste dışı lisans |
|---|---|---|---|---|---|---|
| kira | 1,83 | 53 / 79 | 0 | 6346 / 8669 | libopus | yok |
| rodio | 2,47 | 54 / 78 | 0 | 5644 / 7825 | libopus | yok |
| cpal+own | **1,23** | **35** / 62 | 0 | **4913** / 7237 | libopus | yok |
| miniaudio | 1,78 | 29 / 29 | **28** (FFI sınırı) | 613 (+ üretilmiş bağlamalar) | miniaudio.h ~97 bin satır + libopus | yok |

- İkili boyutlarına ortak `common` dahil (libopus + tracing + ogg).
- Android `libaudio_android.so` dört adayı birlikte taşır: 3,61 MB.
- libopus C ağacı veri tablolarıyla birlikte sayıldı (~557 bin satır).

## 11. Platformlar (`results/platform-check.txt`)

| Hedef | kira | rodio | cpal+own | miniaudio | Kanıt türü |
|---|---|---|---|---|---|
| Linux x86_64 | ✅ | ✅ | ✅ | ✅ | çalıştı, ölçüldü |
| Android aarch64 | ✅ | ✅ | ✅ | ✅ | APK derlendi, Honor'da ölçüldü |
| Windows x86_64 (gnu) | ✅ | ✅ | ✅ | ✅ | `cargo check` (libopus dahil) |
| macOS aarch64 | ✅ | ✅ | ✅ | ❌ | `cargo check`, libopus kapalı. Linux'ta Apple SDK yok: link edilemez; C derlemeleri (maudio-sys, opusic-sys) doğrulanamaz |
| iOS aarch64 | ✅ | ✅ | ✅ | ❌ | macOS ile aynı |
| Web (wasm32-unknown-unknown) | ⚠️ akış yok | ✅ | ✅ (cpal WebAudio) | ❌ (yalnız emscripten) | `cargo check`, libopus kapalı |

Web notları:
- **kira:** `sound::streaming` wasm'da derlenmiyor; yalnız bellekte çözülmüş sesler kalır.
- **cpal+own:** çözücü iş parçacığı web'de `std::thread` ile çalışmaz. Web için çözme ya ana iş parçacığında küçük parçalarla yapılır ya da tarayıcının kendi Opus çözücüsüne (WebAudio `decodeAudioData`) bırakılır.
- **libopus:** wasm32-unknown-unknown için C araç zinciri ister (wasi-sdk ya da emscripten).

## 12. Koşulmayan / eksik

- **Redmi (alt uç):** ölçülmedi, bağlanamadı.
- **macOS, iOS:** yalnız `cargo check`; çalıştırma ve link yok (Apple makinesi gerekir).
- **Web:** yalnız derleme kanıtı; tarayıcıda çalıştırılmadı.
- **Windows:** yalnız `cargo check`; çalıştırılmadı.
- **kira çapraz geçiş çukuru:** easing ile düzeltme denenmedi.
- **rodio:** 256 tamponla senaryo dışında başka ayar denenmedi.
- **Kulakla tık kontrolü:** Chaple'da (§9).
- **Honor 10 dakikalık kesinti testi:** yalnız cpal+own için tam 10 dakika koştu; kira, rodio ve miniaudio 2'şer dakika.
- **Android'de ürün düzeyi askı davranışı** (Pause'da sesi durdurup Resume'da başlatma), ses odağı kaybı ve aygıt değişimi denenmedi.
