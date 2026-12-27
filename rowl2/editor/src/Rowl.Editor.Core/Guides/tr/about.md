# Başvuru sayfalarının sözleri

## ref-keys
Değiştirmek için {{App.Settings}} › {{Settings.Keys}}. Bu liste senin seçtiğin tuşları gösterir. Mac'te Ctrl yerine ⌘ kullanılır.

## ref-components
Sahnedeki bir nesneyi yapan parçalar. Her birinin alanları denetçide görünen adıyla ve dosyadaki adıyla yazar. Betikten `rowl.set("Nesne", "sprite.opacity", …)` biçiminde ulaşılır: `rowl.` olmadan bileşenin adı, nokta, alan.

## ref-scripts
Betiklerin kullanabildiği her şey. Dili Luau'dur. Nasıl başlanacağı [Betikler](scripts.md) sayfasındadır.

## ref-screens
Bir ekranın (`ui/<ad>.screen.json`) parçaları, düğmelerin yapabildikleri ve bir stilin alanları. Ekranı elle değiştirmek [Ekranlar ve stiller](screens.md) sayfasındadır.

## ref-files
Proje sıradan bir klasördür; dosyaları metindir ve elle de açılabilir. Her dosyanın başında biçimi ve sürümü yazar: `"format": "rowl.scene/1"`. Eski sürümler açılırken yenilenir, tanınmayan alanlar silinmez.

## component.ambience
Yağmur ya da kalabalık gibi süren ses. Birkaçı birlikte çalar; aynı adlı yenisi eskisinin yerine geçer, dosyasız olanı susturur.

## component.animation
Nesneyi zaman içinde hareket ettirir. Yer değerleri nesnenin sahnedeki yerine göredir.

## component.camera
Sahneyi kaydırır, yakınlaştırır, döndürür ve sarsar.

## component.character
Bir karakteri ve ifadesini gösterir. Karakterin resimleri kendi dosyasındadır.

## component.choice
Oyuncuya sorulan soru ve seçenekleri. Sahnenin satırları bitince görünür.

## component.dialogue
Konuşulan satırlar. Mesajlaşma seçilirse aynı satırlar telefonda görünür.

## component.hotspot
Nesneyi tıklanabilir yapar: bir yere götürür, eşya verir ya da eşya ister.

## component.music
Sahnenin müziği. Aynı anda bir parça çalar ve sahneler arasında sürer.

## component.script
Sahneye bağlı Luau betiği: bir dosya ya da burada yazılan kod.

## component.set_variables
Sahneye girilince değişkenleri değiştirir.

## component.sound
Bir kez çalan ses. Gecikme verilebilir.

## component.sprite
Bir resim gösterir; istenirse kare kare oynatır.

## component.transform
Nesnenin yeri, boyu, dönüşü, önde mi arkada mı olduğu, sahneye nasıl gelip nasıl gittiği.

## component.transition
Önceki sahneden buna geçiş, ışık parlaması, renk tonu ve kenar karartma.

## component.video
Nesnenin resmi bir videoysa: sesi, döngüsü, atlanıp atlanamayacağı ve bitince ne olacağı.

## component.particles
Nesnenin yerinde çok sayıda küçük şey: yağmur, kar, toz, kıvılcım ya da kendi resmin.

## type.any
Herhangi bir değer; türü değişkeninkiyle aynı olmalı.

## type.asset:audio
Projedeki bir ses: `asset:audio/rain.ogg`

## type.asset:image
Projedeki bir resim: `asset:images/town.png` ya da bir video: `asset:videos/opening.webm`

## type.asset:script
Projedeki bir betik: `asset:scripts/shop.luau`

## type.bool
`true` ya da `false`

## type.color
Renk: `#RRGGBB`; sona eklenen iki hane opaklıktır

## type.enum
Yazan değerlerden biri

## type.float
Sayı, kesirli olabilir

## type.id
Editörün verdiği kimlik. Çeviriler ve kayıtlar bununla bulur; elle değiştirme

