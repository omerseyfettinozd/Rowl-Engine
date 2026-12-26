# Mod yapmak

Mod, bir oyuna eklenen ya da onda bir şeyi değiştiren tek bir `.rowlmod` dosyasıdır. Aynı editörle yapılır.

## Başlamak

- Kendi oyununa: ana ekranda projenin menüsünden **Mod ya da ek paket yap**.
- Başkasının oyununa: **Başka bir oyuna mod yap** de ve oyunun klasöründeki `game.rowlpkg` dosyasını seç.

Oyunun çalışan bir kopyası açılır. Ne istersen değiştir: sahne ekle, resim değiştir, çeviri yap. Bütün paneller her zamanki gibi çalışır.

Oyunun yapımcısı başkalarının modlarına izin vermediyse mod başlatılamaz.

## Çıkarmak

**Dışa aktar** paneli oyundan farkını gösterir. Dosyaya yalnız farklar girer; oyunun kendisi girmez.

- **Kimliği** `ada.gece` gibidir. Kayıtlar ve başka modlar onu bununla tanır; birilerine verdikten sonra değiştirme.
- **Sürüm** üç sayıdır. Kayıtları ya da senin moduna bağlı modları bozacak bir değişiklikte ilk sayıyı artır.
- **Önce gereken modlar** ve **Birlikte çalışmayan modlar** `ada.ortak ^1.0, ada.ek` biçiminde yazılır.

## Nasıl birleşir

- Sahne, ekran, karakter ve dosyalar bütün olarak değişir. İki mod aynı sahneyi değiştirirse sıradaki sonuncusu geçerlidir.
- Değişkenler, çeviriler, başarımlar, eşyalar, mesajlaşmalar, galeri, müzik odası ve sonlar tek tek eklenir; birbirini silmez.
- Oyunun genel ayarları değişmez: ilk sahne, çözünürlük.
- Oyundan silemezsin. Silmek istediğin sahneye giden yolu değiştir.

> Oyunun çok değişen bir sahnesini baştan yazmak yerine, ondan ayrılan yeni bir sahne ekle. Oyun güncellenince modun daha az bozulur.

## Ek paket

Kendi oyununa, kendi anahtarınla çıkardığın mod bir ek pakettir: oyuncuya sorulmadan açılır. Hikâye onun açık olup olmadığını sorabilir: `has(installed_mods, "ada.gece")`.

Paketi kimin aldığını Rowl denetlemez; satış mağazanın işidir.

## Kararlılık

Modların dayandığı her şey [Betik işlevleri](ref-scripts.md), [Bileşenler](ref-components.md) ve [Ekran parçaları](ref-screens.md) sayfalarındadır. Bu sayfalar motorun kendisinden üretilir. Burada yazmayan bir şeye dayanma; bir sonraki sürümde olmayabilir.

Çalışan bir örnek: motorun kaynağındaki `samples/signal`.
