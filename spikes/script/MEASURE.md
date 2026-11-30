# K7 / K25: betik dili ölçümleri

- **Tarih:** 2026-11-30
- **Sürümler:** mlua 0.12.3 (mlua-sys 0.14.0) · Luau 748 (`luau0-src 0.24.1`) · Lua 5.4.9 (`lua-src 551.1.1`) · rustc 1.99.1
- **Ham çıktılar:** `results/`
- **Adlar:** `luau` = yorumlayıcı · `jit` = Luau + makine kodu üretimi (codegen) · `lua54` = Lua 5.4

## Komutlar
```bash
CARGO_TARGET_DIR=target/luau cargo build --release --features luau      # jit, lua54 aynı biçimde
./target/luau/release/script-spike sandbox
./target/luau/release/script-spike bench
ATLA=desen_geri_izleme,desen_gsub_dev ./target/lua54/release/script-spike sandbox   # bu ikisi asılı kalıyor
YALNIZ=desen_geri_izleme timeout 20 ./target/lua54/release/script-spike sandbox
./android.sh luau                                                       # arm64, NDK 28.2
adb push …/script-spike libc++_shared.so /data/local/tmp/rowl-k7/        # Luau libc++ ister
adb shell "cd /data/local/tmp/rowl-k7 && LD_LIBRARY_PATH=. taskset 10 ./luau bench"
```

## Makineler
| Cihaz | Ayrıntı |
|---|---|
| Linux | Ryzen 9 8940HX, 32 iş parçacığı, CachyOS 7.3, `powersave` yöneticisi, yük ~3 |
| Honor DNY-NX9 | Snapdragon 7 Gen 3, Android 16. `taskset 10` = A715 2,4 GHz (büyük), `taskset 01` = A510 1,8 GHz (küçük). Ekran açık, başlatıcı önde, ~17 dk dokunulmamış; 33 °C, ısıl durum 0 |
| Redmi | **Ölçülmedi** (bağlı değil) |

Honor'da ikili `adb shell`'den koşuldu (APK değil). Uygulama açılmadığı için `am force-stop` gerekmedi.

## 1. Korumalı alan

Süre sınırı 5 ms (butceler.md sert sınır), bellek sınırı 64 MiB (eski motor).

| Deneme | Luau (Linux · Honor · wine) | Lua 5.4 |
|---|---|---|
| `io`, `os`, `package`, `require`, `load*`, `debug`, `getfenv`, `string.dump`, `ffi`, `socket` erişimi (19 ad) | Hepsi yok | Hepsi yok (elle silindi) |
| `while true do end` | 5,05 ms'de kesildi (Honor 5,24) | 5,02 ms'de kesildi |
| Döngü içinde `pcall` / `coroutine` ile hatayı yutma | 5,02 ms | 5,0–5,9 ms, **ancak kanca düzeltmesinden sonra**; ilk (saf) kanca ile süreç asılı kaldı |
| `string.rep('x', 2^40)` | Boş metin döner, bellek ayrılmaz | "resulting string too large" |
| `string.rep` 200 MiB / 1 GiB | Bellek hatası | Bellek hatası |
| Karesel birleştirme, tablo şişirme | 5 ms'de kesildi | 5,2–5,8 ms |
| `table.concat` ile 4 GiB | Bellek hatası, 9–10 ms (Honor 17 ms) | 5,8 ms'de süre hatası |
| `__lt` / `__index` sonsuz özyineleme, derin özyineleme | Yığın hatası | Yığın / süre hatası |
| Kötü sıralama karşılaştırıcısı | 5–6 ms | 5,15 ms |
| **Desen geri izleme** (`a*a*…b`, `.-.-.-.-b`) | 5 ms'de kesildi | **KALDI: 20 sn'de bitmedi** (Linux ve Honor). C içinde döndüğü için kanca çalışmaz |
| Salt okunur `string`, motor tablosu, metin metatable'ı | Yerleşik (`sandbox` + `set_readonly`) | Elle: vekil tablo + metatable kilidi + `rawset` silme |
| Koşul (`when`) yazamaz: değişken, liste, yeni ad, `table.insert` | 4/4 engellendi | 4/4 engellendi |
| Hata sonrası VM kullanılabilir | Evet | Evet |

