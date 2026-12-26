# Yazmak

{{Panel.Script}} paneli açık sahnenin metnidir. Her satır, oyuncunun okuyacağı bir ekrandır.

- Enter yeni satır açar.
- Satırın başındaki yere tıkla ve konuşanı seç. Kimse seçilmezse anlatımdır.
- Satırda `/` yaz: konuşan, ifade, mesaj, {{Script.Choice}}, {{Script.Exit}} ve yeni sahne aynı listeden gelir. Listede olmayan bir ad yazarsan yeni karakter olur.
- {{key:move-up}} ve {{key:move-down}} satırı taşır, {{key:duplicate}} çoğaltır.

## Seçim

{{Script.Choice}} sahnenin sonuna gelir. Her seçeneğin yanındaki yer nereye gidileceğini gösterir; orada yeni bir ad yazarsan sahnesi kendiliğinden açılır. Seçeneğin menüsündeki {{Script.AddCondition}} onu yalnız bir koşul doğruyken gösterir.

Seçim kutusunu {{Panel.Inspector}} panelinde açınca şunlar da vardır:

- **Süre.** Sıfırdan büyükse oyuncunun vakti sınırlıdır. Her seçenekte süre bitince ne olacağını söylersin: o seçilsin, yalnız geç kalana ait gizli bir yol olsun ya da hiçbir şey olmasın. Oyuncu isterse süreyi uzatır ya da kapatır; oyunu buna göre düşün.
- **Kilitli seçenek.** Koşulu tutmayan seçenek gizlenir ya da kilitli görünür. Kilitliyse yanına bir ipucu yazabilirsin.

## Metni süslemek

Seçtiğin yeri {{Script.Bold}} ya da {{Script.Italic}} yapabilir, etiket yazabilirsin: `<color=#ff8800>turuncu</color>`, `<wave>…</wave>`, `<pause=0.5>`. Hepsi: [Yazı etiketleri](ref-tags.md).

## Metinde değişken

`{para}` yazarsan oyunda değişkenin değeri görünür. Süslü ayraç yazmak için `{{` kullan.

Sayıya göre değişen metin: `{ $para -> [0] Hiç param yok. *[other] {$para} liram var. }` Yıldızlı olan, ötekilerden hiçbiri uymazsa kullanılır ve hep bulunmalıdır.
