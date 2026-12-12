# Dikey dilim (Faz 0 §7) — plan

Amaç: Faz 0'da kazanan parçaları **tek küçük oyunda birlikte** çalıştırmak. Parçalar ayrı ayrı ölçüldü
(`olcumler-2026-12-11.md`); dilim, birlikte çalıştıklarının kanıtıdır. Onaylanırsa Faz 1 başlar.

Yer: `spikes/slice/`. Faz 0 deneme kodudur; `rowl2/`'ye taşınmaz (`kod-duzeni.md` §3), ürün kodu Faz 1'de
kurallara uyarak yeniden yazılır. Yine de crate sınırları `rowl2` ağacını taklit eder ki Faz 1'e ders taşısın.

## İçerik (yol haritası §7)
- 1 mekân (çayır), 2 karakter (Margot, Evelyn), diyalog, 1 seçim (2 sonlu), müzik.
- Kaydet / yükle; **hikâye değiştikten sonra yükleme** dahil (`veri-modeli.md` §9 kuralları).
- 1 Luau betiği (seçime göre değişken yazar).
- Telemetri (JSONL, `telemetri.md`).
- Linux ve Android'de çalışır; editörden 1 alanı düzenleme; hikâye botu dilimi baştan sona gezer.

## Kazanan parçalar
| Parça | Seçim | Kaynak |
|---|---|---|
| Veri | JSON, `rowl.<tür>/1` | ADR 0001, `veri-modeli.md` |
| Sahne / ECS | bevy_ecs 0.20.1 | ADR 0002 |
| Çizim / metin | wgpu 31 + winit 0.30 + cosmic-text 0.19; Android'de yüzeysiz Vulkan yoklaması + GL geri dönüşü; askıda cihaz tutulur | ADR 0004, ölçüm K19/K26 |
| Varlık | KTX2 UASTC (+zstd) hedef; dilimde PNG/JPEG de kabul (KTX2 yazıcısı spesifikasyona uygun değil) | K14 |
| Ses | cpal 0.18.2 + kendi küçük karıştırıcı, Vorbis için lewton | ADR 0005 |
| Betik | Luau, mlua 0.12.3 (`luau`, `vendored`), motorun geri kalanı mlua türü görmez | ADR 0007 |
| Koşul dili | storybot `expr.rs` (K25) | K37 |
| Köprü | C ABI (`extern "C"`), C# tarafı P/Invoke | ADR 0003 |
| Editör | Avalonia + sahne görünümü (kopya kip) | ADR 0006, 0008 |
| Bot | storybot yaklaşımı: bütün dallar + altın kare | K37 |

## Crate'ler
```
spikes/slice/
  Cargo.toml                 # çalışma alanı
  game/                      # örnek proje (rowl.project/1 …), varlıklar samples/first_light'tan
  crates/
    slice-frame/             # SÖZLEŞME: çekirdek → oyuncu kare tanımı + girdi olayları (şef yazar)
    slice-core/              # proje yükleme, hikâye çalışma anı (bevy_ecs), koşullar, Luau, kayıt/yükleme, telemetri
    slice-audio/             # cpal + karıştırıcı + lewton
    slice-player/            # winit + wgpu + cosmic-text; masaüstü ikili + Android cdylib (aynı kod)
    slice-ffi/               # editör için C ABI (alan düzenleme + anlık görüntü)
    slice-bot/               # başsız gezgin: bütün dallar, kayıt/yükleme senaryoları, altın kare
  editor/                    # Avalonia: tek alan düzenleme + sahne görüntüsü
```

## Kilometre taşları
1. **M1 çekirdek (başsız):** `slice-core` + `slice-bot` + örnek oyun. Bot bütün dalları gezer, Luau betiği koşar,
   kayıt/yükleme ve "hikâye değişti" senaryoları geçer, telemetri JSONL yazılır. PC + Honor (`adb shell`).
2. **M2 oyuncu:** `slice-player` + `slice-audio`: arka plan, iki karakter, metin kutusu, seçim düğmeleri
   (dokunma/fare/klavye), müzik. Linux penceresi + Android APK.
3. **M3 editör:** `slice-ffi` + Avalonia: bir alanı (ör. bir diyalog satırı) değiştir → oyun görüntüsü güncellenir.
4. **M4 kabul:** K26 bütçeleri (`butceler.md`), altın kareler (PC + Honor, GL + Vulkan), bot geçişi,
   ölçüm raporu; **Chaple gerçek pencerede dener**.

## Çıkış ölçütü (yol haritası §7b'den)
- Linux ve Android'de çalışıyor, ölçümler K26 eşiklerinin altında.
- Bot bütün dalları hatasız geziyor; kayıt/yükleme senaryoları geçiyor.
- Editörde alan düzenleme oyuna yansıyor.
- Chaple gerçek pencerede denedi.

## Durum (2026-12-12)

