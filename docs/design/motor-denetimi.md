# Motor denetimi: her işlev bizzat denendi mi?

31 Aralık 2026. Chaple'ın isteği: demo oyuna geçmeden önce motorda olması gereken her işlevin gerçekten çalıştığını, daha önce denenmemişse elle deneyerek görmek. Denemeler gerçek pencerede fare ve klavyeyle yapıldı; test projesi, örnek oyun (*Sessiz Frekans*) ve editörden çıkarılan paketler kullanıldı.

## Bulunan ve düzeltilen hatalar

| Hata | Etkisi |
|---|---|
| Android 9'da arka plana geçen oyun bunu ancak geri dönünce öğreniyordu | Ses arkada sürerdi, o ana kadarki oyun kaydedilmezdi, telefon oyunu kapatınca yalancı "çöktü" uyarısı çıkardı |
| Otomatik kayıt yalnız düzgün çıkışta yazılıyordu | Çökmede ya da elektrik kesilince son elle kayıttan beri her şey giderdi. Artık seçim gelince ya da dakikada bir kaydeder |
| Android'de gezinme çubuğu açık kalıyordu | Oyun ekranın bir şeridini kaybediyordu |
| Başka sürümden kalma oynatıcıyla oyun çıkarılıyordu | Yağmur gibi yeni özellikler oyunda sessizce eksik kalıyordu |
| Sahne önizlemesi başka sahneye giden seçenekleri göstermiyordu | Yazar seçeneklerini eksik görüyordu |
| Linux'ta `~/.config` ya da `Belgeler` klasörü henüz yoksa editör yanlış yere yazıyordu | Ayarlar, editörün başlatıldığı klasöre düşüyordu |
| Duraklatma menüsünde "Çıkış" kesiliyordu | Son düğme yarım görünüyordu |
| Projeden çıkınca kartının resmi yenilenmiyordu | Ana sayfada eski resim kalıyordu |
| Yazı kutusu ve kaydırma çubuğu menüleri İngilizceydi | Türkçe editörde Cut / Copy / Paste |
| Tek seçenekli "+" gereksiz menü açıyordu | Fazladan bir tık |
| Ekran kartını kullanamayan tarayıcıda "Oyun durdu" deniyordu | Oyuncu sebebi öğrenemiyordu |
| `zbus` ve `zvariant` güvenlik duyuruları | RUSTSEC-2026-0724, 0740, 0741 |

## Elle denenenler

**Oyuncu:** başlık, ayarlar, dil değiştirme, tuş değiştirme, kaydet / yükle / hızlı kayıt, devam et, geri adım, geçmiş, otomatik, atla, duraklat, telefon mesajlaşması, tıklanabilir alanlar, kamera, çanta ve eşya kullanma, radyo mini oyunu, süreli seçim, başarım, bir sona varma, bölümler, sonlar, galeri, müzik odası, modlar ekranı, çökme bildirimi.

**Editör:** ana sayfa, şablonlar, dersler (ilk ders, 2. adıma kadar), Yaz, Akış, Sahne, Karakterler, Ses, Animasyon, Ekranlar, Çeviri, değişkenler, blok betik, koşullar, ara sahne videosu, yağmur, tıklanabilir alan, müzik ekleme, eşya, başarım, mesajlaşma, son, sorunlar, geçmiş, adlı an, deneme ve vazgeçme, geri al / yinele, birlikte çalışma (iki yazar), ortak projeyi açma, mod yapma, eklenti, açık tema, kısayollar.

**Çıkarılan oyun:**

| Yer | Sonuç |
|---|---|
| Linux | Oynandı; 9 KB'lık güncelleme dosyası 0.1.0'ı 0.2.0 yaptı, kayıt durdu |
| Windows (Wine) | Kuruldu, oynandı, güncellendi, kaldırıldı; kayıtlar kaldı |
| Web | Chrome ve Firefox'ta oynandı; sayfa yenilenince kayıt durdu |
| Android 9 ve 16 (emülatör) | Oynandı; arka planda öldürülünce kaldığı yerden sürdü; müzik arkada sustu, dönünce sürdü |
| Google Play paketi (AAB) | Çıktı; imzası ve yapısı doğrulandı (`jarsigner`, `bundletool validate`), Play'e yüklenmedi |
| Mod | Editörde yapıldı, Linux'ta oyunla açıldı |

## Elle denenmeyenler

- **Yalnız testle doğrulanan:** MP4'ü çevirerek ekleme, varlığı sahneye sürükleme. Yalıtılmış oturumda sistemin dosya penceresi ve sürükleme kullanılamadı.
- **Oyun kolu ve ekran okuyucu:** aygıtla denenmedi. Ekran okuyucunun okuduğu ağaca bakıldı.
- **Elde olmayanlar:** gerçek Windows, macOS, iOS, bu denetimde gerçek telefon, mağazalara yükleme.

## Bilinen küçük eksikler

- Adı değişen eşyanın koşullarda kullanılan adı eski kalır (`yeni_esya_2`).
- Güncelleme dosyasıyla yenilenen Windows oyununun kaldırma penceresi ilk kurulan sürümü yazar.
