# Bileşenler

Sahnedeki bir nesneyi yapan parçalar. Her birinin alanları denetçide görünen adıyla ve dosyadaki adıyla yazar. Betikten `rowl.set("Nesne", "sprite.opacity", …)` biçiminde ulaşılır: `rowl.` olmadan bileşenin adı, nokta, alan.

## Ortam sesi

`rowl.ambience`: Yağmur ya da kalabalık gibi süren ses. Birkaçı birlikte çalar; aynı adlı yenisi eskisinin yerine geçer, dosyasız olanı susturur.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Dosya | `track` | `asset:audio` |  |
| Yatak adı | `bed` | `string` |  |
| Geçiş süresi | `duration` | `float` ≥ 0 | `1` |
| Ses düzeyi | `gain` | `float` 0–1 | `1` |
| Süzgeç | `dsp_filter` | `string` |  |

## Animasyon

`rowl.animation`: Nesneyi zaman içinde hareket ettirir. Yer değerleri nesnenin sahnedeki yerine göredir.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| İzler | `tracks` | `list<struct>` |  |
| İzler › Değişen şey | `tracks[].channel` | `enum`: `x` (Yatay yer), `y` (Dikey yer), `scale` (Ölçek), `rotation` (Dönüş), `opacity` (Opaklık) | `y` |
| İzler › Anahtar kareler | `tracks[].keys` | `list<struct>` |  |
| İzler › Anahtar kareler › Zaman (saniye) | `tracks[].keys[].at` | `float` ≥ 0 | `0` |
| İzler › Anahtar kareler › Değer | `tracks[].keys[].value` | `float` | `0` |
| İzler › Anahtar kareler › Eğri | `tracks[].keys[].easing` | `string` | `linear` |
| Tekrar | `repeat` | `enum`: `once` (Bir kez), `again` (Baştan), `back_and_forth` (İleri geri) | `once` |
| Gecikme | `delay` | `float` ≥ 0 | `0` |
| Hız | `speed` | `float` ≥ 0 | `1` |

## Kamera

`rowl.camera`: Sahneyi kaydırır, yakınlaştırır, döndürür ve sarsar.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Konum | `position` | `vec2` | `[0, 0]` |
| Yakınlık | `zoom` | `float` 0.1–10 | `1` |
| Dönüş | `rotation` | `float` | `0` |
| Kayma süresi | `pan_duration` | `float` ≥ 0 | `0` |
| Yakınlaşma süresi | `zoom_duration` | `float` ≥ 0 | `0` |
| Yumuşatma | `easing` | `string` | `ease_in_out` |
| Sarsıntı | `shake` | `struct` |  |
| Sarsıntı › Şiddet | `shake.intensity` | `float` ≥ 0 | `0` |
| Sarsıntı › Süre | `shake.duration` | `float` ≥ 0 | `0` |
| Sarsıntı › Sıklık | `shake.frequency` | `float` ≥ 0 | `25` |
| Sarsıntı › Sönümleme | `shake.damping` | `float` ≥ 0 | `1` |
| Sarsıntı › Yön | `shake.direction` | `vec2` | `[1, 1]` |
| Sarsıntı › Kalp atışı gibi | `shake.beats` | `bool` | `false` |

## Karakter

`rowl.character`: Bir karakteri ve ifadesini gösterir. Karakterin resimleri kendi dosyasındadır.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Karakter | `definition` | `ref:character` |  |
| İfade | `expression` | `string` | `neutral` |
| Görünür | `visible` | `bool` | `true` |

## Seçim