| Kilometre taşı | Durum | Kanıt |
|---|---|---|
| M1 çekirdek + bot | Geçti | `slice-bot`: 3 son, 15/15 satır, her satırda kaydet/yükle, hikâye-değişti kuralları; PC + Honor PASS (`results/d1-bot-*.json`) |
| M2 oyuncu + ses | Geçti (Chaple gerçek pencerede denedi, 2026-12-12) | Honor Vulkan: ilk kare 266 ms, girdi→ekran p99 14 ms, kare işi p99 6,3 ms, durağan ekranda 0 kare, VmHWM 218 MB; Honor GL: ilk kare 296 ms, p99 13,6 ms; 3× arka plan/dönüş temiz |
| M3 editör | Geçti (Chaple elle denedi) | `slice-ffi` C ABI + Avalonia: satır metni değiştir → dosya atomik yazılır → önizleme 15 ms'de güncel (`scripts/editor-run.sh`) |
| M2b alt sınır (emülatör) | Geçti | AVD 3 GB, API 36, SwiftShader GL (2026-12-12): ilk kare 1,56 sn (bütçe 3,5 sn), girdi→ekran p99 17,6 ms (bütçe 50), kare işi p99 17,5 ms, durağan 0 kare, 3 döngü otomatik oyun, 3× arka plan/dönüş temiz; VmHWM 193 MB (yazılım GL dahil). Android 9 imajı denenmedi |
| M2e Android 9 (API 28) | Geçti (emülatör) | 2026-12-12, 3 GB, 320×640, yazılım GPU: Vulkan yok, otomatik kip GL'ye geçti. İlk kare 0,72 sn (GL zorunlu kipte 0,47), girdi→ekran p99 12,5–17,7 ms, durağan 0, 3 döngü, arka plana gidip dönme geçti; PSS 45 MB (`results/autoplay-android9-emu-*.json`). Telefon editörü prototipi de açıldı (ilk açılış 6,8 sn, PSS 123 MB). Gerçek Android 9 cihaz denenmedi |
| M2c web | Geçti (Chromium, Firefox, Android Chrome; WebGL2) | 2026-12-12, `scripts/web-build.sh`, `results/web-autoplay-chromium.json`: ilk kare 403 ms (web bütçesi 3 sn), girdi→ekran p99 1,9 ms, kare işi p99 1,2 ms, durağan 0 kare, 3 döngü otomatik oyun; wasm 9,2 MB ham / ~2,6 MB gzip (bütçe 8 MB). Luau web'de wasi-sdk ile çalışıyor (2026-12-12, `web-luau` özelliği; exnref destekleyen tarayıcı gerekir, Chrome 133 açamadı), kayıt bellekte, müzik döngüsüz. Firefox, Android tarayıcı ve WebGPU denenmedi |
| M2d Windows | Kısmen (Wine) | mingw ile çapraz derleme geçti (oyuncu, köprü, bot); Wine'da bot 12/13 (kalan: telemetri p99 2,2 µs, Wine zamanlayıcısı). mingw ikilisi `libstdc++-6.dll` ister. **MSVC (2026-12-12):** clang-cl + lld-link + diskteki MSVC/Windows SDK (xwin) ile derlendi; statik CRT (`+crt-static`) ile yalnız Windows sistem DLL'leri kalıyor, ek paket gerekmez. Wine'da bot 12/13 (aynı telemetri maddesi), oyuncu Vulkan ile 3 döngü, durağan 0 (ilk kare 5 sn: Wine açılışı). Gerçek Windows denenmedi. macOS/iOS: Luau C++ için Apple SDK gerektiğinden Linux'tan derlenemedi |
| M4 kabul | Geçti: Chaple oyunu, kulak testini ve editörü gerçek pencerede denedi (2026-12-12) | Gerçek Hyprland (NVIDIA RTX 5070): ilk kare 400 ms (bütçe 1,0 sn), VmHWM 186 MB, durağan 0 kare. |

Testler: slice-core 9 (d1) + 7 (d5) + 1, slice-audio 1, slice-ffi 2 — hepsi geçiyor.

