# Rowl yeniden yapım: Faz 0 yol haritası (ana belge)

- **Tarih:** 2026-11-29
- **Dal:** `rewrite/faz0-kararlar`
- **Bu belge:** Yeni bir sohbette Faz 0'a buradan başlanır. Plan dosyası (`~/.claude/plans/atomic-percolating-diffie-…md`) bu belgeyle aynı içerikte; ikisi çelişirse **bu belge** geçerlidir.

## 1. Hedef (Chaple'ın sözleriyle)
"En mükemmel, en hızlı, en iyi, en güvenilir, en optimum program." Bunun parçaları:
- en modüler,
- en hızlı,
- kullanımı kolay ve eğlenceli,
- insanların yaratıcılığına açık,
- **modlanabilir**,
- **her cihazda eksiksiz.**

İlke: **Düşünülmemiş yer bırakılmaz.** Her parça için bir karar kaydı (ADR) yazılır ya da "neden şimdi değil" açıkça belirtilir.

## 2. Kalıcı kurallar
1. **Motor Rust ile yazılır**, parça parça taşınır. **Editör C#/Avalonia** ile kalır. Bellek hatası kabul edilmez.
2. **Her cihaz, hem oyun hem editör:**
   - Hedef cihazlar: Linux, Windows, macOS, Android, iOS (bilgisayar, tablet, telefon).
   - Oyuncu oyunu, geliştirici editörü her birinde eksiksiz kullanır.
   - Test şimdilik hep Linux'ta yapılır. Ama her kod taşınabilir yazılır; 5 platform desteği her kararda eleme ölçütüdür.
3. **Her etkinlik veridir:**
   - Geliştirme sırasında motor ve editörün yaptığı her şey olay olarak toplanır. Hedef **şimdilik yerel**: dosya, yerel toplayıcı, telefon için adb.
   - Uzak sunucu ileride kesin eklenecek; gönderici buna göre takılıp çıkarılabilir tasarlanır.
   - Oyuncu sürümünde veri toplama varsayılan olarak kapalıdır; yalnız açık rızayla açılır.
4. **Ticari serbestlik:** Yalnız MIT, Apache-2.0, zlib, BSD ve kamu malı lisanslar kabul edilir. GPL ve statik bağlanan LGPL elenir.
5. **Yerleşik = mod:** Motorun kendi bileşenleri, modlarla aynı şema ve kayıt defterini kullanır.
6. **Yazar özelleştirir:** Oyuncunun gördüğü arayüz koda gömülmez; yazar editörden değiştirir.
7. Kabul kanıta dayanır. Başsız sonuç gerçek pencere kabulü sayılmaz. Son söz Chaple'ındır.

## 3. Neydik → ne oluyoruz → neden

| Parça | Neydik | Ne oluyoruz | Neden |
|---|---|---|---|
| Motor dili | C++ | Rust | Bellek güvenliği; derleyici geri bildirimi |
| Editör dili | C#/Avalonia | Aynı | Zaten güvenli; Avalonia mobil ve web'de de çalışıyor |
| Yapı | Tek torba | Ayrı modüller, kesin sınırlar | Değişiklik başka yeri bozmasın |
| Sahne modeli | Tek karakter, sabit alanlar | Sahne → nesne → bileşen | Sınırsız nesne; Unity tarzı Denetçi |
| Denetçi | Elle yazılmış dev sayfa | Şemadan kurulan kartlar | Yeni bileşen = 1 dosya |
| Pencereler | Kendi sistemimiz, akıcı değil | Dock + panel kaydı + uyarlanır yerleşim | Akıcı; telefona da uysun |
| Kayıt | Tek harf değişince bozuluyor | Kalıcı kimlik + en yakın sahneden devam | Güncellemede oyuncu kaybı yok |
| Değişkenler | Hepsi metin | Türlü | Doğru hesap ve koşul |
| Ses | Dosyanın tamamı çözülüyor | Akışla çalma | Anında başlar, bellek şişmez |
| Çizim | SDL3 | wgpu (aday) | Her cihaz, hızlı |
| Metin | HarfBuzz + FriBidi (LGPL) | cosmic-text (aday) | Lisans riski kalkar |
| Betik | Lua 5.4, 2 komut | Luau, geniş API (aday) | Güvenli ve yaratıcı |
| Modlar | Yok | İçerik / betik / eklenti | Topluluk genişletebilsin |
| Çıktı alma | Tek düğme + Python | Dışa aktarma ekranı | Her cihaza kolay çıktı |
| Cihazlar | Pratikte Linux | Oyun + editör her cihazda | Herkes her yerde |
| Veri toplama | Dağınık günlükler | Düzenli olaylar (yerel) | Veriyle geliştirme |

