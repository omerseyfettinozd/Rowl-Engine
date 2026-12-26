# Karakterler

{{Panel.Characters}} panelinde karakterin adını, rengini ve resimlerini bir kez belirlersin; her sahnede aynı kalır.

## Karakter yapmak

1. {{Character.New}} düğmesine bas ya da panele bir resim bırak.
2. Adını ve ad rengini yaz. Oyuncu bunları konuşma kutusunda görür.
3. Resimlerini ekle. Her resim bir katmandır; katmanlar üst üste durur: gövde, saç, gözler, ağız.

## İfadeler

Bir ifade, hangi katmanın nasıl değiştiğidir. {{Character.NewExpression}} de, sonra katmanlardan birine o ifade için başka resim ver ya da onu gizle. Dokunmadığın katmanlar her zamanki gibi kalır.

Yazarken satırda `/` ile ifadeyi seç; o satırda yüzü değişir ve değiştirene kadar öyle kalır.

## Canlı durması

- **Ağız kareleri** karakter konuşurken döner, **göz kırpma kareleri** arada bir oynar.
- Konuşan karakter öne çıkar, ötekiler geri çekilir: {{Character.Speaking}} ve {{Character.Quiet}} bölümlerinde büyüklük, opaklık ve renk ayarlanır.
- Sallanma, boşta dururken hafif bir hareket verir.

## Sahneye koymak

Karakteri panelden sahneye sürükle ya da menüsünden {{Character.ToScene}} de. Sahnede yerini, geliş ve gidiş biçimini nesnenin kendisinde ayarlarsın.