## type.int
Tam sayı

## type.list<struct>
Sıralı liste; her öğenin alanları altında yazar

## type.ref:character
Bir karakterin kimliği

## type.ref:chat
Bir mesajlaşmanın kimliği

## type.ref:item
Bir eşyanın kimliği

## type.ref:scene
Bir sahnenin kimliği

## type.ref:style
Bir stilin kimliği

## type.ref:variable
Bir değişkenin adı

## type.string
Metin

## type.struct
Bir arada duran alanlar; altında yazar

## type.text
Oyuncunun okuduğu metin. Çevrilir; etiket ve değişken alır

## type.vec2
İki sayı, yatay ve dikey: `[960, 540]`

## script.call
Modun WebAssembly eklentisindeki bir işlevi çağırır. Oyunun kendi betiklerinde eklenti yoktur. [WebAssembly eklentisi](mod-plugin.md)

## script.get
Sahnedeki bir nesnenin alanını okur: `rowl.get("Lamba", "sprite.opacity")`

## script.on
Bir an gelince işlevi çalıştırır. Olayda `name`, `line` ve seçimde `option` ile `id` bulunur. Birden çok işlev aynı anı bekleyebilir.

## script.play
Ses çalar. Kanal yazılmazsa efekttir: `rowl.play("audio/rain.ogg", { channel = "ambience", bed = "yagmur", seconds = 2 })`

## script.scene
Şu anki sahnenin adı. İşlev değildir, doğrudan okunur.

## script.set
Sahnedeki bir nesneyi değiştirir. Süre verilirse yer, ölçek, dönüş, opaklık, renk ve kamera yavaşça değişir; öteki alanlar hemen: `rowl.set("Kapı", "transform.position", { 400, 300 }, 1, "ease_out")`

## script.stop
Bir kanalı ya da adıyla tek bir ortam sesini susturur: `rowl.stop("music", { seconds = 2 })`

## script.var_change
Değişkeni bir işlemle değiştirir: `rowl.var_change("para", "add", 5)`. Tabloda son değer hangi ada yazılacağıdır.

## script.var_get
Bir değişkenin şimdiki değeri.

## script.var_set
Değişkene yeni değer verir. Türü değişkeninkiyle aynı olmalı.

## script.has
Listede ya da tabloda bir değerin olup olmadığını söyler. Koşullarda da kullanılır.

## handlers
Betikte bu adla bir işlev yazarsan anı gelince kendiliğinden çalışır.