## 4. Ağaç: üst-alt ilişkisi

```
Rowl (programın kendisi)
├─ Platform (her cihaz)      pencere · dokunmatik/fare/klavye/kol · dosya/depo · yaşam döngüsü · ekran/DPI/yön
├─ Çekirdek (Rust)           ortak araçlar · telemetri · dosya/paket/mod katmanı · sahne-nesne-bileşen · hikâye akışı · kayıt/profil
├─ Sistemler (Rust)          çizim · metin · ses · betik · modlar · oyun içi arayüz · video · animasyon · oyun döngüsü
├─ Köprü                     C arayüzü · C# bağlantısı
└─ Editör (C#)               kabuk/paneller · seçim/geri alma · düğüm grafiği · hiyerarşi · denetçi · varlıklar · çeviri · çıktı alma
```

**Bağımlılık kuralı:** Bağlantı yalnız yukarıdan aşağı ya da aynı dal içinde kurulur. Paneller birbirini tanımaz; yalnız editör çekirdeğinin servisleriyle konuşur.

## 5. Kararlar (K listesi)
Her karar aynı 5 adımdan geçer: aday → deneme (`spikes/<konu>/`) → ölçüm (`MEASURE.md`) → eşik → ADR (`docs/adr/NNNN-*.md`) → Chaple onayı. Şablon: `docs/adr/0000-sablon.md`.

