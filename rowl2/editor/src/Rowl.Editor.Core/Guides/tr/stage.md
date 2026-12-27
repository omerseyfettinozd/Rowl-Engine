# Sahneyi kurmak

{{Panel.Scene}} paneli sahneyi oyuncunun göreceği gibi gösterir. Resim, karakter, konuşma kutusu ve seçimler birer nesnedir.

## Nesne eklemek

Artı düğmesine bas ya da dosyayı sahneye bırak. Bilgisayarından sürüklediğin dosya önce projeye kopyalanır. Tanınan biçimler:

- Resim: PNG, JPEG, WebP
- Video: MP4, MOV, MKV, WebM, GIF ve ötekiler, bkz. [Video](video.md)
- Ses: Ogg Vorbis, Opus, MP3, WAV, FLAC
- Yazı tipi: TTF, OTF, TTC

Arka plan için resmi seç ve menüsünden {{Scene.Fill}}, sonra {{Scene.Back}} de. Bütün ekranı kaplayan resim yanlışlıkla kaymasın diye yalnız Alt ile sürüklenir.

## Taşımak, boyutlandırmak, döndürmek

- Sürükle. Köşeden çekince boyutlandırılır, köşenin biraz dışından çekince döner. Kenarlara ve ortaya gelince hizalanır.
- Ok tuşları azar azar kaydırır.
- Shift ya da Ctrl ile tıklayarak, boş yerden kutu çizerek ya da {{key:select-all}} ile birden çok nesne seç. Hepsi birlikte taşınır, boyutlandırılır, hizalanır.
- Tekerlek yakınlaştırır, orta ya da sağ tuşla sürüklemek kaydırır. Telefonda iki parmak kullan. {{key:fit}} bütününü gösterir.

## Nesneler paneli

{{Panel.Objects}} açık sahnedeki her şeyi listeler; üstte duran önde görünür. Gözle gizler, kilitle yanlışlıkla seçilmesini önlersin. Bir nesneyi başka bir nesnenin üstüne bırakırsan ona bağlanır ve onunla birlikte hareket eder.

## Denetçi ve bileşenler

{{Panel.Inspector}} seçtiğin şeyin bütün ayarlarını gösterir. Nesneye yeni bir yetenek vermek için {{Inspector.AddComponent}}: ses, betik, animasyon, tıklanabilir alan. Hepsinin alanları: [Bileşenler](ref-components.md).

## Kamera ve geçiş

Sahnenin boş yerine tıkla ve kamera ya da sahne geçişi ekle.

- **Kamera** kaydırır, yakınlaştırır, döndürür ve sarsar.
- **Geçiş** önceki sahneden buna nasıl gelindiğini söyler: belirme, silinme, itme ve ötekiler. Renk tonu ve kenar karartma da buradadır.

Hareketleri zaman çizgisinde görmek için: [Animasyon](motion.md).