Notlar:
- Aynı VM'de bir betiğin yazdığı **genel ad diğerine görünür** (`genel_yazma_kalici=true`). Her mod için ayrı ortam tablosu ya da ayrı VM gerekir (K33/K34).
- Süre aşımı, betik hatayı `pcall` ile yutsa bile `guarded` sonucu hata yapar (`engine.rs`).
- Süre ve bellek kesmesi motor API'si içinde geçen Rust süresini kesemez.
- Asılan iki desen için Lua 5.4'te eski motorun yaptığı gibi desen sınırlayan sarmalayıcı gerekir (`lua_sandbox.cpp` `boundedPatternCall`); bu denemede yazılmadı.

### Android'de codegen: süreç çöküyor
`jit` ikilisi Honor'da ilk betik hatasında **abort** oluyor (çıkış 134):
```
libc++abi: terminating due to uncaught exception of type lua_exception: lua_exception: runtime error
```
Yerel koda derlenmiş işlevin içinden geçen C++ istisnası yakalanamıyor. Sonsuz döngü kesmesi ve salt okunur ihlali ikisi de tetikliyor. Linux ve wine'da aynı denemeler geçiyor. Yorumlayıcı ikilisi Honor'da 46/46 geçiyor. Kök neden incelenmedi; yalnız `adb shell` ikilisiyle görüldü, APK içinde denenmedi.

Ayrıca Android + codegen bağlanmıyor (`undefined symbol: __clear_cache`); `build.rs` NDK `builtins` kitaplığını ekliyor.

## 2. Hız (ortanca / p99)

Koşul: `gold >= 10 and has(inventory, "anahtar") and affinity.margot >= 5 and not met_evelyn` (5 öğeli liste, `has` Rust işlevi). Değişkenler salt okunur.

### Linux
| Ölçü | luau | jit | lua54 |
|---|---|---|---|
| Koşul (hazır işlev) | 0,81 / 0,91 µs | 0,80 / 0,88 | 1,42 / 1,52 |
| Koşul + süre koruması | 0,93 / 1,07 | 0,93 / 1,01 | 1,48 / 1,62 |
| Basit koşul `gold >= 10` | 0,11 / 0,17 | 0,11 / 0,15 | 0,10 / 0,14 |
| Derle + bir kez çağır | 11,4 / 19,5 | 11,8 / 19,9 | 5,5 / 14,4 |
| 1000 koşulu derle + önbellek | 10,1 / 11,4 ms | 10,4 / 11,5 | 3,8 / 4,5 |
| 1000 koşulu değerlendir | 0,48 / 0,53 ms | 0,47 / 0,49 | 0,80 / 0,87 |
| `on_enter` (durum + 21 API çağrısı) | 3,8 / 4,1 µs | 3,4 / 3,7 | 2,6 / 2,9 |
| Rust → betik → Rust | 0,17 / 0,21 µs | 0,17 / 0,21 | 0,16 / 0,20 |
| Betikten 10 000 API çağrısı | 0,97 / 1,00 ms | 0,97 / 1,03 | 1,04 / 1,07 |
| VM kurulumu (API + ortam dahil) | 150 / 251 µs | 427 / 497 | 71 / 124 |

### Honor, büyük çekirdek (A715)
| Ölçü | luau | jit | lua54 |
|---|---|---|---|
| Koşul | 1,24 / 1,51 µs | 1,25 / 1,49 | 2,18 / 2,46 |
| Koşul + süre koruması | 1,57 / 1,84 | 1,55 / 1,82 | 2,36 / 2,71 |
| Derle + çağır | 22,8 / 45,3 | 23,3 / 45,2 | 8,6 / 25,5 |
| 1000 koşul derle | 20,3 / 22,7 ms | 21,5 / 22,9 | 7,2 / 8,4 |
| 1000 koşul değerlendir | 0,75 / 0,83 ms | 0,75 / 0,81 | 1,21 / 1,27 |
| `on_enter` | 7,1 / 8,8 µs | 6,3 / 8,0 | 3,8 / 4,6 |
| Rust → betik → Rust | 0,26 / 0,35 µs | 0,28 / 0,36 | 0,24 / 0,32 |
| VM kurulumu | 208 / 299 µs | 434 / 611 | 117 / 305 |

