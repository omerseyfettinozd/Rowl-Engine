# Oyun açılmıyorsa

- **Hiç açılmıyor.** Zip'ten çıkardığından ve bütün dosyaların aynı klasörde olduğundan emin ol. Ekran kartı sürücünü güncelle.
- **Birden kapandı.** Oyunu yeniden aç. Bunu fark eder ve bir rapor gösterir: {{player:report}}. Raporu oyunun yapımcısına gönderebilirsin; kendiliğinden hiçbir yere gitmez.
- **Modlardan sonra açılmıyor.** Bir sonraki açılışta eklediğin modlar kapatılır. {{player:mods}} ekranından tek tek açarak hangisi olduğunu bul. Bilgisayarda oyunu `--no-mods` ile de başlatabilirsin.
- **Ses yok.** {{player:preferences}} ekranında ses düzeylerine, sonra cihazın kendi sesine bak.
- **Kayıt açılmıyor.** Bozuk ya da oyunun daha yeni sürümünden olan kayıt nedenini söyler. Ötekiler etkilenmez.

## Komut satırı

| Seçenek | Ne yapar |
|---|---|
| `--window` | Pencerede açar |
| `--no-mods` | Eklediğin modlar olmadan açar |
| `--mod dosya` | Bir modla açar |
| `--install`, `--uninstall` | Linux'ta uygulama menüsüne ekler, çıkarır |
