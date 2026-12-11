# K25: iOS ve mağaza kısıtları

- **Durum:** **Kabul edildi (Chaple, 2026-12-05).** İki soru da evet: iOS'ta inen içerik yalnız veri; basit koşullar motorun kendi değerlendiricisiyle.
- **Tarih:** 2026-12-05
- **Etkilediği konular:**
  - K7 betik (ADR 0007)
  - K8 WASM eklenti
  - K23 süreç (ADR 0003)
  - K33 mod API'si
  - K34 korumalı alan
  - K41 editör (ADR 0006)
  - K47 mağaza içerik kuralları
- **Not:** Bu belge kuralların mühendislik okumasıdır, hukuk görüşü değildir. Belirsiz maddeler ilk mağaza gönderiminden önce Apple App Review / Play destek ile yazılı olarak sorulur.

## 1. Kaynaklar (2026-12-05'te okundu)

| Kaynak | Madde | Özet |
|---|---|---|
| App Store Review Guidelines (son güncelleme 16 Eki 2026) | **2.5.2** | Uygulama kendi paketinde kapalı olmalı. Uygulamanın **özelliğini/işlevini ekleyen ya da değiştiren kodu indiremez, kuramaz, çalıştıramaz**. İstisna: kod öğreten eğitim uygulamaları (kaynak tamamen görünür ve düzenlenebilir olmalı). |
| 〃 | **4.7** (4.7.1–4.7.5) | İkilinin dışında yazılım sunulabilir: **HTML5/JavaScript** mini uygulama ve oyunlar, akışlı oyunlar, sohbet botları, **eklentiler**. Sorumlu geliştiricidir. Ayrıca: içerik süzme, şikâyet ve engelleme şart; yerel API açılamaz; liste ve meta veri tutulur; yaş sınırı uygulanır. Luau ve WASM adıyla geçmez. |
| 〃 | **1.2 / 1.2.1** | Kullanıcı içeriği (UGC): süzme, şikâyet, kullanıcı engelleme, iletişim bilgisi. Yaratıcı içeriği uygulamanın **temel işlevini değiştiremez**. |
| 〃 | JIT | Kılavuzda geçmiyor. iOS işletim sistemi App Store uygulamalarına çalışma anında makine kodu üretme izni vermiyor. .NET belgeleri de iOS'ta JIT olmadığını söylüyor. |
| Google Play — Device and Network Abuse | | Google Play dışından **çalıştırılabilir kod** (dex, JAR, `.so`) indirilemez. **İstisna:** Android API'lerine yalnız dolaylı erişim veren sanal makine veya yorumlayıcıda çalışan kod. JavaScript, Python, **Lua** gibi yorumlanan diller çalışma anında yüklenebilir. Şartı: Play kurallarının çiğnenmesine yol açmamalı. |

## 2. Ne demek? (durumlar)