### Honor, küçük çekirdek (A510) — zayıf cihaza en yakın veri
| Ölçü | luau | jit | lua54 |
|---|---|---|---|
| Koşul | 4,42 / 8,15 µs | 4,38 / 7,41 | 7,64 / 11,7 |
| Koşul + süre koruması | 5,15 / 8,63 | 5,06 / 9,32 | 8,02 / 12,2 |
| 1000 koşul derle | **80 / 89 ms** | 83 / 96 | 32 / 39 |
| 1000 koşul değerlendir | 2,95 / 4,44 ms | 2,87 / 4,76 | 4,69 / 6,43 |
| `on_enter` | 20,1 / 41,4 µs | 17,2 / 28,2 | 13,1 / 21,7 |
| Rust → betik → Rust | 0,98 / 2,05 µs | 1,06 / 2,15 | 0,93 / 1,71 |
| VM kurulumu | 0,75 / 1,38 ms | 1,22 / 2,03 | 0,46 / 1,14 |

`on_enter`'da Lua 5.4'ün önde olması ölçülen sayıdır; nedeni ayrıştırılmadı. İki tarafta motor tabloları salt okunur, `state` yazılabilir.

## 3. JIT'siz hız (K25)

| Yük | Linux yorumlayıcı → codegen | Honor A715 | Honor A510 | Lua 5.4 (Linux · A715 · A510) |
|---|---|---|---|---|
| `fib(24)` | 9,6 → 7,2 ms (1,3×) | 13,8 → 9,3 (1,5×) | 50 → 32 (1,5×) | 9,3 · 11,6 · 40 |
| 100 bin tablo yaz/oku | 6,9 → 4,3 (1,6×) | 10,0 → 7,4 (1,3×) | 44 → 32 (1,4×) | 6,1 · 8,7 · 37 |
| 1 milyon kayan nokta adımı | 26 → 15 (1,8×) | 33 → 20 (1,6×) | 161 → 79 (2,0×) | 36 · 35 · 149 |
| Koşul, `on_enter`, API | fark yok (≤ %15) | aynı | aynı | — |

Codegen yalnız saf hesap döngülerinde 1,3–2× kazandırıyor. Rowl'un iki kullanımında (koşul, geri çağrı) fark gürültü düzeyinde. iOS'ta ve Android'de kapalı olması bütçeyi etkilemiyor. Codegen açıkken VM kurulumu 2–3× yavaş.

Honor'daki "codegen" sayıları yalnız hatasız `bench` koşusundan; aynı ikili hata durumunda çöküyor (§1).

## Bütçe karşılaştırması

| Bütçe | Eşik (orta Android) | Luau, Honor A715 / A510 p99 | Lua 5.4 | Sonuç |
|---|---|---|---|---|
| Koşul | ≤ 0,1 ms | 0,0018 / 0,0086 ms | 0,0027 / 0,012 ms | İkisi de geçti (≥ 8× pay) |
| Geri çağrı tipik | ≤ 1 ms | 0,009 / 0,041 ms | 0,005 / 0,022 ms | Geçti |
| Geri çağrı sert sınır | 5 ms | 5,04–5,24 ms'de kesiyor | **desen aramasında kesemiyor** | Lua 5.4 kaldı |
| 1000 koşul derleme (bütçe yok) | sahne değişimi ≤ 200 ms | 23 / 89 ms | 8 / 39 ms | Sahne başına derlenmeli, bütün oyun açılışta değil |

## 4. Derleme kanıtı