`rowl.choice`: Oyuncuya sorulan soru ve seçenekleri. Sahnenin satırları bitince görünür.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Soru | `prompt` | `text` |  |
| Sorunun kimliği | `prompt_content_id` | `id` |  |
| Seçenekler | `options` | `list<struct>` |  |
| Seçenekler › Kimlik | `options[].id` | `id` |  |
| Seçenekler › Metin kimliği | `options[].content_id` | `id` |  |
| Seçenekler › Metin | `options[].text` | `text` |  |
| Seçenekler › Gittiği yer | `options[].to` | `ref:scene` |  |
| Seçenekler › Koşul | `options[].when` | `string` |  |
| Seçenekler › Etiket | `options[].label` | `string` |  |
| Seçenekler › Koşul tutmazsa | `options[].if_false` | `enum`: `default` (Projedeki gibi), `hidden` (Gizli), `locked` (Kilitli) | `default` |
| Seçenekler › Kilitliyken ipucu | `options[].locked_hint` | `text` |  |
| Seçenekler › İpucunun kimliği | `options[].locked_hint_content_id` | `id` |  |
| Seçenekler › Her zaman göster | `options[].always` | `bool` | `false` |
| Seçenekler › Süre bitince | `options[].late` | `enum`: `no` (Bir şey olmaz), `too` (Bu seçilir), `only` (Yalnız o zaman seçilir, ekranda görünmez) | `no` |
| Seçenekler › Mesaj olarak gider | `options[].sends` | `bool` | `true` |
| Süre (saniye, 0 = süresiz) | `seconds` | `float` 0–600 | `0` |
| Kutu biçimi | `box_style` | `ref:style` |  |

## Diyalog

`rowl.dialogue`: Konuşulan satırlar. Mesajlaşma seçilirse aynı satırlar telefonda görünür.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Telefonda yazıldığı yer | `chat` | `ref:chat` |  |
| Konuşan karakter | `speaker_character` | `ref:character` |  |
| Konuşan | `speaker` | `string` |  |
| Satırlar | `lines` | `list<struct>` |  |
| Satırlar › Metin kimliği | `lines[].content_id` | `id` |  |
| Satırlar › Metin | `lines[].text` | `text` |  |
| Satırlar › Bu satırı söyleyen | `lines[].speaker_character` | `ref:character` |  |
| Satırlar › Bu satırda görünen ad | `lines[].speaker` | `string` |  |
| Satırlar › Seslendirme | `lines[].voice` | `asset:audio` |  |
| Satırlar › İfade | `lines[].expression` | `string` |  |
| Satırlar › Mesajdaki resim | `lines[].picture` | `asset:image` |  |
| Harf harf yaz | `typewriter_enabled` | `bool` | `true` |
| Yazı hızı | `text_speed` | `float` ≥ 0 | `30` |
| Daktilo sesi | `typewriter_sound` | `asset:audio` |  |
| Konuşma sesi | `voice_blip` | `struct` |  |
| Konuşma sesi › Ses | `voice_blip.sound` | `asset:audio` |  |
| Konuşma sesi › Perde | `voice_blip.pitch` | `float` 0.25–4 | `1` |
| Konuşma sesi › Değişkenlik | `voice_blip.variance` | `float` 0–0.5 | `0.08` |
| Konuşma sesi › Kaç harfte bir | `voice_blip.cadence` | `int` ≥ 1 | `1` |
| Konuşma sesi › Noktalamayı atla | `voice_blip.skip_punctuation` | `bool` | `true` |
| Konuşma sesi › Ses düzeyi | `voice_blip.gain` | `float` 0–1 | `0.85` |
| Kendiliğinden ilerle | `auto_advance` | `bool` | `false` |
| İlerleme beklemesi | `auto_advance_delay` | `float` ≥ 0 | `2` |
| Kutu biçimi | `box_style` | `ref:style` |  |

## Tıklanabilir alan

