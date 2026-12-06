# Karakter İfade Animasyonu Sözleşmesi

Kod ile bu belge çelişirse **kod kazanır**, belge düzeltilir.
Kaynaklar: `engine/include/rowl/scene/character_animation.hpp`
(+ `src/scene/character_animation.cpp`, saf mantık, SDL yok),
`Engine` sunum katmanı (`engine.cpp`), `c_api_character_animation.cpp`,
managed ayna `editor/Src/Native/NativeBridge.cs` +
`CharacterAnimationBridge.cs`. Testler: `tests/test_character_animation.cpp`
(`rowl_native_tests` gövdesinde, sanitizer kapsamında),
`editor/Tests/CharacterAnimationContractTests.cs`.

## 1. İfade biçimleri

| kind | Ne çizer |
|---|---|
| `image` | Tek sabit resim (`image`). |
| `sequence` | Kare dizisi: `frames` (PNG listesi) **ya da** `sheet` + `cols`/`rows`/`count`; `fps` (0,120], `loop` (vars. `true`). |
| `layered` | `layers` dizisi; **dizi sırası = çizim sırası** (ilk = en altta). |
| `skeleton` | Yalnız arayüz noktası (`ISkeletonExpressionBackend`). Arka uç yokken `fallback` resmi çizilir, `errors` tanı verir. |

Katman rolleri (`role`):

- `static` (vars.): `image` ya da kare dizisi (döngü/tek sefer).
- `blink`: kare dizisi her kırpmada bir kez oynar; aralık `interval: [min, max]`
  saniye (vars. `[2, 5]`, `0 < min <= max <= 120`). Kırpma dışında `idle`
  (opsiyonel) çizilir.
- `talk`: konuşurken kare dizisi döngüde; susunca `idle` (opsiyonel).

Katman başına `visible` (vars. `true`) ve `opacity` [0,1]. Editör fps için 8/12/24
önerir; motor (0,120] aralığındaki her değeri kabul eder.

## 2. Proje/sahne JSON şeması

Veri, mevcut `character` bileşeninin `data` objesine **yeni bir anahtar** olarak
girer: `data.animation`. Animatör bileşen `id`'siyle anahtarlanır.

```json
{"type":"character","id":"evelyn","enabled":true,
 "data":{"x":1440,"y":340,"width":360,"height":540,
  "animation":{
    "version":1,
    "expression":"neutral",
    "transition":0.25,
    "enter_fade":0.4,
    "speaker":"Evelyn",
    "seed":42,
    "expressions":{
      "neutral":{"kind":"layered","layers":[
        {"name":"pose","role":"static","image":"ev/pose.png"},
        {"name":"eyes","role":"blink","sheet":"ev/blink.png","cols":4,"rows":1,"fps":24,"interval":[2,5]},
        {"name":"mouth","role":"talk","frames":["ev/m0.png","ev/m1.png","ev/m2.png"],"fps":12,"idle":"ev/m_closed.png"}]},
      "walk":{"kind":"sequence","sheet":"ev/walk.png","cols":4,"rows":2,"count":7,"fps":12,"loop":true},
      "happy":{"kind":"image","image":"ev/happy.png"}}}}}
```

- `kind` yazılmazsa çıkarılır (`layers` → layered, `frames`/`sheet` → sequence,
  `skeleton` → skeleton, yoksa image).
- `expressions` obje ya da `[{ "name": ..., ... }]` dizisi olabilir; varsayılan
  ifade ilk tanımdır (obje biçiminde ad sırası).
- `transition`/`enter_fade`: 0..30 sn. `seed`: negatif olmayan tam sayı.
- **Geriye uyum:** `animation` yoksa eski yol (`sprite`, `sheet_*`, `layers`)
  bayt-birebir aynı çalışır. Bilinmeyen anahtarlar yok sayılır; `version` > 1
  bilinen alanlarla okunur. Bozuk `animation` sahneyi düşürmez: eski yola
  düşülür ve `last_error` tanı bırakır.
- Kanonik biçim: `RowlEngine_ValidateCharacterAnimationJson` → `normalized`
  (gidiş-dönüş testli).

## 3. Çalışma zamanı

- Saat yalnız `Step(dt>0)` ile ilerler (duraklatmada donar). Kare =
  `floor(elapsed*fps + 1e-6)`: sabit adımlı aynı `dt` dizisi her makinede aynı
  kareyi verir.
