# K26: Hedef cihazlar ve bütçeler

- **Durum:** **Hedef kabul edildi (Chaple, 2026-12-05): seçenek A "Geniş"** (bkz. §0). Bütçe sayıları hâlâ taslak. Sayılar ölçümle kalibre edilecek: her deneme sonucu bu tabloyla karşılaştırılır. Fark varsa ya kod düzelir ya da gerekçesiyle bu belge güncellenir.
- **Tarih:** 2026-11-29 (taslak), 2026-12-05 (hedef kararı)
- **Kaynaklar:**
  - eski `PERFORMANCE_BUDGETS.md` (yalnız hedef kataloğuydu, ölçülmemişti),
  - K2 ve K4 ilk ölçümleri,
  - karar turu 3, 9a, 23 ve 23b.

## 0. Hedef kararı (K26, 2026-12-05)

**Seçilen: A — Geniş.** Desteklenen en zayıf telefon:
- **3 GB RAM**,
- **Android 9 (API 28)** ve üstü,
- **Vulkan 1.1 varsa Vulkan, yoksa GLES 3.0** (wgpu GL arka ucu).

Kapsam yaklaşık %95 Android cihaz. Seçenekler:
- **A — Geniş** (seçilen): 3 GB, Android 9+, GLES yedeği. ~%95.
- **B — Dengeli** (önceki taslak): 4 GB, Android 10+, Vulkan 1.1. ~%85–87.
- **C — Dar:** 6 GB, Android 12+, Vulkan 1.1. Türkiye'de ~%70.

Dayanak (2026-12-05 araştırması):
- **Vulkan:**
  - Android panosuna göre (Kasım 2025) cihazların ~%87'sinde Vulkan 1.1+ var.
  - ~%4'ü yalnız 1.0.3 destekliyor.
  - ~%9'unda Vulkan yok.
  - Android 15'ten beri 1.1 zorunlu.
- **Android sürümü:** Türkiye'de (StatCounter, Haziran 2026) Android 11 hâlâ ~%11,5. Android 12+ hedefi ~%15–20 kullanıcıyı dışarıda bırakır.
- **Ucuz telefon satışı:**
  - Dünyada en çok satan ucuzlarda 4 GB yaygın (Galaxy A07 4G: Helio G99, Mali-G57 MC2, 4 GB; 2026 Ç1 ilk 5).
  - Bellek fiyatları yüzünden 2027'de ucuz telefonların yeniden 4 GB'a inmesi bekleniyor.
- **Türkiye marka payı (StatCounter 2025):** Apple %22, Samsung %15, Xiaomi %12.

Sonuçları:
- **GLES yedeği zorunlu:** Vulkan'sız ya da yalnız Vulkan 1.0 olan cihazlarda wgpu GL arka ucu (GLES 3.0) çalışmak zorunda. K4 kalanına eklenir: GLES yolunda kare, açılış ve doğruluk ölçümü. Denetim betikleri (ör. `android-checks.sh`) her iki arka uçta koşulur.
- **minSdk 28:** NDK hedefi zaten `aarch64-linux-android28`. Android 9'da olmayan API'ler (ör. `AChoreographer_postFrameCallback64` API 29) çalışma anında aranır ya da yedeklenir.
- **Karar 23b aynen geçerli:** oyun alt sınırda çalışmak zorunda. Editör alt sınırda ölçülür, mümkünse çalışır; editör eşikleri orta sınıfa (4 GB) göredir.
- **Açık soru:** 3 GB'lık eski telefonların bir kısmı yalnız 32 bit (armeabi-v7a) çalışır. Desteklenip desteklenmeyeceği ayrıca ölçülüp karara bağlanacak (bkz. §6).

## 1. Cihaz sınıfları

