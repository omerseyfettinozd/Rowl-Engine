# K20: Derleme, dağıtım ve yerel doğrulama kapısı

- **Durum:** Kabul edildi (Chaple, 2026-12-06).
- **Tarih:** 2026-12-06
- **Dayandığı kararlar:**
  - `K31` (`docs/design/kod-duzeni.md`): `rowl2/` tek repo düzeni, araç zinciri sabitleme, katman denetimi, `csbindgen` kod senkronu.
  - `K32` (`docs/design/motor-modulleri.md`): katman tablosu, `cargo xtask check-layers` kuralları, `rowl-pack`, `rowl-ffi`, `rowl-storybot`.
  - `K3` + `K23` (`docs/adr/0003-kopru-ve-surec.md`): `csbindgen` (`1.9.8`) + `cbindgen` (`0.29.4`), aynı süreç kuralı ve release profilinde `panic = "abort"` yasağı.
  - `K41` (`docs/adr/0006-editor-arayuz-dili.md`): .NET 10 + Avalonia 12, masaüstü `AvaloniaEdit`, Android yerel `EditText`, NativeAOT / ReadyToRun.
  - `K4` + `K5` (`docs/adr/0004-cizim-metin.md`), `K7` (`docs/adr/0007-betik.md`): `wgpu`, `parley`, `mlua` (`luau` + `vendored`, JIT kapalı), `wasm32` için `wasi-sdk` 34 + `wasm-bindgen`.
  - `K24` (`docs/adr/0008-sahne-gomme.md`): Android `native` (`SurfaceView`), masaüstü `copy`, `scripts/android-checks.sh`.
  - `K25` (`docs/design/ios-magaza-kisitlari.md`), `K26` (`docs/design/butceler.md`), `K34` + `K46` (`docs/design/paket-guvenligi.md`), `K37` (`docs/design/ajan-test-altyapisi.md`), `K10` (`docs/design/editor-modulleri.md`), `K1` (`docs/design/veri-modeli.md`), `K38`, `K39`, `K51`.

## 1. Amaç ve çalışma kuralı

Yeni motor (`rowl2/`) Linux, Windows, macOS, Android, iOS ve web oyuncusunu hedefler. Ancak geliştirme düzeni tek geliştirici + bu Linux PC + USB bağlı Android telefon üzerine kuruludur.