- Göz kırpma RNG'si tohumlanabilir **splitmix64**; `std::*_distribution`
  kullanılmaz (uygulamaya göre değişir). Aynı tohum + aynı `Step` dizisi =
  aynı kırpma zamanları.
- Konuşma (`talking`): konuşma satırı yazılırken (daktilo sürüyor) ve
  diyalog `speaker`'ı `animation.speaker` ile eşleşirken; `speaker` boşsa
  sahnede tek karakter varsa. Host `SetCharacterAnimationTalking` ile
  zorlayabilir (-1 otomatik, 0 kapalı, 1 açık).
- **İfade geçişi:** yeni ifade altta tam opak, eski ifade üstte `1-t` ile
  solar (aynı duruşlu katmanlarda arka plan sızmaz). Sahne güncellemesi aynı
  `id` ile farklı `expression` getirirse geçiş başlar; aynı tanım gelirse
  saatler korunur.
- **Sahneye giriş:** yeni `id` + `enter_fade > 0` → opaklık 0→1. Giriş
  efektleri oynatılmayan güncellemelerde (kayıt yükleme vb.) geçiş/belirme yok.
- Sunum: canlı listede karakter başına tek temsil kaydı durur (tween /
  konuşan vurgusu / dudak salınımı onun üzerinde çalışır); kare birleştirmenin
  sonunda katman çizimlerine genişler. Sprite sayfası hücresi
  `CharacterRenderData::sheetCell` ile çizilir; kare hash'ine yalnız
  `sheetCell >= 0` iken girer (eski kare hash'leri değişmez).

## 4. Kaynak ömrü ve hatalar

- Modül yalnız varlık **yollarını** tutar. Dokular `Window` doku önbelleğinde
  yaşar (RAII: `destroyCachedTexture`, bütçe/LRU). Sahne yüklenirken tüm kareler
  mevcut `loadTexture` yolundan ısıtılır (prefetch); pencere yoksa VFS
  varlık probu kullanılır.
- Eksik dosya: `missing asset 'x.png' (expression 'happy', layer 'eyes', frame 3)`.
  Izgaraya bölünmeyen sprite sayfası: gerçek doku boyutuyla
  `... is not divisible into a 3x1 grid ('sheet.png')`. Tanılar logda ve
  `GetCharacterAnimationStateJson` → `characters[].errors` içinde; eksik doku
  çizimde mevcut yer tutucuya düşer.

## 5. C API (`ROWL_ENGINE_CAPABILITY_CHARACTER_ANIMATION` = 67108864)

| Giriş | Not |
|---|---|
| `ValidateCharacterAnimationJson(json, buf, size, req)` | Handle'sız. `{"ok","error","normalized","assets"}`. |
| `SliceSpriteSheetJson(w, h, cols, rows, count, buf, size, req)` | Handle'sız. `[{"x","y","w","h"}]` satır-öncelikli. |
| `GetCharacterAnimationStateJson(h, buf, size, req)` | `{"characters":[{id, expression, kind, previous, transition_progress, enter_progress, talking, talk_override, animating, frame?, layers, draws, errors}], "last_error"}` |
| `SetCharacterAnimationExpression(h, id, expr, seconds)` | `seconds < 0` = şema varsayılanı, `0` = anında. |
| `SetCharacterAnimationTalking(h, id, mode)` | -1/0/1. |
| `SetCharacterAnimationSeed(h, id, seed)` | Kırpma zamanlayıcılarını yeni tohumla baştan kurar. |
| `SetCharacterAnimationLayerVisible(h, id, layer, visible)` | Geçerli ifadenin katmanı. |

Eklemeli ABI: eski girişler değişmedi; 7 yeni sembol `tools/abi_baseline.txt`'e
eklendi (255→262, `test_d18bii_abi_pin.py` sayımı), editör köprü sayımı
238=76+162 (legacy 162 aynı). Caller-buffer sözleşmesi ortaktır (NULL/0
boyut sorgusu, dar tampon temizlenir + `BUFFER_TOO_SMALL`). Guard: ölü handle
`INVALID_HANDLE`, yabancı thread `WRONG_THREAD`; geçersiz girdi
`INVALID_ARGUMENT` + `last_error`. Managed imzalar `c_api.h` prototiplerine
karşı `CharacterAnimationContractTests` ile kilitlidir.

## 6. Kapsam dışı

- İskelet (Spine vb.) arka ucu: yalnız `ISkeletonExpressionBackend` arayüzü.
- Editör arayüzü (zaman çizelgesi, fps seçici): veri modeli ve uçlar hazır.