| Hedef | luau | jit | lua54 |
|---|---|---|---|
| `x86_64-unknown-linux-gnu` | Koştu | Koştu | Koştu |
| `aarch64-linux-android` | Derlendi, Honor'da koştu | Derlendi (`build.rs` eki), **hata anında çöküyor** | Derlendi, koştu |
| `x86_64-pc-windows-gnu` | Derlendi, wine 46/46 | Derlendi, wine 46/46 | Derlendi, wine 44/44 (2 desen atlandı) |
| `x86_64-pc-windows-msvc` | **Ölçülmedi** | — | — |
| `aarch64-apple-ios` | **Ölçülmedi:** Apple SDK yok (`xcrun` bulunamadı) | aynı | aynı |
| `aarch64-apple-darwin` | **Ölçülmedi** (aynı neden) | | |
| `wasm32-unknown-unknown` | Düz derleme başarısız (`string.h` yok); **wasi-sdk ile derlendi, Chrome'da koştu** | JIT yok | Denenmedi |

### Web: tek ikili çalışıyor (`web/`)

Luau + wgpu 30 (WebGL2) + wasm-bindgen 0.2.130, hedef `wasm32-unknown-unknown`, C çalışma zamanı wasi-sdk 34.

```bash
cd web && WASI_SDK_PATH=… WASM_BINDGEN=… ./build.sh
python3 -m http.server -d site 8765
google-chrome-stable --headless=new --user-data-dir=<boş dizin> --use-angle=vulkan --ignore-gpu-blocklist --timeout=15000 --screenshot=web.png http://127.0.0.1:8765/
```

