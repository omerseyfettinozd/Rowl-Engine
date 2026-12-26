# Rowl yeniden yapım: Faz 0 yol haritası (ana belge)

- **Tarih:** 2026-11-29 (3. tarama: K30–K40, geçiş stratejisi, faz haritası eklendi)
- **Dal:** `rewrite/faz0-kararlar`
- **Bu belge:** Faz 0'ın **tek kaynağıdır**. Yeni bir sohbette buradan başlanır. Eski plan dosyaları (`~/.claude/plans/…`) yalnız buraya yönlendirir.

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
   - **Web (karar 9a):** Oyun tarayıcıda da oynanır (itch.io, yazarın sitesi). Editörün web sürümü sonra ayrıca karara bağlanır. Ses, iş parçacığı ve dosya kararları web'i de hesaba katar.
   - Oyuncu oyunu, geliştirici editörü her birinde eksiksiz kullanır.
   - **Editör kademeli gelir (karar 3):** PC ve tablette baştan tam; telefonda önce sade kip (metin, seçim, sınama), sonra tam.
   - Test şimdilik hep Linux'ta yapılır. Ama her kod taşınabilir yazılır; 5 platform desteği her kararda eleme ölçütüdür.
3. **Her etkinlik veridir:**
   - Geliştirme sırasında motor ve editörün yaptığı her şey olay olarak toplanır. Hedef **şimdilik yerel**: dosya, yerel toplayıcı, telefon için adb.
   - Uzak sunucu ileride kesin eklenecek; gönderici buna göre takılıp çıkarılabilir tasarlanır.
   - Oyuncu sürümünde veri toplama varsayılan olarak kapalıdır; yalnız açık rızayla açılır.
4. **Ticari serbestlik (karar 5b):**
   - İzinli kütüphane lisansları: MIT, Apache-2.0, zlib, BSD-2/3, ISC, BSL-1.0, Unicode-3.0, CC0, kamu malı ve MPL-2.0. MPL dosya düzeyinde paylaşım ister; yalnız o kütüphanenin kendi dosyalarını değiştirirsek açarız.
   - GPL ve LGPL elenir.
   - **Tek istisna: libgit2** (Chaple, 2026-12-26). Lisansı GPLv2 + bağlama istisnasıdır: değiştirilmeden bağlanınca ürünün kodu açılmaz, satılabilir. Yalnız editörde durur (`rowl-share`), oyunculara giden dosyalara girmez. Koşullar: kaynağı değiştirilmez; editör yayımlanırken lisans metni (`COPYING`) yanında gider.
   - Lisansın izinli olması seçim demek değildir: her kütüphane denemeyle ölçülerek seçilir.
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
| Metin | HarfBuzz + FriBidi (LGPL) | parley | Lisans riski kalkar |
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

**Sütunlar:**
- **Bağlı:** Bu kararın sonucunu bekleyen ya da ona girdi veren kararlar.
- **Sahip:**
  - `ana`: ana oturum,
  - `alt-K3` gibi: ilgili alt oturum,
  - `Chaple`: senin kararın,
  - `—`: henüz atanmadı.
- **Sıra:**
  - **S1:** önce gelir; mimariyi belirler ya da en büyük riski taşır.
  - **S2:** S1 bitince.
  - **S3:** Faz 0'da en az bir sayfalık karar yazılır; ayrıntı ilgili fazda.

