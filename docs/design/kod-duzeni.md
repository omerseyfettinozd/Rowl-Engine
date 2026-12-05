# K31: Kod düzeni ve repo

- **Durum:** **Kabul edildi (Chaple, 2026-12-05).** Editör kısmı K41 (ADR 0006), K3/K23 (ADR 0003) ve K24 (ADR 0008) kararlarıyla tamamlandı. Kod yorumları İngilizce.
- **Tarih:** 2026-11-29, güncelleme 2026-12-05
- **Dayandığı kararlar:**
  - K30: ayrı yeni motor, eski motor bakım modunda.
  - Karar 5: motor MIT/Apache, editör FSL-1.1-MIT.
  - Karar 6: yerleşik = mod, aynı kayıt defteri.
  - Karar 11: kalite kuralları ürün kodunda tam.
  - ADR 0003: köprü `csbindgen`, editör ve motor aynı süreçte.
  - ADR 0006: editör C# / .NET 10 + Avalonia 12.
  - ADR 0008: sahne görünümü Android'de native, masaüstünde copy; tek `ISceneView`.
  - K26: alt sınır Android 9 (API 28), GLES yedeği.

## 1. Neden
Eski motorda yapı tek torbaydı: `MainWindowViewModel` 2828 satır, bileşen türleri 23 yerde elle yazılmış. Yeni motorda her parçanın sınırı **derleyici ve CI tarafından** korunur; yalnız belgeye bırakılmaz.

## 2. Repo kararı
- **Aynı repo**, yeni kök `rowl2/`.
  - Eski motor (`engine/`, `editor/`, …) bakım modunda yerinde kalır.
  - Eski motor emekli olunca `rowl2/` içeriği köke taşınır (`git mv`, Faz 6).
- **Neden aynı repo:**
  - Örnek projeler, belgeler ve dönüştürücü altın testleri eski formatlara erişebilir.
  - Tek PR akışı, tek sorun takibi.
  - Ayrı repo, geçmişi ve bağlamı böler.
- **CI yollara göre ayrılır:**
  - `rowl2/**` değişince Rust işleri koşar.
  - Eski yollar değişince eski işler koşar.
  - Böylece biri diğerini yavaşlatmaz.

## 3. Klasör ağacı

```
rowl2/
  Cargo.toml              # çalışma alanı; ortak sürüm, ortak bağımlılık sürümleri
  rust-toolchain.toml     # sabit Rust sürümü (karar: araç zinciri sabitlenir)
  deny.toml               # cargo-deny: izinli lisanslar (§2 kural 4), yasaklı bağımlılıklar
  layers.toml             # katman tablosu (§4): hangi crate hangi katmanda
  xtask/                  # cargo xtask: katman denetimi, android/web derleme, ölçüm, şema üretimi
  crates/
    platform/
      rowl-platform       # pencere, giriş (dokunma/fare/klavye/kol), dosya ve depo, yaşam döngüsü, DPI
    core/
      rowl-util           # ortak türler, hata türleri, kimlikler (UUID ↔ kısa sayı, karar 13)
      rowl-telemetry      # tracing → OTel modelinde JSONL, Sink arayüzü (K11)
      rowl-vfs            # dosya / paket (.rowlpkg) / mod katmanları (K33, K34)
      rowl-schema         # bileşen şeması + kayıt defteri, JSON Schema üretimi (karar 6, 15)
      rowl-frame          # kare verisi: çizim listesi, glif listesi, erişilebilirlik ağacı (K32)
      rowl-scene          # sahne → nesne → bileşen modeli, ECS (K1, K2)
      rowl-module         # Module arayüzü, kayıt defterleri, aşamalar, olay yolu (K32)
      rowl-story          # hikâye akışı, koşullar, değişkenler (liste/sözlük dahil, karar 16)
      rowl-save           # kayıt, profil, geri sarma, yönlendirmeler (K1 §9, §13)
    systems/
      rowl-render         # çizim (K4)
      rowl-text           # metin dizgisi + zengin metin (K5, K35)
      rowl-audio          # ses (K6)
      rowl-script         # betik (K7)
      rowl-ui             # oyun içi arayüz ve tema (K13)
      rowl-anim           # animasyon (K16)
      rowl-video          # ara sahne videosu (K15)
      rowl-a11y           # erişilebilirlik (K17)
      rowl-l10n           # yerelleştirme (K18)
      rowl-runtime        # oyun döngüsü: sistemleri bir araya getirir (K19)
    bridge/
      rowl-editor-core    # editörün Rust tarafı: sahne düzenleme komutları, geri al/yinele (K36),
                          # denetçi verisi, sahne görünümü (ISceneView'ın motor yarısı, K24)
      rowl-ffi            # ince C arayüzü (extern "C"); csbindgen ile C#, cbindgen ile rowl.h üretir (ADR 0003)
    tools/
      rowl-convert        # eski proje ve kayıt dönüştürücü (karar 19)
      rowl-pack           # paketleyici / dışa aktarma çekirdeği
      rowl-telemetry-cli  # yerel sorgu + MCP sunucusu (telemetri §8)
      rowl-storybot       # bütün dalları gezen hikâye botu (K37)
  apps/
    rowl-player           # masaüstü oyuncu
    rowl-player-android
    rowl-player-ios
    rowl-player-web
  editor/                 # C# / .NET 10 + Avalonia 12 çözümü (ADR 0006) — ağaç §3a
  schemas/                # yerleşik bileşen şemaları (rowl.*.json)
  tests/golden/           # altın dosyalar: eski proje → dönüştürücü → beklenen çıktı
  fuzz/                   # cargo-fuzz hedefleri: sahne, kayıt, paket okuyucuları
  benches/                # criterion ölçümleri; eşikler docs/design/butceler.md
```

