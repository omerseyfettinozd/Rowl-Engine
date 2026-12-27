# Video

Hazır bir video ara sahne, hareketli arka plan ya da saydam karakter olabilir. Dosyayı sahneye bırak ya da {{Panel.Assets}} panelinden ekle.

## Hangi dosyalar

MP4, MOV, MKV, WebM, AVI ve GIF. Editör dosyayı bütün cihazların oynatabildiği biçime (WebM içinde AV1 ve Opus) çevirir. Bunun için bilgisayarında ücretsiz `ffmpeg` programı kurulu olmalı. Dosya zaten o biçimdeyse olduğu gibi alınır; telefondaki editör yalnız bunları alır.

Çevrilen videonun uzun kenarı en çok 1920 piksel, hızı saniyede en çok 60 karedir.

## Ara sahne

{{Panel.Assets}} panelinde videonun menüsünden {{Assets.ToScene}}, sonra {{Assets.AsCutscene}} de. Video ekranı doldurur, sesiyle oynar ve bitince hikâye ilerler. Nesnedeki {{Schema.Video}} bileşeninde:

- {{Schema.Video.End}}: hikâye ilerlesin ya da son karede kalsın.
- {{Schema.Video.Skip}}: kapatırsan oyuncu videoyu sonuna kadar izler.
- {{Schema.Video.Gain}}: ses düzeyi. Oyuncunun efekt sesi ayarı buna da uygulanır.
- {{Schema.Video.Loop}}: bitince baştan başlar; hikâye onu beklemez.

Aynı sahneye konuşma da koyabilirsin; satırlar video oynarken okunur.

## Hareketli resim

Resim konan her yere video da konabilir: {{Schema.Sprite}} bileşenine, karakterin katmanına, ekranlara. {{Schema.Video}} bileşeni yoksa sessizdir ve döner. Döngünün belli olmaması için ilk ve son karesi birbirini tutmalı.

## Saydam video

Karakterin arkası görünsün istiyorsan videoyu saydam çıkar: ProRes 4444 (MOV), saydam WebM ya da GIF. Editör saydamlığı korur. Yeşil perdeyi çıkaran program silmeli.

## Bilmen gerekenler

- Oyuncu hareketi azalttıysa dönen videolar ilk karede durur. Ara sahneler yine oynar.
- Tarayıcıda videoyu tarayıcı açar. AV1 bilmeyen eski Safari'de ara sahne atlanır; önemli bilgiyi yalnız videoda verme.
- Eski telefonlarda büyük video takılabilir. Arka plan için 1280×720 ve 30 kare çoğu zaman yeter.