Bulgular / Faz 1'e taşınacaklar:
- **PC ilk kare (izole pc-eye oturumu) 1,3–1,6 sn**: adaptör ~600 ms + yüzey ~550 ms, sayılar koşudan koşuya aynı (zaman aşımı/bileşik sunucu kaynaklı). Aynı oturumda kabul edilmiş render-text de 1,4 sn. Gerçek Hyprland'de ölçülmeli.
- Masaüstü GPU seçimi: `LowPower` (tümleşik) izole oturumda hızlı ve az bellekli göründü, ama Chaple'ın Hyprland'inde (ekran NVIDIA'ya bağlı, MUX yok) Radeon'da çizilen pencere **siyah** kaldı. Varsayılan yeniden `HighPerformance`; `SLICE_GPU=low` tümleşik GPU ister. Faz 1: adaptörü ekranı süren GPU'ya göre seç. Gerçek oturumda boru hattı 284 ms'de hazır.
- Telemetri olayı p99'u bir koşuda 9,7 µs (bütçe 1 µs); 5 tekrarda 0,32 µs. Olası neden (iz alınarak doğrulanmadı): 64 KB tampon boşaltması (eşzamanlı `write`) ölçülen olayın içine denk geliyor. Motorda telemetri yazımı ayrı iş parçacığına alınmalı.
- bevy_ecs 0.20'de kaynaklar da varlık: `World::clear_entities` durum kaynağını siler; sahne varlıkları tek tek silinmeli.
- mlua (Luau) tam sayı değerli sayıları `Value::Integer` verir; dönüşümler ikisini de kabul etmeli.
- Kontrol turu (D5): döngüsel Luau tablosu çökmesi, zaman aşımında yazılan değişkenlerin kalması, biten müziğin underrun sayması, telemetri rotasyonu, kayıt kenar durumları düzeltildi. Belirsiz kalanlar (spike kapsamı): bölüm başı geri dönüşü, `migrations/save`, `rollback`, `audio.position`, `state` yazımı, çok parmak dokunma.
- İşçi denetimi: Muse Ember dört kez istenmeden kod bozdu (dörtgen köşesi, rapor anahtarı, tarih fonksiyonu, 221 satır silme) ve bir renk değiştirdi; hepsi satır satır fark denetiminde yakalandı.
- **Ses gecikmesi (Chaple'ın kulak testi, 2026-12-12):** tıklamadan "dıt"a ~290 ms. `SLICE_AUDIO_TRACE=1` ile ölçüldü: basma→apply 0 ms, apply→mikser 1–9 ms, çıkış gecikmesi 279–295 ms. Neden: varsayılan çıkış Bluetooth kulaklık (A2DP, AAC kodek); bu yolun doğal gecikmesi 200–300 ms. Motor payı ≤10 ms + PipeWire döngüsü 10,7 ms. Sabit 256 kare tampon ve cpal'in yerel PipeWire host'u (denendi, geri alındı: 279 ms, ayrıca libpipewire bağımlılığı) değiştirmedi. Ayrıca fare tıklaması bırakmada tetikleniyordu (80–150 ms); basmaya alındı. Dizüstü hoparlöründe (Chaple, 2026-12-12): basma→apply 6,5 ms, apply→mikser 4,6 ms, çıkış 15,9 ms, **toplam 27 ms** (bütçe 30 ms) — geçti. Faz 1: oyuncu tercihlerinde "ses gecikmesi" bilgisi/uyarısı düşünülebilir.
- **Editör yazımı biçimi bozuyor (Chaple'ın denemesi, 2026-12-12):** 4 satır metin değişikliği dosyada 244 satırlık fark üretti: anahtarlar alfabetik sıralanıyor, tek satırlık nesneler açılıyor. İçerik doğru, oyun doğru yükledi. Faz 1: editör alan sırasını ve biçimi korumalı (git farkı yalnız değişen alanı göstermeli).
- **Kontrol turu 2 (2026-12-12):** (1) Biçim koruyan yazım: `slice-core/src/json_edit.rs` yalnız değişen değerin baytlarını yazar; anahtar sırası, girinti ve tek satırlık nesneler korunur (testler: Türkçe, kaçış, değişmeyen dosya bayt bayt aynı, bozuk JSON'a dokunmaz). (2) GPU seçimi: bağlı ekranın PCI kimliği (`/sys/class/drm`) adaptörle eşlenir; bu makinede NVIDIA'yı doğru seçti, nedeni raporda `adapter_pick_reason`. (3) Ses: `latency_class` (eşik 100 ms, `SLICE_AUDIO_HIGH_LATENCY_MS`) ve `output_device_kind` (bluetooth/other/unknown) verisi, `audio_output` telemetri olayı; PipeWire'ın `default` aygıtında tür `unknown` kalır. (4) Telemetri: yazımı ayrı iş parçacığına almak bot p99'unu kötüleştirdi (eski 0,18–0,41 µs, yeni 0,41–5,4 µs, 5'er koşu); alınmadı. 9,7 µs'lik tek koşunun nedeni boşaltma değil; kök neden bilinmiyor.
- **Kontrol turu 3 (2026-12-12):** (1) Web: Firefox 161 (masaüstü, izole oturum) ilk kare ~160 ms, 3 döngü, durağan 0 (Firefox süreleri ms'ye yuvarlıyor); Android Chrome 133 (emülatör, yazılım GPU) ilk kare ~0,95 sn, girdi→ekran p99 18 ms (`results/web-autoplay-firefox.json`, `results/web-autoplay-android-emu-chrome.json`). Web adresindeki `?autoplay=1&loops=3` sırasında döngü sayısı yanlış okunuyordu; düzeltildi. (2) GL: dilim PC'de AMD iGPU GL ile 3 koşu, ilk kare 136–164 ms, girdi→ekran p99 2,9–41 ms (tek koşuda tek sıçrama), durağan 0 (`results/pc-autoplay-isolated-*.json`). (3) Telemetri sıçramasının kökü bulundu (`slice-core/examples/telemetry_spikes.rs`, 200 bin olay × 3): 5 µs'yi aşan ~265 olayın 256'sı 64 KB tamponun dosyaya boşaltıldığı olay (yazım ~20 µs); kalan birkaçı işletim sisteminin kesmesi. p99 0,26 µs, p99,9 ~20 µs. Faz 1 önerisi: boşaltmayı olay anında değil kare sonunda/boşta yap.
