# Ses

Sesler {{Panel.Assets}} panelinde durur, {{Panel.Sound}} panelinde dinlenir ve ayarlanır.

## Türleri

| Tür | Ne zaman |
|---|---|
| {{Schema.Music}} | Aynı anda bir parça çalar. Yeni sahne başka müzik istemezse sürer. |
| {{Schema.Ambience}} | Yağmur, kalabalık, rüzgâr. İstediğin kadarı birlikte çalar; her birinin bir adı vardır ve sahneler arasında sürer. |
| {{Schema.Sound}} | Kapı, çan gibi bir kez duyulan efekt. |
| Seslendirme | Satırın kendi sesi. Satırı seçip denetçiden ver. |

Sahneye koymak için sesi {{Panel.Assets}} panelinden sahneye sürükle ve türünü seç. Bir müziği ya da ortam sesini susturmak için aynı bileşeni dosyasız koy; ortam sesinde aynı adı yaz.

## Karıştırıcı

{{Sound.Mixer}} oyunun başlangıç ses düzeylerini tutar; oyuncu bunları ayarlardan değiştirebilir. {{Sound.duck}} biri seslendirilen bir satır söylerken müziğin ne kadar kısılacağını belirler.

Gösterge kızarırsa ses taşıyor demektir ve cızırdar. O dosyanın ses düzeyini düşür.

## Süzgeçler

Müzik ve ortam sesi telefondan, su altından ya da mağaradan geliyormuş gibi duyulabilir.

## Dosya boyutu

Uzun müzik için Ogg Vorbis ya da Opus kullan; WAV on kat yer tutar. Uzun dosyalar parça parça okunur, belleği doldurmaz.
