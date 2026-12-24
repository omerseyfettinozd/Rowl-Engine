# Faz 5: modlar, ek paketler, birlikte çalışma

- **Durum:** sürüyor (Faz 4 2026-12-24'te bitti).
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
4. **Modun değişkenleri** kendi ad alanındadır (`yazar.mod.ad`). Oyunun değişkenlerini okur ve değiştirir; kalıcı olanlar için `persistent_vars` izni gerekir.
5. **Eklenti (WASM) bir işlev kitaplığıdır:** betikten `rowl.call("işlev", …)` ile çağrılır. Dosya, ağ ve saat görmez. Aynı mod dosyasının içindedir.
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
