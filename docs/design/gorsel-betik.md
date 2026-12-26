# K43: Görsel (blok) betik

- **Durum:** Kabul edildi (Chaple, 2026-12-06).
- **Tarih:** 2026-12-06
- **Ölçüm durumu:** Bu konuda henüz deneme ve performans ölçümü yapılmadı (**ölçülmedi**).

> **Gerçekleşen (iş 132, 2026-12-26), aşağıdaki taslağın önüne geçer:**
>
> - **Tek kaynak Luau metnidir.** `.blocks.json` dosyası, salt okunur `.luau` ve "Koda dönüştür" adımı yoktur (§4.3 ve §5'in yerine). Bloklar metinden okunur, metne geri yazılır. Bloğun anlatamadığı parça "kod" bloğu olarak harfi harfine kalır.
> - **Neden:** iki dosya zamanla ayrışır, git'te iki kez birleştirilir ve koda geçen yazar bloklara dönemez. Taslağın itirazı "keyfi Luau bloğa çevrilemez" idi; kod bloğu bunu çözer. Değişken adını değiştirme, geri alma, arama ve hata denetimi hazır haliyle çalışır.
> - **Güvence:** okunan ve yazılacak metnin derlenmiş hâli bayt bayt, yorumları sözcük sözcük karşılaştırılır. Tutmazsa bütün betik tek kod bloğu olarak gösterilir.
> - **Değişkenler** blokta adıyla durur, kimliğiyle değil: ad değişince metin zaten her yerde değişiyor.
> - **Açık sorular:** satır düzeni "Koşul → Eylem" (1), dosya sorusu düştü (3), `while` bloğu yok, "N kez" ve "her biri için" var (4).

## 1. Dayandığı kararlar

- **K43** (`docs/design/faz0-yol-haritasi.md`): Kod bilmeyen yazar için görsel (blok) betik ihtiyacı.
- **K27** (`docs/design/faz0-yol-haritasi.md`, karar 12 ve 24): Hedef kullanıcı önce kod bilmeyen yazardır; basit kipte yazar dili, ileri kipte bileşenler ve betikler sunulur.
- **K7** (`docs/adr/0007-betik.md`): Betik dili **Luau** (JIT kapalı); bloklar okunur Luau metni üretir, ayrı çalışma zamanı kurulmaz, `variables.json` türleri yuva türü ve `.d.luau` tanımı olur.
- **K25** (`docs/design/ios-magaza-kisitlari.md`): iOS App Store kuralları gereği tüm Luau betikleri uygulama paketinde bulunur; sonradan inen içerik yalnız veri olabilir; basit `when` koşulları ve değişken işlemleri motorun Rust değerlendiricisiyle çalışır.
- **K37** (`docs/design/ajan-test-altyapisi.md`): `rowl-story` koşul değerlendiricisi hem oyun hem `rowl-storybot` tarafından aynı kodla kullanılır; Luau ile 60 000 ifadede sıfır fark doğrulanmıştır.
- **K36** (`docs/design/editor-cekirdegi.md`): Her düzenleme `ICommandBus` komut yolundan geçer ve kalıcı geçmişe (`.rowl/history/`) atomik yazılır; mantık çekirdeği `rowl-editor-core` içindedir.
- **K10** (`docs/design/editor-modulleri.md`): `Rowl.Editor.Core` Avalonia'dan bağımsızdır; Betik ve Blok Editörü paneli çekirdek servisleriyle konuşur (`§9` soru 7).
- **K41** (`docs/adr/0006-editor-arayuz-dili.md`) ve **K12** (`docs/design/faz0-yol-haritasi.md`): Editör C# / .NET 10 + Avalonia 12 ile yazılır; telefon ve tablette uyarlanır yerleşim ve dokunma hedefleri (en az 44 px) korunur.
- **K1** (`docs/design/veri-modeli.md`) ve **ADR 0001** (`docs/adr/0001-veri-bicimi.md`): Sahne → nesne → bileşen modeli, UUID v7 kimlikler, `variables.json`, `when` koşulları, `rowl.set_variables`, `rowl.script` ve 2 boşluklu JSON biçimi.
- **K31, K32, K33, K34** (`docs/design/kod-duzeni.md`, `docs/design/motor-modulleri.md`, `docs/design/mod-api.md`, `docs/design/paket-guvenligi.md`): `rowl2/` katman düzeni, `ScriptApiDesc`, korumalı alan sınırları (yalnız kaynak metin, 5 ms süre ve bellek kotası).
- **K26** (`docs/design/butceler.md`): Koşul değerlendirme ve geri çağrı bütçeleri.

## 2. Eski motorda bugün ne var

- **Görsel blok editörü yok:** Yalnız `README.md` (satır 230) ve `README.tr.md` (satır 230) yol haritasında "Scratch tarzı blok birleştirme" olarak anılmıştır; kod karşılığı yoktur (`docs/design/ozellik-envanteri.md` HK-19).
- **Metin tabanlı Lua editörü var:** `editor/Views/Panels/LuaEditorView.axaml.cs`, `editor/ViewModels/LuaEditorViewModel.cs` ve `editor/Services/Scripting/LuaScriptWorkspace.cs` yalnız `.lua` dosyalarını söz dizimi renklendirmesiyle düzenler (`ozellik-envanteri.md` ED-27).
- **Betik ve koşul bileşenleri:**
  - `editor/ViewModels/Components/ScriptComponentViewModel.cs` (`script` bileşeni: dosya yolu ve satır içi Lua kodu metni).
  - `editor/ViewModels/Components/ConditionComponentViewModel.cs` (`condition` bileşeni: metin koşul ifadesi ve başarısızlık hedefi; `engine/src/core/engine.cpp` içinde bileşen döngüsünde işlenmez, `ozellik-envanteri.md` HK-04).
- **Çalışma zamanı:** `engine/src/core/engine.cpp` (satır 1365–1432), `engine/src/scripting/lua_sandbox.cpp` ve `engine/src/scripting/lua_condition_purity.cpp` seçenek koşullarını ve düğüm betiklerini Lua 5.4 korumalı alanında (`rowl.var_get` / `rowl.var_set`) çalıştırır.

## 3. Seçenekler ve öneri

| Ölçüt | A: Luau'ya derlenen blok editörü (**öneri**) | B: Yalnız düğüm grafiği | C: Yok (yalnız metin Luau) |
|---|---|---|---|
| Kod bilmeyen yazar (K27) | Yüksek; bloklarla hatasız mantık kurar | Orta; koşul ve hesapta yine metin kod ister | Düşük; sözdizimi bilmeyen yazar tıkanır |
| Düğüm grafiği okunurluğu | Temiz; hesap ve olay düğüm grafiğini şişirmez | Bozulur; küçük hesaplar tuvale düğüm yığar | Temiz |
| Çalışma zamanı ve iOS (K25) | Ek VM yok; koşulda veri yolu, olayda Luau | Aynen | Aynen |
| Bakım ve öğrenme eğrisi | Orta; blok tuvali + üretici yazılır | Düşük | En düşük |
| Koda geçiş ("tavanı kaldırma") | Üretilen Luau görülür ve koda çevrilebilir | Yok | Zaten kod |

- **Önerilen seçenek:** **A — Luau'ya derlenen blok editörü** (koşul ve basit değişken işlemlerinde doğrudan K25 veri çıktısı üretecek şekilde).
- **Gerekçe:** Kod bilmeyen yazar (K27) sayaç artırma, envanter kontrolü, çoklu koşul ve sahne olaylarını yazım hatası yapmadan kurabilmelidir. Blokların ayrı bir yorumlayıcı yerine mevcut **Luau** ve **K1 veri modeline** derlenmesi motor tarafında yeni çalışma zamanı riski doğurmaz; korumalı alan ve kota (K34) otomatik korunur.

## 4. Önerilen tasarım

### 4.1 İki katmanlı blok çıktısı (K25 ve K37 uyumu)

Her blok kullanımı proje için zorunlu olarak `.luau` dosyası üretmez. Editör blokları iki katmana ayrılır:

1. **Veri katmanı blokları (betiksiz yol):**
   - **Değişken işlemleri:** `variables.json` değişkenlerine değer atama, artırma/azaltma, açıp kapama, listeye ekleme/çıkarma, sözlük anahtarı yazma. Doğrudan `rowl.set_variables` bileşeni verisi üretir.
   - **Koşul blokları:** Değişken okuma, sabitler, `== != < <= > >=`, `+ - * / %`, `..`, `and / or / not`, `#`, `has(liste, değer)`, `sözlük.anahtar`. Doğrudan `flow.next[].when` veya `rowl.choice.options[].when` metin ifadesi üretir.
   - **Avantajı:** Çıktı `rowl-story` içindeki Rust değerlendiricisinin (K25/K37) alt kümesinde kalır. Hikâye **yalnız veri** sayılır; iOS'ta sonradan indirilen içerik/galeri olarak dağıtılabilir (K25).
2. **Betik katmanı blokları (Luau yolu):**
   - **Olay başlıkları:** `Sahneye girince (on_enter)`, `Satırda (on_line)`, `Çıkışta (on_exit)`, `Olay gelince (rowl.on)`.
   - **Akış ve motor API'si:** Koşullu dallanma (`if/else`), döngü, yerel geçici değer ve `ScriptApiDesc` (`rowl-module`) üzerinden açılan motor komutları.
   - **Çıktısı:** Okunur `scripts/<ad>.luau` dosyası + sahnede `rowl.script` bağlantısı. Çalışma anında `rowl-script` Luau sanal makinesinde 5 ms sert sınırıyla çalışır (ADR 0007).
   - **Editör göstergesi:** Editör, blok tuvalinde anlık olarak *"Yalnız veri (iOS DLC uyumlu)"* veya *"Luau betiği üretir (paket içi)"* rozeti gösterir.

### 4.2 Blok → Luau üretimi nerede durur? (Rust ↔ C# sınırı)

- **Öneri:** Blok ağacı modeli, tür/şema doğrulama, K25 alt küme denetimi ve Luau/ifade üretimi **Rust tarafında (`rowl-editor-core`)**; blok paleti, sürükle-bırak tuvali ve görünüm **C# editörde (`Rowl.Editor.Core` + `Rowl.Editor.UI`)** yaşar.
- **Gerekçeler:**
  - **Tek gerçek kaynak:** `variables.json` türleri, `rowl-schema` alanları, `ScriptApiDesc` işlev tanımları ve K25 alt küme kuralları Rust'tadır; C#'ta ikinci bir tür/ifade denetleyicisi yazılmaz (`editor-modulleri.md` §3.3).
  - **K36 komut ve geçmiş bütünlüğü:** Blok değişikliği ile üretilen `.luau` veya `when` verisi `rowl-editor-core` içinde tek atomik komutta yazılır; MCP ajanları ve CLI araçları (K45) da C# arayüzüne gerek duymadan aynı doğrulama ve üretim yolunu kullanır.
  - **Test edilebilirlik:** Blok ağacı → Luau çıktısı eşlik ve altın testleri Rust'ta arayüz açmadan doğrudan koşar.

### 4.3 Gidiş-dönüş (Luau'dan bloğa geri) mümkün mü?

- **Karar önerisi:** Tam Luau kodundan bloklara geri dönüş (**desteklenmez**). Üretim **tek yönlüdür (Blok → Luau)**.
- **Neden:** Luau; kapalı kapsamlar (closure), metatable yapıları, serbest yerel işlevler ve çoklu dönüşler içeren tam bir dildir. Keyfi Luau kodunu görsel bloklara geri çevirmek kayıplıdır; el yazısı yorumları ve biçimi bozar, ayrıca karmaşık bir ayrıştırıcı bakım yükü getirir.
- **Pratik iş akışı:**
  - Blokla oluşturulan betik, yazarın düzenlediği `.blocks.json` dosyası ile üretilen salt okunur `.luau` dosyasını eşleştirir (üretilen dosyanın başında uyarı yorumu bulunur).
  - Yazar isterse panelde üretilen Luau'yu canlı yan görünümde izleyerek dili öğrenir.
  - Yazar ileri kod yazmak isterse **"Koda dönüştür"** düğmesiyle `.blocks.json` bağını koparıp normal `.luau` düzenlemeye geçer. Bu işlem K36 komutudur; yapıldığı anda `Ctrl+Z` ile geri alınabilir, ancak elle kod yazıldıktan sonra tekrar bloğa geri çevrilmez.
  - **Küçük istisna (koşul ifadesi):** `when` alanındaki metin K25 alt kümesi içindeyse editör açılışta bunu koşul bloklarına ayırabilir; alt küme dışı bir Luau ifadesi ise *"Gelişmiş Luau ifadesi"* tek bloğu olarak korunur.

### 4.4 Komut sistemi (K36) ve canlı yenileme

- Blok ekleme, silme, yuvaya takma, taşıma ve parametre değiştirme eylemleri `ICommandBus` üzerinden tek tip komut olarak gider.
- Sürükleme veya sayı/metin yazma adımları K36 birleştirme penceresinde toplanır; geri alma (`Ctrl+Z`) tek anlamlı adımda işler.
- Tek komut hem kaynak blok dosyasını hem üretilen çıktıyı (`scripts/<ad>.luau` veya sahne `when`/`set_variables` alanı) aynı `writes` kümesinde `.rowl/history/` deposuna yazar; çökmede kaynak ile üretilen kod hiçbir zaman ayrışmaz.
- Oyna modunda (K28/K36 §5b) blok düzenlenince yeni Luau/sahne verisi çalışan motora anında aktarılır.

### 4.5 iOS kuralı (K25: betik pakette)

- Bloktan Luau üretimi geliştirme ve dışa aktarma sırasında gerçekleşir; oyuncu sürümü `.blocks.json` dosyasını hiç görmez ve okumaz.
- Üretilen `.luau` dosyaları iOS mağaza derlemesinde mutlaka `.rowlpkg` uygulama paketinin içine konur (K25).
- Sonradan indirilen içerik veya topluluk hikâyesi yalnız veri katmanı bloklarıyla (`when` + `rowl.set_variables`) kurulduysa betiksiz kalır ve iOS'ta izinli olur; betik katmanı bloğu içeriyorsa iOS dışa aktarma denetleyicisi uyarı verir ve indirme paketi olarak işaretlemeyi engeller.

### 4.6 Rakip örneklerden alınan fikirler (kopya tasarım yok)

- **Scratch / Blockly:** Değerlerin yuvarlak/altıgen yuva şekilleriyle tür uyumu sağlaması (ör. sayı yuvasına yalnız sayı/değişken bloğunun oturması) sözdizimi hatasını önler; ancak serbest 2B fizik blokları ve ağır WebView tabanlı tuval gömme alınmaz.
- **GDevelop olay sistemi:** *"Koşul → Eylem"* satır düzeni, iç içe derin yapboz yığınlarına göre hem daha okunaklıdır hem tablet/dokunmatik ekranda daha kolay seçilir; görsel roman olay odaklı (`on_enter`, `on_line`, `on_choice`) olduğundan GDevelop'un her kare çalışan döngü mantığı alınmaz.
- **Naninovel:** Hikâye akış grafiği ve diyalog/seçim düzenlemesi sade yazar alanında kalır; blok betik her diyalog satırını sarmalamaz, yalnız mantık ve özel olay gereken sahnelerde açılır.

## 5. Veri modeli ve dosya biçimi etkisi (K1 uyumu)

- **Oyuncu veri modeline yeni bileşen eklenmez:** Çalışma zamanı mevcut `when`, `rowl.set_variables` ve `rowl.script` (`docs/design/veri-modeli.md` §5–§6) yapılarını kullanır.
- **Yeni editör kaynak dosyası:** `scripts/<ad>.blocks.json` (K1 §3'teki `scripts/` altında veya `.rowl-editor/` ile eşlenik proje kaynağında, pakete girmez).
  - Üst alanlar: `"format": "rowl.blocks/1"`, `"id": "<UUIDv7>"`, `"target_script": "scripts/<ad>.luau"`, `"blocks": [...]`.
  - Biçimlendirme ADR 0001 ile aynıdır: 2 boşluk girinti, kararlı anahtar sırası, git farkına (K29) uygun sade JSON.
- **Değişken kimliği:** Bloklar `variables.json` içindeki değişkeni adıyla değil **değişken UUID'siyle** tutar (`veri-modeli.md` §8). Yazar değişken adını değiştirince blok kırılmaz, üretilen Luau adı otomatik güncellenir.
- **Paketleme (`rowl-pack`):** `.blocks.json` dosyaları dışa aktarılan `.rowlpkg` paketine konulmaz; yalnız derlenmiş `.luau` ve sahne JSON'ları paketlenir.

## 6. Hangi fazda yapılır (faz haritası §10)

| Faz | Bu konuya düşen iş | Not |
|---|---|---|
| **Faz 1 — Çekirdek** | `rowl-story` koşul değerlendiricisi (K25/K37), `variables.json` türleri, `rowl.set_variables` şeması | Blokların veri katmanı hedefi hazır olur |
| **Faz 2 — Sistemler** | `rowl-script` Luau sanal makinesi, korumalı alan ve `ScriptApiDesc` (`rowl-api.json`) | Blokların Luau hedefi ve API kataloğu hazır olur |
| **Faz 3 — Editör** | `rowl-editor-core` blok ağacı + Luau/ifade üreticisi, C# blok editörü paneli (K10/K41), K36 komut bağlaması | Masaüstü ve tablette tam sürüm; telefonda yalnız koşul/değişken kurucu veya `DesktopTabletOnly` |
| **Faz 5 — Modlar** | Modların `ScriptApiDesc` ile yeni blok kategorileri açması (K33) | Başlangıçta yalnız yerleşik API blokları |
| **Faz 6 — Cila** | Hazır blok şablonları, öğretici örnekler (K40), gerçek yazar testiyle (K52) blok dili iyileştirmesi | — |

## 7. Açık sorular (Chaple'a) ve kalan listesi

### Açık sorular

1. **Arayüz biçimi:** İlk sürümde GDevelop benzeri *"Koşul → Eylem"* satır düzeni mi, yoksa Scratch benzeri tam yapboz blokları mı tercih edilsin (tablet dokunmatik kullanımı dahil)?
2. **Telefon editörü (Karar 3, K12):** Telefonda sade kipte görsel blok editörü tamamen gizlensin mi (`DesktopTabletOnly`), yoksa yalnız basit *"Koşul ve Değişken Ayarla"* sihirbazı mı sunulsun?
3. **`rowl.blocks/1` dosya konumu:** Blok kaynak dosyası `scripts/<ad>.blocks.json` yanında mı dursun (git iş birliğine açık), yoksa `.rowl-editor/blocks/` altında mı?
4. **Döngü blokları:** Kod bilmeyen yazar için sonsuz döngü tuzağını önlemek adına `while` bloğu hiç sunulmayıp yalnız sınırlı `N kez tekrarla` ve `listedeki her öğe için` döngüleri mi verilsin (Luau 5 ms sınırı yedek olarak yine kalır)?

### Kalan listesi

- **Blok → Luau üretici denemesi (`spikes/`):** Küçük bir blok ağacından hem K25 `when` ifadesi hem `rowl.set_variables` hem okunur `.luau` üreten ilk prototip (**ölçülmedi**).
- **Şemadan otomatik blok paleti:** `rowl2/api/rowl-api.json` ve `variables.json` değişince blok yuvalarının otomatik güncellenmesi sözleşmesi (Faz 3 öncesi).
- **Erişilebilirlik (K17):** Sürükle-bırak blok tuvalinin fare/dokunma yanında klavye ve ekran okuyucuyla (blok ekleme/taşıma kısayolları) kullanımı tasarımı.
- **Çeviri (K18):** Blok etiketlerinin ve hata mesajlarının TR/EN yerelleştirme kataloguna bağlanması (üretilen Luau içindeki tanımlayıcılar İngilizce, arayüzdeki blok metinleri yazarın dilinde).