- Faz 0 deneme kodu (`spikes/`) `rowl2/`'ye **taşınmaz**; ürün kodu kurallara uyarak yeniden yazılır, denemeler ölçüm kanıtı olarak kalır.
- Bir crate **tek iş** yapar. Bir crate 5 bin satırı geçerse bölünmesi değerlendirilir.
- Mod ve eklenti API'si (K33) `rowl-schema` ve `rowl-script` üzerinden açılır. Modcu iç crate'lere dokunmaz.

## 3a. Editör ağacı (`rowl2/editor/`)

```
rowl2/editor/
  LICENSE                 # FSL-1.1-MIT (karar 5)
  Rowl.Editor.slnx
  Directory.Build.props   # net10.0, Nullable, TreatWarningsAsErrors, çözümleyiciler; Avalonia 12 sürümü tek yerde
  src/
    Rowl.Bridge/          # csbindgen'in ürettiği NativeMethods.g.cs + güvenli sarmalayıcı:
                          # BridgeException(Code, Message), tutamaklar, tampon büyütme, [UnmanagedCallersOnly] geri çağrılar
    Rowl.Editor.Core/     # ViewModel'ler, komutlar, panel kayıt defteri (K9, K10), proje modeli — Avalonia'ya BAĞIMLI DEĞİL
    Rowl.Editor.UI/       # Avalonia 12 görünümleri, Dock, tema (K27); ISceneView arayüzü + CopySceneView
    Rowl.Editor.Desktop/  # masaüstü giriş noktası; uzun metin AvaloniaEdit (ADR 0006)
    Rowl.Editor.Android/  # Android giriş noktası; NativeSceneView (SurfaceView + zfix, ADR 0008), uzun metin yerel EditText
    Rowl.Editor.iOS/      # Faz 4 (CAMetalLayer native görünüm hedefi)
  tests/
    Rowl.Bridge.Tests/        # köprü sözleşmesi: hata kodları, panik sonrası kapanma, BufferTooSmall
    Rowl.Editor.Core.Tests/   # ViewModel ve komut testleri (Avalonia'sız, hızlı)
    Rowl.Editor.UITests/      # Avalonia.Headless ile arayüz testleri
  scripts/
    android-checks.sh     # ADR 0008 hız dışı denetimleri; Avalonia sürümü her değiştiğinde koşulur
```