`rowl.hotspot`: Nesneyi tıklanabilir yapar: bir yere götürür, eşya verir ya da eşya ister.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Adı | `text` | `text` |  |
| Metin kimliği | `content_id` | `id` |  |
| Gittiği yer | `to` | `ref:scene` |  |
| Koşul | `when` | `string` |  |
| Koşul tutmazsa | `if_false` | `enum`: `hidden` (Gizli), `locked` (Kilitli) | `hidden` |
| Kilitliyken ipucu | `locked_hint` | `text` |  |
| İpucunun kimliği | `locked_hint_content_id` | `id` |  |
| Gereken eşya | `item` | `ref:item` |  |
| Çantadan çıkarmadan kullanılır | `by_itself` | `bool` | `false` |
| Kullanınca eşya biter | `takes` | `bool` | `false` |
| Burada bulunan eşya | `gives` | `ref:item` |  |
| Sonra sahne sürer | `stays` | `bool` | `false` |
| Süre bitince | `late` | `enum`: `no` (Bir şey olmaz), `too` (Bu seçilir), `only` (Yalnız o zaman seçilir, ekranda görünmez) | `no` |
| Çerçevesi | `show` | `enum`: `pointed` (Üstüne gelince görünür), `always` (Hep görünür), `never` (Görünmez, oyuncu arayıp bulur) | `pointed` |
| Çerçeve rengi | `color` | `color` | `#38BDF8` |
| Köşe yuvarlaklığı | `radius` | `float` ≥ 0 | `12` |

## Müzik

`rowl.music`: Sahnenin müziği. Aynı anda bir parça çalar ve sahneler arasında sürer.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Parça | `track` | `asset:audio` |  |
| Geçiş | `transition` | `enum`: `default` (Projedeki gibi), `none` (Yok), `fade` (Belirme), `crossfade` (İç içe geçme) | `default` |
| Süre | `duration` | `float` ≥ 0 | `0` |
| Döngü | `loop` | `bool` | `true` |
| Ses düzeyi | `gain` | `float` 0–1 | `1` |
| Süzgeç | `dsp_filter` | `string` |  |

## Parçacıklar

`rowl.particles`: Nesnenin yerinde çok sayıda küçük şey: yağmur, kar, toz, kıvılcım ya da kendi resmin.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Tür | `kind` | `enum`: `rain`, `snow`, `dust`, `leaves`, `petals`, `sparks`, `smoke`, `fog`, `bubbles`, `stars`, `own` | `rain` |
| Miktar | `amount` | `float` ≥ 0 | `1` |
| Hız | `speed` | `float` | `1` |
| Boy | `size` | `float` ≥ 0 | `1` |
| Rüzgâr | `wind` | `vec2` | `[0, 0]` |
| Salınım | `sway` | `float` ≥ 0 | `1` |
| Dönme | `spin` | `float` | `1` |
| Yer | `reach` | `enum`: `kind`, `within`, `from` | `kind` |
| Karışım | `blend` | `enum`: `kind`, `normal`, `add` (Artır), `multiply` | `kind` |

## Betik

`rowl.script`: Sahneye bağlı Luau betiği: bir dosya ya da burada yazılan kod.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Dosya | `file` | `asset:script` |  |
| Kod | `code` | `string` |  |
| Girişte | `on_enter` | `string` |  |
| Her satırda | `on_line` | `string` |  |
| Çıkışta | `on_exit` | `string` |  |

## Değişken ata

`rowl.set_variables`: Sahneye girilince değişkenleri değiştirir.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| İşlemler | `ops` | `list<struct>` |  |
| İşlemler › Değişken | `ops[].var` | `ref:variable` |  |
| İşlemler › İşlem | `ops[].op` | `enum`: `set` (Yap), `add` (Artır), `sub` (Azalt), `toggle` (Tersine çevir), `push` (İtme), `remove` (Listeden çıkar), `set_key` (Anahtarına yaz) | `set` |
| İşlemler › Anahtar | `ops[].key` | `string` |  |
| İşlemler › Değer | `ops[].value` | `any` |  |

## Ses

