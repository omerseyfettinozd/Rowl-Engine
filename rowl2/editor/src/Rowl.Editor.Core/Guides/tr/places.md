# Tıklanabilir alanlar ve eşyalar

Oyuncu sahnede bir yere tıklayabilir, bir şey bulup taşıyabilir ve başka yerde kullanabilir. Kod gerekmez.

## Tıklanabilir alan

{{Panel.Scene}} panelinde artı düğmesinden {{Scene.NewSpot}} ekle, yerine götür ve boyutlandır. Denetçide:

- **Ad.** Oyuncu üstüne gelince görür; ekran okuyucu da bunu okur.
- **Gittiği yer.** Boş bırakırsan sahnenin kendi çıkışı kullanılır.
- **Koşul.** Tutmazsa alan gizlenir ya da kilitli görünür ve ipucunu söyler.
- **Görünme.** Üstüne gelince, her zaman ya da hiç. Hiç görünmeyen alanı da oyuncu ayarlardan gösterebilir.

Bir resmin kendisi tıklansın istiyorsan bileşeni doğrudan o resme ekle.

Sahnede hem seçim hem alan olabilir; oyuncu hangisini kullanırsa o yoldan gider. Yalnız alan varsa sahnenin son satırından sonra oyuncunun bir yer bulması beklenir.

## Eşya

{{Panel.Items}} paneline eşyanı ekle: adı, resmi, oyuncuya ne anlatıldığı ve koşullarda geçecek kısa adı. İlk eşyayla birlikte çantayı tutan `inventory` değişkeni de gelir.

Alanın eşyayla ilgili ayarları:

- **Burada bulunur.** Tıklayınca çantaya girer. Oyuncu onu taşırken alan görünmez.
- **Gereken eşya.** Oyuncu eşyayı çantadan alıp buraya götürmelidir. İstersen taşıması yetsin, istersen kullanınca bitsin.
- **Sahne sürer.** Tıklanınca başka sahneye gidilmez, oyuncu aramaya devam eder.

Koşullarda: `has(inventory, "anahtar")`.

## Çanta

Çanta düğmesi, oyunda en az bir eşya varsa kendiliğinden görünür. Çantanın ve düğmesinin görünüşünü {{Panel.Screens}} panelinden değiştirebilirsin.
