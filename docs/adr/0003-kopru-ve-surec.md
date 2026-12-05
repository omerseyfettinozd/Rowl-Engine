# ADR 0003 — Editör–motor köprüsü ve süreç düzeni (K3 + K23)

- **Durum:** Kabul edildi (Chaple, 2026-12-05). Açık kanıt: iOS bağlama, Redmi; bkz. "Kabulden önce"
- **Tarih:** 2026-12-05
- **Deneme:** `spikes/bridge/` (ham sayılar: `MEASURE.md`)
- **İlgili:** K3, K23, K19, K24, K25, K11

## Bağlam

Rowl Engine'de motor Rust ile, editör ise C# / .NET 10 + Avalonia ile yazılıyor. İki karar birlikte ele alınır:

- **K3 (köprü):** C# editör ile Rust motoru arasındaki çağrı katmanı nasıl üretilecek ve korunacak?
- **K23 (süreç düzeni):** Motor editörle aynı süreçte FFI (doğrudan yerel fonksiyon çağrısı) ile mi, yoksa ayrı süreçte IPC (süreçler arası mesajlaşma) ile mi çalışacak?

Önemli platform kısıtı: iOS, uygulamaların ayrı alt süreç başlatmasına izin vermez. Ayrıca eski C++ motordan (`docs/THREAD_CONTRACT_LEGACY_BRIDGE.md`) gelen dersler vardır: tutamak (handle) başına tek sahip iş parçacığı kuralı, editör çağrılarının o iş parçacığına sıralanması, "sessiz" ve "yüksek sesli" iki ayrı katmanın karmaşa yaratması ve sembol silmeden eklemeli ABI (ikili uygulama arayüzü) zorunluluğu.

## Adaylar

| Aday | Sürüm | Lisans | Eleme |
|---|---|---|---|
| **(a) `csbindgen`** (Cysharp) | `1.9.8` | MIT | Geçti — Rust `extern "C"` yüzeyinden (`ffi/src/lib.rs`) C# P/Invoke (platform çağrısı) kodunu otomatik üretir |
| **(b) `cbindgen` + elle C#** | `0.29.4` | MPL-2.0 (yalnız derleme aracı, çıktıya girmez) | Geçti — (a) ile aynı `extern "C"` yüzeyinden C başlık dosyası üretir; C# sarmalayıcısı elle yazılır |
| **(c) `uniffi` + `uniffi-bindgen-cs`** (NordSecurity) | `0.32.2` / `v0.12.0` | MPL-2.0 + MPL-2.0 (`uniffi` çalışma zamanı kütüphanesi ikiliye girer; MPL dosya bazlıdır, değiştirilmediği sürece ticari kullanım serbesttir) | Geçti — üçüncü taraf C# üreticisi Mozilla `uniffi 0.32.2` sürümüne kilitlidir |

Süreç düzeni (K23) için iki seçenek karşılaştırıldı:
- **Aynı süreç (FFI):** Editör ve motor aynı bellekte yaşar, çağrılar doğrudan C ABI üzerinden gider.
- **Ayrı süreç (IPC):** Alt süreç Unix domain socket (yerel süreçler arası soket) üzerinden `4 bayt uzunluk + ikili gövde` ile konuşur. iOS'ta çalıştırılamaz.

## Deneme görevi ve eşikler

Ortak sahne modeli (`core/`, `serde_json`) üzerinde dört temel işlem ölçüldü: `noop` (çıplak köprü geçişi), `set_field`, `get_field` ve `set_field + 1 abone` (olay geri çağırması). Ayrıca üç adayda da UTF-8 gidiş-dönüş, 5000 baytlık tampon büyütme, hata kodları, geri çağırma içinden köprüye dönme ve çift kapatma doğruluk testleri çalıştırıldı.

| Görev | Eşik / bağlam |
|---|---|
| `noop` ve `set_field` / `get_field` | Mutlak eşik yok; `docs/design/butceler.md` içindeki **60 Hz'de 16,7 ms kare bütçesi** bağlamında değerlendirildi (denetçi paneli tek karede yüzlerce alan okur) |
| Sözleşme testleri (`ffi/tests/sozlesme.rs`) | Linux ve Honor'da hatasız geçmeli |

## Ölçümler