`rowl.sound`: Bir kez çalan ses. Gecikme verilebilir.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Parça | `track` | `asset:audio` |  |
| Gecikme | `delay` | `float` ≥ 0 | `0` |
| Kanal | `channel` | `int` | `0` |
| Ses düzeyi | `gain` | `float` 0–1 | `1` |

## Resim

`rowl.sprite`: Bir resim gösterir; istenirse kare kare oynatır.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Görsel | `image` | `asset:image` |  |
| Sesli okunan betimleme | `about` | `text` |  |
| Betimleme kimliği | `about_content_id` | `id` |  |
| Sığdırma | `fit` | `enum`: `cover` (Doldur), `contain` (Sığdır), `stretch` (Uzat) | `cover` |
| Renk tonu | `tint` | `color` | `#ffffff` |
| Opaklık | `opacity` | `float` 0–1 | `1` |
| Derinlik kayması | `parallax` | `vec2` | `[1, 1]` |
| Kare dizisi | `flipbook` | `struct` |  |
| Kare dizisi › Sütun | `flipbook.columns` | `int` ≥ 1 | `1` |
| Kare dizisi › Satır | `flipbook.rows` | `int` ≥ 1 | `1` |
| Kare dizisi › Kare sayısı | `flipbook.count` | `int` ≥ 0 | `0` |
| Kare dizisi › Saniyedeki kare | `flipbook.fps` | `float` ≥ 0 | `12` |
| Kare dizisi › Tekrar | `flipbook.repeat` | `enum`: `once` (Bir kez), `again` (Baştan), `back_and_forth` (İleri geri) | `again` |
| Kare dizisi › İlk kare | `flipbook.start` | `int` ≥ 0 | `0` |

## Yerleşim

`rowl.transform`: Nesnenin yeri, boyu, dönüşü, önde mi arkada mı olduğu, sahneye nasıl gelip nasıl gittiği.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Konum | `position` | `vec2` | `[0, 0]` |
| Boyut | `size` | `vec2` | `[0, 0]` |
| Ölçek | `scale` | `float` | `1` |
| Dönüş | `rotation` | `float` | `0` |
| Katman | `layer` | `int` | `0` |
| Giriş | `enter` | `struct` |  |
| Giriş › Efekt | `enter.effect` | `enum`: `none` (Yok), `fade` (Belirme), `dissolve` (Çözülme), `wipe` (Silinme), `iris` (Göz bebeği), `slide` (Kayma), `push` (İtme), `flash` (Parlama), `uncover` (Açılma), `blocks` (Kareler), `shrink` (Küçülme) | `none` |
| Giriş › Süre | `enter.duration` | `float` ≥ 0 | `0` |
| Giriş › Yön | `enter.direction` | `enum`: `left` (Sol), `right` (Sağ), `up` (Yukarı), `down` (Aşağı) | `left` |
| Giriş › Eğri | `enter.easing` | `string` | `linear` |
| Çıkış | `exit` | `struct` |  |
| Çıkış › Efekt | `exit.effect` | `enum`: `none` (Yok), `fade` (Belirme), `dissolve` (Çözülme), `wipe` (Silinme), `iris` (Göz bebeği), `slide` (Kayma), `push` (İtme), `flash` (Parlama), `uncover` (Açılma), `blocks` (Kareler), `shrink` (Küçülme) | `none` |
| Çıkış › Süre | `exit.duration` | `float` ≥ 0 | `0` |
| Çıkış › Yön | `exit.direction` | `enum`: `left` (Sol), `right` (Sağ), `up` (Yukarı), `down` (Aşağı) | `left` |
| Çıkış › Eğri | `exit.easing` | `string` | `linear` |

## Geçiş

