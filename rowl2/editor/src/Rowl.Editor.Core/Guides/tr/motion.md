# Animasyon

{{Panel.Motion}} paneli sahnenin zaman çizgisidir: sahne geçişi, kamera, nesnelerin gelişi ve kendi animasyonların alt alta durur.

## Hazır animasyonlar

Bir nesne seç, artı düğmesine bas ve hazırlardan birini al: {{Motion.Ready.float}}, {{Motion.Ready.breathe}}, {{Motion.Ready.sway}}, {{Motion.Ready.pulse}}, {{Motion.Ready.arrive}} ve ötekiler. Sonra değerlerini değiştirebilirsin.

## Kendi animasyonun

1. Nesneyi seç ve bir özellik ekle: yatay yer, dikey yer, ölçek, dönüş ya da opaklık.
2. Oynatma çizgisini bir ana getir ve {{Motion.AddKey}} de. Değerini yaz.
3. Başka bir ana ikinci ana kareyi koy. Arası kendiliğinden dolar.
4. {{Motion.Curve}} arasının nasıl geçeceğini belirler: yavaş başla, sek, yay gibi salın ya da kendi eğrini çiz.

Değerler nesnenin sahnedeki yerine göredir: yatay yer 0, nesnenin durduğu yerdir.

Animasyon bir kez oynar, baştan başlar ya da ileri geri gider.

## Kare kare resim

Bütün kareleri tek resimde duran bir çizimi oynatmak için {{Schema.Sprite}} bileşenindeki {{Schema.Sprite.Flipbook}} alanına kaç sütun ve satır olduğunu yaz.

## Oyuncu istemezse

Oyuncu hareketi azaltabilir. O zaman sarsıntı ve büyük kaymalar oynamaz, nesne doğrudan son yerinde görünür. Hikâyenin anlaşılması bir harekete bağlı olmasın.
