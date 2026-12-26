# Ekstralar

Oyuncunun kazanıp sakladığı şeyler. Hepsi oyuncunun kendi bilgisinde durur: kayıt silinse de, yeni oyun başlasa da kalır. Düğmeleri yalnız oyunda böyle bir şey varsa görünür.

| Panel | Ne | Koşul yazmazsan |
|---|---|---|
| {{Panel.Achievements}} | Koşulu tutunca bir kart gösterilir | Hiç kazanılmaz; koşul ya da sayılan bir şey gerekir |
| {{Panel.Gallery}} | Yeniden bakılacak resimler | Resim hikâyede görülünce açılır |
| {{Panel.MusicRoom}} | Yeniden dinlenecek müzikler | Parça hikâyede duyulunca açılır |
| {{Panel.Endings}} | Toplanan sonlar | Son, sahnesine gelinince açılır |

Galeri, müzik odası ve sonlar panelinde artı düğmesi, hikâyede olup daha eklenmemiş olanları önerir.

## Başarım

Koşul yaz ya da bir şeyi say. Sayılan şey `para`, `#sonlar` gibi bir değerdir; hedefine ulaşınca başarım kazanılır ve oyuncu ne kadar kaldığını görür. Gizli başarımın adı kazanılana kadar yazmaz.

## Bölüm seçme

{{Panel.Scenes}} panelinde bir bölüme tıkla ve {{Extra.Selectable}} kutusunu işaretle. Oyuncu o bölüme bir kez varınca listeden yeniden izleyebilir ya da oradan yeni oyun başlatabilir. Oradan başlayan oyunun değişkenlerini aynı yerde verirsin, örneğin `para = 5`.

Yeniden izlemek oyuncunun süren oyununu değiştirmez.
