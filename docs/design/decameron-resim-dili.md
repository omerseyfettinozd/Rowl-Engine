# Decameron: resim dili

Karar (Chaple, 27 Aralık 2026): bütün çizimler yalnız **siyah ve beyaz**, karakalem ve mürekkep manga paneli; Miura'nın yöntemine yakın, karanlık ve ağır. Yüzler kusursuz olmayacak. Çocuksu değil.

Aynı gün denenip bırakılanlar: gerçekçi resim, gravür, 1900'ler kitap resmi, renkli 14. yüzyıl minyatürü ("karakteristik tarzı yok") ve temiz yüzlü manga ("AI gibi", "çok kusursuz").

Miura'nın panelleri kopyalanmaz ve kaynak resim olarak kullanılmaz; yalnız yöntem alınır.

## Kurallar

1. **Yalnız iki ton:** mürekkep ve kâğıt. Yumuşak gri yok.
2. **Çevre yoğun, yüz açık.** Taş, kumaş ve tahta biçimi izleyen sık taramayla; yüzün ışık alan yanı boş kâğıt.
3. **Yüzler eğridir:** kemerli ya da kırık burun, farklı yükseklikte gözler, çukur göz altı, çarpık ağız, yara izi, düzensiz diş.
4. **Herkes ayrı bir insandır.** Kemik yapısı, burun, çene ve yaş her kişide ayrı yazılır.
5. **Kimse karşıdan, simetrik ve poz verir gibi durmaz.**
6. **Kadın karakterler genç ve kadınsıdır ama güzellenmez.** Kitapta yedi kadın 18–28 yaşındadır; yaşlı ya da çocuk çizilmez.
7. **Kara kütle:** yas giysileri tek kara leke olur, içinden yüz ve el çıkar.
8. **Dönem 1348:** kaba dokuma, pelerin, örtü, ip kuşak. Düğme, fermuar, gömlek yakası, yağmur borusu, panjur yok.
9. **Panel düzeni:** oluklar eğik, bir büyük panel, küçük yakın planlar.
10. **Metinden taşmaz:** resimde yalnız kitabın anlattığı olur.

## Yüzler nasıl bozuluyor (tarif)

Model kendi başına hep simetrik ve düzgün yüz çiziyor; istemde "çirkin" demek yetmiyor. Dördü birlikte işe yarıyor:

1. **Kaynak resim gerçek bir insanın çizimi olsun** (`-r`). Kadınlar için Dürer, *Sanatçının annesi*, 1514; erkekler için Hollar'ın Leonardo'dan grotesk başları, Met [360781](https://www.metmuseum.org/art/collection/search/360781) ve [360756](https://www.metmuseum.org/art/collection/search/360756). Hepsi kamu malı.
2. **Küçük çiz:** yakın plan 640–768 piksel, sahne 1024x800 ya da 1408x704. Büyük çizilince çizgi incelir, yüz pürüzsüzleşir.
3. **Kusurları tek tek yaz:** "long crooked nose with a bump, one eye lower than the other, sunken dark sockets, wide cracked mouth pulled to one side". Kadınlarda buna "young, feminine but gaunt" eklenir; yoksa yaşlı ve erkeksi çıkıyor.
4. **`murekkep.py --boz 1.5`:** grileri atar, çizgiyi titretir, yüz oranlarını hafifçe yamultur. Onaylanan üst sınır belli olana kadar değer 1,5.

Aynı kişinin yeni resmi, o kişinin onaylı **ham** resmi kaynak gösterilerek çizilir (mürekkepten geçmiş hâli değil).

### Tuzaklar

- "manga panel" yazınca resim ikiye bölünür: "one drawing, no frame" de.
- "different skull" yazınca gerçekten iskelet çizer.
- "biting her lip" ağza parmak, "big ears" elf kulağı çizdirir.
- Resmin kenarında bazen beyaz pay ve çerçeve çizgisi olur; `panel.py` kırpar (%3,5; gerekirse %9,5).

## Araçlar

Model FLUX.2 klein 4B (Apache 2.0). Betikler, kaynak resimler, istemler ve ham çizimler oyun klasöründe `cizim/manga` altında: `uret.sh` (kart serbest, işlemci boost kapalı, fan son hız), `ciz.sh`, `murekkep.py`, `panel.py`, `kaynak/`, `istem/` (y4.sh en yeni), `ham/`. Örnek sayfa: `cizim/manga/sayfa.jpg`.

```bash
uret.sh bash istem/y4.sh
murekkep.py ham/k6.png k6-m.png --boz 1.5
panel.py sayfa.jpg
```

Dayanaklar: [manga kalemleri ve çizgi](https://www.tcj.com/the-artists-touch-and-drawing-tools-a-history-of-changes-in-manga-expression/), [Miura'nın tarama ve beyaz kullanımı](https://madegooddesigns.com/kentaro-miura/) (ikinci el), [Inoue'de ifade](https://www.yokogaomag.com/editorial/vagabond-takehiko-inoues-mastery-of-expression).
