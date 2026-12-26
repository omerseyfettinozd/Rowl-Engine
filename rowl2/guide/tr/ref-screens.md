# Ekran parçaları

Bir ekranın (`ui/<ad>.screen.json`) parçaları, düğmelerin yapabildikleri ve bir stilin alanları. Ekranı elle değiştirmek [Ekranlar ve stiller](screens.md) sayfasındadır.

## Parçalar

| Yazılışı | Ne |
|---|---|
| `box` | Kutu. İçine başka parçalar konur, yan yana ya da alt alta dizer |
| `row` | Satır (yan yana). Yan yana dizen kutu |
| `text` | Yazı. `{ad}` yazan yerlere değer gelir |
| `image` | Görsel. Projedeki bir resim |
| `button` | Düğme. Basılınca bir iş yapar |
| `slider` | Kaydırıcı. Bir ayarı ya da ekran değerini sürükleyerek değiştirir |
| `check` | Aç/kapa. Bir ayarı açar ya da kapatır |
| `meter` | Gösterge. Bir değeri çubukla gösterir; değiştirmez |

### Kullanılamazken

| Alan | Yazılışı | Tür |
|---|---|---|
| Zemin | `background` | `color` |
| Çerçeve | `border` | `color` |
| Çerçeve kalınlığı | `border_width` | `float` |
| Renk | `color` | `color` |
| Dolu kısmı | `fill` | `color` |
| Görsel | `image` | `asset:image` |
| Tutamacı | `knob` | `color` |
| Opaklık | `opacity` | `float` |
| Köşe yuvarlaklığı | `radius` | `float` |
| Boya | `tint` | `color` |
| Yolu | `track` | `color` |

### Yer

| Alan | Yazılışı | Tür |
|---|---|---|
| Alttan | `bottom` | `size` |
| Soldan | `left` | `size` |
| Sağdan | `right` | `size` |
| Üstten | `top` | `size` |

### Görünüş

| Alan | Yazılışı | Tür |
|---|---|---|
| Zemin | `background` | `color` |
| Çerçeve | `border` | `color` |
| Çerçeve kalınlığı | `border_width` | `float` |
| Opaklık | `opacity` | `float` |
| Köşe yuvarlaklığı | `radius` | `float` |

### Oyuncu üzerindeyken

| Alan | Yazılışı | Tür |
|---|---|---|
| Zemin | `background` | `color` |
| Çerçeve | `border` | `color` |
| Çerçeve kalınlığı | `border_width` | `float` |
| Renk | `color` | `color` |
| Dolu kısmı | `fill` | `color` |
| Görsel | `image` | `asset:image` |
| Tutamacı | `knob` | `color` |
| Opaklık | `opacity` | `float` |
| Köşe yuvarlaklığı | `radius` | `float` |
| Boya | `tint` | `color` |
| Yolu | `track` | `color` |

### İçindekilerin dizilişi

| Alan | Yazılışı | Tür |
|---|---|---|
| Hiza | `align` | `enum`: `start` (Başta), `center` (Ortada), `end` (Sonda), `stretch` (Uzat) |
| Yön | `direction` | `enum`: `column` (Alt alta), `row` (Yan yana) |
| Aralık | `gap` | `size` |
| Dağılım | `justify` | `enum`: `start` (Başta), `center` (Ortada), `end` (Sonda), `between` (Aralara dağıt), `around` (Çevrelerine dağıt), `evenly` (Eşit dağıt) |
| İç boşluk | `padding` | `sides` |
| Kaydırma | `scroll` | `enum`: `start` (Başta), `end` (Sonda) |
| Sığmayan alta geçer | `wrap` | `bool` |

### Harfler

| Alan | Yazılışı | Tür |
|---|---|---|
| Hiza | `align` | `enum`: `start` (Başta), `left` (Sol), `center` (Ortada), `right` (Sağ), `justify` (İki yana yasla) |
| Renk | `color` | `color` |
| Yazı tipi | `font` | `font` |
| Satır aralığı | `line_height` | `float` |
| Boyut | `size` | `float` |
| Harf harf yazılır | `typed` | `bool` |
| Dikey hiza | `vertical` | `enum`: `start` (Başta), `center` (Ortada), `end` (Sonda) |

### Görsel

| Alan | Yazılışı | Tür |
|---|---|---|
| Sığma | `fit` | `enum`: `cover` (Doldur), `contain` (Sığdır), `stretch` (Uzat) |
| Görsel | `image` | `asset:image` |
| Boya | `tint` | `color` |

### Boyut