| Sınıf | Örnek / test cihazı | Ne çalışmak zorunda | Not |
|---|---|---|---|
| **Masaüstü (geliştirme)** | Chaple'ın dizüstüsü: Ryzen 9 8940HX + RTX 5070 Laptop | Oyun + editör | Çok güçlü; **referans değil**. Burada ölçülen değerler orta sınıfa oranlanmadan eşik sayılmaz |
| **Masaüstü (referans)** | 4–5 yıllık, tümleşik GPU'lu dizüstü (ör. Intel Iris Xe / Radeon Vega) | Oyun + editör | Cihaz yoksa geliştirme makinesinde tümleşik GPU seçilir ya da CPU sınırlanır |
| **Orta Android (ana hedef)** | **Gerçek cihaz yok.** Örnek: Galaxy A07 4G (Helio G99, Mali-G57 MC2, 4 GB). Emülatörde 4 GB RAM ve 4 çekirdekle taklit edilir | Oyun + editör (telefonda önce sade kip) | 3–4 yıllık orta seviye: ~4 GB RAM, Vulkan 1.1, Android 10+. Editör eşikleri bu sınıfa göre |
| **Üst-orta Android** | Honor DNY-NX9 (Chaple'ın telefonu): Snapdragon 7 Gen 3, 12 GB RAM, Android 16. adb ile doğrulandı (2026-11-29) | Oyun + editör | K26 alt sınırından **güçlü**. Ölçümleri bilgi verir ama alt sınır kanıtı sayılmaz. Honor sütunundaki eşikler bu sınıf için geçerlidir |
| **Alt sınır Android (K26, seçenek A)** | **Gerçek cihaz yok** (Redmi elde yok, 2026-12-05). Emülatörde 3 GB RAM + GLES (bugünkü AVD `rowl-alt-sinir` Android 16 / API 36; Android 9 imajı ayrıca denenmeli) (`-gpu swiftshader_indirect` / GL arka ucu zorla) ile taklit edilir | **Oyun zorunlu**; editör mümkünse | Karar 23b. 3 GB RAM, Android 9+, Vulkan yoksa GLES 3.0, giriş seviyesi GPU |
| **Tablet** | Yok (Android emülatöründe tablet boyutu) | Oyun + editör tam | Gerçek tablet sonra |
| **iOS** | Yok | Oyun + editör | Faz 0'da yalnız derleme kanıtı (K20, K25) |
| **Web (oyuncu)** | Chromium + Firefox, masaüstü ve Android | Yalnız oyun | Karar 9a. WebGPU yoksa WebGL2. Dilim ölçümü (2026-12-12, Chromium, WebGL2): ilk kare 403 ms, girdi→ekran p99 1,9 ms, wasm ~2,6 MB gzip; Firefox ve Android tarayıcı denenmedi |

## 2. Oyun (oyuncu) bütçeleri

| Ölçü | Masaüstü ref. | Orta Android (ana hedef; Honor'da da) | Alt sınır (3 GB, GLES olabilir) | Web | Neden |
|---|---|---|---|---|---|
| Kare süresi p99 (hareketli sahne) | ≤ 8 ms | ≤ 16,6 ms (60 fps) | ≤ 33,3 ms (30 fps) | ≤ 16,6 ms | Görsel romanda hareket az. 60 fps rahat olmalı; alt uçta 30 fps kabul |
| Durağan ekranda çizim | Değişiklik yoksa çizim yok | Aynı | Aynı | Aynı | Pil: metin okunurken GPU boşta |
| Açılış → ilk kare | ≤ 1,0 sn | ≤ 2,0 sn | ≤ 3,5 sn | ≤ 3,0 sn (indirme sonrası) | wgpu ilk ölçüm 0,39 sn (güçlü makine) |
| Sahne değişimi (tıklama → yeni kare) | ≤ 100 ms | ≤ 200 ms | ≤ 300 ms | ≤ 200 ms | Bugün 70–180 ms ölçüldü (başsız). Önceden yükleme şart (K14) |
| Tıklama → metin ilerlemesi | ≤ 16 ms | ≤ 33 ms | ≤ 50 ms | ≤ 33 ms | Oyuncunun "gecikme" hissettiği sınır |
| Bellek tepe (oyun, içerik hariç çekirdek) | ≤ 150 MB | ≤ 120 MB | ≤ 80 MB | ≤ 120 MB | 3 GB'lık cihazda Android'in kendisi RAM'in yarısını kullanıyor |
| Bellek tepe (tipik içerikle toplam) | ≤ 512 MB | ≤ 300 MB | ≤ 200 MB | ≤ 300 MB | Doku önbelleği cihaz sınıfına göre ayarlanır |
| Ses: efekt başlama gecikmesi | ≤ 30 ms | ≤ 50 ms | ≤ 80 ms | ≤ 80 ms | Tık sesi ile görüntü uyumu |
| Ses: müzik/akış başlama | ≤ 150 ms | ≤ 200 ms | ≤ 300 ms | ≤ 300 ms | Akışla çalma (K6) |
| Ses: 10 dakikada kesinti (underrun) | 0 | 0 | 0 | 0 | |
| Kayıt yazma | ≤ 30 ms | ≤ 50 ms | ≤ 100 ms | ≤ 100 ms | Atomik yazma dahil, küçük resim ayrı iş parçacığında |
| Kayıt yükleme (hikâye değişmiş olsa da) | ≤ 150 ms | ≤ 250 ms | ≤ 400 ms | ≤ 300 ms | Yönlendirme / geçilen sahneler dahil |
| Koşul değerlendirme (`when`) | ≤ 0,05 ms | ≤ 0,1 ms | ≤ 0,2 ms | ≤ 0,1 ms | Seçim menüsünde onlarca koşul olabilir |
| Betik geri çağrısı (tek çağrı) | ≤ 1 ms tipik, 5 ms sert sınır | aynı sert sınır | aynı | aynı | Bugünkü korumalı alan sınırı korunur (K7, K34) |
| Telemetri olayı (açıkken) | ≤ 1 µs | ≤ 2 µs | ≤ 5 µs | ≤ 2 µs | K11 |
| Arka plana alınınca durma | ≤ 100 ms | ≤ 100 ms | ≤ 100 ms | sekme gizlenince | İşletim sistemi güç kuralları |
| Pil (okuma ekranı, 15 dk) | — | ≤ %3 | ≤ %4 | — | Durağan ekranda çizim yok kuralıyla |

## 3. Editör bütçeleri

| Ölçü | Masaüstü ref. | Tablet | Orta Android (sade kip) | Neden |
|---|---|---|---|---|
| Soğuk açılış → kullanılabilir | ≤ 2,5 sn | ≤ 3,5 sn | ≤ 4 sn | Eski hedef 3 sn idi |
| Tuş → ekranda harf (metin yazma) | ≤ 16 ms | ≤ 25 ms | ≤ 33 ms | Hedef kullanıcı çok yazı yazan yazar (K27, K41) |
| Seçim → Denetçi ve Hiyerarşi yenilemesi | ≤ 30 ms | ≤ 50 ms | ≤ 80 ms | Bugün 40–60 ms ölçüldü; çok yavaş hissediliyordu |
| Alan değişikliği → sahne görünümünde görünme | ≤ 33 ms | ≤ 50 ms | ≤ 80 ms | Canlı önizleme (K24, K28) |
| Geri al / yinele | ≤ 16 ms | ≤ 25 ms | ≤ 33 ms | K36 |
| 1000 sahneli projede açılış | ≤ 3 sn | ≤ 5 sn | ≤ 6 sn | Sahne başına dosya, tembel yükleme |
| 1000 sahneli projede genel arama | ≤ 100 ms | ≤ 200 ms | ≤ 300 ms | K36 |
| Bellek (1000 sahneli proje) | ≤ 800 MB | ≤ 500 MB | ≤ 400 MB | |

## 4. Boyut bütçeleri

| Ne | Bütçe | Neden |
|---|---|---|
| Oyuncu çalışma zamanı, Android (APK, içerik hariç) | ≤ 25 MB | Mağaza indirme dönüşümü |
| Oyuncu çalışma zamanı, masaüstü (içerik hariç) | ≤ 40 MB | |
| Web oyuncu (wasm, gzip'li) | ≤ 8 MB | İlk açılış süresi |
| Editör kurulumu, masaüstü | ≤ 250 MB | |
| Editör, Android | ≤ 120 MB | |
| Temiz derleme süresi (geliştirme makinesi, motor) | ≤ 3 dk | Geliştirme hızı (K2 ve K41'de ölçülür) |
| Artımlı derleme (tek dosya değişimi) | ≤ 15 sn | |

## 5. Nasıl ölçülür
- Her deneme ham sayıları `MEASURE.md`'ye yazar: cihaz, işletim sistemi, sürücü, tekrar sayısı, ortanca ve p99.
- Masaüstü eşikleri **referans masaüstü** içindir. Geliştirme makinesindeki sayılar ayrıca not edilir.
- Android ölçümü adb ile yapılır: `dumpsys gfxinfo` / `perfetto`, `dumpsys meminfo`, açılış için `am start -W`.
- Bütçe aşımı telemetride uyarı olayı üretir (K11) ve ajan sorgu aracında görünür.
- Faz 1'den sonra bu sayılar CI'da `criterion` + cihaz ölçümleriyle korunur. Eşik yükseltmek yalnız Chaple onayı ve gerekçeli ADR ile olur.

## 6. Açık noktalar
- **Gerçek orta ve alt sınır cihazı yok** (yalnız Honor, hedeften güçlü; Redmi elde yok). Emülatör taklidi kullanılır. Ucuz bir orta cihaz (ör. Galaxy A07) ya da ikinci el 3 GB'lık Android 9–10 telefon alınması Chaple'ın kararı.
- **GLES yolu (2026-12-12 itibarıyla ölçüldü):** K4/K5 Honor GLES ve PC AMD GL'de (olcumler-2026-12-11.md), dilim Honor GLES + emülatör + PC AMD GL'de (ilk kare ~140 ms, durağanda kare yok), K24 copy ve native emülatör GLES'te (ADR 0008). NVIDIA'nın EGL'i Linux'ta wgpu'ya GL vermiyor; Vulkan birincil yol olduğu için engel değil. Gerçek Vulkan'sız eski telefon ölçülmedi.
- **32 bit (armeabi-v7a):** 3 GB'lık eski telefonların bir kısmı 32 bit. Dilim ölçümü (2026-12-12): armv7 derlemesi sorunsuz; küçültülmüş ikili 7,8 MB (arm64 11,3 MB), sıkıştırılmış ~4,2 MB. İki ABI tek APK'da indirmeyi ~4–5 MB büyütür (Play'de ABI'ye göre bölünür). 32 bit cihaz olmadığı için çalışma denenmedi; karar Chaple'da.
- **Android 9 API farkları:** API 29+ çağrılar (Choreographer 64 bit geri çağrısı vb.) için çalışma anı denetimi. Dilim ve telefon editörü prototipi Android 9 emülatöründe çalıştı (2026-12-12, dikey-dilim.md M2e); Vulkan'sız yolda GL'ye geçiş kendiliğinden oldu.
- Referans masaüstü cihazı yok: tümleşik GPU yolu ya da sınırlandırılmış CPU ile taklit edilecek.
- Tablet ve iOS için gerçek cihaz yok.