Tüm değerler 3 koşunun ortancasıdır (`ns/çağrı`; parantez içi C# tarafında ayrılan `bayt/çağrı`, yani çöp toplayıcı yükü).

### Linux (AMD Ryzen 9 8940HX, .NET 10 CoreCLR, performans profili)

| Aday | `noop` | `set_field` | `get_field` | `set_field + 1 abone` |
|---|---|---|---|---|
| **a (`csbindgen`)** | 4.7 (0 B) | 305.1 (0 B) | 305.6 (32 B) | 451.5 (96 B) |
| **b (`cbindgen` + elle C#)** | 4.7 (0 B) | 300.1 (0 B) | 319.6 (32 B) | 449.8 (96 B) |
| **c (`uniffi`)** | 53.0 (88 B) | 598.8 (368 B) | 632.5 (408 B) | 1153.3 (1040 B) |

### Honor DNY-NX9 (Android, .NET 10 Mono, arm64, NDK 28.2)

| Aday | `noop` | `set_field` | `get_field` | `set_field + 1 abone` |
|---|---|---|---|---|
| **a (`csbindgen`)** | 94.4 (0 B) | 440.8 (0 B) | 609.3 (32 B) | 1210.9 (96 B) |
| **b (`cbindgen` + elle C#)** | 94.4 (0 B) | 593.8 (0 B) | 694.3 (32 B) | 1366.3 (96 B) |
| **c (`uniffi`)** | 155.9 (152 B) | 1888.2 (1072 B) | 1979.4 (1112 B) | 3836.8 (2128 B) |

### IPC (Linux, Unix soket — 3 koşu ortancası)

| Ölçüm | Ortanca | FFI ile karşılaştırma / Not |
|---|---|---|
| `noop` | 34069.2 ns (`~33 µs` genel) | FFI `noop`'tan `~7000` kat yavaş |
| `set_field` | 33066.6 ns | FFI `set_field`'dan `~100` kat yavaş |
| `get_field` | 36986.4 ns | FFI `get_field`'dan `~100` kat yavaş |
| `set_field + 1 abone` | ölçülmedi | — |
| 500 `get_field` (kare bütçesi bağlamı) | `≈ 16 ms` (Linux IPC) | Honor'da `a` ile 500 `get_field` `≈ 0,3 ms`; IPC tek başına `16,7 ms` kare bütçesini doldurur |
| Soğuk başlatma (IPC) | 1.52 ms | Başlat + bağlan + sahne aç + ilk yanıt |
| Panic yalıtımı (çıkış kodu 101) | algılama 0.10 ms / toplam 2.01 ms | Bellekteki değişiklikler kaybolur, sahne dosyadan açılır |
| Abort yalıtımı (`SIGABRT`) | algılama 128.17 ms / toplam 129.95 ms | Sürenin çoğu `systemd-coredump` |

- **Doğruluk ve platform durumu:** Doğruluk testlerinin tamamı üç adayda da Linux ve Honor'da geçti. iOS için `librowl_bridge.a` (`18,1 MB`, strip edilmemiş) derlendi ama çalıştırılmadı. Redmi (alt uç), Android IPC, Windows ve macOS **ölçülmedi**.

## Puan tablosu (ADR 0000 ölçütleri)

| Ölçüt (ağırlık) | a (`csbindgen`) | b (`cbindgen` + elle C#) | c (`uniffi`) |
|---|---|---|---|
| **Hız (×3)** | 5 → 15 | 4 → 12 | 2 → 6 |
| **Mod / genişletme (×3)** | 3 → 9 | 3 → 9 | 3 → 9 |
| **Bellek güvenliği (×2)** | 4 → 8 | 3 → 6 | 5 → 10 |
| **Olgunluk ve bakım (×2)** | 4 → 8 | 5 → 10 | 3 → 6 |
| **Kullanım kolaylığı (×1)** | 4 | 2 | 5 |
| **Derleme ve ikili boyutu (×1)** | 4 | 4 | 3 |
| **Toplam / 60** | **48** | **43** | **39** |

Gerekçeler:
- **Hız:** `a` her iki platformda da en hızlı ve sıfır/en düşük GC yüklü adaydır; `b` telefonda elle yazılan dizgi dönüşümü nedeniyle `set_field`'da `~%35` yavaştır; `c` telefonda `2–4` kat yavaş ve çağrı başına `1–2 KB` çöp üretir.
- **Mod / genişletme:** Modlar köprüye doğrudan değmez; K32 `Module` arayüzü Rust tarafındadır, bu nedenle üç aday eşittir.
- **Bellek güvenliği:** `a`'da C# bağlaması otomatik üretilir, elle `unsafe` (derleyici bellek denetimi dışı) kod azdır; `b`'de C# `unsafe` kodu elle yazılır; `c` tamamen üretilir.
- **Olgunluk:** `a` (Cysharp) etkin bakımlıdır; `b` (`cbindgen`) çok yaygındır; `c`'nin C# üreticisi üçüncü taraftır ve belirli bir `uniffi` sürümüne kilitlidir.
- **Derleme ve ikili boyutu:** Android `.so` boyutu `a` ve `b`'de `668 KB`, `c`'de `805 KB` (+ `2359` satır üretilmiş C#) oldu.

## Karar

- **K3 (köprü):** **(a) `csbindgen` (`1.9.8`)** seçilir. Aynı `extern "C"` yüzeyinden `cbindgen` (`0.29.4`) ile C başlık dosyası da üretilir (belgeleme ve ileride C/Swift barındırıcıları için), ancak C# bağlaması `csbindgen`'den gelir. `uniffi` elenmez ama hız ve GC yükü nedeniyle seçilmez.
- **K23 (süreç düzeni):** Editör ile motor çekirdeği (sahne düzenleme, şema, denetçi) **aynı süreçte**, FFI ile çalışır. Gerekçe: IPC `~7000` kat yavaştır, denetçi gibi sık çağrılar bir kareyi tek başına doldurur, iOS ayrı sürece izin vermez ve tek yol her cihazda aynı kodun çalışmasını sağlar.
- **Oyna modu (editörde oyunu çalıştırmak; `docs/design/faz0-yol-haritasi.md` §5b):** Masaüstü ve Android'de oyunun ayrı süreçte çalışması seçenek olarak **açık** kalır. Çünkü ayrı süreç `abort`, segfault (bellek erişim hatası) ve OOM'dan (bellek tükenmesi) da korur ve yeniden başlatma `~2 ms` ölçülmüştür. Ancak oyun görüntüsünün editöre gömülmesi (K24) süreçler arası doku paylaşımı ister; bu nedenle Oyna modu süreç kararı K24 denemesinden sonra kesinleşir. iOS'ta her durumda aynı süreç + `catch_unwind` + panik sonrası motoru yeniden kurma kullanılır.
- **Panik sonrası yeniden kurma:** Aynı süreçte panikten sonra "motoru yeniden başlat" için motorun kendi durumunu sıfırdan kurabilmesi gerekir. Denemede yalnız `rowl_debug_reset` vardır; üretimde `rowl_engine_shutdown` + yeniden `open` yolu tasarlanacaktır.

## Sözleşme (§5a: hata, panik, iş parçacığı, bellek)

Bu bölüm `ffi/src/lib.rs` ve `ffi/tests/sozlesme.rs` ile doğrulanan çekirdek sözleşmeyi ve üretim kurallarını tanımlar:

- **Hata sözleşmesi:** Her çağrı `RowlStatus` (`int`) döner: `0 Ok`, `1 NotFound`, `2 InvalidJson`, `3 ObjectNotFound`, `4 FieldNotFound`, `5 InvalidHandle`, `6 InvalidUtf8`, `7 BufferTooSmall`, `8 Panic`, `9 InvalidArgument`. Ayrıntılı ileti `rowl_last_error` ile alınır ve çağıran iş parçacığına özeldir; hata dönünce **aynı iş parçacığında** okunur. C# tarafı kod ve iletiyi `BridgeException(Code, Message)` olarak fırlatır.
- **Panik sözleşmesi:** Her dış giriş noktası `catch_unwind` ile sarılıdır; Rust paniği FFI sınırını geçmez. Panik oluşursa `Panic` kodu ve `"panik: <ileti>"` döner; ardından `POISONED` bayrağı açılır ve köprü kalıcı olarak kapanır. Sonraki her çağrı iş yapmadan `Panic` ve `"köprü panik sonrası kapalı; motoru yeniden başlatın"` döner; bozuk durumla devam edilmez.
- **Aynı süreç sınırı ve derleme kuralı:** `catch_unwind` yalnız Rust paniğini yakalar. `abort`, OOM, yığın taşması, segfault veya `unsafe`/C kütüphanesi çökmesi tüm süreci (editörü de) öldürür. Bu nedenle release profilinde **`panic = "abort"` kullanılmamalıdır**.
- **Bellek sahipliği:** Rust, C#'a hiç bellek vermez (`Free` fonksiyonu yoktur). Giriş dizgileri `(işaretçi, uzunluk)` biçiminde UTF-8'dir ve yalnız çağrı süresince ödünç alınır. Çıkış verisi çağıranın tamponuna yazılır; tampon küçükse `BufferTooSmall` ve gereken boyut döner, C# tamponu büyütüp yeniden dener. Tutamak (handle) işaretçi değil kimliktir; kapanmış tutamak `InvalidHandle` döner.
- **Geri çağırma (abonelik):** Geri çağırmalar `set_field` çağrısını yapan iş parçacığında, kilit bırakıldıktan sonra çalışır; içinden köprüye geri dönmek güvenlidir (kilitlenme olmaz). C# geri çağırması `[UnmanagedCallersOnly]` ile işaretlenir ve her istisnayı yakalar (C# istisnası Rust'a geçemez). `user_data` sahibi C#'tır.
  - **Bilinen açık:** Başka iş parçacığında süren bir `set_field`, abonelik listesinin kopyasını almış olabilir; bu durumda `rowl_unsubscribe` döndükten sonra bile bir geri çağırma gelebilir. Üretim tasarımında ya tek sahip iş parçacığı kuralı ya da abonelik çıkışında süren çağrılar bitene kadar bekleme uygulanmalıdır.
- **İş parçacığı sözleşmesi ve ABI kuralı:** Denemede sahne kaydı `Mutex` (karşılıklı dışlama kilidi) ile korunduğu için her çağrı herhangi bir iş parçacığından yapılabilir. Eski C++ motorun dersine göre üretim önerisi: motor tutamağının tek sahibi motorun ana döngü iş parçacığıdır (K19); editör çağrıları bir kuyrukla oraya gider; yabancı iş parçacığından gelen çağrı her zaman `WrongThread` kodu döner ("sessiz" katman yoktur) ve ABI eklemelidir (sembol silmek yasaktır).

## Sonuçlar

- **İyi olan:** Sıfır/çok düşük çöp üreten hızlı köprü (`4.7 ns` masaüstü, `94.4 ns` Honor); `cbindgen` ile C başlığının yan ürün olarak çıkması; panik yalıtımının ve bellek sözleşmesinin net olması; tüm platformlarda (iOS dahil) aynı çekirdek modelinin korunması.
- **Kötü olan:** `catch_unwind` dışı çökmeler (`abort`/OOM/segfault) editörü de düşürür; panic sonrası motor durumunun sıfırdan kurulması için ek yaşam döngüsü kodu (`rowl_engine_shutdown` + `open`) gerekir; `csbindgen` sürümü ve C# sözleşmesi eldeki testlerle korunmalıdır.
- **Kabul edilen risk:** Alt uç Android (Redmi), iOS çalışma zamanı bağlaması, Windows ve macOS henüz ölçülmeden çekirdek kararı verilmektedir.

## Kabulden önce / açık işler

- **iOS doğrulaması:** `xcframework` ve C# statik bağlama (`DllImport("__Internal")` / NativeAOT / Mono AOT) Mac veya bulut üzerinde doğrulanmalı (Faz 4).
- **Eksik cihaz ölçümleri:** Redmi (alt uç Android) ölçümü; Android'de IPC ölçümü (Oyna modu kararı için); Windows ve macOS ölçümleri.
- **Telemetri kancası:** `tracing` bu denemede eklenmedi; köprü çağrı süresi ve hata kodları K11 olay kataloğuna bağlanmalı.
- **Abonelik çıkışı yarışı:** Yukarıdaki bilinen açık (tek sahip iş parçacığı veya çıkışı bekleme) üretim kodunda kapatılmalı.
- **Yaşam döngüsü API'si:** Panik sonrası temiz kurulum için `rowl_engine_shutdown` ve yeniden `open` akışı tasarlanmalı.

## Yeniden bakma koşulu

- K24 denemesinde doku paylaşımı ayrı süreçte Oyna modunu engelleyecek kadar maliyetli çıkarsa veya Android IPC ölçümü kabul edilemez bulunursa,
- iOS'ta `csbindgen` ile statik bağlama (`__Internal`) veya AOT tarafında çözülemeyen bir engel çıkarsa,
- `csbindgen` bakımı durursa veya lisansı değişirse (`cbindgen` + el yazımı C# ya da `uniffi` yoluna dönülür).