## script.on_choice
Oyuncu seçince. Seçeneğin sırası (1'den başlar) ve kimliği

## script.on_enter
Sahneye girilince. Hangi satırda olunduğu

## script.on_exit
Sahneden çıkarken. Hangi satırda olunduğu

## script.on_line
Her satırda. Satırın numarası, 1'den başlar

## moment.enter
Sahneye girilince

## moment.line
Her satırda

## moment.choice
Oyuncu seçince

## moment.exit
Sahneden çıkarken

## change.set
Yeni değer verir

## change.add
Ekler

## change.sub
Çıkarır

## change.toggle
Doğruyu yanlış, yanlışı doğru yapar; değer almaz

## change.push
Listenin sonuna ekler

## change.remove
Listeden değeri, tablodan adı çıkarır

## change.set_key
Tabloda bir ada değer verir

## sound.channel
Hangi kanalda çalacağı

## sound.bed
Ortam sesinin adı; aynı adla yenisi eskisinin yerine geçer

## sound.filter
Süzgeç: `telephone`, `underwater`, `cave`

## sound.gain
Ses düzeyi, 1 olağan

## sound.pitch
Perde, 1 olağan

## sound.delay
Kaç saniye sonra başlayacağı

## sound.seconds
Belirme ya da geçiş süresi, saniye

## sound.slot
Aynı yuvaya gelen yeni ses eskisini keser

## sound.loop
Bitince baştan başlasın mı

## variable.installed_mods
Açık modların ve ek paketlerin kimlik listesi. Yalnız okunur

## luau
Dilin kendi işlevlerinden bunlar açıktır. `math.random` kayıtla birlikte saklanan zardır.

## part.box
İçine başka parçalar konur, yan yana ya da alt alta dizer

## part.row
Yan yana dizen kutu

## part.text
`{ad}` yazan yerlere değer gelir

## part.image
Projedeki bir resim

## part.button
Basılınca bir iş yapar

## part.slider
Bir ayarı ya da ekran değerini sürükleyerek değiştirir

## part.check
Bir ayarı açar ya da kapatır

## part.meter
Bir değeri çubukla gösterir; değiştirmez

## deeds
Düğmenin `do` alanına yazılır. Yanındaki değerler `with` alanındadır; `{ad}` yazılırsa o anki değer gider.

## states
Ekrandaki parçaların `when` ve `enabled` koşullarında geçen durumlar. Hikâyenin değişkenleri de `var_` ile başlayan adlarıyla kullanılır.

## styles
Bir stilin (`styles/<ad>.style.json`) alanları.

## file.achievements
Başarımlar: `extras/achievements.json`

## file.chapter
Bir bölümün adı, sırası, ilk sahnesi: `chapters/<bölüm>/chapter.json`

## file.character
Bir karakterin adı, katmanları, ifadeleri: `characters/<ad>.character.json`

## file.chats
Telefondaki mesajlaşmalar: `extras/chats.json`

## file.component-schema
Bir bileşenin alanları: `schemas/<tür>.json`

## file.editor-layout
Akıştaki yerler ve notlar; oyuna girmez: `.rowl-editor/layout.json`

## file.endings
Toplanan sonlar: `extras/endings.json`

## file.gallery
Galeri: `extras/gallery.json`

## file.items
Eşyalar: `extras/items.json`

## file.locale
Bir dilin çevirileri ve menü sözleri: `locales/<dil>.json`

## file.music-room
Müzik odası: `extras/music-room.json`

## file.player-profile
Oyuncunun ayarları ve açtığı ekstralar; projede değil, oyuncunun cihazında

## file.project
Oyunun adı, sürümü, dilleri, çözünürlüğü, ilk sahnesi: `project.rowl.json`

## file.redirects
Taşınan ya da silinen sahnelerin yerine nereye gidileceği: `redirects.json`

## file.save
Bir kayıt; projede değil, oyuncunun cihazında

## file.scene
Bir sahnenin nesneleri ve yolları: `chapters/<bölüm>/<ad>.scene.json`

## file.screen
Bir ekran: `ui/<ad>.screen.json`

## file.style
Bir konuşma stili: `styles/<ad>.style.json`

## file.theme
Ekranların ortak görünüşü: `ui/theme.json`

## file.variables
Değişkenler: `variables.json`

## manifest
Modun bildirimi `mod.rowl.json` dosyasıdır; {{Panel.Export}} paneli onu senin yerine yazar.

```json
{
  "id": "ada.gece",
  "version": "1.0.0",
  "rowl_api": "^1",
  "game": "<oyunun kimliği>",
  "name": { "tr": "Gece", "en": "Night" },
  "about": { "tr": "Yeni bir yol ve yeni bir son." },
  "author": "Ada",
  "depends": [{ "id": "ada.ortak", "version": "^1" }],
  "conflicts": [{ "id": "baska.gece", "version": "*" }],
  "load_after": ["zeyn.tema"],
  "permissions": ["persistent_vars"],
  "script": "scripts/gece.luau",
  "plugin": "plugins/mors.wasm"
}
```

`script` ve `plugin` `assets/` altındaki dosyalardır. `game` yazılmazsa mod her oyuna uyar. `depends` içindeki modlar önce açılır; `load_after` ve `load_before` yalnız o mod varsa sırayı belirler.

## permission.persistent_vars
Yeni oyunda silinmeyen değişkenlere yazmak. Oyuncuya modu eklerken söylenir.