`rowl.transition`: Önceki sahneden buna geçiş, ışık parlaması, renk tonu ve kenar karartma.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Efekt | `effect` | `enum`: `fade` (Belirme), `dissolve` (Çözülme), `wipe` (Silinme), `iris` (Göz bebeği), `slide` (Kayma), `push` (İtme), `flash` (Parlama), `uncover` (Açılma), `blocks` (Kareler), `shrink` (Küçülme) | `fade` |
| Süre | `duration` | `float` ≥ 0 | `1` |
| Yön | `direction` | `enum`: `left` (Sol), `right` (Sağ), `up` (Yukarı), `down` (Aşağı) | `left` |
| Eğri | `easing` | `string` | `linear` |
| Renk | `color` | `color` | `#000000` |
| Parlama | `flash` | `struct` |  |
| Parlama › Renk | `flash.color` | `color` | `#ffffff` |
| Parlama › Süre | `flash.duration` | `float` ≥ 0 | `0` |
| Parlama › Şiddet | `flash.intensity` | `float` 0–1 | `0` |
| Renk tonu | `tint` | `struct` |  |
| Renk tonu › Renk | `tint.color` | `color` | `#ffffff` |
| Renk tonu › Opaklık | `tint.opacity` | `float` 0–1 | `0` |
| Kenar karartma | `vignette` | `struct` |  |
| Kenar karartma › Renk | `vignette.color` | `color` | `#000000` |
| Kenar karartma › Şiddet | `vignette.intensity` | `float` 0–1 | `0` |
| Kenar karartma › Yarıçap | `vignette.radius` | `float` 0–1 | `0.75` |
| Filtre | `filter` | `struct` |  |
| Filtre › Siyah beyaz | `filter.gray` | `float` 0–1 | `0` |
| Filtre › Eski fotoğraf | `filter.sepia` | `float` 0–1 | `0` |
| Filtre › Bulanıklık | `filter.blur` | `float` 0–200 | `0` |
| Filtre › Parlaklık | `filter.brightness` | `float` 0–4 | `1` |
| Filtre › Karşıtlık | `filter.contrast` | `float` 0–4 | `1` |

## Video

`rowl.video`: Nesnenin resmi bir videoysa: sesi, döngüsü, atlanıp atlanamayacağı ve bitince ne olacağı.

| Alan | Yazılışı | Tür | Olağan |
|---|---|---|---|
| Döngü | `loop` | `bool` | `false` |
| Ses düzeyi | `gain` | `float` 0–1 | `1` |
| Bitince | `end` | `enum`: `next`, `stay` | `next` |
| Atlanabilir | `skip` | `bool` | `true` |

## Türler

| Tür | Ne |
|---|---|
| `any` | Herhangi bir değer; türü değişkeninkiyle aynı olmalı. |
| `asset:audio` | Projedeki bir ses: `asset:audio/rain.ogg` |
| `asset:image` | Projedeki bir resim: `asset:images/town.png` ya da bir video: `asset:videos/opening.webm` |
| `asset:script` | Projedeki bir betik: `asset:scripts/shop.luau` |
| `bool` | `true` ya da `false` |
| `color` | Renk: `#RRGGBB`; sona eklenen iki hane opaklıktır |
| `enum` | Yazan değerlerden biri |
| `float` | Sayı, kesirli olabilir |
| `id` | Editörün verdiği kimlik. Çeviriler ve kayıtlar bununla bulur; elle değiştirme |
| `int` | Tam sayı |
| `list<struct>` | Sıralı liste; her öğenin alanları altında yazar |
| `ref:character` | Bir karakterin kimliği |
| `ref:chat` | Bir mesajlaşmanın kimliği |
| `ref:item` | Bir eşyanın kimliği |
| `ref:scene` | Bir sahnenin kimliği |
| `ref:style` | Bir stilin kimliği |
| `ref:variable` | Bir değişkenin adı |
| `string` | Metin |
| `struct` | Bir arada duran alanlar; altında yazar |
| `text` | Oyuncunun okuduğu metin. Çevrilir; etiket ve değişken alır |
| `vec2` | İki sayı, yatay ve dikey: `[960, 540]` |
