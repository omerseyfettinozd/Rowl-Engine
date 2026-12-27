# Yağmur, kar ve filtreler

Sahneye hava, toz ya da kıvılcım ekleyebilir, bütün sahneyi eski bir fotoğraf gibi gösterebilirsin. Hazır resim ya da video gerekmez.

## Yağmur ekle

Sahneye nesne eklerken {{Scene.NewParticles}} seç. Bütün resme yağmur yağar. Neyin yağacağını {{Schema.Particles}} bileşeninde {{Schema.Particles.Kind}} ile değiştir: kar, toz, yaprak, çiçek yaprağı, kıvılcım, duman, sis, kabarcık, yıldız.

Sonraki sahnede de yağsın istiyorsan nesneyi oraya kopyala. Aynı ayarlarla kesilmeden sürer.

## Kendine göre ayarla

Aşağıdaki sayılarda 1 türün kendi değeridir; 2 iki katı, 0,5 yarısıdır.

- {{Schema.Particles.Amount}}: ne kadar çok olduğu. 0 hiç göstermez.
- {{Schema.Particles.Speed}}: ne kadar hızlı olduğu. Eksi sayı ters yöne götürür.
- {{Schema.Particles.Size}}, {{Schema.Particles.Sway}}, {{Schema.Particles.Spin}}: boyu, sağa sola salınması, dönmesi.
- {{Schema.Particles.Wind}}: hepsini sürükler; saniyede kaç piksel sağa ve aşağı. Eksi sayılar sola ve yukarıdır.
- {{Schema.Particles.Blend}}: ışık gibi parlasın ya da gölge gibi karartsın.

Rengi ve saydamlığı nesnenin {{Schema.Sprite}} bileşenindeki {{Schema.Sprite.Tint}} ve {{Schema.Sprite.Opacity}} değiştirir. Öndeki nesnelerin arkasında yağsın istiyorsan {{Schema.Transform.Layer}} değerini küçült.

## Kendi resmin yağsın

{{Schema.Sprite}} bileşenine bir resim koy: kalp, para, mektup, ne istersen. Türün hareketi kalır, görünen senin resmin olur. Hareketi de baştan kurmak için {{Schema.Particles.Kind.own}} türünü seç.

## Yalnız bir yerde

{{Schema.Transform}} bileşenindeki {{Schema.Transform.Size}} sıfırsa bütün resme yayılır. Boy verirsen yalnız o kutuda olur: pencerenin ardındaki kar, ocaktaki kıvılcım. {{Schema.Particles.Reach}} ile kutunun içinde mi kalacağını, kutudan çıkıp dağılacağını mı seçersin.

## Bütün sahneye filtre

{{Schema.Transition}} bileşenindeki {{Schema.Transition.Filter}} sahnenin tamamını değiştirir: siyah beyaz, eski fotoğraf, bulanık, karanlık. Konuşma kutusu ve menüler etkilenmez. Geçişin süresi varsa filtre de o sürede yavaşça gelir; anı ve rüya sahneleri için uygundur.

Aynı bileşende {{Schema.Transition.Tint}}, {{Schema.Transition.Vignette}} ve {{Schema.Transition.Flash}} de vardır.

## Bilmen gerekenler

- Oyuncu hareketi azalttıysa parçacıklar görünür ama durur.
- Bir nesne en çok 4000 parçacık gösterir. Eski telefonlarda az tut.