| Alan | Yazılışı | Tür |
|---|---|---|
| Kendi hizası | `align_self` | `enum`: `start` (Başta), `center` (Ortada), `end` (Sonda), `stretch` (Uzat) |
| Boş yeri doldurma | `grow` | `float` |
| Yükseklik | `height` | `size` |
| En çok yükseklik | `max_height` | `size` |
| En çok genişlik | `max_width` | `size` |
| En az yükseklik | `min_height` | `size` |
| En az genişlik | `min_width` | `size` |
| Daralma | `shrink` | `float` |
| Genişlik | `width` | `size` |

### Kaydırıcı ve düğmesi

| Alan | Yazılışı | Tür |
|---|---|---|
| Dolu kısmı | `fill` | `color` |
| Tutamacı | `knob` | `color` |
| Kalınlık | `thickness` | `float` |
| Yolu | `track` | `color` |

### Bekleme işareti

| Alan | Yazılışı | Tür |
|---|---|---|
| Yalnız satır bitince görünür | `waits` | `bool` |

## Düğmenin yaptıkları

Düğmenin `do` alanına yazılır. Yanındaki değerler `with` alanındadır; `{ad}` yazılırsa o anki değer gider.

| Yazılışı | Ne | Yanında |
|---|---|---|
| `ask_key` | Bir tuş sorar ve ona iş verir | `button` (Kumandanınki), `for` (İş) |
| `auto` | Kendiliğinden ilerletir |  |
| `back` | Bir satır geri gider |  |
| `change` | Ekranın bir değerini değiştirir | `close` (Sonra ekranı kapatır), `from` (En az), `name` (Ayarın adı), `step` (Adım), `to` (En çok), `value` (Değer) |
| `choose` | Seçeneği seçer | `option` (Seçenek) |
| `close` | Ekranı kapatır |  |
| `continue` | Kaldığı yerden sürdürür |  |
| `delete` | Kaydı siler | `close` (Sonra ekranı kapatır), `slot` (Yuva) |
| `fullscreen` | Tam ekrana geçer |  |
| `hold` | Eşyayı eline alır | `item` (Eşya) |
| `listen` | Müzik odasında çalar | `by` (Kaç adım), `track` (Yolu) |
| `load` | Kaydı açar | `slot` (Yuva) |
| `mod_move` | Modun sırasını değiştirir | `by` (Kaç adım), `mod` (Mod) |
| `mod_on` | Modu açar ya da kapatır | `ask` (Soran ekran), `close` (Sonra ekranı kapatır), `mod` (Mod), `value` (Değer) |
| `mod_remove` | Modu siler | `close` (Sonra ekranı kapatır), `mod` (Mod) |
| `mod_trust` | Modu yapana güvenir ve açar | `close` (Sonra ekranı kapatır), `mod` (Mod) |
| `open` | Başka ekran açar | `screen` (Ekran) |
| `quit` | Oyundan çıkar |  |
| `report` | Son kapanmanın raporunu gösterir |  |
| `reset` | Ayarları sıfırlar | `keys` (Yalnız tuşlar) |
| `return` | Yeniden izlemeyi bitirir |  |
| `save` | Kaydeder | `ask` (Soran ekran), `close` (Sonra ekranı kapatır), `slot` (Yuva) |
| `say` | Satırın sesini yeniden çalar | `voice` (Ses) |
| `set` | Bir ayarı değiştirir | `close` (Sonra ekranı kapatır), `from` (En az), `name` (Ayarın adı), `step` (Adım), `to` (En çok), `value` (Değer) |
| `skip` | Okunanları atlar |  |
| `start` | Yeni oyun başlatır | `chapter` (Bölüm), `ending` (Son), `replay` (Yalnız yeniden izletir) |
| `title` | Başlığa döner |  |
| `turn` | Sayfa çevirir | `by` (Kaç adım) |

## Durumlar

Ekrandaki parçaların `when` ve `enabled` koşullarında geçen durumlar. Hikâyenin değişkenleri de `var_` ile başlayan adlarıyla kullanılır.

