# Ekranlar ve stiller

Oyuncunun gördüğü her ekran senindir: başlık, duraklatma, kayıtlar, ayarlar, konuşma kutusu. Dokunmadığın ekran hazır hâliyle çalışır.

## Stil: kutunun görünüşü

Yalnız konuşma kutusunun ve seçeneklerin rengini, yazı tipini, yerini değiştireceksen **Stiller** yeter. Hazır bir görünüşten başla, sonra **Bütün oyunda kullan** ya da **Bu sahnede kullan** de.

## Ekranı değiştirmek

1. **Ekranlar** panelinde ekranı seç ve **Değiştirmeye başla** de. Ekranın bir kopyası projene gelir.
2. Parçaları sürükle, sırala, yenisini ekle. Görünüşü **Denetçi** panelinde.
3. **Durumlar** ile ekranı başka durumda gör: kayıt yokken, seçenek kilitliyken.
4. Beğenmezsen menüden **Hazır haline dön**.

**Oyundan çıkar** dersen o ekran oyunda hiç çıkmaz. **Yeni ekran** ile kendi ekranını yapar, bir düğmeye **Başka ekran açar** işini vererek açarsın.

## Yazıda değer göstermek

Ekrandaki yazıya `{var_para}` yazarsan değişkenin değeri görünür: değişkenin adının başına `var_` gelir. `{word_start}` ise oyuncunun dilindeki hazır sözdür.

**Gösterge** parçası bir değeri çubukla gösterir: sevgi, can, kalan süre.

## Oyunun tuşları

Oyuncu tuşları **Tuşlar** ekranından değiştirebilir. Başlangıçtaki tuşları sen seçmek istersen `project.rowl.json` dosyasında `settings` içine yaz: klavye için `"key_history": "KeyL F1"`, kumanda için `"pad_history": "GamepadSelect"`. İşler `advance`, `back`, `skip_held`, `skip`, `auto`, `history`, `bag`, `pause`, `quick_save`, `quick_load` ve `fullscreen`. Boş metin işi tuşsuz bırakır.

## Her ekrana sığsın

Ekranı **Oyun** panelinde telefon, tablet ve geniş ekran biçiminde dene. Boyutları piksel yerine yüzde verirsen her cihaza uyar. Oyuncu yazıyı iki katına büyütebilir; kutulara sabit yükseklik verme.

Bütün parçalar ve işler: [Ekran parçaları](ref-screens.md).