| # | Konu | Adaylar (öneri **kalın**) | Durum |
|---|---|---|---|
| K1 | Veri modeli + kayıt formatı | Tasarım | ✅ Yazıldı: `docs/design/veri-modeli.md`, ADR 0001 (**JSON**). §13'te Chaple'a 3 soru |
| K2 | ECS temeli | **bevy_ecs** · hecs · flecs | 🟡 Ölçüldü, hepsi eşiği geçti (`spikes/ecs`). ADR 0002 yazılacak; derleme süresi tekrar ölçülecek |
| K3 | Editör–motor köprüsü | **csbindgen** · cbindgen · uniffi | ⏸ Kod var, ölçüm yok. Dal `claude/xenodochial-liskov-8536d9`. iOS statik bağlantıyı da kanıtlamalı |
| K4 | Çizim | **wgpu** · SDL3 GPU | ⏸ wgpu: kare 0,29 ms, açılış 0,39 sn. SDL3 ve Android ölçülmedi. Dal `claude/great-taussig-12bc62` |
| K5 | Metin | **cosmic-text** · swash + rustybuzz | ⏸ Dizgi 0,10 ms (K4 dalında) |
| K6 | Ses | **kira** · rodio · cpal | ⏸ Kod var, ölçüm yok. Dal `claude/competent-poincare-2c6958` |
| K7 | Betik dili | **Luau** · Lua 5.4 (mlua) | ⬜ |
| K8 | İleri eklenti (WASM) | **wasmtime** | ⏸ Faz 5'e ertelendi; K2 ve K3 bunu engellemeyecek |
| K9 | Pencere yerleştirme | **Dock** · mevcut | ⏸ Panel kaydı yazıldı. Dal `claude/determined-hellman-085b9e`. Mobil davranışı K12 ile birlikte bakılır |
| K10 | Editör modül sınırları | Tasarım | ⬜ `docs/design/editor-modulleri.md` |
| K11 | Telemetri | **tracing** + JSONL · OpenTelemetry | 📝 Taslak hazır: `docs/design/telemetri.md` (hedef yerel) |
| K12 | Editörün her cihazda çalışması | Avalonia mobil + uyarlanır yerleşim | ⬜ Android'de editör dilimi denemesi |
| K13 | Oyun içi arayüz (menü, metin kutusu, tema) | **taffy** (flex düzen) + veri tabanlı tema · kendi düzenimiz | ⬜ Yazar özelleştirir kuralı |
| K14 | Varlık hattı | Görsel (PNG/WebP/AVIF), mobil doku sıkıştırma (**KTX2/Basis**), atlas, ses formatları, önbellek | ⬜ |
| K15 | Video (ara sahne) | AV1 (**dav1d**, BSD) · platform çözücüleri · ffmpeg (LGPL ⚠️ elenebilir) | ⬜ |
| K16 | Karakter animasyonu | Kendi katmanlı sprite + tween · Spine/Live2D (**özel lisans** ⚠️ yalnız eklenti olarak) | ⬜ |
| K17 | Giriş ve erişilebilirlik | Giriş eşleme (dokunma, kol), ekran okuyucu (**AccessKit**, MIT/Apache), yüksek karşıtlık, yazı boyutu | ⬜ Bugünkü motorda erişilebilirlik var; kaybolmamalı |
| K18 | Yerelleştirme | Bugünkü `content_id` katalogları · **Fluent** (MIT/Apache, çoğul ve cinsiyet desteği) | ⬜ Editör TR/EN de buna bağlanır |
| K19 | İş parçacığı ve zamanlama | Tek ana döngü + iş havuzu (**rayon**) · async | ⬜ Mobil askıya alma uyumu |
| K20 | Derleme, dağıtım, CI | Cargo çalışma alanı, **cargo-ndk** (Android), xcframework (iOS), çapraz derleme | ⬜ Test önce Linux; diğerleri "derleniyor" kapısı |
| K21 | Rowl'un kendi lisansı ve iş modeli | MIT/Apache · ücretli · karma | ⬜ **Karar Chaple'da** |
| K22 | **Mevcut özellik envanteri** | Bugünkü motor ve editördeki her özelliğin listesi: galeri, müzik odası, başarımlar, geçmiş (backlog), otomatik/atla, bölümler, profil, erişilebilirlik, çeviri masası, çökme günlüğü, kayıt yuvaları… Her biri için: yeni motorda nerede, hangi fazda | ⬜ **Hiçbir şey sessizce kaybolmamalı** |
| K23 | Motor editörün içinde mi, ayrı süreçte mi? | Aynı süreç (FFI) · **ayrı süreç + IPC** (motor çökerse editör ayakta kalır) · karma | ⬜ K3'ü doğrudan etkiler |
| K24 | Sahne görünümünü editöre gömme | wgpu dokusunu Avalonia'ya paylaşma · kare kopyalama · ayrı pencere | ⬜ **En büyük teknik risk**; telefonda da çalışmalı. Erken denenmeli |
| K25 | iOS kısıtları | iOS JIT'e izin vermez: Luau JIT kapalı, WASM için yorumlayıcı (wasmtime Pulley · wasmi). App Store / Play kuralları (indirilen kod, mod) | ⬜ K7 ve K8'i etkiler |
| K26 | Hedef cihaz alt sınırı ve bütçeler | En zayıf desteklenen telefon/tablet; RAM, uygulama boyutu, pil, açılış süresi bütçeleri | ⬜ Eşikler buna göre yazılır |
| K27 | Kullanıcı ve deneyim tasarımı | Kimin için (yeni başlayan yazar, sanatçı, modcu)? Rakip analizi (Ren'Py, Naninovel, TyranoBuilder, Godot). Editör tasarım dili, ilk açılış deneyimi, şablonlar | ⬜ "Kolay ve eğlenceli" bunun ölçüsü |
| K28 | Editör eklentileri ve canlı yenileme | Editörün C# eklentilerle genişlemesi; dosya değişince oyunun canlı yenilenmesi (oynarken düzenleme) | ⬜ Yaratıcılık katmanı |
| K29 | Sürüm kontrolü ve iş birliği | Editörde git ile çalışma; çakışma çözümü (sahne başına dosya bunu kolaylaştırır) | ⬜ |

## 6. Her karara uygulanan ortak politikalar
- **Güvenlik:**
  - `unsafe` kod yalnız işaretli küçük modüllerde durur; her `unsafe` bir `SAFETY:` açıklaması taşır.
  - `#![deny(unsafe_code)]` varsayılan olarak açık.
  - `unsafe` içeren modüller `miri` ile test edilir.
- **Lisans otomatik denetlenir:** `cargo-deny` kullanılır. GPL ya da LGPL gelirse derleme kırılır; tavsiye olarak bırakılmaz.
- **Testler:**
  - birim testleri,
  - özellik testleri (`proptest`),
  - **bulanık test** (`cargo-fuzz`): sahne, kayıt ve paket okuyucuları için,
  - altın dosya testleri: eski proje → dönüştürücü → beklenen çıktı,
  - ölçüm testleri (`criterion`): eşikler CI'da korunur.
- **Kod kalitesi:** `clippy -D warnings`, `rustfmt`, ve hata türleri (`thiserror`). Panik yalnız gerçekten imkânsız durumlar için kullanılır.
- **Güvenilirlik:**
  - Kayıt dosyası atomik yazılır.
  - Bozuk dosya karantinaya alınır.
  - Yükleme hatasında oturum geri alınır.
  - Paket imzası doğrulanır.
  - Mod korumalı alanda çalışır.
- **Mobil:**
  - Askıya alınınca durum kaydedilir.
  - Bellek baskısı olayı dinlenir.
  - Pil dostu kare sınırı uygulanır.
  - Dokunma hedefleri en az 44 px.
- **Sürümleme:** Her dosyada `"format": "rowl.<tür>/<sürüm>"` bulunur. Eski projeler için belirlenimci bir dönüştürücü yazılır.

## 7. Sıradaki adımlar (yeni sohbette)
1. Bu belgeyi ve `docs/design/veri-modeli.md` belgesini oku. Vault'taki `Rowl-Engine-DURUM.md` dosyasının en üst bölümüne bak.
2. Duran 4 alt oturumu sürdür (ya da yenilerini başlat): K3, K4+K5, K6, K9.
   - Her biri kendi dalında yarım iş bıraktı. Ölçümleri tamamlayıp `MEASURE.md` ve ADR yazacak, `rewrite/faz0-kararlar` tabanlı PR açacak.
   - Briefe iki kuralı ekle: her cihaz (oyun + editör) ve telemetri kancası.
3. Bu oturumda: K2 ADR'si, K7, K10, K11 denemesi, K12.
4. Öncelikli: K22 (envanter), K23 + K24 (editör–motor mimarisi, en büyük risk), K25 (iOS). Sonra K13–K20 ve K26–K29: her biri için en az bir sayfalık karar. K21 için Chaple'a sor.
5. Chaple'ın onayını al: K1'deki 3 soru, K11 tamam, K21.
6. **Dikey dilim:** kazanan parçalarla küçük bir oyun.
   - İçerik: 1 sahne, 2 karakter, diyalog, seçim, müzik, kaydet/yükle (hikâye değiştikten sonra yükleme de dahil), 1 Luau betiği, telemetri.
   - Çalışacağı yerler: Linux ve Android; editörden 1 alanı düzenleme.
7. Dikey dilim onaylanırsa **Faz 1** (çekirdek) başlar.

## 7b. Faz 0'ın çıkış ölçütü (ne zaman "bitti" deriz)
- K1–K29'un her biri için ya kabul edilmiş bir ADR var ya da "neden sonraya kaldı" yazılı.
- Dikey dilim Linux'ta ve Android'de çalışıyor, ölçümler eşiklerin altında, Chaple gerçek pencerede denedi.
- K22 envanterinde her özelliğin bir yeri ve fazı var.
- Risk listesi (aşağıda) güncel.

## 7c. Risk listesi
| Risk | Etki | Önlem |
|---|---|---|
| Sahne görünümünü editöre gömmek (K24) mobilde zor | Editör telefonda eksik kalır | İlk denenecek iş; olmazsa ayrı görünüm |
| iOS JIT yasağı (K25) | Betik/WASM yavaşlar | Yorumlayıcı ölçülür; eşik ona göre |
| Bevy sürüm kırılmaları (K2) | Bakım yükü | Sürüm sabitlenir, yükseltme planlı |
| Tek geliştirici + ajan kotası | Takvim kayar | Paralel oturum sayısı kotaya göre; her oturum ara sonucu diske yazar |
| Eski projelerin dönüşümü | Kullanıcı işi kaybolur | Belirlenimci dönüştürücü + altın dosya testleri |
| Özellik kaybı (K22) | Gerileme | Envanter + her faz sonunda kontrol |

## 7d. Kapsam dışı (şimdilik, bilerek)
Oyun konsolları (Switch, PlayStation, Xbox: kapalı SDK'lar), çok oyunculu ağ, 3B. Gerekirse ayrı karar.

## 8. Açık sorular (Chaple)
- **K1:**
  - Sahne başına ayrı dosya mı?
  - Silinmiş bir sahneye denk gelen kayıtta en yakın sahneden devam mı?
  - Koşulu tutmayan seçenek gizlensin mi?
- **K21:** Rowl'un kendi lisansı ne olacak (açık kaynak mı, ücretli mi)?
- **Web:** Tarayıcıda oynama ve düzenleme de istiyor musun? Avalonia ve wgpu ikisi de web'i destekliyor.
- **Bulut:** Kayıtların cihazlar arasında eşitlenmesi ileride istenir mi?
- **K26:** Desteklenecek en zayıf cihaz ne olsun (ör. 3–4 yıllık orta seviye Android)?
- **K27:** Rowl'u en çok kim kullanacak: hiç kod bilmeyen yazar mı, sanatçı mı, modcu mu?
- **Zaman:** Faz 0 için bir hedef tarih ya da kota bütçesi var mı?