| Yazılışı | Ne |
|---|---|
| `can_continue` | Devam edilebilir |
| `has_saves` | Kayıt var |
| `has_problem` | Bir sorun oldu |
| `has_title` | Başlık ekranı var |
| `has_window` | Bilgisayarda |
| `has_keys` | Klavye ya da kumanda var |
| `waits` | Tuş soruluyor |
| `waits_key` | Klavye tuşu bekleniyor |
| `waits_button` | Kumanda düğmesi bekleniyor |
| `playing` | Hikâye başladı |
| `mode` | Kip |
| `has_line` | Bir satır var |
| `has_speaker` | Konuşan var |
| `has_voice` | Satırın sesi var |
| `has_options` | Seçenekler var |
| `has_time` | Seçimin süresi var |
| `has_history` | Geçmiş var |
| `has_icon` | Resmi var |
| `done` | Kazanılmış |
| `has_achievements` | Başarım var |
| `has_items` | Eşya var |
| `can_use` | Eşya kullanılabilir |
| `has_gallery` | Galeri var |
| `has_music_room` | Müzik odası var |
| `has_extras` | Ekstralar var |
| `has_chapters` | Seçilebilen bölüm var |
| `has_endings` | Toplanacak son var |
| `replays` | Yeniden izliyor |
| `can_play` | Yeniden izlenebilir |
| `heard` | Şu an çalıyor |
| `listening` | Bir parça çalıyor |
| `has_image` | Gösterilecek resim var |
| `has_image_text` | Resmin açıklaması var |
| `has_artist` | Sanatçısı yazıyor |
| `has_track_artist` | Çalanın sanatçısı yazıyor |
| `has_track_icon` | Çalanın resmi var |
| `bare` | Yalnız resim görünüyor |
| `many` | Birden çok var |
| `has_text` | Açıklaması var |
| `has_chat_icon` | Mesajlaşmanın resmi var |
| `types` | Karşıdaki yazıyor |
| `mine` | Oyuncunun mesajı |
| `theirs` | Karşıdakinin mesajı |
| `note` | Mesajların arasındaki not |
| `has_picture` | İçinde resim var |
| `has_prompt` | Sorunun yazısı var |
| `has_timed_choices` | Süreli seçim var |
| `has_mods` | Mod var |
| `fell` | Oyun modlarla açılamadı |
| `lasting` | Kalıcı bilgileri değiştirebilir |
| `on` | Açık |
| `works` | Çalışıyor |
| `own` | Oyunla geldi |
| `first` | İlk sırada |
| `last` | Son sırada |
| `auto` | Kendiliğinden ilerliyor |
| `skipping` | Atlıyor |
| `fullscreen` | Tam ekran |
| `has_spots` | Tıklanabilir alan var |
| `has_spot` | Bir alan gösteriliyor |
| `spot` | Gösterilen alanın adı |
| `show_spots` | Alanlar gösteriliyor |

## Stiller

Bir stilin (`styles/<ad>.style.json`) alanları.

### Konuşma kutusu

| Alan | Yazılışı | Tür |
|---|---|---|
| Çerçeve | `border_color` | `color` |
| Çerçeve kalınlığı | `border_thickness` | `float` |
| Zemin | `box_color` | `color` |
| Zemin opaklığı | `box_opacity` | `float` |
| Köşe yuvarlaklığı | `corner_radius` | `float` |
| Zemin görseli | `custom_box_texture` | `asset:image` |

### Konuşulan yazı

| Alan | Yazılışı | Tür |
|---|---|---|
| Yazı tipi | `font_family` | `font` |
| Boyut | `font_size` | `float` |
| Hiza | `text_alignment` | `enum`: `left` (Sol), `center` (Ortada), `right` (Sağ), `justify` (İki yana yasla) |
| Yazı rengi | `text_color` | `color` |

### Seçeneklerin zemini

| Alan | Yazılışı | Tür |
|---|---|---|
| Zemin | `option.background_color` | `color` |
| Zemin görseli | `option.background_image` | `asset:image` |
| Çerçeve | `option.border_color` | `color` |
| Çerçeve kalınlığı | `option.border_thickness` | `float` |
| Köşe yuvarlaklığı | `option.corner_radius` | `float` |
| Kullanılamazken zemin | `option.disabled_color` | `color` |
| Üzerindeyken zemin | `option.hover_color` | `color` |
| Opaklık | `option.opacity` | `float` |
| Kalan süre çubuğu | `option.timer_color` | `color` |

### Seçeneklerin yazısı

| Alan | Yazılışı | Tür |
|---|---|---|
| Yazı tipi | `option.font_family` | `font` |
| Boyut | `option.font_size` | `float` |
| Hiza | `option.text_alignment` | `enum`: `left` (Sol), `center` (Ortada), `right` (Sağ), `justify` (İki yana yasla) |
| Yazı rengi | `option.text_color` | `color` |

### Seçeneklerin yeri

| Alan | Yazılışı | Tür |
|---|---|---|
| Aralık | `option.gap` | `float` |
| Yükseklik | `option.height` | `float` |
| Genişlik | `option.width` | `float` |
| Soldan | `option.x` | `float` |
| Üstten | `option.y` | `float` |

### Farklı görünen seçenekler

| Alan | Yazılışı | Tür |
|---|---|---|
| Sırayla seçenekler | `buttons` | `list<struct>` |

### Konuşanın adı

| Alan | Yazılışı | Tür |
|---|---|---|
| Renk | `speaker_color` | `color` |
| Yazı tipi | `speaker_font_family` | `font` |
| Boyut | `speaker_font_size` | `float` |