- **Katman kuralı (C#):** `Core` → yalnız `Bridge`; `UI` → `Core` + `Bridge`; giriş noktaları (`Desktop`, `Android`, `iOS`) → `UI`. Platforma özgü kod yalnız giriş noktalarında. `cargo xtask check-layers` `.csproj` içindeki `ProjectReference` ve `PackageReference` (ör. `Core`'da Avalonia yasak) satırlarını da denetler.
- **Üretilen kod:** `rowl-ffi`'nin `build.rs`'i `NativeMethods.g.cs` ve `include/rowl.h` dosyalarını üretir; ikisi de repoya girer. CI yeniden üretip `git diff --exit-code` ile farkı yakalar (C# ile Rust sözleşmesi hiç kopmaz).
- **Yerel kütüphane paketleme:** `cargo xtask android` → `cargo ndk` ile `arm64-v8a` (`minSdk 28`, K26); `armeabi-v7a` K26 açık noktası. `.so` dosyaları `Rowl.Editor.Android` ve `rowl-player-android` tarafından alınır. Masaüstünde `cargo xtask desktop` → `librowl_ffi.{so,dll,dylib}`.
- **Aynı süreç kuralları (ADR 0003):** release profilinde `panic = "abort"` yasak; motor tutamağının tek sahibi motor iş parçacığı, editör çağrıları kuyrukla gider.

## 4. Bağımlılık kuralı nasıl zorlanır
Katmanlar, alttan üste:

| Katman | Crate'ler | Kimi kullanabilir |
|---|---|---|
| 0 platform | `rowl-platform` | yalnız dış kütüphaneler |
| 1 core | `rowl-util` → `rowl-telemetry` → `rowl-vfs`, `rowl-schema`, `rowl-frame` → `rowl-scene` → `rowl-module` → `rowl-story` → `rowl-save` | 0 + kendi katmanında solundakiler |
| 2 systems | `rowl-render`, `rowl-text`, `rowl-audio`, … | 0, 1; **birbirini kullanmaz**. Ortak ihtiyaç 1'e iner ya da `rowl-runtime` bağlar |
| 3 runtime | `rowl-runtime` | 0, 1, 2 |
| 4 bridge / tools | `rowl-editor-core` → `rowl-ffi`; `rowl-convert`, … | 0–3 (+ kendi katmanında solundakiler) |
| 5 apps / editor | `rowl-player-*`, editör | 0–4 |

**Zorlama:**
- `cargo xtask check-layers` komutu `cargo metadata` çıktısını `layers.toml` ile karşılaştırır. Yukarı doğru ya da yanlara (sistemden sisteme) bir bağlantı varsa **CI kırılır**.
- `deny.toml` dış bağımlılıkları denetler: izinli lisanslar ve yasaklı crate'ler. Ayrıca aynı kütüphanenin iki sürümü gelirse uyarı verir.
- Her crate `#![deny(unsafe_code)]` ile başlar. `unsafe` yalnız `layers.toml` içinde `unsafe_allowed = true` işaretli crate'lerde olur (ör. `rowl-ffi`, `rowl-platform`; `rowl-render` yalnız yüzey oluşturma için — `create_surface_unsafe`, `ANativeWindow`; `rowl-audio` yalnız libopus bağlaması için). Liste kısa tutulur, her ekleme gerekçeyle `layers.toml`'a yazılır. Her `unsafe` bloğunun bir `// SAFETY:` açıklaması olur; `clippy::undocumented_unsafe_blocks` bunu zorlar.

## 5. Lisanslar repoda nasıl durur
- Bugünkü kök `LICENSE` dosyası **MIT**. Eski motor ve eski editör MIT olarak yayımlanmış durumda; geçmiş sürümler öyle kalır.
- `rowl2/` motoru ve çalışma zamanı: `LICENSE-MIT` + `LICENSE-APACHE` (ikili lisans, Rust ekosistemi standardı).
- `rowl2/editor/`: kendi `LICENSE` dosyası olur (FSL-1.1-MIT, karar 5). Her dosyanın başına SPDX etiketi konur (`SPDX-License-Identifier: …`). Böylece karışık lisanslı repo araçlarla doğrulanabilir.
- Dış katkı için CLA, ilk dış PR'dan önce kurulur (karar 5).

## 6. Adlandırma ve dil
- Crate adı `rowl-*`. Kod tanımlayıcıları İngilizce (Rust ekosistemi ve modcular için).
- Kod yorumları İngilizce. Neden: modcu ve katkıcı kitlesi uluslararası.
- **Chaple'ın okuyabilmesi için:** her crate'in `README.md` dosyası Türkçe ve İngilizce kısa özet içerir; ADR ve tasarım belgeleri Türkçe kalır.
- Hata metinleri kullanıcıya hiçbir zaman doğrudan gitmez. Kullanıcı metni çeviri kataloğundan gelir (§6 hata politikası).

## 7. Dal ve PR akışı
- **Faz 0:**
  - `rewrite/faz0-kararlar` belgeler için (PR #22).
  - Her deneme kendi dalında; PR'ı `rewrite/faz0-kararlar` tabanlı açılır.
- **Faz 1'den itibaren:**
  - Faz 0 PR'ı main'e birleşir.
  - Yeni motor `main` üzerinde `rowl2/` altında küçük özellik dallarıyla gelişir. Her PR CI'dan geçer; birleştirme kararı Chaple'dadır.
- **Eski motor:** Yalnız hata düzeltme PR'ları açılır. Etiket: `eski-motor`.
- **Sürüm etiketleri:** Yeni motor için `rowl2-v0.x` biçimi kullanılır. 1.0 kararı Chaple'dadır.

## 8. Açık noktalar
- ~~**K41:** `rowl2/editor/` C# mı, Rust mı?~~ ✅ C# / Avalonia 12 (ADR 0006); `rowl-ffi` gerekli (ADR 0003). Ağaç §3a.
- **Oyna modu süreci (ADR 0003/0008):** ayrı süreç seçeneği açık; karar K28/K36. Ayrı süreç gelirse `apps/` altına ek bir giriş noktası eklenir, ağaç değişmez.
- **K2 (ECS) ve K32 (motor modülleri):** ✅ kesinleşti — bkz. `motor-modulleri.md` (bevy_ecs yalnız `rowl-scene` içinde; yeni `rowl-module`, `rowl-frame`).
- ~~**Kod yorumlarının dili**~~ ✅ İngilizce (Chaple, 2026-12-05); crate README'leri Türkçe + İngilizce özet.