| # | Konu | Adaylar (öneri **kalın**) | Durum | Bağlı | Sahip | Sıra |
|---|---|---|---|---|---|---|
| K1 | Veri modeli + kayıt formatı | Tasarım | **Ölçüm (2026-12-11):** JSON RON/TOML'dan 2–4 kat hızlı, MessagePack JSON'dan yalnız 1,4–1,9 kat; postcard elendi. **Öneri:** JSON kalır (ADR 0001). ✅ Yazıldı: `docs/design/veri-modeli.md`, ADR 0001 (**JSON**, karar 14 ile ölçüme yeniden açıldı: `spikes/format/`). §3'e eksik dosyalar eklendi (karakter, stil, arayüz, başarım). §13'teki 3 soru derin analizle karara bağlandı: sahne başına dosya + kaydetme işlemi, `redirects.json` → `trail` yedeği, seçenekte `if_false: hidden/locked`. Chaple onayladı (karar 20–22) | — | ana | S1 |
| K2 | ECS temeli | **bevy_ecs** · hecs · flecs | **Ölçüm (2026-12-11):** bevy_ecs wasm/iOS/Android derleniyor; flecs Android'de derlenmiyor. ✅ **Kabul edildi (Chaple, 2026-12-05): bevy_ecs** (ADR 0002; puan 51 / hecs 45 / flecs 36). **Kalan:** Android/iOS/wasm derlemesi | K1, K32 | ana | S1 |
| K3 | Editör–motor köprüsü | **csbindgen** · cbindgen · uniffi | ✅ **Kabul edildi (Chaple, 2026-12-05): csbindgen** (ADR 0003). Linux noop 4,7 ns, Honor 94 ns; uniffi 2–4 kat yavaş + çöp. §5a sözleşmesi yazıldı ve test edildi (panik → kod + ileti, panik sonrası köprü kapanır). iOS statik kütüphane derlendi (çalıştırılmadı). **Kalan:** iOS bağlama (Faz 4), telemetri kancası, abonelik çıkışı yarışı (Redmi yok; cihazlar PC + Honor, 2026-12-05) | K23 | alt-K3 | S1 |
| K4 | Çizim (+ gölgelendirici, art-işlem, parçacık) | **wgpu** · SDL3 GPU | **Ölçüm (2026-12-11, `olcumler-2026-12-11.md`):** GLES yolu doğru (Vulkan ile en çok 6/255 fark; Honor Adreno 720 GLES 60 fps sabit, p99 19,9 ms); wgpu 31 ile aynı hız, açılış ~100 ms kısa. ✅ **Kabul edildi (Chaple, 2026-11-30): wgpu** (ADR 0004, PR #23). Honor kare p99 11 ms, açılış 0,6 sn; web çalışıyor. **Kalan:** alt sınır cihaz ölçümü; **GLES 3.0 arka ucu zorunlu (K26 A)** — doğruluk + hız ölçülecek; kötü çıkarsa yeniden açılır | K26 | alt-K4 | S1 |
| K5 | Metin | **parley** · cosmic-text · swash + rustybuzz | ✅ **Karar değişti (Chaple, 2026-12-23): parley** (ADR 0004 Ek, `spikes/text-compare/MEASURE.md`); 2026-11-30 kabulü cosmic-text idi, yedek olarak kalır. Yazı tipleri paketle gelir, yedekler aile adıyla verilir. **Kalan:** (Redmi yok; cihazlar PC + Honor, 2026-12-05) | K4, K35 | alt-K4 | S1 |
| K6 | Ses | kira · rodio · cpal · miniaudio (C, kamu malı) + çözücüler: Symphonia (MPL) · libopus (BSD) · lewton. **Opus desteği şart** | ✅ **Kabul edildi (Chaple, 2026-11-30): cpal + kendi karıştırıcımız + libopus** (ADR 0005, PR #24); şef ham veriyi kontrol etti. **Kalan:** Chaple'ın kulak testi (MEASURE §9; sorun çıkarsa yeniden açılır) (Redmi yok; cihazlar PC + Honor, 2026-12-05) | K26 | alt-K6 | S1 |
| K7 | Betik dili | **Luau** · Lua 5.4 (mlua) | ✅ **Kabul edildi (Chaple, 2026-11-30): Luau, JIT kapalı** (ADR 0007, PR #26). Web'de wgpu ile tek ikili çalışıyor, luau-lsp 5/5. **Kalan:** iOS derleme kanıtı (Faz 4, Mac/bulut) (Redmi yok; cihazlar PC + Honor, 2026-12-05) | K25, K34 | ana | S1 |
| K8 | İleri eklenti (WASM) | **wasmtime** | ✅ **Kabul (Chaple, 2026-12-12): ADR 0010, ileri eklenti motoru wasmi; masaüstü wasmtime ileride isteğe bağlı.** Önceki not: **Ölçüm (2026-12-11):** wasmi 2, Pulley'den 2–11 kat hızlı, 50 kat hızlı yükleniyor (PC + Honor); Cranelift wasmi'den 4–8 kat hızlı. **Öneri:** ilk sürümde tek motor wasmi, wasmtime yalnız masaüstü sonra. 🟡 **Yön seçildi (Chaple, 2026-12-08):** Küçük deneme şimdi, yapım sonra. Deneme ve ADR bekliyor. Önceki not: **Karar 10:** Faz 0'da küçük deneme (`spikes/wasm/`: wasmtime ↔ wasmi, iOS'ta yorumlayıcı hızı) + ADR; asıl yapım Faz 5. Mimari şimdiden buna uygun kurulur ADR 0010 yazıldı (Önerildi, 2026-12-12). | K25, K33 | — | S3 |
| K9 | Pencere yerleştirme | **Dock** · mevcut | ✅ **Kabul (Chaple, 2026-12-13): döşeme davranışı onaylandı** (web prototipi `second-brain/🛠️ 600-Arsenal/Premium-Arayuz/ornek-rowl/prototip-doseme`, sözleşme `_referans/DOSEME-SOZLESME.md`): istisnasız her panel ve sayfa (Yaz/Akış/Sahne ayrı paneller; Karakter düzenleyici, Varlıklar, Animasyon, Oyuncu arayüzü, Oyna panel) taşınır, sekme olur, bölünür, yüzer, ayrı pencereye çıkar; Hyprland gibi çalışma alanları (+ yeni alan, Alt+1..9, Alt+Shift+1..9 panel gönder), yeni panel odaktakini böler (en küçük 260×180), "Yer değiştir" bırakma hedefi, Alt+sürükle/Alt+sağ sürükle, Alt+Ok odak, Alt+Shift+Ok takas, Alt+Ctrl+Ok boyut, Alt+F tam ekran, Alt+Boşluk yüzen, Alt+Q kapat, Alt+J yön çevir; odak çerçevesi, Denetçi odağı izler; telefonda tek panel + ayrı kayıtlı şerit. Faz 3 Avalonia editörü bu davranışa uyar; Dock kütüphanesi mi kendi döşeme katmanı mı ayrıca ölçülür (Dock denemesi bu ölçütü karşılamadı). Önceki not: **Ölçüm 2 (2026-12-12, Avalonia 12.2.1 + Dock 12.2.0, `spikes/editor-dock-a12`):** taşıma tek satır (`Watermark`→`PlaceholderText`); aynı izole oturumda A11/A12: sekme taşıma p95 91–95 / 28–29 ms, yüzen pencere p95 149–152 / 105–118 ms, düzen yükleme medyan 118–123 / 19–24 ms (A12 görünümleri yeniden kurmuyor), açılış 2,6–2,7 / 1,8–2,0 sn; kalıcılık doğru. ADR 0006 Avalonia 12 dedi, deneme ve dilim editörü 11.3'teydi; Faz 1 editörü 12 ile başlar. Not: ilk A12 koşusunda izole oturumun Xwayland'i assert ile çöktü (pc-eye ortamı; sonraki 2 koşu temiz), gerçek ekranda izlenmeli. **Ölçüm (2026-12-11):** Dock kalıcılık doğru; sekme taşıma p95 109 ms (yalıtılmış masaüstü), gerçek ekranda yeniden ölçülecek. 🟡 **Yön seçildi (Chaple, 2026-12-08):** Dock temel aday; karar vermeden önce başka kütüphaneler ve kendi parçalarımız araştırılacak. Önceki not: **Gereksinim (Chaple, 2026-12-05): her panel eşit, her kutu sekme grubu.** Eski editörde alt şerit 5 sekmesi koda gömülü tek kutu (Varlıklar ve Konsol ayrılamıyor), diğer paneller sekme olamayan ayrı kutular; bu ayrım kalkar. Her panel her gruba sekme olarak bırakılır ya da ayrılır; kenara bırakınca kutu bölünür; ayrı pencere (ikinci monitör); isimli yerleşimler ("Yazma", "Test") + varsayılana dön; sürükle-bırak, kapat-aç ve yerleşimin hatırlanması korunur; eklenti panelleri (K28) aynı kayıttan aynı serbestlikle; telefonda tek panel + sekme. Panel kaydı yazıldı. **Eksik:** ölçüm, Chaple'ın gerçek pencerede denemesi, mobil davranış (K12). Dal `claude/determined-hellman-085b9e` | K10, K12 | alt-K9 | S2 |
| K10 | Editör modül sınırları | Tasarım | ✅ **Kabul edildi (Chaple, 2026-12-06):** `editor-modulleri.md`. Eski editör ölçüldü: 61 622 satır ürün kodu, 131 servisin 45'i ViewModel'e bağımlı (+1 tam adla), 23'ü Avalonia'ya; `MainWindowViewModel` 2828 satır; 20 elle yazılmış `IUndoAction`. Yeni düzen: Bridge → Core (Avalonia'sız) → UI → platform; tek panel kaydı (`IPanelDescriptor`, telefon davranışı), iletişim yalnız komut yolu + olay yolu + seçim servisi; denetim `.csproj` zinciri + `check-layers` + yansıma testi; eski koddan taşınacak/yeniden yazılacak tablosu. **Kalan:** panel başına proje mi ad alanı mı (K28 ile), telefon panel davranışları (K12) Seçenek A (katmanlı; B tek proje ve C panel başına proje karşılaştırıldı). | K31, K36 | ana | S2 |
| K11 | Telemetri | **tracing** + JSONL · OpenTelemetry | ✅ **Kabul edildi (Chaple, 2026-12-06):** `telemetri.md` §9, `spikes/runtime/` (MEASURE.md). Kendi `tracing` katmanı → OTel modelinde JSONL + mmap halka dosyası. Açık olay 650 ns (PC, 1,7 GHz sınırlı) / 504 ns (Honor), kapalı ~1 ns; 10 bin olay/sn kayıpsız; panic/abort/segfault 3/3 son 1000 olay sağlam; SQLite aktarımı + ajan sorguları çalışıyor | K31 | ana | S2 |
| K12 | Editörün her cihazda çalışması | Avalonia mobil + uyarlanır yerleşim | 🟡 **Yön seçildi (Chaple, 2026-12-08):** Tek Avalonia editörü, uyarlanan yerleşim. Android denemesi bekliyor. **Prototip (2026-12-12):** `spikes/editor-mobile-a12` (Avalonia 12.2.1): telefon (Taslak A) ve tablet (Taslak B) kabuğu tıklanabilir; masaüstünde ve Android emülatörde (3 GB, API 36) çalıştı: soğuk açılış 3,0 sn, PSS 128 MB, alt sayfa Denetçi ve sekmeler çalışıyor; sistem çubuğu kenar payı eksik (README). **Araştırma (2026-12-12):** 18 uygulama, 9 ortak kalıp, 3 taslak (telefon sade kip, tablet tam kip, telefonda çalışma kipleri) — `k12-mobil-editor-arastirma.md`; ekran görüntüleri ve gerçek cihaz denemesi yapılmadı. Önceki not: Android'de editör dilimi denemesi. **Araştırma işi (Chaple, 2026-12-05):** telefon/tablette çok panelli profesyonel uygulamalar incelenir — video kurgu (CapCut, KineMaster, LumaFusion; bize en yakın: önizleme + zaman çizelgesi + alttan ayarlar), oyun motoru (Godot Android editörü, GDevelop mobil), çizim/tasarım (Procreate, Affinity iPad "persona", Nomad Sculpt), not/yazı (Obsidian, Notion), kod (Acode, Spck), elektronik tasarım (EveryCircuit, EasyEDA; tam mobil editör var mı doğrulanır). Kalıplar: alttan açılan sayfa, seçime göre araç çubuğu, kenar çekmeceleri, çalışma kipleri (K9 isimli yerleşimlerin telefon karşılığı), komut paleti, tablette bölme. Çıktı: ekran görüntüleri, kalıp karşılaştırması, Rowl telefon editörü için 2–3 taslak. Gemini kotasıyla yapılır | K9, K24 | ana | S2 |
| K13 | Oyun içi arayüz (menü, metin kutusu, tema) | **taffy** (flex düzen) + veri tabanlı tema · kendi düzenimiz | ✅ **Karar (Chaple, 2026-12-08):** Her oyuncu ekranı düzenlenebilir veri; yerleşim taffy. Önceki not: Yazar özelleştirir kuralı | K4, K5, K35 | ana | S3 |
| K14 | Varlık hattı | Görsel (PNG/WebP/AVIF), mobil doku sıkıştırma (**KTX2/Basis**), atlas, ses formatları, önbellek, önceden yükleme | ✅ **Kabul (Chaple, 2026-12-12): ADR 0009, kaynak PNG/WebP, mağaza paketi KTX2, web/indirme AVIF.** Önceki not: **Ölçüm 3 (2026-12-12, AVIF, PC):** arka plan 39 KB / 45,7 dB, çözme 34 ms, GPU 8,1 MB → dağıtımda değil, web/indirme boyutunda aday (ADR 0009). **Ölçüm 2 (2026-12-11):** zstd3 kayıpsız, 2,07→1,12 MB, Honor yükleme 29,6 ms; varsayılan UASTC+RDO+zstd3. **Ölçüm (2026-12-11):** KTX2 GPU belleği 4 kat az; UASTC 47–55 dB ve Honor'da PNG'den hızlı (28 / 43 ms); ETC1S arayüzü bozuyor (en kötü blok 16,5 dB). **Öneri:** UASTC varsayılan + zstd süper sıkıştırma, ETC1S yalnız arka plan. 🟡 **Yön seçildi (Chaple, 2026-12-08):** PNG/WebP kaynak + mobil için KTX2. Önce test: bellek farkı ve görüntü kalitesi. ADR 0009 yazıldı (Önerildi, 2026-12-12). | K4, K26 | ana | S3 |
| K15 | Video (ara sahne) | AV1 (**dav1d**, BSD) · platform çözücüleri · ffmpeg (LGPL ⚠️ elenebilir) | **Ölçüm 2 (2026-12-11):** rav1d git+asm aarch64 doğru ve tek iş parçacığında 2–2,5 kat hızlı. **Ölçüm (2026-12-11):** Android sistem dav1d (MediaCodec) 1080p 194–243 fps; rav1d asm'siz Honor 1080p sahne 252 fps; PC C dav1d = rav1d bit bit. **Öneri:** Android MediaCodec, masaüstü C dav1d; rav1d crates.io paketi aarch64 asm ile derlenmiyor. 🟡 **Yön seçildi (Chaple, 2026-12-08):** dav1d seçildi. Telefonda hız, pil, boyut ölçüldü (2026-12-12): 20 sn AV1 ara sahne ~12 J ek işlemci enerjisi (pilin ~%0,014), rav1d yedeği ikiliye +1,34 MB; öneri değişmedi (`olcumler-2026-12-11.md` §K15 enerji). | K4, K6 | — | S3 |
| K16 | Karakter animasyonu | Kendi katmanlı sprite + tween · Spine/Live2D (**özel lisans** ⚠️ yalnız eklenti olarak) | ✅ **Karar (Chaple, 2026-12-08):** Çekirdekte kendi sistemimiz (katmanlı resim + ifade + göz kırpma/nefes/ağız hareketi) ilk yayında. Live2D ve Spine motora girmez; yayından sonra ayrı, isteğe bağlı eklenti, lisansı yazar kendisi alır (Live2D: yıllık gelir ~¥10M altı büyük ihtimalle ücretsiz, üstü sözleşme; Spine: her yazarın kendi Spine lisansı) ve editör bunu açıkça söyler. Açık kaynak alternatifler (Inochi2D, Rive) araştırılır, uygunsa çekirdeğe alınır. Eklenti yazılmadan önce sözleşme metinleri doğrulanır | K2, K13 | — | S3 |
| K17 | Giriş ve erişilebilirlik | Giriş eşleme (dokunma, kol), ekran okuyucu (**AccessKit**, MIT/Apache), yüksek karşıtlık, yazı boyutu | ✅ **Karar (Chaple, 2026-12-08):** AccessKit yolu seçildi; ilk sürümde öncelik değil, yalnız temeli (bileşenlerde ad ve rol, eylem tabanlı girdi), ekran okuyucu desteği ve testi sonra. Önceki not: Bugünkü motorda erişilebilirlik var; kaybolmamalı | K13 | — | S3 |
| K18 | Yerelleştirme | Bugünkü `content_id` katalogları · **Fluent** (MIT/Apache, çoğul ve cinsiyet desteği) | ✅ **Karar (Chaple, 2026-12-08; akış onayı 2026-12-09):** Dört parça: (1) satır kimliği (metin düzelince çeviri kaybolmaz, "değişti" işareti), (2) **Fluent** mesaj biçimi (Rust fluent-rs, C# Linguini), (3) editörde çeviri masası (yan yana dil, eksik/değişti, yüzde, çeviri raporu), (4) CSV/XLIFF dışa-içe aktarma. Motor içi model bizim; Fluent yalnız okuma-yazma katmanı → MessageFormat 2 olgunlaşınca eklenebilir. Yazar akışı: Türkçe yaz → dil ekle → kendisi/çevirmen/(ileride yapay zekâ) çevirir → dile özel görsel, ses, yazı tipi isteğe bağlı → **tek pakette birden çok dil**; oyuncu ilk açılışta cihaz dilini alır, ayarlardan değiştirir; eksik satırda ana dil gösterilir | K1, K35 | — | S3 |
| K19 | İş parçacığı ve zamanlama | Tek ana döngü + iş havuzu (**rayon**) · async | **Ölçüm 2 (2026-12-11):** Cihaz tutulunca geri dönüş ilk kare Vulkan 17 ms / GL 5 ms. **Ölçüm (2026-12-11):** Honor askıya alma: askıda 0 kare, geri dönüş ilk kare 90–109 ms. ✅ **Kabul edildi (Chaple, 2026-12-06):** `oyun-dongusu.md`, `spikes/runtime/` (MEASURE.md). Tek ana döngü, async yok; ECS tek iş parçacıklı (çok iş parçacıklı sabit maliyeti 55–250 µs, telefonda daha yavaş); rayon havuzu `max(2, çekirdek/2)` → 60 Hz bozulmadı; sanal saat + yükleme beklemesi 12/12 aynı olay günlüğü; "yalnız değişince çiz" boşta %0,3/%0,8 işlemci. **Kalan:** mobil askıya alma ölçümü Faz 1 (APK) | K2, K3 | ana | S2 |
| K20 | Derleme, dağıtım, CI | Cargo çalışma alanı, **cargo-ndk** (Android), xcframework (iOS), wasm (web oyuncu), çapraz derleme | ✅ **Kabul edildi (Chaple, 2026-12-06):** `derleme-dagitim.md` (taslak Gemini 4 Hydrogen, şef kanıt yollarını doğruladı; ölçüm yok). Önceki not: Test önce Linux; diğerleri "derleniyor" kapısı Testler yerelde (PC + telefon), Windows/macOS yalnız derleniyor kapısı; masaüstü ReadyToRun. | K31 | — | S2 |
| K21 | Rowl'un kendi lisansı ve iş modeli | MIT/Apache · ücretli · karma | ✅ **Karar (Chaple, karar 5):** karma model (§12). Motor MIT/Apache; editör kaynağı görünür + gecikmeli MIT; gelir: Steam ve mağaza satışı, ek paketler, varlık mağazası komisyonu. **Kalan:** hukuki metin (Faz 4 öncesi) **Güncelleme (Chaple, 2026-12-09):** Motor ve editör **her zaman ücretsiz**; isteyen "destekçi sürümü" satın alır (Krita modeli, Steam + site). **Bulutta çalışan sistemler Premium abonelikte** (sunucu ister, kırılamaz, maliyeti karşılar); Premium almayan yazar da oyununu baştan sona yapıp çıkarabilir. Ayrıntı §12 "Karar 2026-12-09" | K38 | Chaple | S2 |
| K22 | **Mevcut özellik envanteri** | Bugünkü motor ve editördeki her özelliğin listesi: galeri, müzik odası, başarımlar, geçmiş (backlog), otomatik/atla, bölümler, profil, erişilebilirlik, çeviri masası, çökme günlüğü, kayıt yuvaları… Her biri için: yeni motorda nerede, hangi fazda | ✅ **Kabul edildi (Chaple, 2026-12-06).** `docs/design/ozellik-envanteri.md`: 181 özellik (tam 120, kısmi 35, yalnız belgede 26), yeni motordaki yeri ve fazı; belge–kod çelişkileri. K42–K45 buradan çıktı. ✅ **Satır satır doğrulandı (2026-12-06):** 181 satır; 1 kanıt düzeltmesi (PL-08), diğer itirazlar şef incelemesinde çürütüldü. **Kalan:** — (faz sonu kontrollerinde esas alınır) | — | ana | S1 |
| K23 | Motor editörün içinde mi, ayrı süreçte mi? | Aynı süreç (FFI) · **ayrı süreç + IPC** (motor çökerse editör ayakta kalır) · karma | ✅ **Kabul edildi (Chaple, 2026-12-05): aynı süreç (FFI)** (ADR 0003). Ayrı süreç (Unix soket) ~33 µs/çağrı, FFI'dan ~7000 kat yavaş; iOS ayrı süreç vermez. Oyna modu için ayrı süreç seçeneği açık (çökmeden sonra yeniden başlatma ~2 ms); kesin karar K24 sonrası | K3, K25 | ana | S1 |
| K24 | Sahne görünümünü editöre gömme | wgpu dokusunu Avalonia'ya paylaşma · kare kopyalama · ayrı pencere | ✅ **Kabul edildi (Chaple, 2026-12-05; ADR 0008):** Android **native** (wgpu doğrudan SurfaceView; Honor 8,3 ms, işlemci yarı), masaüstü **copy** (9–13 ms); tek `ISceneView` arayüzü, yalnız değişince çiz, ekran görüntüsü `rowl_view_snapshot`. Hız dışı 17 denetim geçti (menü, döndürme, arka plan, iki görünüm). Linux GPU paylaşımı çalışıyor ama ilk sürüm copy'den iyi değil. Ölçülmedi: orta/alt Android, iOS, Windows, macOS | K4, K12, K23 | ana | S1 |
| K25 | iOS kısıtları | iOS JIT'e izin vermez: Luau JIT kapalı, WASM için yorumlayıcı (wasmtime Pulley · wasmi). App Store / Play kuralları (indirilen kod, mod) | ✅ **Kabul edildi (Chaple, 2026-12-05):** `docs/design/ios-magaza-kisitlari.md`. App Store 2.5.2 (kod indirme yasak) + 4.7 (yalnız HTML5/JS mini oyun ve eklenti adıyla); Play: yorumlayıcıda Lua izinli, indirilen yerel kod/JIT yasak. **Öneri:** iOS'ta tüm Luau betikleri pakette, sonradan inen içerik yalnız veri; basit `when` koşulları motorun kendi değerlendiricisiyle (yazım aynı); Android/masaüstünde betikli mod izinli (K34 şart); WASM mobilde yalnız yorumlayıcı, JIT yalnız masaüstü, iOS'ta indirilen WASM kapalı. **Kalan:** Faz 4'te Apple'a yazılı soru; Faz 1'de koşul değerlendiricisi | K7, K8, K23 | ana | S1 |
| K26 | Hedef cihaz alt sınırı ve bütçeler | En zayıf desteklenen telefon/tablet; RAM, uygulama boyutu, pil, açılış süresi bütçeleri | **Ölçüm 2 (2026-12-12, dikey dilim):** emülatör 3 GB, API 36, SwiftShader GL: ilk kare 1,56 sn (bütçe 3,5), girdi→ekran p99 17,6 ms, kare işi p99 17,5 ms, durağan 0 kare, VmHWM 193 MB (çekirdek bütçesi 80 MB ölçülemez: VmHWM GL yazılım çiziciyi de sayar), 3× arka plan/dönüş temiz. Android 9 imajı henüz denenmedi. **Ölçüm (2026-12-11):** Emülatör alt sınır (3 GB, GL): 56 fps; Android auto-arka uç çökmesi bulundu ve düzeltildi. ✅ **Kabul edildi (Chaple, 2026-12-05): seçenek A "Geniş"** — alt sınır **3 GB RAM, Android 9+ (API 28), Vulkan 1.1 yoksa GLES 3.0** (~%95 cihaz); orta/ana hedef 4 GB, Vulkan 1.1, Android 10+ (ör. Galaxy A07). Pazar verisi ve bütçeler: `docs/design/butceler.md` §0. **Karar 23b aynen:** oyun alt sınırda zorunlu, editör eşikleri orta sınıfa göre. **Kalan:** GLES yolunun ölçümü (K4/K24), 32 bit (armeabi-v7a) kararı, gerçek orta/alt cihaz yok (emülatör taklidi; cihaz alımı Chaple'da), ölçümle kalibrasyon | — | ana + Chaple | S1 |
| K27 | Kullanıcı ve deneyim tasarımı | Kimin için (yeni başlayan yazar, sanatçı, modcu)? Rakip analizi (Ren'Py, Naninovel, TyranoBuilder, Godot). Editör tasarım dili, ilk açılış deneyimi, şablonlar | 🟡 **Yön seçildi (Chaple, 2026-12-08):** Yeni pencere prototipi esas (2026-12-05 "eski görünüm" kararının yerine geçer). Prototip PC ve telefonda iyice denenip netleştirilecek. Önceki not: **Hedef kullanıcı seçildi (Chaple):** önce kod bilmeyen yazar; sanatçı ve modcu ileri seçeneklerle. **Görünüm kararı (Chaple, 2026-12-05):** yeni editör, eski editörün bugünkü görünümünü (main dalı; "sade arayüz" dilimleri: Hiyerarşi, yazılı kipler, düğüm Denetçisi, TR/EN, PR #21) temel alır; sıfırdan tasarım yok, üzerinde küçük düzeltmeler yapılır. **Düzeltme listesi bitti (karar 43, 2026-12-23).** **Kalan:** rakip analizi (yalnız fikir almak için), ilk açılış deneyimi, şablonlar | K22 | ana + Chaple | S2 |
| K28 | Editör eklentileri ve canlı yenileme | Editörün C# eklentilerle genişlemesi; dosya değişince oyunun canlı yenilenmesi (oynarken düzenleme) | ✅ **Karar (Chaple, 2026-12-08):** Yapı baştan modüler, eklenti API'si sonra; canlı yenileme ilk yayında. Önceki not: Yaratıcılık katmanı; oynarken düzenleme tasarımı §5b | K10, K33 | — | S3 |
| K29 | Sürüm kontrolü ve iş birliği | Editörde git ile çalışma; çakışma çözümü (sahne başına dosya bunu kolaylaştırır) | ✅ **Karar (Chaple, 2026-12-08/09):** İlk sürümde git dostu dosyalar + editörde "Gönder / Al" düğmeleri (arka planda git; yazar git öğrenmez); çakışmada iki hâl yan yana, "benimki / onunki / birleştir"; resim gibi ikili dosyada biri seçilir; ortak GitHub/GitLab deposu. Canlı ortak çalışma (aynı anda, CRDT + sunucu) yayından sonra güncellemeyle; mimari önünü kapatmaz (UUID v7 + K36 komutları) | K1 | — | S3 |
| K30 | **Geçiş stratejisi** | **Ayrı yeni motor + eski motor bakım modunda + dönüştürücüyle geçiş** · eski C++ motorun içine Rust parçaları tek tek takmak | ✅ **Karar (Chaple):** ayrı yeni motor. Eski motor dokunulmaz yedeğe alındı (§9) | K22, K23 | Chaple | S1 |
| K31 | Kod düzeni ve repo | **Aynı repo, yeni kök `rowl2/` (Cargo çalışma alanı + .NET çözümü)** · ayrı repo | ✅ **Kabul edildi (Chaple, 2026-12-05).** `docs/design/kod-duzeni.md`: `rowl2/` ağacı, crate listesi, katman tablosu + `cargo xtask check-layers`, lisans dosyaları, dal akışı. **Editör kısmı tamamlandı (2026-12-05):** §3a `rowl2/editor/` .NET çözümü (Bridge / Core / UI / Desktop / Android / iOS), C# katman kuralı, üretilen köprü kodu CI denetimi, `rowl-editor-core` + ince `rowl-ffi`. Kod yorumları İngilizce. **Kalan:** — (uygulama Faz 1'de) | K30, K41 | ana | S1 |
| K32 | Motor modül sınırları | Tasarım: dal başına crate, sistem arayüzleri (trait), kayıt defteri, olay yolu | ✅ **Kabul edildi (Chaple, 2026-12-05):** `docs/design/motor-modulleri.md` — crate tablosu + katman denetimleri, `rowl-scene` bevy_ecs sarmalayıcısı (dışa sızmaz), tek `Module` arayüzü ile yerleşik = mod, aşamalar, olay yolu, hata/panik, Faz 1 sırası. Açık sorular 1, 2, 11 onaylandı (yeni crate'ler, story → save, yerel mod kapalı); kalanlar K19/K3/K33'te | K2, K31 | ana | S1 |
| K33 | Mod API'si ve kararlılık sözleşmesi | Mod bildirimi (manifest), **semver** API sürümü, izinler, bağımlılık ve çakışma çözümü, dağıtım (dosya · mağaza atölyesi) | ✅ **Kabul edildi (Chaple, 2026-12-06):** `mod-api.md`, `spikes/modapi/`. Bildirim (`mod.rowl.json`: id, semver, `rowl_api`, depends/conflicts/load_after, izinler, `patches`), API sürüm ve eskitme kuralı, çözücü 15/15 senaryo (zincirleme kapatma, döngü, çakışma, üstüne yazma raporu), 1000 mod 9 ms; kayıt uyumu (eksik / ana sürüm / yeni mod) | K32, K34 | ana | S2 |
| K34 | Paket ve korumalı alan güvenliği | İmza (**ed25519**), anahtar yönetimi, Luau CPU/bellek kotası, dosya ve ağ izinleri | **Ölçüm (2026-12-11):** Keystore TEE Ed25519 çalışıyor (EC+ed25519 eğrisi; "Ed25519" adı sessizce P-256 veriyor), dalek doğruladı. ✅ **Kabul edildi (Chaple, 2026-12-06):** `paket-guvenligi.md`, `spikes/package/` (MEASURE.md). Paket v2: ed25519 imza + kayıt başına blake3, açılış 0,7 ms (130 MB); 28/28 saldırı reddi, 50 000 rastgele bozmada imzalı paket 0 kabul / 0 çökme. Mod başına ayrı Luau VM (ortak VM'de bellek kotası paylaşılıyor; VM ~430 KB, 0,3 ms), yetenek tablosuyla izin, modlar arası tablo/işlev paylaşımı yok. Honor (2026-12-06): 28/28, bozmada 0 kabul / 0 çökme, yalıtım 18/18; sahne 5,5 ms (karıştırmalı 13,3 ms). **Kalan:** Android Keystore sarma | K7 | ana | S2 |
| K35 | Zengin metin işaretleme | Bugünkü etiketler (`RICH_TEXT_MARKUP_CONTRACT.md`) korunur · yeni sözdizimi | **Ölçüm 2 (2026-12-11):** COLRv1 çizici (skrifa) telefonda renkli emoji çiziyor; CBDT dağıtımı gereksiz. **Ölçüm (2026-12-11):** Emoji kök nedeni: sistem COLRv1, swash çizemiyor; CBDT yazı tipiyle telefonda renkli. ✅ **Kabul edildi (Chaple, 2026-12-06):** `zengin-metin.md`, `spikes/markup/`. Eski etiketler aynen; Rust portu eski kütüphaneyle 100 013/100 013 girdide bayt bayt aynı JSON (2 girdi 256 KiB üstü, eski ABI zaten reddediyor). Yeni etiketler: `<ruby=…>`, `<font=…>`, `<link=…>`, `{değişken}` (değer kaçışlanır). cosmic-text yerleşimi 40 µs (p99 112 µs); ruby, sağdan sola, emoji görselde doğru. Honor yerleşimi p50 42 / p99 89 µs; telefonda renkli emoji çizilmedi, Android yazı tipi yükleme elle (Faz 1). **Eksik:** geniş ruby taşması (Faz 1), dikey yazı yok, telefonda emoji | K5 | ana | S2 |
| K36 | Editör çekirdeği | Komut sistemi + geri alma (her alan), otomatik kayıt, proje denetleyici, genel arama, **hikâye hata ayıklayıcı** (kesme noktası, değişken izleme) | ✅ **Kabul edildi (Chaple, 2026-12-06):** `editor-cekirdegi.md`, `spikes/history/`. Her değişiklik komut, kalıcı geçmiş `.rowl/history/` (önce günlük + atomik yazma, blake3 + zstd delta), geri al kapanınca kaybolmaz, deneme dalı, saklama + GC. PC / Honor: 100 SIGKILL turunda bozulma 0 / 0; düzenleme fsync p50 7,0 / 13,3 ms (Honor p99 25,8 ms) → disk yazımı ayrı iş parçacığında; sahne geçmişi delta 3,9 MB / tam 12,6 MB; açılış 21 / 23 ms. Öneri: çekirdek mantık Rust `rowl-editor-core`'da. **Kalan:** Windows/macOS fsync, güç kesme (Honor f2fs nobarrier), denetleyici/arama/hata ayıklayıcı ölçümleri Faz 1 | K10 | ana | S2 |
| K37 | Ajan test ve gözlem altyapısı | RowlEye'ın yeni karşılığı: başsız oynatma, belirlenimci kare, görsel regresyon (altın kareler), **bütün dalları gezen hikâye botu** + kapsam raporu | **Ölçüm (2026-12-11):** Honor GLES altın kare: tekrar bit bit aynı, Vulkan farkı ≤2/255. ✅ **Kabul edildi (Chaple, 2026-12-06):** `docs/design/ajan-test-altyapisi.md`, deneme `spikes/storybot/` (MEASURE.md). Hikâye botu: 6/6 kasıtlı sorun bulundu, en kısa yolla; canlılık budaması + sahne başı sınırla 2^30 durumlu en kötü örnekte tam kapsam 2,2 sn. Koşul değerlendiricisi Luau ile 60 000 ifadede fark 0. Altın kareler: aynı cihazda bit bit aynı, NVIDIA/AMD/GL/Adreno arası fark ≤ 7/255 → tolerans ≤ 8 ve ≤ %0,1 piksel. **Kalan:** başsız oynatma + bot yolunu motorda oynatma Faz 1; Honor'da GLES altın karesi | K4, K11 | ana | S1 |
| K38 | Platform hizmetleri | Başarım ve bulut kayıt (Steam, Google Play, Game Center), mağaza imzalama (APK, macOS notarization, App Store), Android SAF ve iOS dosya erişimi, uygulama içi satın alma | ✅ **Karar (Chaple, 2026-12-08):** Önce yerel başarım ve ortak arayüz; mağaza bağlantıları sonra. Önceki not: Dosya erişimi Faz 1'de; diğerleri Faz 4 | K20, K21 | — | S3 |
| K39 | Güncelleme ve yama | Oyun için fark paketi, editörün kendini güncellemesi, sürüm kanalları (kararlı / deneme) | **Ölçüm (2026-12-11):** Velopack (Linux AppImage) iki yuva yan yana çalışıyor, delta 1,1 MB / tam 57,6 MB, bozuk paket reddediliyor. Windows/macOS ve Steam DLC denemesi kaldı. ✅ **Karar (Chaple, 2026-12-09; 25 kaynaklı araştırma):** **Ana güvence geri uyumluluk:** (1) proje motor klasörü dışında, her açılış/dönüştürmede tarihli yedek, K36 kalıcı geçmiş, bozuk dosya ayrılır; (2) her yeni sürüm tüm eski projeleri açar: sürüm kipi (Rust edition / Minecraft `min_engine_version` gibi), davranış anahtarları **açıkça kaydedilir** (Roblox "Default" dersi), sıralı dondurulmuş göç zinciri, ileri uyum (eski motor bilmediği alanı silmez, salt okunur açar), proje dosyasında düz sürüm metni; (3) güncelleme bozmaz: iki yuvalı kurulum + ilk sağlıklı açılışta kabul, imzalı sürüm listesi (TUF fikri; geri düşürme/dondurma), yayından önce "Rowl crater" (örnek + izinli kullanıcı projeleri hikâye botuyla), kademeli yayın + uzaktan kapatma (çökme > %1 durdur); (4) içerik (şablon, eklenti, dil, dublaj, grafik paketi) uyumlu motor sürümünü taşır, uyumsuzu inmez. **Sürüm ve paket indirme kuralı:** mağaza izin veriyorsa bizim siteden, vermiyorsa mağazanın kendi paket sistemiyle. PC/Mac/Linux site: Hub (Velopack adayı) yan yana sürüm, Linux'ta Flathub; Steam: her motor sürümü ücretsiz DLC (yan yana, denenecek) + dal API'si; Play: Hub + en yeni motor, başka sürüm Play isteğe bağlı modül (yerel kod denenecek), içerik Play Asset Delivery; site APK: her sürüm ayrı uygulama; iPhone/iPad: tek sürüm + geri uyumluluk, içerik Background Assets/ODR; Mac App Store'a girilmez. Hub güncelleme istemi Play in-app update ile; App Store 7 günlük kademeli yayın, TestFlight beta. Telefonda proje paylaşılan klasörde (uygulama silinince kaybolmasın). İleride: editör/motor ayrı sürüm (GameMaker modeli), bulut derleme. **Faz 0 denemeleri:** Play modülünde `.so`, Steam DLC yan yana, Velopack + iki yuva **Platform onayı (Chaple, 2026-12-09):** Öncelik "her sürüm eski sürümlerde yapılmış her şeyi destekler, geri dönme isteği doğmaz" (gerçekçi sınırlar: veri/kayıt %100, betik ~%99, görüntü "aynı görünür" ≤8/255, kırıcı değişiklik yalnız ana sürümde + duyuru + otomatik düzeltme; platform zorunlulukları ve güvenlik istisna). Site (Win/Linux/Mac): Unity/Unreal gibi sürüm indirme; Steam: Hub'da sürüm seçilince "DLC olarak inecek, onay?"; **Play ve iOS: her zaman en yeni kararlı sürüm** (Play modül denemesi düşürüldü); site APK: PC gibi | K1, K34 | — | S3 |
| K40 | Belgeler ve öğrenme | Yazar rehberi, şemadan otomatik modcu API belgesi, örnek projeler ve şablonlar, TR/EN | ✅ **Karar (Chaple, 2026-12-08):** Yazılı rehber, örnek, şablon + editör içi "ilk oyununu yap" öğreticisi; öğretici repoları araştırılacak; video serisi yayından sonra. Önceki not: **Ek (Chaple, 2026-12-05):** Kararlı 1.0.0 sürümü çıkıp uzun test süreci bittikten sonra motoru baştan sona öğreten **video serisi** çekilecek (TR/EN). Videolar belgelerle aynı örnek projeleri kullanır; arayüz oturmadan çekilmez | K27, K33 | — | S3 |
| K41 | **Editör arayüz dili** | Avalonia (C#, bugünkü) · Rust arayüzü: **egui** · Makepad · Slint (lisansı kontrol edilecek) | ✅ **Kabul edildi (Chaple, 2026-11-30): Avalonia 12** (ADR 0006, PR #25), metin koşulu kapandı (2026-12-05): uzun metin Android'de yerel `EditText` (NativeControlHost), masaüstünde AvaloniaEdit (ADR 0006 Ek). Sonuç: K3 köprü gerekli (Rust motor + C# editör); K24 için kare kopyalama başlangıç yolu | K3, K9, K10, K12, K24 | ana | S1 |
| K42 | Ek içerik ve kilit açma | Galeri, müzik odası, başarımlar, açılan sonlar, bölüm seçme; yazar tanımı `extras/` + `persistent` değişkenler | ✅ **Kabul edildi (Chaple, 2026-12-06):** `ek-icerik.md` (taslak Gemini 4 Hydrogen, şef kanıt yollarını doğruladı; ölçüm yok). Önceki not: Eski motorda çoğu yalnız belgede (K22) | K1, K13, K38 | ana | S2 |
| K43 | Görsel (blok) betik | Luau'ya derlenen blok editörü · yalnız düğüm grafiği · yok | ✅ **Kabul edildi (Chaple, 2026-12-06):** `gorsel-betik.md` (taslak Gemini 4 Hydrogen, şef kanıt yollarını doğruladı; ölçüm yok). Önceki not: Kod bilmeyen yazar için (K27) Seçenek A (bloklar → Luau); ilk adım hazır düğüm eylemleri. | K7, K36, K41 | ana | S2 |
| K44 | Oyun mekaniği genişletmeleri | Zamanlı seçim, noktala-tıkla, mini oyun: yerleşik · mod/eklenti | ✅ **Karar (Chaple, 2026-12-08):** İlk yayında yerleşik üç mekanik: **zamanlı seçim**, **tıklanabilir alanlar** (noktala-tıkla), **telefon/mesaj ekranı**. Harita ve metin girişi temel düğümlerle; QTE ve mini oyunlar güncellemeyle ya da mod. **Ek (Chaple, 2026-12-13): envanter ekranı da ilk yayında yerleşik** (eşya çantası paneli, eşyayı sahnedeki nesnenin üstüne sürükle-bırak; eşya listesi `list<string>` değişkeninde, karar 36) | K7, K13, K33 | — | S3 |
| K45 | Editörde yapay zekâ yardımcısı + öğreticiler | Yardımcı (yazım, tutarlılık, çeviri önerisi), etkileşimli öğretici, başlangıç şablonları. **Ek (Chaple, 2026-12-05): kendi yapay zekânı bağla** — yazar kendi hesabını/anahtarını bağlar: ChatGPT (OpenAI), Gemini, Claude ve yerel modeller (Ollama vb.); tek bir sağlayıcı arayüzü, sağlayıcı başına küçük bağlayıcı. Ayrıca editör ve motor bir **MCP sunucusu** açar: dış ajanlar (Claude Code, Gemini CLI vb.) projeyi okuyup komut sistemi (K36) üzerinden değiştirebilir, her değişiklik geri alınabilir. Anahtar işletim sisteminin güvenli deposunda saklanır; proje verisi yalnız yazarın onayıyla gönderilir | ✅ **Karar (Chaple, 2026-12-08/09):** **İlk çıkışta kapalı/gizli**; sağlam çalışıp ayrı bir güncellemeyle gelir. Sağlayıcı kuralları (2026): ChatGPT aboneliği "Sign in with ChatGPT" ile resmî (ortak başvurusu); Claude ve Gemini aboneliğini üçüncü uygulamaya bağlamak yasak → doğrudan bağlanmaz. Yollar: (1) ChatGPT girişi, (2) **MCP**: PC'de Claude Code / Codex / Gemini CLI doğrudan; tablet/telefonda **bulut köprüsü** (eşleşme kodu, bizim sunucu K49, şifreli, yazar onayı) ile Claude/ChatGPT uygulamasının bağlayıcısı, (3) API anahtarı, (4) yerel model (PC; telefonda zayıf). Claude mobil bağlayıcı desteği uygulamadan önce doğrulanır | K27, K36, K40, K11 | — | S3 |
| K46 | Oyun varlıklarını koruma | Paket içinde şifreleme ya da karıştırma (yazarın resim/sesi kolayca çıkarılamasın) · koruma yok, yalnız lisans uyarısı. Gerçekçi hedef: "sıradan çıkarmayı zorlaştırmak", tam koruma değil | ✅ **Kabul edildi (Chaple, 2026-12-06):** `paket-guvenligi.md` §5. İsteğe bağlı chacha20 karıştırma (anahtar oyun ikilisinden), varsayılan kapalı, "sıradan çıkarmayı zorlaştırır" diye açıkça yazılır; 4 MB sahne 1,75 → 5,96 ms (PC, 1,7 GHz). Mod paketlerinde yok | K1, K14, K34 | ana | S2 |
| K47 | Mağaza içerik kuralları | Yaş derecelendirmesi (IARC), Google Play / App Store yetişkin içerik kuralları, Steam yapay zekâ içerik beyanı; editörün yazara yardımı (içerik etiketleri, dışa aktarmada uyarı) | ✅ **Karar (Chaple, 2026-12-08):** İçerik etiketi alanı + kısa rehber. Önceki not: **Eklendi 2026-12-05** | K20, K38 | — | S3 |
| K48 | Varlık mağazası ve mod atölyesinin işletme tarafı | Ödeme altyapısı, KDV/vergi, şirket, iade; telif ihlali şikâyeti (takedown); yüklenen mod ve varlıklarda zararlı kod ve çalıntı içerik denetimi | ✅ **Karar (Chaple, 2026-12-08):** Yayından sonra, kullanıcı birikince. Önceki not: **Eklendi 2026-12-05.** Teknik taraf K33/K34'te; bu satır işletme ve hukuk | K21, K33, K34 | Chaple | S3 |
| K49 | Sunucu altyapısı ve maliyeti | Telemetri toplayıcı, mod atölyesi, varlık mağazası, kullanıcı hesapları: kim barındırır, aylık maliyet, kimlik doğrulama, yedekleme | ✅ **Karar (Chaple, 2026-12-08):** Kendi küçük sunucumuz; planlaması çıkışa yakın. Önceki not: **Eklendi 2026-12-05.** `telemetri.md` yalnız "ileride" diyor | K11, K33, K48 | — | S3 |
| K50 | "Rowl" adı ve marka | Ad tescilli mi, başkası kullanıyor mu; marka başvurusu (Steam yayınından önce) | ⏸ **Beklemede (Chaple, 2026-12-08):** "Rowl" adı başkalarında olduğu için ad değişikliği düşünülüyor; yeni ad bulunana kadar alan adı ve marka araştırması yapılmaz. Önceki araştırma (eski ad için): rowl.com/.net/.dev/.app/.io dolu; ABD'de ROWL finans sınıfında kayıtlı **Neden sonraya kaldı:** yeni ad bulunmadan alan adı/marka araştırması anlamsız; Faz 0 çıkışını tutmaz, ad seçilince ayrı karar. | K21 | Chaple | S3 |
| K51 | Motorla gelen varlıkların lisansı | Varsayılan yazı tipleri, arayüz sesleri, örnek resim/projelerin lisans listesi ve otomatik denetimi (kod için `cargo-deny` var, varlıklar için yok) | ✅ **Karar (Chaple, 2026-12-08):** Yalnız serbest lisanslı varlıklar + otomatik liste. Önceki not: **Eklendi 2026-12-05** | K14, K21, K40 | — | S3 |
| K52 | Gerçek yazarla erken deneme | Hedef kullanıcı (K27) ile Faz 3 içinde 1–2 gerçek yazarın editörü denemesi: görev listesi, gözlem, telemetri; bulgular editör tasarımına geri döner | ✅ **Kabul edildi (Chaple, 2026-12-06):** `gercek-yazar-denemesi.md` (taslak Gemini 4 Hydrogen, şef kanıt yollarını doğruladı; ölçüm yok). Önceki not: **Eklendi 2026-12-05 (Chaple onayı).** Bugünkü planda ilk gerçek kullanıcı ancak Faz 6'da | K27, K36, K37 | ana | S2 |
| K53 | Oyun içi reklam ve satın alma (eklenti) | Motorda ortak `ads` / satın alma arayüzü; platform bağlayıcıları ayrı eklenti (Android/iOS: AdMob · AppLovin MAX · Unity LevelPlay; web: H5 Games Ads; Steam'de oyun içi reklam yasak olabilir, doğrulanacak). Editörde reklam ayarları + hikâyede "Reklam noktası" düğümü, sıklık sınırı, kötü kullanım uyarıları; reklam yüklenemezse oyun devam eder. GDPR izin ekranı (UMP), iOS ATT, COPPA / Play aile kuralları; telemetri rızasıyla tek ekran | ✅ **Karar (Chaple, 2026-12-08):** İlk yayında yok; sonra eklenti. Önceki not: **Eklendi 2026-12-05 — olası, karar değil.** Reklam düğümü ve rıza veri modelini etkiler; Faz 0'da bir sayfa, yapım Faz 4–5 **Güncelleme (Chaple, 2026-12-09):** Reklam ve satın alma **temeli ücretsiz** (tek ağ bağlama, elle kurulum); **hazır reklam yönetimi** (çok ağ, tek tık, gelir paneli) Premium | K1, K11, K33, K38 | — | S3 |
| K54 | Topluluk ve destek | Discord / forum, editörün içinden tek tıkla hata bildirme (telemetri ve çökme günlüğü ekli, yazar onayıyla), herkese açık yol haritası, katkı rehberi | ✅ **Karar (Chaple, 2026-12-08):** Editörde "sorun bildir": kullanıcı yazar ve gönderir; cihaz bilgisi ve kullanım verisi rızayla eklenir, e-posta alınabiliyorsa otomatik, yoksa isteğe bağlı alan; bize kendi sistemimize düşer. Sürtünme en az. Önceki not: **Eklendi 2026-12-05 (Chaple onayı)** | K11, K40, K52 | — | S3 |
| K55 | Tanıtım ve yayın planı | Web sitesi, geliştirme günlüğü, fragman, Steam sayfası + istek listesi (yayından aylar önce), ilk duyurunun zamanı, mağaza sayfası metinleri (TR/EN) | ✅ **Karar (Chaple, 2026-12-08):** Geliştirme günlüğü erken, Steam sayfası arayüz oturunca. Önceki not: **Eklendi 2026-12-05 (Chaple onayı)** | K21, K50, K57 | Chaple | S3 |
| K56 | Açık beta / erken erişim programı | K52 ile kararlı 1.0.0 arası: katılımcılar, sürüm kanalı (K39), hata sıralama, sürüm notları, geri bildirim döngüsü | ✅ **Karar (Chaple, 2026-12-08):** Küçük kapalı beta; kullanıcı istek gönderir, Chaple seçer. Önceki not: **Eklendi 2026-12-05 (Chaple onayı)** | K39, K52, K54 | — | S3 |
| K57 | Vitrin oyunu | Rowl ile yapılmış kısa, kaliteli örnek oyun: motoru kanıtlar, video serisinde (K40) ve tanıtımda (K55) kullanılır, gerçek kullanımda hataları yakalar. Planı erken yapılır, motor ihtiyaçlarını yönlendirir | ✅ **Kabul edildi (Chaple, 2026-12-06):** sıfırdan, yeni modelle; tür: dördüncü duvarı yıkan psikolojik gerilim (özgün hikâye, var olan oyundan karakter/olay alınmaz; ağır temalar → K47 yaş derecesi). Ayrıca iç test: meta mekanik listesi (dosya klasörü, kayıt silme, sahte çökme, bozulma efektleri, kelime mini oyunu, kalıcı hafıza) ile özgün test oyunu. `vitrin-oyunu.md` (taslak Gemini 4 Hydrogen, şef kanıt yollarını doğruladı; ölçüm yok). Önceki not: **Eklendi 2026-12-05 (Chaple onayı)** | K22, K27, K40, K55 | — | S2 |
| K58 | Çevrim içi hizmetlerin temeli | Hesap, yetki, bulut eşitleme, ödeme için şimdiden atılacak kancalar | 🟡 **Önerildi (2026-12-12):** `docs/design/cevrimici-temel.md`. **Chaple kararı (2026-12-12):** Premium ve çevrim içi hizmetler ilk çıkışta yok, çıkıştan sonra; şimdi yalnız ucuz kancalar (çekirdek ağ görmez, ödeme motorda yok, gizli anahtar gömülmez, kayıtta `save_id`/`device_id`, editörde boş hesap/yetki arayüzleri) | K1, K11, K21, K29, K32, K36, K38, K49 | — | S1 |

### 5a. Alt oturumlara iletilecek ek gereksinimler
Her alt oturum briefine şunlar eklenir:
- **Her cihaz:** 5 platform eleme ölçütüdür. Linux'ta ölçülür, diğerleri için en az "derleniyor mu" kanıtı ya da açık gerekçe yazılır.
- **Telemetri kancası:** Deneme önemli olayları `tracing` ile yayar (K11 olay katalogu).
- **Eşikler:** Eşikler K26 bütçelerinden türetilir; uydurma eşik yazılmaz.

Konuya özel eklemeler:
- **K3:**
  - FFI hata sözleşmesi: Rust hatası → C hata kodu + son hata metni → C# istisnası.
  - Her dış giriş noktası `catch_unwind` ile sarılır; panik sınırı geçemez.
  - İş parçacığı sahipliği yazılır (hangi çağrı hangi iş parçacığından). Bugünkü `THREAD_CONTRACT_LEGACY_BRIDGE.md` dersleri kullanılır.
  - Bellek sahipliği: kim ayırır, kim serbest bırakır.
- **K4+K5:** SDL3 GPU ölçümü, Android ölçümü (Honor telefon, adb), sağdan sola ve emoji dizgisi.
- **K6:** Senaryo ölçümü, Android gecikmesi, askıya alınıp devam edince sesin geri gelmesi.
- **K9:** Ölçüm, yerleşimi kaydedip geri yükleme, telefon boyutunda davranış, Chaple'ın gerçek pencerede denemesi.

### 5b. Tasarım notları: Oyna modu ve otomatik kayıt (Chaple, 2026-12-05)
Öneri niteliğinde; K23, K24, K28, K36 ADR'leri yazılırken temel alınır. Yapım Faz 3.

**Oyna modu** (K23, K24, K28, K36; eski editörde ED-24)
- **Aynı motor:** Editörde oynatılan oyun, oyuncu sürümüyle aynı motordur; ayrı "editör motoru" yok.
- **Başlangıç noktaları:** baştan · bu sahneden · seçili satırdan. **Test profili:** başlangıç değişkenleri önceden ayarlanır (ör. "altın = 50").
- **Oynarken düzenleme:** Proje verisi (metin, görsel, sahne) değişikliği anında projeye yazılır ve çalışan oyun o sahneyi canlı yeniler (K28). Oyun durumu (değişkenler, kayıt, konum) yalnız oyunda yaşar, Durdur'da atılır. Unity'deki "oynarken yapılan değişiklik kaybolur" sorunu yok.
- **Hata ayıklama (K36):** düğüme kesme noktası, değişken izleme ve elle değiştirme, adım adım ilerleme, geri sarma (karar 18), hızlandırma, okunanı atlama. Oyun olayları telemetriye düşer (K11); yazar ve ajanlar "seçenek neden görünmedi?" sorusunu buradan cevaplar.
- **Görüntü (K24):** masaüstünde editör paneli ya da ayrı pencere; telefonda tam ekran.
- **Süreç (K23) önerisi — karma:** masaüstü ve Android'de oyun ayrı süreçte (çökerse editör ayakta kalır); iOS ayrı sürece izin vermez, orada aynı süreç + `catch_unwind`. Kesin karar K23 ölçümüyle.
- **Olası ek:** editörden USB ya da yerel ağdaki telefonda oyna; değişiklikler telefona canlı gider.

**Proje kaydı ve geçmiş** (K36; K29 ile ilişkili; dosya düzeni K1 §13.1)
- **"Kaydedilmemiş değişiklik" yok:** Her değişiklik komut sisteminden geçer ve hemen diske yazılır (geçici dosya + yeniden adlandırma). Çökme ya da elektrik kesintisinde en çok son birkaç saniye kaybolur; açılışta kurtarma otomatik. **Elle kayıt** = isimli kayıt noktası (ör. "bölüm 3 bitti").
- **Kalıcı geçmiş:** `.rowl/history/`, içerik özetiyle adreslenen depo (git nesneleri gibi). Değişmeyen sahne ya da görsel tekrar saklanmaz. **Geri alma yığını kapatıp açınca da sürer.**
- **Otomatik kayıt noktaları:** çalışırken birkaç dakikada bir, kapanışta ve riskli işlemlerden önce (sahne silme, mod kurma, yapay zekâ / ajan değişikliği, dönüştürme).
- **Geçmiş paneli:** zaman çizelgesi (otomatik + isimli noktalar, ne değişti). "1 saat önceye dön" → önce fark önizlemesi; geri dönüşün kendisi de geri alınabilir. Bütün proje ya da **yalnız bir sahne** geri döndürülebilir.
- **Deneme dalı:** "Deneme başlat" → değişiklikler ayrı tutulur; "Vazgeç" tek tıkla öncesine döner, "Kabul et" projeye geçirir. Yazar git bilmek zorunda değil.
- **Saklama:** son 1 gün her değişiklik, son 1 hafta saatlik, son 1 ay günlük; isimli noktalar hiç silinmez; boyut sınırı ayarlanır (telefonda daha düşük).
- **Git (K29):** Yerel geçmiş git olmadan çalışır (telefonda git yok). Git, iş birliği ve paylaşım için ayrı ve isteğe bağlı katman.
- Geçmiş deposunun biçimi proje dosya düzenini etkilediği için K36 karar sayfasında Faz 0'da yazılır.

## 6. Her karara uygulanan ortak politikalar
**Kapsam (karar 11):** Bu politikalar **ürün koduna** uygulanır. Denemeler (`spikes/`) atılabilir koddur; onlarda yalnız lisans denetimi zorunludur. Denemeden ürüne taşınan her satır bütün politikalardan geçer.

- **Güvenlik:**
  - `unsafe` kod yalnız işaretli küçük modüllerde durur; her `unsafe` bir `SAFETY:` açıklaması taşır.
  - `#![deny(unsafe_code)]` varsayılan olarak açık.
  - `unsafe` içeren modüller `miri` ile test edilir.
- **Lisans otomatik denetlenir:** `cargo-deny` izinli listesi §2 kural 4 ile aynıdır. Listede olmayan lisans gelirse derleme kırılır; tavsiye olarak bırakılmaz.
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
- **Araç zinciri sabitlenir:**
  - `rust-toolchain.toml` ile Rust sürümü sabitlenir, edition 2024 kullanılır, en düşük desteklenen sürüm (MSRV) yazılır.
  - `global.json` ile .NET SDK sabitlenir, Avalonia sürümü merkezi paket yönetimiyle (`Directory.Packages.props`) tek yerde durur.
  - Yükseltme planlıdır; kendiliğinden olmaz.
- **Tedarik zinciri:**
  - `cargo-audit`: bilinen açığı olan bağımlılık derlemeyi kırar.
  - `cargo-vet`: yeni bağımlılık eklenince gözden geçirme kaydı istenir.
  - `Cargo.lock` ve NuGet kilit dosyası repoda durur.
- **Hata ve günlük:** Kullanıcıya giden hata metinleri çeviri kataloğundan gelir; iç hata kodları sabittir ve belgelenir.

## 7. Sıradaki adımlar
Sıra K tablosundaki **S1 → S2 → S3** düzenine göredir. Aynı anda en çok 2 alt oturum çalışır (kota).

**Kilometre taşı kuralı (karar 2):**
- Tarih konmaz.
- Her aşama bitince Chaple onayı alınır.
- Bir aşama tahmininin 2 katını geçerse kapsam kısılır, uzatılmaz.

1. **Chaple kararları:**
   - ✅ K30 (ayrı yeni motor), K26 hedef cihaz, K27 hedef kullanıcı verildi; K1 soruları analizle karara bağlandı.
   - Kalanlar: K1 kararlarının onayı, K31, faz haritası, K21 ve §8'deki diğer sorular.
2. **S1 belgeleri (ana oturum):**
   - K22 envanteri,
   - K31 kod düzeni,
   - K32 motor modülleri,
   - K23 süreç kararı,
   - K2 ADR 0002 (+ derleme süresi ölçümü),
   - K37 ajan test altyapısı tasarımı.
3. **S1 denemeleri:**
   - Alt oturumlar: K3, K4+K5 ve K6 sürer; briefe §5a eklenir. Önce K3 ile K4+K5, sonra K6.
   - Ana oturum: K41 editör arayüz dili denemesi (K24 sahne gömme bunun içinde ölçülür), K7 (iOS derlemesi dahil, K25).
4. **S2:** K9, K10, K11 denemesi, K12, K19, K20, K21, K27, K33–K36.
5. **S3:** Her konu için en az bir sayfalık karar: K8, K13–K18, K28, K29, K38–K40.
6. **Dikey dilim:** kazanan parçalarla küçük bir oyun.
   - İçerik: 1 sahne, 2 karakter, diyalog, seçim, müzik, kaydet/yükle (hikâye değiştikten sonra yükleme de dahil), 1 Luau betiği, telemetri.
   - Çalışacağı yerler: Linux ve Android; editörden 1 alanı düzenleme.
   - K37 hikâye botu dilimi baştan sona gezer.
7. Dikey dilim onaylanırsa **Faz 1** (çekirdek) başlar.

## 7b. Faz 0'ın çıkış ölçütü (ne zaman "bitti" deriz)
- K1–K58'nin her biri için ya kabul edilmiş bir ADR var ya da "neden sonraya kaldı" yazılı.
- Dikey dilim Linux'ta ve Android'de çalışıyor, ölçümler K26 eşiklerinin altında, Chaple gerçek pencerede denedi. ✅ (2026-12-12, docs/design/dikey-dilim.md)
- K22 envanterinde her özelliğin bir yeri ve fazı var.
- K30 geçiş stratejisi ve §10 faz haritası Chaple tarafından onaylandı.
- Risk listesi (aşağıda) güncel.

## 7c. Risk listesi
| Risk | Etki | Önlem |
|---|---|---|
| Sahne görünümünü editöre gömmek (K24) mobilde zor | Editör telefonda eksik kalır | İlk denenecek iş; olmazsa ayrı görünüm |
| iOS JIT yasağı (K25) | Betik/WASM yavaşlar | Yorumlayıcı ölçülür; eşik ona göre |
| Bevy sürüm kırılmaları (K2) | Bakım yükü | Sürüm sabitlenir, yükseltme planlı |
| Tek geliştirici + ajan kotası | Takvim kayar | Aynı anda en çok 2 alt oturum; her oturum ara sonucu diske yazar |
| Eski projelerin dönüşümü | Kullanıcı işi kaybolur | Belirlenimci dönüştürücü + altın dosya testleri |
| Özellik kaybı (K22) | Gerileme | Envanter + her faz sonunda kontrol |
| Avalonia mobilde olgun değil (K12) | Editör telefonda eksik ya da yavaş | K12 denemesi erken; olmazsa telefonda sade editör kipi |
| Luau'nun (mlua) iOS ve Android'de derlenmesi (K7) | Betik bir platformda çalışmaz | K7 denemesinde iki platform için derleme kanıtı |
| wgpu Android sürücü farkları (K4) | Bazı telefonlarda bozuk çizim | K26 alt sınır cihazında deneme; GLES yedeği zorunlu (K26 A) ve ölçülür |
| Eski ve yeni motorun aynı anda bakımı (K30) | Emek ikiye bölünür | Eski motor bakım moduna alınır; yalnız hata düzeltmesi |
| Rust öğrenme yükü | Chaple kodu okuyamaz, kararları denetleyemez | Sade kod, Türkçe açıklamalı ADR'ler, her crate için kısa README |
| Belgeler ile kod ayrışır | Yanlış karar | Tek ana belge; her ADR'de ölçüm kanıtı; vault kopyası her güncellemede eşitlenir |
| Kablosuz (Bluetooth) ses gecikmesi | Tık→ses ~290 ms (A2DP AAC); motor payı ≤10 ms | Oyuncu ayarlarında ses gecikmesi bilgisi/uyarısı (Faz 1); hoparlörde 27 ms ölçüldü (docs/design/dikey-dilim.md) |
| Ekranı süren GPU dışında çizim (MUX'suz dizüstü) | Pencere siyah kalır | Dilimde çözüldü (2026-12-12): Linux'ta bağlı ekranın PCI kimliğiyle adaptör seçimi; Windows/macOS için ayrı yol Faz 1 |
| İşçi modelin istenmeden kod silmesi/bozması | Gerileme | Büyük dosyada ARA/YENİ düzenleme; şef her farkı satır satır denetler |
| Editörün kaydederken dosya biçimini bozması | Git farkı okunmaz, ortak çalışma zorlaşır | Faz 1 editör alan sırasını ve biçimi korur; dilimde bayt aralığı değiştiren yazıcı denendi (`json_edit.rs`) |
| Web'de Luau yeni wasm istisna biçimini (exnref) istiyor | Eski tarayıcıda web oyuncu açılmaz | Dilimde çözüldü (2026-12-12): wasi-sdk 34 ile Luau web oyuncusunda çalışıyor (Firefox 161: betik çağrıları geldi, 3 döngü; wasm 10,8 MB ham / 3,5 MB gzip). Android Chrome 133 açamadı (exnref yok); wasi-sdk'nin hazır C++ kitaplığı yalnız exnref ile geldiği için eski biçimle derleme olmadı. KARAR (Chaple, 2026-12-12, karar 33): yalnız güncel tarayıcılar; eskide güncelleme mesajı, eski biçimle derleme yok |
| macOS/iOS derlemesi Linux'tan doğrulanamıyor (Luau C++ için Apple SDK gerekir) | Apple sürümü geç kırılır | Mac ya da bulut CI ile derleme denemesi (Faz 4 öncesi) |
| Windows mingw ikilisi `libstdc++-6.dll` istiyor | DLL'siz açılmaz | Çözüldü (2026-12-12): MSVC hedefi + statik CRT, yalnız sistem DLL'leri; Wine'da bot 12/13, oyuncu çalıştı. Gerçek Windows'ta denenecek |

## 7d. Kapsam dışı (şimdilik, bilerek)
- **Oyun konsolları** (Switch, PlayStation, Xbox: kapalı SDK'lar): şimdi yapılmaz, ama **yol kapanmaz** (karar 9b). Motor konsolu engelleyen bir şey varsaymaz:
  - platform katmanı ayrı durur,
  - JIT'e dayanılmaz,
  - sabit bellek bütçesiyle çalışılabilir.
  İleride bir ortakla eklenebilir.
- Çok oyunculu ağ, 3B. Gerekirse ayrı karar.

## 8. Açık sorular (Chaple)
**2026-12-05: hepsi cevaplandı.**
- **K31:** Aynı repo, `rowl2/` ✅ (karar 25).
- **Faz haritası (§10):** Sıra onaylandı ✅ (karar 26).
- **K1 §13:** Karar turunda onaylanmıştı (karar 20–22).
- **Web:** Karar 9: oyun web'de de, editörün web sürümü sonra.
- **Bulut:** Şimdilik yalnız platform bulutları; ileride kendi sunucumuz (karar 27).
- **Açık PR'lar:** #21 eski motorun `main` dalına birleştirildi, #20 kapatıldı (karar 28).
- **Zaman:** Hedef tarih yok; kilometre taşı kuralı (karar 29).

## 9. Geçiş stratejisi (K30)
**Sorun:** Belgenin bazı yerleri "parça parça taşınır", bazı yerleri "temiz yeniden yapım" diyor. Bu ikisi farklı işler.

| | A: Ayrı yeni motor (seçildi) | B: Eski motorun içine Rust parçalar |
|---|---|---|
| Nasıl | Yeni motor `rowl2/` altında sıfırdan, yeni veri modeliyle kurulur. Eski motor çalışmaya devam eder. Proje dönüştürücüyle geçilir | C++ motor yerinde kalır; ses, metin gibi parçalar tek tek Rust ile değiştirilir |
| Veri modeli | Yeni model (K1) baştan kullanılır | Eski `StoryNode` düzleştirmesi uzun süre kalır; K1 en sona kalır |
| Risk | Uzun süre iki motor; özellik eşitliği ancak Faz 2 sonunda | C++ ve Rust arasında çifte köprü; bellek hatası riski sürer |
| "Parça parça" anlamı | Fazlar parça parça ilerler (önce çekirdek, sonra sistemler, sonra editör) | Kod parça parça değişir |

**Karar (Chaple, 2026-11-29): A — ayrı yeni motor.** Önce eski motorun bugünkü hâli dokunulmaz bir yere yedeklendi:
- **GitHub etiketleri:**
  - `eski-motor/main-2026-11-29` → `cd899fb`
  - `eski-motor/pr20-2026-11-29` → `0021af2`
  - `eski-motor/pr21-2026-11-29` → `a954126`
- **Yerel salt okunur kopya:** `~/Yedekler/rowl-engine-eski-motor-2026-11-29/`
  - Bütün dalların git bundle'ı (doğrulandı).
  - Ana checkout'taki commitlenmemiş değişiklikler.
  - Geri yükleme notu: `BENIOKU.md`.

**Uygulama:**
- **Eski motor bakım modunda:** Yeni özellik eklenmez, yalnız hata düzeltilir. 2026-11-29 itibarıyla geçerli.
- **Eski PR'lar (karar 28, 2026-12-05):** #21 eski motorun `main` dalına birleştirildi, #20 kapatıldı. #21'deki tasarım dersleri (sade arayüz, iki dil) K22 ve K27'ye işlenir.
- **Dönüştürücü:** İlk sürümü Faz 1'de yazılır (`samples/first_light` altın dosya testi). Tam sürüm eski motor emekli olmadan önce biter.
- **Emeklilik:** Eski motor, yeni motor K22 envanterinde eşitliğe ulaştığında ve Chaple onayladığında emekli olur.

## 10. Faz haritası (Chaple onayladı, 2026-12-05)
Faz numaraları diğer belgelerde de böyle kullanılır (ör. `telemetri.md` "çıktı alma ekranı Faz 4", K8 "Faz 5").

| Faz | Kapsam | Dayandığı kararlar | Çıkış ölçütü |
|---|---|---|---|
| **0** | Kararlar + dikey dilim | K1–K40 | §7b |
| **1 — Çekirdek** | Dosya/paket katmanı, veri modeli + şema kayıt defteri, ECS, hikâye akışı, kayıt/profil, telemetri, ajan test altyapısı, dönüştürücü ilk sürüm, platform dosya erişimi | K1, K2, K11, K31, K32, K34, K37, K38 (dosya) | `first_light` dönüştürülüp başsız oynanır; hikâye değişince kayıt yükleme testleri yeşil; hikâye botu bütün dalları gezer |
| **2 — Sistemler** | Çizim, metin, ses, betik, oyun içi arayüz, animasyon, video, giriş, erişilebilirlik, yerelleştirme | K4–K7, K13–K19, K35 | Oyuncu uygulaması Linux ve Android'de K22 "oyuncu" listesinde eski motorla eşit |
| **3 — Editör** | Köprü, panel sistemi, şemadan Denetçi, komut/geri alma, sahne görünümü gömme, canlı yenileme, editör her cihazda | K3, K9, K10, K12, K23, K24, K27, K28, K36, K41 | K22 "editör" listesinde eşitlik; eski editör bakım moduna geçer |
| **4 — Çıktı ve platformlar** | Dışa aktarma ekranı, Windows/macOS/iOS derleme, imzalama, mağazalar, güncelleme | K20, K38, K39 | 5 platformda paket alınır; iOS ve Windows'ta "çalışıyor" kanıtı |
| **5 — Modlar** | Mod API, WASM eklenti, editör eklentileri, mod dağıtımı, iş birliği | K8, K29, K33 | Örnek bir mod (içerik + betik + eklenti) her platformda yüklenir |
| **6 — Cila ve geçiş** | Belgeler, şablonlar, 1.0.0 sonrası öğretici video serisi, erişilebilirlik denetimi, eski motorun emekliye ayrılması | K21, K40, K42–K45 | Chaple onayı; eski motor emekli |

## 11. Karar turu (Chaple ile tek tek gözden geçirme)
Alınan her karar baştan tek tek ele alınır; "daha iyisi olabilir miydi?" sorulur.

| # | Karar | Sonuç |
|---|---|---|
| 1 | Diller (motor Rust, editör C#) | Motor Rust kesin. **Editör dili ölçümle seçilecek:** K41 denemesi (Avalonia ↔ Rust arayüzü) |
| 2 | Yeni motor için süre sınırı | Kilometre taşı kuralı (§7) |
| 3 | Editör telefonda | Kademeli: PC ve tablette tam, telefonda önce sade kip (§2) |
| 4 | Telemetri biçimi | Chaple: "her türlü veri lazım, en iyisini seç". Seçilen: `tracing` → OTel veri modelinde JSONL + ajan sorgu aracı (`telemetri.md` §8) |
| 5 | Lisans ve gelir | Karma gelir modeli + kütüphane listesi genişletildi (MPL dahil); kütüphaneler ölçümle seçilir. Ayrıntı §12 |
| 6 | Yerleşik = mod | Aynı kayıt defteri + derlenmiş tür: yerleşikler ve Rust eklentileri gerçek tür (en hızlı), Luau modları dinamik. Şema ↔ tür uyumu otomatik testle korunur |
| 7 | Yazar özelleştirir | Hazır temalar ve şablonlar + Basit/İleri kip |
| 8 | Karar süreci | Bütün konular tam süreçten geçer (aday → deneme → ölçüm → eşik → ADR → onay). Faz 0 uzar; kilometre taşı kuralı izler |
| 9 | Kapsam: web ve konsol | Oyun web'de de oynanır, editörün web sürümü sonra. Konsol dışarıda, ama yolu kapanmaz (§7d) |
| 10 | WASM eklentisi | Faz 0'da küçük deneme + ADR, asıl yapım Faz 5 |
| 12 | Yazarın gördüğü | Basit kipte yazar dili (sahne, karakter, konuşma, seçim, müzik); İleri kipte bileşenler (K27, K36) |
| 11 | Kod kalitesi kuralları | Ürün kodunda tam; denemelerde yalnız lisans denetimi (§6) |
| 13 | Kimlikler | Dosyada ve kayıtta UUID v7; motor çalışırken bunları 32 bit kısa sayılara çevirir (hız + bellek) |
| 14 | Dosya biçimi | Chaple: "En iyisi JSON mu, ölçelim." ADR 0001 yeniden açıldı. Deneme `spikes/format/`: JSON · RON · TOML · ikili (postcard · MessagePack). Ölçüt: okuma hızı (Android dahil), boyut, git farkı, iki dilde araç |
| 15 | Bileşen şemaları | Şemalar standart JSON Schema olarak da otomatik yayınlanır; modcular dış editörlerde tamamlama ve hata denetimi alır |
| 16 | Değişken türleri | Liste ve sözlük dahil hepsi Faz 1'de (veri-modeli §8) |
| 17 | Kayıt koruması | Varsayılan imzasız; yazar isterse imza. Değiştirilmiş kayıt yüklenir ama başarımlar kapanır |
| 18 | Geri sarma | Geçmiş kayda yazılır; yüklemeden sonra da geri sarılır; adım sayısını yazar ayarlar |
| 19 | Eski proje dönüşümü | Editörde tek tık + rapor ve önizleme; komut satırı aracı da var |
| 20 | Sahne başına dosya | Onaylandı: geçici dosya + yeniden adlandırma ile güvenli kayıt; oyuncu sürümünde tek paket |
| 21 | Silinmiş sahne | Onaylandı: yazarın yönlendirmesi → geçilen son sahne → bölüm başı; etkiler iki kez çalışmaz |
| 22 | Koşulu tutmayan seçenek | Onaylandı: varsayılan gizli, yazar isterse kilitli + ipucu; hepsi kapalıysa yedek |
| 23 | Test cihazları | Honor + Chaple'ın eski Xiaomi Redmi telefonu (alt uç) **Güncelleme (2026-12-05/12):** Redmi elde yok; alt sınır emülatörle taklit edilir (K26, butceler.md §0). |
| 23b | Eski Redmi'de ne beklenir | Oyun çalışmak zorunda (eşik). Editör ölçülür, mümkünse çalışır; her adımda en iyi optimizasyon hedeflenir **Güncelleme (2026-12-05/12):** Redmi elde yok; alt sınır emülatörle taklit edilir (K26, butceler.md §0). |
| 24 | Hedef kullanıcı | Önce kod bilmeyen yazar; modcu İleri kip, Luau, JSON Schema ve K33 (S2) ile beslenir |
| 25 | K31 repo | Aynı repo, yeni kök `rowl2/` (2026-12-05) |
| 26 | Faz haritası | §10 sırası onaylandı: Çekirdek → Sistemler → Editör → Platformlar → Modlar → Cila (2026-12-05) |
| 27 | Bulut kayıt | Şimdilik yalnız platform bulutları (Steam Cloud, Google Play) — Faz 4, K38. İleride kendi sunucumuz (K49): üyelik satılırsa platformdan bağımsız bulut kayıt üyelik özelliği olur. Kayıt biçimi buna şimdiden uygun tasarlanır (2026-12-05) |
| 28 | Eski motor PR'ları | #21 (Hiyerarşi/Denetçi) `main`'e birleştirildi; #20 (D03–D07, kırmızı FreeType testi) kapatıldı, dal duruyor (2026-12-05) |
| 29 | Faz 0 zamanı | Hedef tarih ya da kota sınırı yok; kilometre taşı kuralı (§7) (2026-12-05) |
| 30 | 32 bit Android | Desteklenmez; yalnız 64 bit (arm64-v8a, x86_64). 32 bit cihazlar çoğunlukla 1–2 GB, alt sınır 3 GB (2026-12-12) |
| 31 | Faz haritası eksikleri | K41 → Faz 3, K42–K45 → Faz 6. "Kararın fazı ile yapım fazı farklı olabilir" deseni kabul (envanter 52 satır) (2026-12-12) |
| 32 | Envanter | ED-10 Varlık Mağazası Faz 6; PL-11 düşük cihaz kapısı K37 + K38, Faz 2; OY-36 erişilebilirlik kapsam dışı değil, Faz 6 (2026-12-12) |
| 33 | Web en düşük tarayıcı | Yalnız exnref destekleyen güncel tarayıcılar (yaklaşık Chrome 137+, Firefox 131+, Safari 18.4+); eskide "tarayıcını güncelle" mesajı. Eski biçimle libc++ derleme yapılmaz (2026-12-12) |
| 34 | Gelir modeli §9 | 6 soru (fiyat, destekçi paketi, ilk Premium, komisyon, ödeme firması, şirket) ilk çıkıştan sonraya; motorda yalnız K58 kancaları (2026-12-12) |
| 35 | Faz 1 başlangıcı | Önce Chaple K9 (gerçek pencere) ve K27 (düzeltme listesi) kontrolünü yapar, sonra Faz 1; cihaz denemeleri (Windows, Mac/iPhone) Faz 1'i engellemez (2026-12-12) |
| 36 | Envanter ekranı | Noktala-tıkla oyunlar için hazır envanter ekranı (çanta paneli, eşyayı nesneye sürükle-bırak) ilk yayına alındı; önce güncellemeye/moda bırakılmıştı. K44 kapsamı, yapım Faz 6 (2026-12-13) |
| 37 | Nesne giriş/çıkış efekti | Her nesne (karakter, eşya, resim, düğme) kendi giriş ve çıkış efektini alır; liste sahne geçişleriyle aynı (solma, dissolve, silme, iris, kayma/itme, flaş) + süre/yön; modların özel geçiş efektleri nesnelere de verilebilir. Yalnız karakterde 4 seçenekli `enter` alanının yerine geçer. K16 + K4 (2026-12-13) |
| 38 | Editör döşemesi (K9) | Web döşeme prototipi onaylandı: her panel ve sayfa taşınır, Hyprland gibi çalışma alanları ve klavye kısayolları; Faz 3 editörü bu davranışa uyar. Faz 1 için yalnız K27 düzeltme listesi kaldı (2026-12-13) |
| 39 | Metin kütüphanesi (K5) | cosmic-text yerine parley: PC ve Honor ölçümünde görüntü aynı, parley daha hızlı, bakımsız bağımlılığı yok. Daktilo, ruby ve wgpu atlası Faz 1 iş 37'de ilk doğrulanır; tıkanırsa cosmic-text (2026-12-23) |
| 40 | Güncel parçalar (K5, K6, K14) | Ölçüt (Chaple): testte iyi çıkan güncel parça kullanılır, ticari lisansı temiz olur. Harf çizme glifo, Vorbis Symphonia, Basis Universal resmî 2.5; Opus libopus kalır. Ölçüm `spikes/part-compare/MEASURE.md` (2026-12-23) |
| 41 | Faz 1 başladı | Chaple planı istedi ve kararları veriye göre şefe bıraktı. K27 listesi yalnız D7 editör işlerini bekletir; iskelet ve çekirdek başlar (karar 35'in yerine geçer) (2026-12-23) |
| 42 | Dosya biçimi (ADR 0001) | JSON kalır. Yetki devriyle şef kararı: RON/TOML'dan 2–4 kat hızlı, MessagePack yalnız 1,4–1,9 kat hızlı ama git farkı okunmaz (2026-12-23) |
| 43 | Editör görünümü ve düzeltme listesi (K27) | Chaple öğretici prototipini onayladı; kalan küçük düzeltmeler prototipte yapıldı ve Faz 3 editörünün ölçütüdür: temadaki her renk ayarlardan seçilir (koyu ve açık ayrı, tek tek ve topluca sıfırlanır); Enter'a basılmamış yazı küçük balonla hatırlatılır ve kaybolmaz; `/` menüsü yazdıkça süzülür; satır ve seçenek tek tıkla silinir; sahne kendisine bağlanmaz; kapatma ve silme düğmeleri kırmızıdır; cihaz görünümleri yalnız izlenir (2026-12-23) |

**Tur tamamlandı (2026-11-29):** Mevcut 24 kararın hepsi gözden geçirildi. Açık kalanlar ölçüme bağlandı: K41 editör dili, ADR 0001 dosya biçimi, K6 ses.

**Dalga 2 onayları (2026-11-30):** K4+K5 wgpu + cosmic-text ✅ · K6 cpal + kendi karıştırıcımız + libopus ✅ (kulak testi sonra) · K7 Luau, JIT kapalı ✅ · K41 Avalonia 12 ✅ (metin gecikmesi denemesine bağlı)

## 12. İş modeli ve Rowl'un lisansı (K21, karar 5)
**Gelir (Chaple, Aseprite örneği):**
- Editör Steam'de ve mobil mağazalarda satılır.
- Ek paketler satılır: hazır görseller, ses efektleri, şablonlar.
- **Varlık mağazası:** Herkes kendi paketini satar, Rowl komisyon alır. Bu K33 (modlar) ve K38 (platform hizmetleri) ile birlikte tasarlanır.
- İleride bulut hizmetleri gelebilir: kayıt eşitleme, web'de yayınlama.

**Olası para kazanma modelleri — hiçbiri karar değil (Chaple, 2026-12-05)**
Hepsi aday olarak kaydedildi; birlikte de kullanılabilirler. Yukarıdaki "Gelir" (karar 5) bugünkü plan olarak kalır, bu liste onun yanında değerlendirilir. Örnekler bilgi amaçlıdır; karar öncesi güncel hâlleri kontrol edilir.

*Rowl'un geliri:*
| # | Model | Örnek | Not |
|---|---|---|---|
| G1 | Editörü satmak (Steam, mobil mağazalar) | Aseprite | Bugünkü plan (karar 5) |
| G2 | Ücretsiz araç + Steam'de "destekçi sürümü" | Krita | Kitle toplarken küçük gelir |
| G3 | Bağış: GitHub Sponsors / Patreon / kurumsal fon | Ren'Py, Godot, Blender | Büyük kitle olmadan küçük kalır |
| G4 | Ücretsiz motor + ücretli **hazır** bulut hizmetleri (abonelik, ücretsiz kademe sınırlı) | Unity Gaming Services, W4 Games | İsteyen kendi sunucusunu kurar, ücret yalnız hazır pakete; veri standart biçimde ve dışa aktarılabilir. Adaylar: oyuncu verisi → geliştirici paneli (analitik), çökme raporları, platformdan bağımsız bulut kayıt (karar 27), **Mac'siz iOS derleme**, güncelleme dağıtımı (K39), web'de yayınlama |
| G5 | Ek paketler: şablon, görsel, ses | Blender Studio | Bugünkü planda da var |
| G6 | Varlık mağazası komisyonu | Unity Asset Store, Fab | Ancak kitle büyüyünce işler; K48 |
| G7 | Ticari kullanım / yayın lisansı (kişisel ücretsiz, ticari yayın ücretli) | GameMaker | Motor MIT olduğu için yalnız editörde uygulanabilir |
| G8 | Gelir sınırını geçen oyundan pay | Unreal | Takibi zor; tek geliştirici için ağır |
| G9 | Hazır reklam yönetimi hizmeti (çoklu ağ, raporlar) | — | G4'ün parçası olabilir |
| G10 | Destek, özel geliştirme, konsol aktarımı | W4 Games | Talep gelince |

*Yazarın oyunundan kazanması (motorun sunacağı araçlar):*
| # | Model | Not |
|---|---|---|
| Y1 | Oyunu ücretli satmak | Mağazanın kendi sistemi |
| Y2 | Oyun içi satın alma (bölüm, kostüm, ek hikâye) | K38; K42 ek içerikle bağlantılı |
| Y3 | **Oyun içi reklam** (eklenti, K53) | Ödüllü / ara / afiş; gelir doğrudan yazarın reklam hesabına |
| Y4 | Bölüm bölüm satış / sezon bileti | Y2'nin özel hâli |
| Y5 | Patreon tarzı erken erişim kanalı | Sürüm kanalları (K39) ile |

*Kaçınılacaklar (dersler):* sonradan kural değiştirmek ya da yükleme başına ücret (Unity 2023), oyunlara zorunlu reklam, reklam gelirinden habersiz pay almak.

*Engeller (karar öncesi çözülecek):* ödeme altyapısı (Stripe Türkiye şirketlerini kabul etmiyor olabilir; Paddle / Lemon Squeezy gibi aracı satıcılar), şirket ve vergi (genç girişimci istisnası mali müşavirle doğrulanır), sunucu maliyeti ve hizmetin kesintisiz olması (K49), KVKK/GDPR'de "veri işleyen" sorumluluğu, pazar küçük ve Ren'Py ücretsiz.

**Karar (Chaple, 2026-12-09) — gelir modeli ilkeleri:**
- **Motor ve editör her zaman ücretsiz.** Yerelde çalışan her özellik (dışa aktarma, git Gönder/Al, reklam/satın alma temeli dahil) ücretsiz. Premium almayan yazar da oyununu baştan sona yapıp yayımlayabilir.
- **Destekçi sürümü:** isteyen Steam'de ve sitede satın alır (G2, Krita modeli); karşılığı teşekkür/rozet gibi, işlev kilidi değil.
- **Premium abonelik = bulutta çalışan sistemler** (G4, G9). Adaylar (ayrıntısı ayrıca konuşulacak): canlı ortak çalışma, fazla bulut depolama (az alan ücretsiz), bulut derleme (Mac'siz iPhone), hazır reklam yönetimi + gelir paneli, tam analitik ve çökme paneli, platformdan bağımsız bulut kayıt, web'de yayınlama, mobil yapay zekâ köprüsü (K45), varlık mağazası indirimi. İleride "Ekip" kademesi.
- **Abonelik bitince proje kilitlenmez;** buluttaki proje indirilebilir kalır, yalnız sunucu özellikleri durur.
- Tek "Rowl Hesabı" her cihazda geçerli. Uygulama içi satışta Apple/Google ödemesi zorunlu (komisyon), sitede Paddle/Lemon Squeezy gibi aracı; mağazaların dışarıdan alınmış aboneliği tanıma kuralları karar öncesi doğrulanır.
- K21'deki "editörü Steam'de satmak" (G1) yerine G2 (destekçi sürümü) geçer.

**Ayrıntılı araştırma (2026-12-12):** `docs/design/gelir-modeli.md` — ödeme kanalları (Steam, Apple, Google, web aracı satıcı Paddle/Polar; Lemon Squeezy kapanıyor, Stripe Türkiye'yi desteklemiyor), kademe ve fiyat emsalleri, komisyon oranları, vergi, sunucu maliyeti ve başabaş, faz zamanlaması.

**Lisans:**
- **Motor (oyuncu çalışma zamanı): MIT/Apache-2.0.** Yazarların oyunları her mağazaya serbestçe çıkar. GPL App Store ile uyumsuz olduğu için elendi.
- **Editör: kaynağı görünür + gecikmeli açık.** Önerilen kalıp **FSL-1.1-MIT** (Functional Source License):
  - Kod herkese açık; okunabilir ve kişisel kullanım için derlenebilir.
  - Rakip ürün olarak ya da ücretsiz yeniden dağıtılamaz.
  - Her sürüm **2 yıl sonra kendiliğinden MIT olur.**
  - Chaple dilerse eski sürümleri daha erken de açabilir (telif sahibi o).
- **Katkılar:** Dış katkılar katkı anlaşmasıyla (CLA) alınır. Böylece lisansı değiştirme ve eski sürümleri açma hakkı Chaple'da kalır.

**Korsan dağıtım (Chaple'ın sorusu: "nasıl takip edeceğim?"):**
- Her kopyayı takip etmek mümkün değil; gerek de yok. Lisans hukuki bir araçtır. Yalnız büyük ve görünür dağıtımlara (GitHub, mağaza) kaldırma bildirimi (DMCA) gönderilir.
- Asıl koruma değerdedir:
  - Steam'den otomatik güncelleme ve imzalı resmî sürüm,
  - hesaba bağlı varlık mağazası, ek paketler ve bulut hizmetleri.
  Korsan kopya bunları alamaz.
- Gelirin önemli kısmı (paketler, mağaza komisyonu) editörün lisansından bağımsızdır.
- Lisans metinleri yayımdan önce bir hukukçuya okutulur (Faz 4 öncesi).

