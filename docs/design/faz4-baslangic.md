# Faz 4: çıktı ve platformlar

- **Durum:** sırada (Faz 3 2026-12-24'te bitti).
- **Hedef:** Yazar oyununu tek ekrandan her sisteme çıkarsın; oyuncu kolayca kursun, güncellesin, bozulursa neden bozulduğu anlaşılsın.
- **Ölçüt:** `ozellik-envanteri.md` içindeki Faz 4 satırları (OY-38, 39, 69, 70, 71; VP-03, 13–19; ED-34; PL-01–06; GT-09).
- **Dayandığı belgeler:** `derleme-dagitim.md` (K20), K38 (platform hizmetleri), K39 (güncelleme), `paket-guvenligi.md` (K34), `ek-icerik.md`.

## 1. Bugün ne var (iş 100, 101)

Dışa aktarma ekranı; Linux, Windows ve Android çıktısı; imzalı paket ve APK; denetim botu; lisans dosyası; telefondan çıkarma. iOS uygulaması boş iskelet (web, iş 104–105 ile yapıldı).

## 2. Bu bilgisayarda ne kanıtlanabilir

| Sistem | Kanıt | Yapılamayan |
|---|---|---|
| Linux | Gerçek pencere | — |
| Windows | Çapraz derleme + Wine | Gerçek Windows (Chaple: beklenmez) |
| Android | Emülatör | Mağaza yüklemesi; gerçek telefon gerekirse bildirim atılır |
| Web | Chrome ve Firefox | Safari |
| macOS, iOS | Yalnız "derleniyor" denetimi | Paket ve imza: Apple bilgisayarı ve hesabı yok |

Kanıtlanamayan hiçbir şey "çalışıyor" diye yazılmaz.

## 3. İşler

| İş | Ne | Bitti sayılır |
|---|---|---|
| 104 | Web oyuncusu | **Bitti.** Örnek proje Chrome ve Firefox'ta baştan sona oynanır; ses, dokunma ve kayıt çalışır |
| 105 | Web çıktısı | **Bitti.** Editör tek zip verir; içindekiler herhangi bir sunucuda açılır |
| 106 | Oyunun çökme kaydı ve sorun çıktısı | Çöken oyun yanında okunur bir dosya bırakır; oyuncu tek düğmeyle paylaşabilir |
| 107 | Oyun kumandası, tam ekran ve komut satırı denetimi | Envanterdeki satırlar sınamalı |
| 108 | Kurulum: Linux ve Windows | Linux'ta menü kaydı; Windows'ta kurucu Wine'da kurar ve kaldırır |
| 109 | Google Play paketi (AAB) | `bundletool` doğrular, emülatörde kurulur |
| 110 | Oyun güncellemesi (K39) | Fark paketi uygulanır; bozuk paket reddedilir; eski kayıt açılır |
| 111 | Editörün kendi paketi ve güncellenmesi | İki yuvalı kurulum; bozuk güncellemede eski sürüm açılır |
| 112 | Platform hizmetleri arayüzü (K38) | Yerel başarım ortak arayüzden geçer; mağaza bağlantısı sonradan takılır |
| 113 | macOS ve iOS hazırlığı | Paket yapısı ve betikler hazır; "denenmedi" diye işaretli |
| 114 | Eşitlik turu | Envanterin Faz 4 satırları |

**Faz 4 dışında:** reklam ve satın alma (K53, ilk yayında yok), hesap ve sunucu (K58), mod dağıtımı (Faz 5).

## 4. İlerleme

| İş | Commit | Ne oldu |
|---|---|---|