Sonuç (Chrome, başsız, Linux; ekran görüntüsü `results/web-chrome.png`; Node 26'da da aynı):

| Deneme | Sonuç |
|---|---|
| `io`, `os.execute`, `require`, `loadstring` | Yok |
| Sonsuz döngü, `pcall`'lı döngü, desen geri izleme | 5,1–5,7 ms'de kesildi |
| 200 MiB `string.rep` | Bellek hatası |
| Salt okunur tablo, `error`, derin ve `__lt` özyineleme | Hata, VM sağlam |
| Koşul | ortanca 2,2 µs, p99 3,5 µs (1000'lik küme ortalaması) |
| wgpu | Aynı sayfada tuvali boyadı (`Gl` arka ucu); sonrasında Luau ikinci kez sorunsuz |
| Boyut (Luau + wgpu + yapıştırıcı, `wasm-opt` yok) | 4,02 MB, gzip 1,35 MB (bütçe 8 MB). Yalnız mlua test modülü 1,66 MB |

Gereken dört ek (hepsi `web/` içinde):
1. `#[wasm_bindgen(start)]` içinde `__wasm_call_ctors()`. **Yoksa ilk çağrı sonsuz döngüye girer** (bağlayıcı her dışa aktarımda C++ kurucularını yeniden koşturur).
2. Rust ile WASI libc için ortak ayırıcı.
3. 8 WASI işlevinin JS karşılığı (`site/wasi.js`) ve bir `importmap`; kurucular saat sorduğu için bellek en başta verilmeli.
4. Saat `performance.now()`'dan (`std::time::Instant` bu hedefte yok; motorun süre sınırı buna göre soyutlanmalı).

Bu yol mlua'nın belgelediği yol (`docs/wasm32.md`); wasm-bindgen ile birlikte kullanımı belgede yok, burada denendi. Wasm istisnaları gerektirir: en düşük tarayıcı sürümleri, Firefox, Safari, Android tarayıcısı, WebGPU arka ucu ve winit döngüsü **denenmedi**. Dahili tarayıcı panelinde GPU olmadığı için orada wgpu açılamadı.

`wasm32-unknown-emscripten` ve `wasm32-wasip1` yolları (emsdk indirildi) **denenmedi**: tek ikili yolu çalıştığı için gerekmedi; ikisi de wgpu'nun hedefinden farklı.

Rhai (karşılaştırma): `cargo check` ile `wasm32-unknown-unknown` ve `aarch64-apple-ios` hedeflerinin ikisinde de C araç zinciri olmadan geçti.

## 5. Tür denetimi ve araçlar (`types/`)

Resmi sürümler: Luau 0.748 `luau-analyze`, luau-lsp 1.70.1 (indirilen dosyaların SHA-256'sı GitHub'daki ile aynı). Tam çıktı: `types/output.txt`.

`hatali.luau`'da 5 kasıtlı hata var:

| Hata | `luau-analyze` | `luau-lsp analyze --definitions=rowl.d.luau` |
|---|---|---|
| Sayı alanına metin | Yakaladı | Yakaladı |
| Alan adı yazım hatası (`gld`) | Yakaladı | Yakaladı |
| API'ye yanlış tür (`rowl.say(sayı)`) | Hayır: `rowl`'u tanımıyor | Yakaladı |
| Olmayan API (`rowl.sya`) | Hayır (aynı neden) | Yakaladı |
| Metin listesinden sayı | Yakaladı | Yakaladı |

- `luau-analyze` komut satırında motor tanım dosyası alamıyor; doğru betikte de "Unknown global 'rowl'" veriyor. Araç olarak **luau-lsp** kullanılmalı.
- Tamamlama (LSP isteğiyle, `complete.py`): `state.` → `visits: number, gold: number`; `rowl.` → `say: (string) -> number, add: (number, number) -> number`.
- VS Code kurulu değil: **eklenti arayüzü ve ekran görüntüsü denenmedi.** Aynı sunucunun yanıtı denendi.
- Sürüm farkı: araçlar 0.748, gömülü VM 748 (`luau0-src`). Ürün sürümünde ikisi birlikte sabitlenmeli.

## 6. Boyut, derleme süresi, lisans, `unsafe`

Boyut = deneme ikilisi (release, thin LTO, strip) − boş Rust programı.

| | luau | jit | lua54 |
|---|---|---|---|
| Linux | +1,95 MB | +2,81 MB | +0,61 MB |
| Android arm64 | +1,56 MB **+ 1,25 MB `libc++_shared.so`** | +2,22 + 1,25 | +0,53 |
| Windows gnu | +2,02 MB (+ `libstdc++-6.dll`) | +3,02 | +0,60 |
| Temiz derleme (Linux, bu makine) | 49 sn | 57 sn | 17 sn |

Android oyuncu bütçesi 25 MB; Luau ~2,8 MB yer.

**Lisanslar** (`cargo metadata`): mlua, mlua-sys, luau0-src, lua-src MIT; Luau MIT; Lua MIT; kalanlar MIT/Apache-2.0, Zlib, `Unlicense OR MIT`. Hepsi izinli (MIT seçilerek). GPL/LGPL yok.

**`unsafe`** (kelime sayımı): mlua 576 · mlua-sys 516 · deneme kodu 0. Altındaki C/C++ satır sayısı: Luau VM 29 903 + Compiler 11 581 + Ast 16 815 + Bytecode 11 217 + Common 4 431 (codegen ayrıca 47 958) · Lua 5.4 28 790. Bunlar Rust'ın bellek güvenliği dışında.

## Koşulmayanlar
- Redmi (bağlı değil).
- iOS ve macOS derlemesi (SDK yok).
- Web: Firefox, Safari, telefon tarayıcısı, WebGPU, winit ile tam oyuncu; emscripten ve wasip1 yolları.
- Windows MSVC.
- VS Code eklentisi (arayüz).
- APK içinde ölçüm; orta sınıf emülatör.
- Uzun süre çalışma, GC duraklamaları, saldırgan bayt kodu (yükleyici yalnız metin kabul etmeli), bulanık test.

## Buradan devam
1. macOS/iOS erişimi olunca `cargo build --target aarch64-apple-ios --features luau`.
2. Dikey dilimde web: winit + wgpu + betik aynı oyuncuda, Firefox ve telefon tarayıcısı.

İndirilen araçlar depo dışında: `~/.cache/rowl-k7/` (silinebilir).
