# Sahneler ve yollar

Oyun bölümlerden, bölümler sahnelerden oluşur. Yer ya da zaman değişince yeni sahne başlat; kısa sahneleri düzenlemek kolaydır.

## Sahneler paneli

{{Panel.Scenes}} hepsini listeler. Artı düğmesi sahne ya da bölüm ekler, sürükleyerek sıralarsın. Bir sahnenin menüsündeki {{Scenes.Start}} oyunun ilk sahnesini belirler.

## Akış

{{Panel.Flow}} hikâyenin haritasıdır. Kart bir sahne, çizgi bir yoldur.

- Karttan çizgi çekip başka karta bırakınca iki sahne bağlanır. Boş yere bırakırsan yeni sahne açılır.
- Hiçbir yolun gelmediği sahne {{Flow.Unreached}} yazısıyla belli olur.
- {{key:group}} seçili kartların çevresine çerçeve çizer. Not da ekleyebilirsin; ikisi de oyunda görünmez.
- Kartları {{Flow.Keep}} ile saklayıp başka yerde yeniden kullanabilirsin.
- Bir bölümü öne çıkarınca ötekiler soluklaşır.

## Sahne nasıl biter

Sahnede seçim ya da tıklanabilir alan varsa oyuncunun seçtiği yoldan gidilir. Yoksa sahnenin çıkışları yukarıdan aşağıya denenir ve koşulu tutan ilk çıkış alınır; koşulsuz olanı en sona koy. Hiç çıkışı olmayan sahnede hikâye biter.

> Bütün çıkışların koşulluysa ve hiçbiri tutmazsa hikâye orada kalır. Dışa aktarırken bot bunu bulup söyler.

## Bölüm ayarları

{{Panel.Scenes}} panelinde bölüme tıklayınca ayarları {{Panel.Inspector}} panelinde açılır. Oradan bölümü oyuncunun seçebileceği bir bölüm yapabilirsin: [Ekstralar](extras.md).
