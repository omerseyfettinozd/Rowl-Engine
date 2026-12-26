# Faz 5: modlar, ek paketler, birlikte çalışma

- **Durum:** işleri bitti (2026-12-26). Sıradaki: `faz6-baslangic.md`.
- **Bağlı:** `mod-api.md` (K33), `paket-guvenligi.md` (K34), ADR 0010 (K8), `ios-magaza-kisitlari.md` (K25), `motor-modulleri.md` §7, K28, K29.
- **Çıkış ölçütü:** içerik + betik + eklenti taşıyan örnek bir mod her platformda yüklenir; yazar bir ek paketi (DLC) editörden çıkarır, oyuncu kurar ve eski kaydı açılmaya devam eder.

## 1. Bugün ne var

| Hazır | Eksik |
|---|---|
| Katmanlı dosya düzeni (`rowl-vfs`), imzalı paket | Mod bildirimi ve çözücü yalnız denemede (`spikes/modapi`) |
| Proje katmanlı yüklenir (`ProjectSet::load_layers`) | Oyun yalnız tek katman açar |
| Betik kotası ve korumalı alan (`rowl-script`) | Mod başına VM, izinler |
| `project.rowl.json` → `mods` listesi | Hiçbir yer okumaz |
| Kayıt ve profil | Kayıt hangi modlarla yapıldığını bilmez |

## 2. Kararlar

1. **Mod, ek paket, güncelleme aynı biçimdir:** imzalı `.rowlmod`. Oyunun kendi anahtarıyla imzalıysa **ek paket**tir: soru sorulmadan açılır. Başka anahtarsa oyuncu ilk kurulumda onaylar; sonraki sürüm aynı anahtarla gelmek zorundadır.
2. **Nerede durur:** oyuncunun kurduğu modlar oyunun kayıt klasöründe `mods/<kimlik>.rowlmod`; yazarın oyunla verdikleri paketin içinde. Açık olanlar ve sıraları oyuncunun ayarıdır.
3. **Mod betiği sahne betiğiyle aynı dildedir:** `rowl.on("enter" | "line" | "choice" | "exit")`. Her çağrıda baştan başlar, belleği değişkenlerdir; böylece kayıt, geri alma ve bot olduğu gibi çalışır. Her modun kendi VM'i vardır (16 MiB, 5 ms).
4. **Modun değişkenleri** düz adlıdır; adı ya da kimliği oyunda olan değişken mod tarafından yeniden adlandırılamaz, türü ve kapsamı değiştirilemez (yalnız başlangıç değeri değişir). Mod, oyunun değişkenlerini okur ve değiştirir; kalıcı olanlar için `persistent_vars` izni gerekir.
   - Mod, oyunun bir betik **dosyasını** örtmez: sahneyi değiştirir ya da kendi betiğini getirir. Kendi VM'inde önce kendi dosyasına, sonra altındakilere bakar.
   - Kayıt göç betiği (`migrations/save/`) ertelendi: gerçek bir mod isteyince.
5. **Eklenti (WASM) bir işlev kitaplığıdır:** bildirimdeki `plugin` dosyası; betikten `rowl.call("işlev", …)` ile çağrılır. Dosya, ağ, saat ve hikâye görmez. İki çağrı arasında her şeyi unutur (kayıt ve geri alma aynı sonucu verir). Sınır: 16 MiB, 20 milyon adım, 1 MiB girdi/çıktı. Sözleşme `rowl-wasm/src/lib.rs` başında.
6. **iOS:** sonradan kurulan mod yalnız içerik taşır; betikli olan kapalı kalır ve nedeni yazılır. **Web:** yalnız yazarın oyunla verdiği modlar.
7. **Editörde mod projesi:** temel oyun salt okunur alt katman, mod üst katmandır. Yazar aynı panellerle çalışır.

## 3. İşler

| İş | Ne | Bitti sayılır |
|---|---|---|
| 115 | `rowl-mods`: bildirim, çözücü, üstüne yazma raporu, kayıt karşılaştırması | Denemedeki 15 durum ve 1000 mod sınamada; bozuk bildirim çökertmez |
| 116 | Oyun mod katmanlarıyla açılır | Mod bir sahneyi, resmi ve çeviriyi değiştirir, yenisini ekler; kayıt modları bilir, mod gidince yine açılır |
| 117 | Mod betiği | Kendi VM'i, izinleri, kotası; bozuk mod oyunu ve öbür modu durdurmaz |
| 118 | WASM eklenti (`rowl-wasm`) | Betik eklentiyi çağırır; sonsuz döngü ve bellek aşımı temiz hata verir; Linux, Android, web, Wine |
| 119 | Oyuncuda modlar: kurma, onay, aç/kapa, sıra, sorunlar | Modlar ekranı (yazar değiştirebilir); masaüstünde sürükle-bırak ve komut satırı, Android'de dosyayı oyunla açma |
| 120 | Ek paket (DLC) | Aynı anahtarla imzalı paket sorusuz açılır; hikâye paketin varlığını koşulda sorar |
| 121 | Editörde mod ve ek paket projesi | Kendi oyunundan ya da başkasının paketinden mod başlatır, oynatır, `.rowlmod` çıkarır |
| 122 | API yüzeyi | `api/rowl-api.json`, kapıda fark denetimi; editör yardımı buradan beslenir |
| 123 | Editör eklentileri | Masaüstünde harici panel ve komut (`.dll`), kapatılabilir; bozuk eklenti editörü açılmaz etmez |
| 124 | Birlikte çalışma: Gönder / Al | Git bilmeyen yazar projeyi ortak depoya gönderir, alır; çakışmada iki hâl yan yana |
| 125 | Örnek mod, bot, her platformda deneme | Çıkış ölçütü |

