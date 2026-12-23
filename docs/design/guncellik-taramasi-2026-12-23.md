# Güncellik taraması — 2026-12-23

Önceki tarama: `guncellik-taramasi-2026-12-11.md`. Kaynaklar: crates.io, NuGet ve GitHub kayıtları, OSV ve RustSec
güvenlik veri tabanları, Apple ve Google'ın resmî kural sayfaları, web araması. Yeni ölçüm yapılmadı.

## Sonuç

- Ana kararların hepsi geçerli. Geri dönülmesi gereken karar yok.
- **Bir karar Faz 1'de metin temeli yazılmadan önce ölçülmeli:** K5, cosmic-text ↔ parley.
- **Belgelerimizde olmayan 3 dış konu bulundu:** Android geliştirici doğrulaması, AV1 patent davaları, AB Siber
  Dayanıklılık Yasası (CRA).
- Bakılan 22 Rust ve 5 .NET paketinin seçilen sürümlerinde OSV'de kayıtlı açık yok. OSV sorgusu yalnız paketin
  kendisine bakar; alt bağımlılıkları kapsamaz (aşağıdaki `ttf-parser` böyle bulundu).

## Kararlar

| Karar | Bugünkü durum | Sonuç |
|---|---|---|
| K2 bevy_ecs | 0.20.1 son sürüm | Geçerli |
| K3 csbindgen | 1.9.8 son sürüm, depo 2026-10'da etkin | Geçerli |
| K4 wgpu / winit | wgpu 31.0.1 (2026-12-05). winit 0.30.13 kararlı; 0.31 hâlâ beta, kilometre taşında 25 açık iş | Geçerli. winit 0.31'i bekleme. wgpu'da açık GLES hatası: PowerVR'da `Bgra8Unorm` dokuya yazma başarısız (#11276) → `Rgba8Unorm` kullan |
| **K5 cosmic-text** | Son sürüm 0.19.0 (2026-04). `fontdb 0.23` üzerinden bakımsız ilan edilen `ttf-parser`'a bağlı (RUSTSEC-2026-0192). Ana dalda `fontdb 0.24` ile giderilmiş, yayımlanmamış. Ruby isteği (#331) 2024'ten beri yanıtsız. Bevy 2026-02'de parley'e geçti | **Ölç, sonra kesinleştir.** Aşağıya bak |
| K6 cpal, libopus | cpal 0.18.2, opus 0.4.0, opusic-sys 0.7.9 | Geçerli |
| K7 Luau | Luau haftalık sürüm çıkarıyor, mlua 0.12.3 son sürüm | Geçerli |
| K8 wasmi | 2.0.6 (2026-12-11). 2.0.0–2.0.2 geri çekildi. wasmtime 52 çıktı; son bir ayda wasmtime'da 2 yüksek önemde açık yayımlandı | Geçerli. En az 2.0.6'ya sabitle |
| K14 KTX2/Basis | Basis Universal 2.5 etkin; Rust bağı 2023'ten beri güncellenmemiş. Yeni XUASTC biçiminin Khronos kimliği 2026 başında beklemedeydi | Geçerli. XUASTC'ye geçme, izle |
| K15 video | dav1d 0.12.1 (Rust bağı). rav1d 1.2.0 hazırlanıyor (2026-12-18) | Teknik olarak geçerli, patent notu aşağıda |
| K18 Fluent | fluent-bundle 0.16.0 (2025-05). Rust `mf2` paketi iki haftada 3 ana sürüm çıkardı, Leptos odaklı | Geçerli; MF2'ye geçiş için erken |
| K25 mağaza kuralları | Apple metni 2026-10-16 tarihli: 2.5.2 ve 4.7 kararımızla uyumlu. Google Play de yorumlayıcıdaki kodu yasaklamıyor, politika ihlaline izin vermemesini istiyor | Geçerli |
| K34 | ed25519-dalek 3.0.0, blake3 1.8.9, zstd 0.14.6 | Geçerli |
| K39 Velopack | 1.2.161 kararlı, 1.3 ön sürüm | Geçerli |
| K41 Avalonia 12 | 12.2.2 (2026-12-15), çekirdek MIT, ücretli olan ek araçlar | Geçerli |
| K41 .NET 10 | .NET 11 çıktı ama **ikisinin desteği de 2028-11-14'te bitiyor**. .NET 11 Android'de Mono'yu kaldırdı; bir geliştirici eski telefonda 2 sn daha yavaş açılış ölçtü. Avalonia 12.2.2'nin Android paketi `net10.0-android36.0` hedefli; .NET 11 Native AOT hatası açık (#22465) | .NET 10'da kal. `global.json` ile sabitle (bu makinede SDK 11 kurulu) |

Küçük sürüm farkları: taffy 0.17.0, tracing 0.1.45, MessagePack 4.1.2, Tomlyn 2.11.6, CommunityToolkit.Mvvm 8.4.2,
Rust 1.100.1 (makinede 1.99.1). Tmds.DBus.Protocol 0.21.3 kullanıyoruz, güncel seri 0.95.x: yükseltme uyumu bakılmadı.

## K5: neden ölçülmeli

ADR 0004'ün puanlaması parley'i hiç aday olarak almadı; cosmic-text yalnız "elle kurulan" yolla karşılaştırıldı.
ADR'nin yeniden bakma koşullarından biri K35 (ruby, dikey yazı). İki kütüphanede de ruby hazır değil
(parley #255 açık), yani ruby tek başına seçim nedeni olmaz.

- parley lehine: aylık sürüm, Bevy kullanıyor, `ttf-parser` yok.
- cosmic-text lehine: bizde Türkçe, Arapça ve emoji ile PC ve telefonda çalıştığı kanıtlı; `ttf-parser` sorunu ana dalında çözülmüş.
- parley riski: Android'de `Monospace` ailesi boş kalıyor (#1023, #1024 açık); emoji seçimi için açık işler var.

**Sonuç (aynı gün):** ölçüldü, Chaple parley'i seçti (ADR 0004 Ek).

**O günkü öneri:** Faz 1 iş 37'den (metin temeli) önce aynı deneme sahnesiyle parley ölçülsün. İskelet ve iş 1–31 bunu beklemez.

## Belgelerde olmayan dış konular

1. **Android geliştirici doğrulaması.** 2026-09-30'da Brezilya, Endonezya, Singapur ve Tayland'da, katılan mağazalardan
   kurulumlarda başladı; 2027'de sertifikalı cihazlarda dünya geneline yayılacak. Doğrulanmamış geliştiricinin uygulaması
   ek uyarı ve 24 saat beklemeyle kurulabiliyor. Ücretsiz sınırlı hesap en çok 50 cihaza dağıtıyor; ADB ile kurulum serbest.
   **Bize etkisi:** yazar oyununu APK olarak dağıtırsa bunu yaşar. Dışa aktarma her oyuna yazarın kendi paket adını ve
   kendi imza anahtarını vermeli; rehbere adım eklenmeli. Faz 1'i durdurmaz.
2. **AV1 patent davaları.** Dolby 2026-03'te Snap'e AV1 ve HEVC için dava açtı; Sisvel ayrı bir AV1 lisans havuzu işletiyor.
   Sonuçlanmış karar bulunamadı. AVIF de AV1 tabanlı, ama AVIF'e özel kaynak bulunamadı.
   **Bize etkisi:** karar aynı kalır (Android'de sistem çözücüsü zaten önde). Video çözücü çıkarılabilir modül olsun,
   AVIF yalnız web'de isteğe bağlı kalsın.
3. **AB CRA.** Üreticiler için açık bildirme yükümlülüğü 2026-09-11'de başladı; açık kaynak yöneticileri için tarih
   2027-12-11 olarak geçiyor. Hukukçu kaynaklarına göre ücretli sürüm veya gelir, projeyi üretici sayılmaya yaklaştırıyor.
   **Bize etkisi:** destekçi sürümü ve Premium yayımlanmadan önce hukukçuya sorulmalı (K21).

Bilinen mağaza tarihleri: Google Play yeni uygulamada API 36 istiyor (2026-08-31'den beri); App Store en az iOS 13 hedefi
ve Xcode 26 istiyor. ABD eyaletlerinin uygulama mağazası yaş yasaları (Texas yürürlükte) K47'ye eklenmeli.

## Yapılacaklar

1. Faz 1 iş 2: `global.json` .NET 10, wasmi ≥ 2.0.6, zstd 0.14.6; `deny.toml` bakımsız paketi de bildirsin.
2. Faz 1 iş 37'den önce: parley ↔ cosmic-text ölçümü, ADR 0004'e ek.
3. Faz 4 dışa aktarma: yazarın paket adı, imza anahtarı ve doğrulama rehberi.
4. Gelirli sürümden önce: CRA ve AV1 için hukuki görüş.

## Doğrulanamayanlar

- Dolby–Snap davasının Aralık 2026 durumu.
- CRA'da bizim hangi sınıfa gireceğimiz (hukuki yorum ister).
- .NET 11'in Avalonia Android'deki açılış farkı: ölçüm MAUI uygulamasından, bizde ölçülmedi.
- iOS, Windows ve macOS'taki açık ölçümler önceki gibi duruyor.

## Kaynaklar

- https://rustsec.org/advisories/RUSTSEC-2026-0192.html
- https://github.com/pop-os/cosmic-text/issues/331 · https://github.com/linebender/parley/issues/255 · https://github.com/linebender/parley/issues/1023
- https://bevy.org/learn/migration-guides/0-18-to-0-19/
- https://github.com/gfx-rs/wgpu/issues/11276 · https://github.com/AvaloniaUI/Avalonia/issues/22465
- https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json
- https://learn.microsoft.com/en-us/dotnet/maui/whats-new/dotnet-11?view=net-maui-10.0
- https://dev.to/danardelean/from-net-10-to-net-11-on-a-production-maui-app-coreclr-readytorun-and-nativeaot-measured-on-ko
- https://developer.apple.com/app-store/review/guidelines/ · https://developer.apple.com/news/upcoming-requirements/
- https://support.google.com/googleplay/android-developer/answer/9888379 · https://support.google.com/googleplay/android-developer/answer/11926878?hl=en
- https://developer.android.com/developer-verification · https://www.androidauthority.com/google-android-advanced-flow-sideloading-rollout-begins-3700073/
- https://accessadvance.com/2026/03/24/access-advance-licensor-sues-snap-inc-for-av1-and-hevc-patent-infringement/ · https://lumenci.com/blogs/hevc-vs-av1-vs-vvc-royalties-licensing-risk/
- https://www.goodwinlaw.com/en/insights/publications/2026/09/alerts-lifesciences-technology-preparing-for-eu-cyber-resilience-act
- https://www.wiley.law/alert-Key-Developments-With-State-App-Store-Accountability-Acts-as-Texas-Act-Takes-Effect
- https://github.com/BinomialLLC/basis_universal/wiki/KTX2-File-Format-Support-Technical-Details · https://docs.rs/crate/mf2/latest

## Ek — "parley gibi değişebilecek başka karar var mı?" (2026-12-23, akşam)

Bu kez alt bağımlılıklar da tarandı: denemelerdeki 21 kilit dosyası, 862 paket sürümü (OSV). Rakipler crates.io, GitHub ve web
aramasıyla arandı. **Yeni ölçüm yapılmadı; aşağıdaki hız iddiaları proje sahiplerinindir.**

**Güncelleme (aynı gün, ölçüldü):** Vorbis → Symphonia, resim açma → resmî Basis Universal 2.5, harf çizme → glifo; Opus libopus kalır. Ölçüm: `spikes/part-compare/MEASURE.md`.

**Ölçümden önceki sonuç:** Şimdi değiştirilecek karar yok. Üç parça, işi gelince ölçülmeli (öneri):

| Parça | Bugünkü seçim ve sorunu | Aday | Ne zaman |
|---|---|---|---|
| Resim açma (K14) | `basis-universal` 0.3.1: son sürüm 2023-11, son itme 2024-04 | Açma: `basisu` 0.1.1 (saf Rust, yalnız açar, 2026-07'de çıktı, tek geliştirici). Yazma: resmî C++ kodlayıcıya kendi ince bağımız | İş 40 |
| Ses açma (K6) | libopus sağlam ama C. `lewton` (Vorbis): son sürüm 2021-01 | Opus: `opus-rs` 0.1.42, `rusty-opus` 1.2.1, `ruopus` 0.2.0, `opurs` (crates.io'da yok). Vorbis: Symphonia 0.6.1 (MPL-2.0). ADR 0005'in "saf Rust ≥ 100× gerçek zaman" koşulu ölçülmeli | İş 41 |
| Harfi ekrana çizme (K5'in alt parçası) | `swash` 0.2.11 etkin, ama COLRv1 emoji çizemiyor | `glifo` 0.6.0 (Linebender; skrifa tabanlı, kendini deneysel sayıyor) ya da mevcut skrifa COLRv1 çizicimiz | İş 37 |

Bakıldı, değişmiyor:

- **Luau:** saf Rust adaylar `ulua` 0.1.7 (2026-09'da çıktı) ve `ruau` 0.4.0 (kendini deneysel sayıyor) çok yeni; mlua kalır.
- **Ses çatısı:** Firewheel 0.15.0 Bevy'nin varsayılanı olmaya aday, ama sık kırılıyor; cpal + kendi karıştırıcımız ölçümle seçildi.
- **C# köprüsü:** csbindgen etkin (itme 2026-10-27); Interoptopus da etkin, geçiş için neden bulunmadı.
- **Editör arayüzü:** Avalonia'nın yerine geçecek, Android'de kanıtlı bir aday bu aramada çıkmadı.
- **Çeviri:** Fluent kalır; MF2 (`mf2` 3.0.0) erken.

Sürüm sabitleme (iş 2): `serde_json` en az 1.0.157 (RUSTSEC-2026-0649, 0650, 0659), `wasmi` en az 2.0.6. `wasmtime` kullanılırsa en az
51.0.2 (RUSTSEC-2026-0691, 0692, 0693). `paste` (assets, editor-ui, video denemeleri) bakımsız; açık değil, `deny.toml`'da izlenir.

Kaynaklar: https://github.com/marcogomez/basisu · https://github.com/aclysma/basis-universal-rs · https://github.com/restsend/opus-rs ·
https://github.com/dignifiedquire/opurs · https://github.com/jmg049/ruopus · https://github.com/Remade-With-Rust/rusty-opus ·
https://github.com/pdeljanov/Symphonia · https://github.com/linebender/vello · https://github.com/webc-site/ulua ·
https://github.com/cortesi/ruau · https://github.com/BillyDM/firewheel · https://osv.dev