- **Chaple kuralı:** Testler ve gerçek cihaz doğrulaması yalnız bu Linux bilgisayarda ve USB ile bağlı Android telefonda yapılır. GitHub Actions CI kuyruğunun bitmesi beklenmez.
- **Yayın dışı platform kapısı:** Windows ve macOS (Faz 4'e kadar) yalnızca "derleniyor" kapısı düzeyinde tutulur; bu bilgisayarlarda etkileşimli doğrulama beklenmez.
- **Tek kapı:** Bütün derleme, katman denetimi, test ve paketleme işleri elle kabuk betikleri yerine `rowl2/xtask` altında tek bir Rust komutundan (`cargo xtask ...`) yürür.

## 2. Eski motorda bugün ne var

Eski C++20 motoru ve C# editörü bakım modundadır (`docs/design/faz0-yol-haritasi.md` §9):

- **Derleme ve test:** Kök `CMakeLists.txt` ve `engine/CMakeLists.txt` native kütüphaneyi ve `ctest` kapılarını kurar.
- **Editör:** `editor/RowlEngine.Editor.csproj` (.NET 10 + Avalonia 11.3.11) derleme sonrası `libRowlEngineCore.{so,dylib,dll}` dosyasını çıktı klasörüne kopyalar; `Directory.Build.props` iş yükü çözümleyicisini kapatır.
- **Dışa aktarma ve paketleme:** `editor/Services/ProjectBuildService.cs` ve `EditorBuildCoordinator.cs` doğrulama kapısından sonra Python betiklerini (`tools/package_assets.py`, `tools/export_game.py`, `tools/make_release_launchers.py`, `tools/verify_release_package.py`) çağırır. Bu hat yalnız `.rowlpkg` v1 (zstd + SHA-256, imzasız), deterministik taşınabilir zip ve Linux `.sh` kurucu üretir; Windows NSIS/WiX kurucusu kapsam dışıdır (`tools/export_game.py`).
- **Mobil ve web:** `packaging/android/build_apk.sh` Gradle kullanmadan (`aapt2`, `javac`, `d8`, `zipalign`, `apksigner`) `arm64-v8a` hata ayıklama APK'sı üretir (`minSdk 24`); `export_game.py android` APK üretmez (`docs/PLATFORM_SUPPORT.md`). `packaging/ios/build.sh` yalnız macOS'ta statik kütüphane derleyen ve hiç çalıştırılmamış bir iskelettir. Web oyuncusu yoktur.
- **CI ve kapılar:** `.github/workflows/ci.yml` içinde `linux`, `sanitizer`, `sanitizer-nightly`, `tsan-nightly`, `linux-arm64-compile`, `macos-arm64-compile` ve `windows` işleri tanımlıdır. Yerel sürüm kapısı `tools/run_rc_gates.sh` ile, eklemeli C ABI denetimi `tools/check_abi_additive.py` ile çalışır.

## 3. Cargo çalışma alanı ve hedef platformlar (`rowl2/`)

`rowl2/Cargo.toml` tek çalışma alanıdır (`kod-duzeni.md` §3). Araç zinciri ve tedarik zinciri şu dosyalarla kilitlenir (`faz0-yol-haritasi.md` §6):

- `rust-toolchain.toml` (edition 2024, sabit Rust sürümü) ve `Cargo.lock`,
- `deny.toml` (`cargo-deny`: izinli lisans listesi, yasaklı crate'ler, çift sürüm uyarısı),
- `cargo-audit` (bilinen güvenlik açığı derlemeyi kırar) ve `cargo-vet` (yeni bağımlılıkta gözden geçirme kaydı),
- `layers.toml` (katman ve `unsafe_allowed` kuralları).
- **Profil kuralı (ADR 0003):** Editörle aynı süreçte çalışan `rowl-ffi` nedeniyle release profilinde `panic = "abort"` yasaktır (`catch_unwind` için çözme gerekir). Yalnız çözme desteği olmayan `wasm32-unknown-unknown` hedefi kendi profilinde istisnadır.

| Hedef | Araç / yöntem | Durum ve kapı düzeyi |
|---|---|---|
| **Linux (`x86_64`)** | Doğrudan `cargo` + `.NET 10` | **Tam kapı:** birim, sözleşme, `rowl-storybot`, başsız altın kareler (Mesa), `criterion` bütçe kontrolü. |
| **Android (`aarch64-linux-android`)** | `cargo-ndk` (`minSdk 28`, K26) + `llvm-strip` | **Tam kapı (cihaz varsa):** `librowl_ffi.so` / oyuncu `.so` üretimi, APK kurulumu ve `adb` doğrulaması. `armeabi-v7a` kararı K26'da açık. |
| **iOS (`aarch64-apple-ios`)** | `cargo` (`staticlib`) + `cbindgen` + `xcodebuild -create-xcframework` | **Aşamalı:** Linux'ta `cargo check` ve `rowl.h` denetimi; `xcframework` oluşturma ve `__Internal` bağlama Apple SDK gerektirdiği için Faz 4 (Mac/bulut). |
| **Web oyuncu (`wasm32-unknown-unknown`)** | `wasi-sdk` (denemede 34) + `wasm-bindgen` (`--target web`) | **Derleme + başsız tarayıcı (Faz 2):** `wgpu` (WebGPU/WebGL2) ve `mlua` (Luau) tek ikilide (`spikes/script/web/`). `__wasm_call_ctors` ve Wasm istisnaları zorunlu. |
| **Windows (`x86_64`) ve macOS (`aarch64`)** | Çapraz `cargo check` / çapraz derleme | **Yalnız "derleniyor" kapısı:** donanım kanıtı ve paketleme Faz 4'te. |

### Çapraz derleme kapısı için seçenek karşılaştırması

| Ölçüt | Seçenek A: Yerel `xtask` (`cargo check` + isteğe bağlı çapraz derleyici) (önerilen) | Seçenek B: Her değişiklikte uzak GitHub Actions Windows/macOS koşucusu |
|---|---|---|
| Hız ve geri bildirim | Saniyeler/dakikalar içinde bu PC'de sonuç | Uzak kuyruk ve indirme beklemesi (Chaple kuralına ters) |
| Sağladığı güvence | Derleme, FFI ve platform koşullu kod (`#[cfg]`) kırılmasını anında yakalar | Gerçek MSVC/Apple bağlayıcısını çalıştırır, yine gerçek ekran/cihaz kanıtı vermez |
| Bağımlılık yükü | Düşük (`rustup target add` + gerekirse `cargo-zigbuild`/`xwin`) | Uzak CI dakikası ve YAML bakımı |

**Öneri — Seçenek A:** Windows ve macOS günlük geliştirmede bu Linux PC'den `cargo xtask gate` içindeki hedef denetimiyle korunur. Gerçek bağlama, imzalama ve noter onayı yalnız Faz 4 kilometre taşlarında ve etiketli sürümlerde Mac/Windows ortamında çalıştırılır.

## 4. Yerel kapı betiği (`cargo xtask gate`)

Eski `tools/run_rc_gates.sh` yaklaşımının yerini Rust ile yazılmış tek girişli `cargo xtask gate` alır. Betik temizlik/kirli ağaç durumunu raporlar ve sessiz atlama yapmaz:

1. **Katman ve lisans kapısı (`check-layers`, `deny`):** `cargo metadata` ↔ `layers.toml` denetimi (`motor-modulleri.md` §2.3'teki 9 kural), `rowl2/editor/src/*/*.csproj` bağımlılık taraması ve `deny.toml` + `cargo-audit` kontrolü.
2. **Kod kalitesi (`lint`):** `rustfmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `.NET` çözümlerinde `TreatWarningsAsErrors`.
3. **Köprü sözleşmesi kapısı (`abi-sync`):** `rowl-ffi` üzerinden `NativeMethods.g.cs` ve `include/rowl.h` yeniden üretilir; `git diff --exit-code` ile C#–Rust sözleşmesinin kopmadığı ve ABI'nin yalnız eklemeli büyüdüğü doğrulanır.
4. **Test kapısı (`test`):** Rust birim/özellik testleri (`proptest`), sözleşme testleri (`motor-modulleri.md` §9), `rowl-storybot`, başsız altın kare karşılaştırması (`K37`), ayrıca `Rowl.Bridge.Tests`, `Rowl.Editor.Core.Tests` (yansıma katman testleri dahil) ve `Rowl.Editor.UITests` (`Avalonia.Headless`).
5. **Çapraz hedef kapısı (`cross`):** `wasm32-unknown-unknown`, `x86_64-pc-windows-*`, `aarch64-apple-darwin` ve `aarch64-apple-ios` hedefleri için en azından "derleniyor" denetimi.
6. **Android cihaz kapısı (`android`, telefon bağlıysa veya `--require-android` ile):** `cargo-ndk` ile `arm64-v8a` derleme, `Rowl.Editor.Android` / oyuncu APK paketleme, `adb shell` başsız motor/köprü koşusu ve `scripts/android-checks.sh` (ADR 0008).

- **Kipler:** `--quick` geliştirme sırasında yalnız 1–4. adımları (hızlı testlerle) koşar; `--full` ek olarak `criterion` bütçe eşiklerini, zaman sınırlı `cargo-fuzz` koşusunu ve tüm çapraz hedefleri zorlar. `cargo xtask gate` çalışma süresi henüz **ölçülmedi**.

## 5. Editör paketleme (.NET 10 + Avalonia 12) ve `csbindgen`

`rowl2/editor/` ağacı (`kod-duzeni.md` §3a) `global.json` ile sabit .NET 10 SDK'ya, `Directory.Build.props` ile tek Avalonia 12 sürümüne bağlanır.

- **`csbindgen` denetimi:** `rowl-ffi/build.rs` derleme sırasında `Rowl.Bridge/NativeMethods.g.cs` ve `include/rowl.h` dosyalarını üretir; ikisi de repoya işlenir. Elle düzenleme yapılmaz. Her kapıda yeniden üretim + `git diff --exit-code` ve `Rowl.Bridge.Tests` (`BridgeException`, `BufferTooSmall`, panik sonrası kapanma, `[UnmanagedCallersOnly]` geri çağrılar) koşulur.
- **Android APK (`Rowl.Editor.Android`):** `cargo xtask android` ile `cargo-ndk` (`minSdk 28`, `arm64-v8a`) `librowl_ffi.so` üretir ve `llvm-strip` sonrası .NET Android paketinin `arm64-v8a` yerel kütüphane klasörüne koyar. `dotnet publish -c Release` ile imzalı APK/AAB alınır (ADR 0006 denemesinde Avalonia 12 APK `33 MB`, tam AOT `43 MB` ölçüldü; tam ürün editörü boyutu henüz **ölçülmedi**, K26 bütçesi ≤ 120 MB).

### Masaüstü editör yayın kipi karşılaştırması

| Ölçüt | ReadyToRun (önerilen masaüstü varsayılanı) | NativeAOT |
|---|---|---|
| K28 C# eklentileri | Haricî `.dll` yükleme açık (`AssemblyLoadContext`) | Kapalı (`ADR 0006`) |
| Açılış ve boyut (ADR 0006 denemesi, Avalonia 11) | `1,0–1,1 sn`, bağımsız `142 MB` | `0,56–0,57 sn`, `64 MB` (Avalonia 12 masaüstü boyutu **ölçülmedi**) |
| Kırpma (trimming) riski | Düşük | `Dock.Avalonia` ve `Newtonsoft.Json` özel kırpma ayarı ister (`K9`, `ADR 0006`) |

**Öneri:** Masaüstü editörde K28 eklenti yolunu kapatmamak için **ReadyToRun** varsayılan kabul edilir (bütçe ≤ 250 MB). Mağaza kısıtının zorunlu kıldığı **iOS** hedefinde (`K25`) Mono AOT veya NativeAOT kullanılır; `Dock.Avalonia` kırpma uyumu K9 ve Faz 3/4 içinde doğrulanır.

## 6. Oyun dışa aktarma hattı (`rowl-pack`) ve sürüm kanalları

Eski Python (`export_game.py`, `package_assets.py`) betiklerinin yerini **Katman 4 `rowl-pack`** crate'i alır. Editörün Dışa Aktarma ekranı (`rowl-ffi` üzerinden) ve komut satırı aynı kodu çalıştırır:

1. **Doğrulama kapısı:** `rowl-storybot` ve linter çalıştırılır (`K36` §6.2); hata varsa dışa aktarma durur.
2. **Ayıklama ve lisanslar:** `.rowl-editor/` ve `.rowl/history/` pakete alınmaz (`K1` §3). Motor ve üçüncü taraf lisans bildirimleri (`K51`) pakete eklenir.
3. **Hedefe göre varlık adımı:** Kayıtlı `ExportStep` adımları (`K32` §4.1) varlıkları hedef platform için hazırlar (`K14`).
4. **Paket v2 + imza (`K34`, `K46`):**
   - Yollar deterministik sıralanır; her kaydın `blake3` özeti dizine yazılır.
   - Yazar seçerse kayıtlar `chacha20` ile karıştırılır (`K46`, varsayılan kapalı).
   - `"rowl-pkg-v2" + başlık + blake3(dizin)` üzerinden `ed25519` imza atılır.
   - Yazarın gizli anahtarı işletim sisteminin güvenli deposunda saklanır; açık anahtar oyuncu ikilisine gömülür (`K34` §3).
5. **Platform çıktıları:** Masaüstü için taşınabilir klasör/zip (`RowlGame` + başlatıcı + `game.rowlpkg`), web için `wasm` + JS + paket, Android için imzalı APK/AAB (`K38`), iOS için `ipa` (Faz 4; tüm Luau betikleri pakette, paket dışı betik kapalı — `K25`).
6. **Sürüm kanalları (`K39` bağı):** Yapılar `stable` (kararlı) ve `beta` (deneme) kanallarına ayrılır. İmzalı Paket v2 dizini ve `blake3` kayıt özetleri, Faz 4'te eklenecek fark yaması (delta) ve editörün kendi güncelleme akışı için temel oluşturur; kayıt uyumluluğu kanal geçişlerinde de `K1` kurallarıyla korunur.

**Uygulanan (iş 100):** Oyuncular editörle birlikte hazır gelir (`players.sh <klasör> [linux] [windows] [android]`; editörün yanındaki `players/`, geliştirmede `ROWL_PLAYERS`); yazarın bilgisayarında SDK gerekmez. Her çıktının yanında `NOTICES.txt` durur (`cargo xtask notices`). APK, hazır `player.apk`'nın kimliği, adı, sürümü ve simgesi değiştirilip v2 imzasıyla imzalanarak yapılır. Paketin ve APK'nın anahtarı tek bir gizli dosyadan türer (`keys/author.key`, 0600); işletim sisteminin anahtar deposu, AAB, exe simgesi, web ve sürüm kanalları Faz 4'tedir.

**Uygulanan (iş 104, 105 — web):** `players.sh <klasör> web` motoru `wasm32-unknown-unknown` için derler (`apps/rowl-player-web/build.sh`; C++ parçaları için wasi-sdk 34, `env.sh`). Ölçüm: `player.wasm` 18,4 MB, brotli 4,4 MB; 34 MB'lık örnek yerel sunucudan 0,4 sn'de açıldı. Çizim yalnız WebGL2 iledir. Ses `AudioWorklet` ile, HTTPS olmayan sayfada `ScriptProcessor` ile çalınır; gecikme 120–175 ms ölçüldü. Kayıtlar IndexedDB'de durur, sayfa kapanırken yazılanlar önce localStorage'a yazılıp sonraki açılışta taşınır.

Çıktı bir zip'tir: `index.html`, `style.css`, `icon.png`, `engine-<özet>/`, `game-<özet>/0…` (en çok 24 MB'lık parçalar). Adlar içerikle değiştiği için tarayıcı eski motorla yeni oyunu karıştırmaz. Yazar projesindeki `web/` klasörüyle sayfayı değiştirir ya da dosya ekler; `web/index.html` içinde `{{engine}}` ve `{{game}}` zorunlu, `{{name}}` ve `{{language}}` isteğe bağlıdır. Editör oyunu yalnız bu cihazdan ulaşılan bir adreste gösterir ("Tarayıcıda dene").

Denenen: Chrome 159, Firefox 162 (Linux). Denenmeyen: Safari, gerçek telefon tarayıcısı, itch.io'ya yükleme.

## 7. Veri modeli ve dosya biçimi etkisi

- `project.rowl.json` (`K1` §3) `"format": "rowl.project/1"` yapısını bozmadan isteğe bağlı dışa aktarma ayarlarını taşır: `obfuscate_assets` (varsayılan `false`, `K46`), `channel` (`"stable" | "beta"`, `K39`), `publisher_key_id` (açık anahtar kimliği). Gizli imza anahtarları proje dosyasına **yazılmaz**.
- Paket çıktısı `.rowlpkg` v1'den **Paket v2**'ye geçer (`K34`); eski projeler için `rowl-convert` proje dönüşümü yapar.
- Editör çalışma dosyaları (`.rowl-editor/`, `.rowl/history/`) ve `rowl2/rust-toolchain.toml`, `global.json`, `deny.toml`, `layers.toml` sınırları `K1` ve `K31` ile tam uyumludur.

## 8. Hangi fazda yapılır (`faz0-yol-haritasi.md` §10)

| Faz | K20 kapsamı |
|---|---|
| **0 (Dikey dilim)** | `xtask` iskeleti, `check-layers`, `cargo-ndk` ile Android ve Linux dikey dilimi derlemesi. |
| **1 (Çekirdek)** | `rowl2/` çalışma alanı kilitleme dosyaları, `cargo xtask gate` temeli (Linux + `adb`), `rowl-pack` (Paket v2 + `ed25519`), Android Keystore sarma denemesi. |
| **2 (Sistemler)** | Web oyuncu (`wasm32` + `wasi-sdk` + `wasm-bindgen`) hattı; `gate` içine Windows/macOS/wasm "derleniyor" kapısı; GLES 3.0 ve boyut bütçeleri ölçümü. |
| **3 (Editör)** | `rowl2/editor/` çözümü, `csbindgen` + `git diff` kapısı, C# katman/yansıma testleri, masaüstü ReadyToRun ve `Rowl.Editor.Android` APK derlemesi, `scripts/android-checks.sh` entegrasyonu. |
| **4 (Çıktı ve platformlar)** | Tam dışa aktarma ekranı; Windows/macOS/iOS gerçek paketleme, `xcframework`, imzalama ve noter onayı (`K38`); `K39` fark yaması ve sürüm kanalları. |
| **5 (Modlar)** | Mod paketleme/imzalama hattı (`K33`, `K34`), mağaza ikinci imzası (`K48`), `K28` editör eklenti paketlemesi. |
| **6 (Cila ve geçiş)** | `rowl2/` köküne taşıma (`git mv`), eski `CMakeLists.txt` / Python dışa aktarma araçlarının ve eski CI işlerinin emekliye ayrılması. |

## 9. Açık sorular (Chaple'a) ve Kalan listesi

### Açık sorular

1. **32 bit Android (`armeabi-v7a`):** K26 alt sınırı olan 3 GB'lık bazı eski telefonlar 32 bittir. `armeabi-v7a` ikinci ABI olarak eklensin mi (APK boyutu ve derleme süresi artar), yoksa yalnız `arm64-v8a` mı desteklensin?
2. **Masaüstü editör kipi:** K28 eklentileri için **ReadyToRun** mı varsayılan olsun, yoksa daha küçük ve hızlı açılış için **NativeAOT** seçilip masaüstü eklentileri yalnız Luau/WASM + MCP ile mi sınırlandırılsın?
3. **iOS / macOS derleme ortamı (Faz 4):** `xcframework` oluşturma, `__Internal` bağlama ve Apple imzalama için yerel Mac donanımı mı yoksa bulut Mac / G4 derleme hizmeti mi planlanıyor?
4. **Çapraz derleme derinliği:** `cargo xtask gate` Windows/macOS için yalnız `cargo check` mi koşturmalı, yoksa `cargo-zigbuild`/`xwin` ile tam bağlama da denenmeli mi?

### Kalan listesi

- `cargo xtask gate` tam koşu süresi ve artımlı derleme süreleri (**ölçülmedi**).
- Tam ürün motoruyla Linux, Android (`arm64-v8a` / `armeabi-v7a`), masaüstü editör ve web (`wasm` gzip) nihai boyut bütçeleri (**ölçülmedi**).
- Avalonia 12 + `Dock.Avalonia` + `Newtonsoft.Json` NativeAOT kırpma doğrulaması (**ölçülmedi**).
- iOS `xcframework` üretimi, C# `__Internal` bağlama ve Apple mağaza imzası (Faz 4, **ölçülmedi**).
- Windows ve macOS gerçek cihaz çalıştırma ve paket imzalama (Faz 4, **ölçülmedi**).
- Android Keystore ile `ed25519` anahtar sarma (Faz 1, **ölçülmedi**).
- K39 fark yaması ve editör kendini güncelleme akışı (Faz 4).