## 4. İlerleme

| İş | Commit | Ne oldu |
|---|---|---|
| 115 | `51b9a3a` | Bildirim, çözücü, üstüne yazma raporu, kayıt karşılaştırması |
| 116–118 | `4367115` | Oyun mod katmanlarıyla açılır (sahne, resim, çeviri, yazı tipi, kayıt); her modun kendi Luau VM'i, izni ve kotası; `rowl.call` ile WASM eklentisi (wasmi 2.0.6). Helium h106 denetimi: çözücüde kapalı modun çakışması, döngüyü bekleyen mod ve değişken kapsamı kaçağı düzeltildi. Web, Android ve Wine'da eklenti denemesi 125'te |
| 119 | `2c0ac14` | `Shelf`: oyuncunun modları kayıt klasöründe `mods/`; aynı imza sorusuz, başka imza onayla; aç/kapa, sıra, silme, oyun modlarla açılamazsa eklenenler kapanır; iOS'ta betikli mod kurulmaz; `only_own_mods` ile yazar başkasının modunu kapatır. Ekranlar `mods`, `mod_ask`, `mod_remove` (yazar değiştirebilir); kayıt eksik modu söyler. Masaüstünde sürükle-bırak ve `--mod`/`--no-mods`, Android'de dosyayı oyunla açma. Bir modun betikleri artık yalnız kendisini, bildirdiği bağımlılıkları ve oyunu görür. Linux'ta ve Android emülatöründe denendi. Helium h107–h108 bulguları işlendi |
| 120–121 | `adc6d13` | Hikâye `installed_mods` ile ek paketi sorar. Editörde mod projesi, oyunun çalışan kopyasıdır (`mod.rowl.json` + `base.rowl.json`): ana ekrandan kendi oyunundan ya da bir `game.rowlpkg` dosyasından başlar, bütün paneller aynen çalışır, Dışa aktar paneli oyundan farkı gösterir ve yalnız farkı imzalı `.rowlmod` yapar. Bildirim geri alınabilir komutlarla yazılır, hataları Sorunlar'da görünür. Yazar `only_own_mods` ile başkalarının mod yapmasını kapatabilir |
| 122 | `5638837` | `api/rowl-api.json` ve `api/rowl.d.luau` motordan yazılır; motor değişip dosya değişmezse kapı kırmızıdır. `released.json` konunca sürüm sayıları da denetlenir. Kod editörü işlevlerin imzasını gösterir |
| 123 | `703fe72` | Ayarlar → Eklentiler: `.rowlplugin` dosyası güven sorusundan sonra eklenir, kapatılır, silinir. Eklenti panel ve komut getirir (`IEditorPlugin`); hatası yalnız kendisini durdurur, editörün açılışını bozan eklenti sonraki açılışta kapalıdır. `--plugin`, `--no-plugins`. Rehber ve örnek: `rowl2/editor/plugins/` |
| 124 | `1dbd078`, `c47d6c7` | **Birlikte** paneli: ortak yer bir depo adresi (GitHub, GitLab, Codeberg, kendi sunucusu) ya da ortak klasördür. Yazar önce kimin ne gönderdiğini görür, **Al** hepsini tek adımda geri alınabilir getirir, **Gönder** önce alır sonra gönderir. Aynı sahnenin ayrı alanlarını, nesnelerini ve satırlarını değiştirenler birbirini bozmaz; aynı şeyi değiştirdilerse önceki, benimki ve onunki yan yana sorulur (resimde küçük görüntü, metinde "kendim yazayım"). Ana ekranda "Ortak projeyi aç". Erişim belirteci yalnız kendi sunucusuna gider, `share.json`da (0600) durur, silinebilir. Motor `rowl-share` (libgit2, lisans istisnası `faz0-yol-haritasi.md` kural 4) ve `rowl-online` (HTTPS). Helium ve Neon denetledi: yönlendirmede belirteç sızması, eski kararın yeni çakışmaya uygulanması, yok sayılan klasörün silinmiş sayılması, kopya kimlikli sahne ve sıralama kaybı düzeltildi. Gerçek GitHub, GitLab ve Codeberg'e bağlantı Linux ve Wine'da, GitHub'a bağlantı Android emülatöründe denendi; emülatörden yerel git sunucusuna gönderme ve oradan alma çalıştı; belirteçle gerçek bir sunucuya gönderme denenmedi (yerel git sunucusuyla sınanır) |
| 125 | `6627763` | `rowl2/samples/lighthouse` (oyun) ve `rowl2/samples/signal` (mod: seçenek, iki sahne, resim, İngilizce, betik, Rust'tan WASM eklentisi). Editör yolundan denetimlerle ek paket olarak çıkar; eski kayıt modla ve mod silinince sürer; bot modlu ve modsuz sorunsuz. Yayın oyuncularıyla denendi: Linux ve Wine'da `--mod` ile kurma, Android 16 emülatöründe dosyayı oyunla açma, web'de (Firefox, Chrome) oyunun içindeki mod; hepsinde eklentinin Mors metni aynı. Kapı eklentiyi kaynağından yeniden derleyip bayt bayt karşılaştırır. Denenmedi: gerçek Windows, Apple |
