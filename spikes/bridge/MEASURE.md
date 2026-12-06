# Köprü ve süreç düzeni denemesi — ölçümler (`spikes/bridge/`)

Bu belge, Rowl Engine editörü (C# / .NET 10 + Avalonia) ile motoru (Rust) arasındaki köprü (K3) ve süreç düzeni (K23) denemesinin ham sonuçlarını toplar.

## Deneme düzeni

- **`core/`:** Ortak sahne modeli (`serde_json` kullanır). `set_field` ve `get_field` gerçekten JSON ayrıştırır; bu nedenle sürelerin çoğu köprü geçişi değil JSON işidir. Köprünün çıplak geçiş maliyeti `noop` (iş yapmayan boş çağrı) sütunundadır.
- **`ffi/`:** Doğrudan C ABI (ikili uygulama arayüzü) yüzeyi (`ffi/src/lib.rs`). Aday **(a) `csbindgen`** ve aday **(b) `cbindgen` + elle yazılan C#** aynı Rust `extern "C"` yüzeyini paylaşır.
- **`uniffi/`:** Aday **(c) `uniffi` + `uniffi-bindgen-cs`**.
- **`ipc/`:** Ayrı süreç karşılaştırması. Unix domain socket (aynı makinede süreçler arası yerel soket) üzerinden `4 bayt uzunluk + ikili gövde` biçimiyle konuşur; alt süreç aynı `core::Scene` modelini tutar.
- **Ölçüm koşucusu:** Masaüstünde `dotnet/BridgeBench`, telefonda `dotnet/BridgeBench.Android`, ortak ölçüm kodu `Runner.cs`. Her aday ayrı süreçte ölçülür.
- **Tekrar sayısı:** FFI (doğrudan yerel fonksiyon çağrısı) için `N = 1.000.000` çağrı; IPC (süreçler arası mesajlaşma) için `N = 200.000` çağrı. Her ölçümde 2 ısınma + 5 tur çalıştırıldı ve ortanca `ns/çağrı` (nanosaniye / çağrı) alındı.
- **Bellek sütunu:** Parantez içindeki bayt değerleri, C# tarafında çağrı başına ayrılan belleği, yani GC (çöp toplayıcı) yükünü gösterir.

## Komutlar

- **Masaüstü derleme ve FFI ölçümü** (`a`, `b` veya `c` ile ayrı süreçlerde):
  ```sh
  cargo build --release && cd dotnet/BridgeBench && dotnet build -c Release && dotnet bin/Release/net10.0/BridgeBench.dll ../../testdata/scene.json 1000000 a
  ```
- **IPC ölçümü ve çökme yalıtımı:**
  ```sh
  ./target/release/rowl_bridge_ipc bench testdata/scene.json 200000
  ```
- **Android derleme ve çalıştırma:**
  ```sh
  scripts/android.sh run <seri>
  ```
- **Sözleşme testleri:**
  ```sh
  cargo test -p rowl_bridge --release
  ```
  (Test dosyası: `ffi/tests/sozlesme.rs`.)
- **iOS statik kütüphane derleme kanıtı:**
  ```sh
  cargo rustc -p rowl_bridge --release --target aarch64-apple-ios --crate-type staticlib
  ```

## Makine ve cihazlar

- **Linux (geliştirme makinesi):** AMD Ryzen 9 8940HX, 32 çekirdek, `rustc 1.99.1`, .NET 10 (CoreCLR). Ölçümler yalnız ölçüm süresince `powerprofilesctl launch` ile "performans" güç profilinde alındı. 3 koşu.
- **Android (orta-üst hedef cihaz):** Honor DNY-NX9, .NET 10 Android (Mono çalışma zamanı), `arm64`, NDK 28.2. 3 koşu.
- **Android (alt uç Redmi):** ölçülmedi.
- **iOS:** Yalnız derleme kanıtı alındı (`librowl_bridge.a`, 18,1 MB, strip edilmemiş / hata ayıklama simgeleri temizlenmemiş). iPhone'da çalıştırılmadı, Xcode ile bağlanmadı; iOS'ta .NET'in istediği statik bağlama (`DllImport("__Internal")` ya da NativeAOT / Mono AOT) bu denemede doğrulanmadı.
- **Windows / macOS:** ölçülmedi (platform işleri ertelendi).

## Ham sonuçlar — Linux (ns/çağrı, 3 koşu)

Tablodaki ilk değer süre (`ns/çağrı`), parantez içi C# tarafında ayrılan bellektir (`bayt/çağrı`). Bayt miktarı üç koşuda da aynıdır.

| Aday / Koşu | `noop` | `set_field` | `get_field` | `set_field + 1 abone` |
|---|---|---|---|---|
| **a (`csbindgen`) — koşu 1** | 4.7 (0 B) | 305.1 (0 B) | 307.6 (32 B) | 433.6 (96 B) |
| **a (`csbindgen`) — koşu 2** | 4.9 (0 B) | 307.7 (0 B) | 305.6 (32 B) | 460.5 (96 B) |
| **a (`csbindgen`) — koşu 3** | 4.7 (0 B) | 303.5 (0 B) | 301.4 (32 B) | 451.5 (96 B) |
| **a — ortanca (3 koşu)** | **4.7 (0 B)** | **305.1 (0 B)** | **305.6 (32 B)** | **451.5 (96 B)** |
| **b (`cbindgen` + elle C#) — koşu 1** | 4.7 (0 B) | 300.0 (0 B) | 319.6 (32 B) | 467.7 (96 B) |
| **b (`cbindgen` + elle C#) — koşu 2** | 4.6 (0 B) | 300.1 (0 B) | 318.7 (32 B) | 431.4 (96 B) |
| **b (`cbindgen` + elle C#) — koşu 3** | 4.7 (0 B) | 310.9 (0 B) | 339.2 (32 B) | 449.8 (96 B) |
| **b — ortanca (3 koşu)** | **4.7 (0 B)** | **300.1 (0 B)** | **319.6 (32 B)** | **449.8 (96 B)** |
| **c (`uniffi`) — koşu 1** | 53.0 (88 B) | 605.2 (368 B) | 628.6 (408 B) | 1153.3 (1040 B) |
| **c (`uniffi`) — koşu 2** | 52.8 (88 B) | 596.1 (368 B) | 632.5 (408 B) | 1197.1 (1040 B) |
| **c (`uniffi`) — koşu 3** | 53.0 (88 B) | 598.8 (368 B) | 637.1 (408 B) | 1147.5 (1040 B) |
| **c — ortanca (3 koşu)** | **53.0 (88 B)** | **598.8 (368 B)** | **632.5 (408 B)** | **1153.3 (1040 B)** |

### Linux — IPC (ayrı süreç, Unix soket, ns/çağrı, 3 koşu)

| İşlem | Koşu 1 | Koşu 2 | Koşu 3 | Ortanca |
|---|---|---|---|---|
| `noop` | 32697.7 | 34076.8 | 34069.2 | **34069.2** |
| `set_field` | 28664.9 | 37535.4 | 33066.6 | **33066.6** |
| `get_field` | 36986.4 | 36987.5 | 32756.4 | **36986.4** |
| `set_field + 1 abone` | ölçülmedi | ölçülmedi | ölçülmedi | **ölçülmedi** |

- Güç tasarrufu profilindeki ilk denemede IPC `~27.5–28.4 µs` (mikrosaniye) ölçüldü; profiller arası fark gürültü düzeyindedir, FFI sayıları değişmedi.

### Linux — IPC çökme yalıtımı (ms, 3 koşu)

Alt süreç kasıtlı ölür; ana süreç ölümü algılar, alt süreci yeniden başlatır, sahneyi dosyadan açar ve `get_field` ile doğrular.

| Senaryo | Koşu 1 | Koşu 2 | Koşu 3 | Ortanca | Not |
|---|---|---|---|---|---|
| Soğuk başlatma (başlat + bağlan + sahne aç + ilk yanıt) | 1.47 | 1.52 | 1.59 | **1.52** | |
| Panic (çıkış kodu 101) — algılama | 0.11 | 0.10 | 0.10 | **0.10** | |
| Panic (çıkış kodu 101) — algılama + yeniden başlatma + ilk yanıt | 2.03 | 2.01 | 1.95 | **2.01** | |
| Abort (`SIGABRT`, çekirdek dökümü) — algılama | 125.33 | 158.66 | 128.17 | **128.17** | Sürenin çoğu `systemd-coredump` |
| Abort (`SIGABRT`, çekirdek dökümü) — toplam | 127.04 | 160.18 | 129.95 | **129.95** | Sürenin çoğu `systemd-coredump` |

- Yeniden başlatmada bellekteki değişiklikler kaybolur; sahne dosyadan yeniden açılır.

## Ham sonuçlar — Honor DNY-NX9 (ns/çağrı, 3 koşu)

| Aday / Koşu | `noop` | `set_field` | `get_field` | `set_field + 1 abone` |
|---|---|---|---|---|
| **a (`csbindgen`) — koşu 1** | 94.4 (0 B) | 443.4 (0 B) | 608.0 (32 B) | 1229.6 (96 B) |
| **a (`csbindgen`) — koşu 2** | 94.4 (0 B) | 437.5 (0 B) | 609.3 (32 B) | 1210.9 (96 B) |
| **a (`csbindgen`) — koşu 3** | 94.5 (0 B) | 440.8 (0 B) | 622.7 (32 B) | 1206.9 (96 B) |
| **a — ortanca (3 koşu)** | **94.4 (0 B)** | **440.8 (0 B)** | **609.3 (32 B)** | **1210.9 (96 B)** |
| **b (`cbindgen` + elle C#) — koşu 1** | 95.3 (0 B) | 591.2 (0 B) | 701.8 (32 B) | 1370.7 (96 B) |
| **b (`cbindgen` + elle C#) — koşu 2** | 93.9 (0 B) | 600.2 (0 B) | 694.3 (32 B) | 1366.3 (96 B) |
| **b (`cbindgen` + elle C#) — koşu 3** | 94.4 (0 B) | 593.8 (0 B) | 687.3 (32 B) | 1361.2 (96 B) |
| **b — ortanca (3 koşu)** | **94.4 (0 B)** | **593.8 (0 B)** | **694.3 (32 B)** | **1366.3 (96 B)** |
| **c (`uniffi`) — koşu 1** | 155.9 (152 B) | 1901.4 (1072 B) | 1979.4 (1112 B) | 3781.2 (2128 B) |
| **c (`uniffi`) — koşu 2** | 155.2 (152 B) | 1880.6 (1072 B) | 1965.4 (1112 B) | 3836.8 (2128 B) |
| **c (`uniffi`) — koşu 3** | 156.5 (152 B) | 1888.2 (1072 B) | 1989.5 (1112 B) | 3894.9 (2128 B) |
| **c — ortanca (3 koşu)** | **155.9 (152 B)** | **1888.2 (1072 B)** | **1979.4 (1112 B)** | **3836.8 (2128 B)** |

### İkili boyutları

- **Android `.so` (dinamik kütüphane):** a ve b `668 KB`, c `805 KB` (+ `2359` satır üretilmiş C# kodu).
- **iOS `librowl_bridge.a`:** `18,1 MB` (strip edilmemiş).

## Doğruluk testleri

Aşağıdaki testlerin tamamı üç adayda da (`a`, `b`, `c`) Linux ve Honor'da **TAMAM** olarak geçti. Ayrıca `cargo test -p rowl_bridge --release` (`ffi/tests/sozlesme.rs`) geçti:

- `set_field` / `get_field` temel okuma-yazma
- Dosyadan dizgi okuma
- UTF-8 gidiş-dönüş (`"ğüşıöç ✓ 漢字"`)
- 5000 baytlık dönüş (tampon büyütme / `BufferTooSmall` yeniden denemesi)
- Yok nesne, bozuk JSON ve yok alan için hata kodları ve iletileri
- Olay aboneliği
- Geri çağırma (callback) içinden köprüye geri dönme (kilitlenme yok)
- Yok dosya hatası
- Çift kapatma (aynı tutamağı ikinci kez kapatmada güvenli `InvalidHandle` dönüşü)

## Gözlemler

- **JSON ayrıştırma payı:** `set_field` ve `get_field` sürelerinin büyük bölümü `serde_json` ayrıştırmasıdır; köprünün çıplak geçiş maliyeti `noop` sütunudur.
- **Masaüstü vs telefon çıplak çağrısı:** Telefonda çıplak çağrı `~94 ns` (masaüstünde `4.7 ns`). Fark Mono'nun P/Invoke (C#'tan yerel C fonksiyonu çağırma) geçişinden ve daha yavaş işlemci çekirdeğinden gelir; yine de `1 ms` içinde `~10.000` çağrı yapılabilir.
- **b neden a'dan yavaş:** Telefonda `b`, `a`'dan `set_field` işleminde `~%35` daha yavaştır. Rust tarafı aynıdır; fark, elle yazılan C# dizgi dönüştürme kodunun `csbindgen`'in ürettiğinden verimsiz olmasından kaynaklanır.
- **`uniffi` maliyeti:** Telefonda her çağrıda `1–2 KB` çöp (GC baskısı) üretir ve `a`'ya göre `2–4` kat yavaştır.
- **IPC maliyeti ve kare bütçesi:** IPC yaklaşık `33 µs` sürer; bu değer FFI `noop`'tan `~7000` kat, `set`/`get` işlemlerinden `~100` kat yavaştır. `docs/design/butceler.md` içindeki 60 Hz kare bütçesi `16,7 ms`'dir. Denetçi paneli tek karede yüzlerce alan okur: `a` ile 500 `get_field` Honor'da `≈ 0,3 ms` tutarken, IPC ile 500 gidiş-dönüş Linux sayısına göre `≈ 16 ms` sürer ve tek başına bir kareyi doldurur.
- **Çökme yalıtımı sınırı:** IPC ile panic algılama `0.10 ms`, yeniden başlatıp ilk yanıtı alma `2.01 ms` sürer; ancak `SIGABRT` (çekirdek dökümü) durumunda `systemd-coredump` yüzünden süre `~128–160 ms`'ye çıkar ve bellekte kaydedilmemiş değişiklikler kaybolur.

## Ölçülmeyenler

- **Redmi (alt uç Android):** ölçülmedi.
- **Android'de IPC:** ölçülmedi.
- **iOS çalıştırma ve bağlama:** iPhone'da çalıştırılmadı, Xcode ile bağlama ve .NET statik bağlama (`DllImport("__Internal")` veya NativeAOT / Mono AOT) doğrulanmadı.
- **Windows ve macOS:** ölçülmedi (platform işleri ertelendi).
- **Telemetri kancası (`tracing`):** bu denemede ölçülmedi / eklenmedi.