| Durum | iOS (App Store) | Android (Play) | Masaüstü / web |
|---|---|---|---|
| Oyunun kendi Luau betikleri, uygulama paketinin içinde | ✅ Sorun yok (yorumlayıcı, JIT kapalı — ADR 0007) | ✅ | ✅ |
| Sonradan indirilen hikâye/DLC — **yalnız veri** (metin, resim, ses, sahne JSON'u) | ✅ Veri koddan sayılmaz (ilk açılışta büyük indirme varsa kullanıcıya söylenir, 4.2.3) | ✅ | ✅ |
| Sonradan indirilen hikâye/mod — **Luau betikli** | ⚠️ **Yüksek risk.** 2.5.2'ye göre işlev değiştiren kod sayılır. 4.7 yalnız HTML5/JS adını veriyor | ✅ Lua adıyla izinli. Korumalı alan (K34) şart: yalnız motor API'si, Android API'sine erişim yok | ✅ |
| Kullanıcının paylaştığı hikâyeler (oyun içi galeri) | ⚠️ Yalnız veri ise 1.2 kuralları yeterli (süzme, şikâyet, engelleme). Betikli ise yukarıdaki risk | ✅ + Play UGC kuralları (süzme, şikâyet) | ✅ |
| Editörde yazarın **kendi yazdığı** betiği çalıştırması | 🟡 Orta risk. Kod indirilmiyor, kullanıcı yazıyor (Pythonista/Swift Playgrounds örneği). Başkasından alınan proje dosyası açılınca 2.5.2 sorusu doğar | ✅ | ✅ |
| İndirilen WASM eklentisi, **yorumlayıcıyla** (wasmi / wasmtime Pulley) | ⚠️ Belirsiz. 4.7 "eklenti" diyor, 2.5.2 kod indirmeyi yasaklıyor | 🟡 Yorumlayıcı istisnasına uyar ama WASM adıyla geçmiyor | ✅ |
| İndirilen WASM eklentisi, **JIT ile** (wasmtime Cranelift) | ❌ İşletim sistemi izin vermez | ❌ **Yüksek risk.** Makine koduna çevrilen indirilmiş kod, yasaklı "yerel kod indirme"ye en yakın durum | ✅ (masaüstünde sorun yok) |
| Ayrı süreç (Oyna modu, K23) | ❌ iOS izin vermez → aynı süreç + `catch_unwind` (ADR 0003) | ✅ | ✅ |
| İndirilen yerel kütüphane (`.so` / `.dylib`) | ❌ | ❌ | Mod için kullanılmaz (güvenlik, K34) |

## 3. Öneri

1. **Mağaza sürümlerinde "betik paketin içinde" kuralı (iOS):**
   - App Store'a çıkan oyunda **tüm Luau betikleri uygulama paketinin içinde** olur.
   - Sonradan inen hikâye/DLC/kullanıcı içeriği iOS'ta **yalnız veri** olabilir.
   - Motor bunu kendisi zorlar: iOS mağaza derlemesinde paket içi olmayan kaynaktan gelen betiği yüklemez. Telemetri olayı üretir, yazara dışa aktarmada uyarı verir.
2. **Koşullar için betiksiz yol (K1/K7'ye küçük etki):**
   - K1'de `when` koşulları bugün de salt okunur Luau ifadesi (`gold >= 10 and met_margot`). Yazım biçimi **değişmez**.
   - Motor bu ifadelerin **küçük bir alt kümesini** Rust'ta kendi değerlendiricisiyle çalıştırır: değişken adı, sayı/metin/mantık sabiti, karşılaştırma, `and`/`or`/`not`, dört işlem. Aynı şey atama/artırma gibi basit değişken işlemleri için de geçerli.
   - Alt kümede kalan hikâye **yalnız veri** sayılır. iOS'ta indirilebilir, galeride paylaşılabilir. Alt kümeyi aşan koşul Luau'ya düşer; o hikâye "betikli" sayılır (1. madde).
   - Editör, koşulun alt kümede olup olmadığını yazara gösterir.
   - Değerlendirici Faz 1'de yazılır. ADR 0007'nin koşul ölçümü (p99 3,5 µs, web) karşılaştırma tabanıdır. İki yolun aynı sonucu verdiği altın testlerle korunur.
3. **Android ve masaüstü:** İndirilen Luau betikli mod ve hikâyelere izin verilir. Korumalı alan (K34) zorunlu: yalnız motor API'si, dosya/ağ izni bildirimli, süre ve bellek kotası.
4. **WASM eklentileri (K8):**
   - Mobilde **yalnız yorumlayıcı** (wasmi ya da wasmtime Pulley; K8 denemesi seçer).
   - **JIT (Cranelift) yalnız masaüstünde.**
   - iOS'ta indirilen WASM eklentisi, Apple'dan yazılı onay gelene kadar **kapalı**. Yalnız uygulama paketine gömülü eklentiler çalışır.
5. **Editör iOS'ta:**
   - Yazarın kendi yazdığı betik çalışır.
   - Dışarıdan alınan betikli proje açılabilir ve düzenlenebilir. Kaynak tam görünür kalır (2.5.2 eğitim istisnasının ruhu).
   - İlk App Store gönderiminden önce App Review'a sorulur.
   - Onay çıkmazsa iOS editöründe dış projelerin betikleri "salt okunur, Oyna kapalı" olur.
6. **UGC kuralları (1.2, 4.7.1, Play UGC):** Paylaşım özelliği (galeri, mod atölyesi) gelince süzme, şikâyet, kullanıcı engelleme, yaş sınırı ve içerik listesi zorunlu. K33/K47'ye girdi.
7. **Teknik iOS kuralları (değişmez):**
   - JIT yok: Luau JIT kapalı, ADR 0007.
   - .NET: Mono AOT ya da NativeAOT. `Reflection.Emit` ve çalışma anında kod üretimi yok. Avalonia ve `Dock` için kırpma ayarı yapılır. Newtonsoft (Dock yerleşim kaydı) AOT'ta doğrulanır.
   - Rust kütüphanesi statik bağlanır (xcframework, `__Internal`; ADR 0003).
   - Tek süreç (ADR 0003).
   - Sahne görünümü `CAMetalLayer` (ADR 0008).

## 4. Riskler ve doğrulama

- **Apple yorumu değişebilir:** 4.7 2024–2025'te genişledi, ileride Luau/WASM'ı da kapsayabilir ya da daraltabilir. Her yıl kılavuz değişiklik notu okunur. 1. madde tek bir derleme bayrağıyla açılıp kapanır, motor mimarisi değişmez.
- **Yazılı soru listesi** (ilk iOS gönderiminden önce, Faz 4):
  - indirilen betikli hikâye,
  - editörde dış proje,
  - WASM eklentisi.
- **K8 denemesi:** iPhone yok. Yorumlayıcı hızı Honor ve Linux'ta ölçülür (Pulley ve wasmi). iOS sayısı Mac/bulut gelince (Faz 4).

## 5. Kararlar (Chaple, 2026-12-05)

- ✅ 1. madde: iOS'ta sonradan inen içerik yalnız veri; betikler uygulama paketinde.
- ✅ 2. madde: basit `when` koşulları ve değişken işlemleri motorun Rust değerlendiricisiyle (yazım aynı, K1 bozulmaz).
- Kalan: Faz 4'te Apple'a yazılı soru listesi (§4).
