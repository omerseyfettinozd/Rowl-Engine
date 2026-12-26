# Betik işlevleri

Betiklerin kullanabildiği her şey. Dili Luau'dur. Nasıl başlanacağı [Betikler](scripts.md) sayfasındadır.

## İşlevler

### rowl.call

```lua
rowl.call: (name: string, ...any) -> any
```

Modun WebAssembly eklentisindeki bir işlevi çağırır. Oyunun kendi betiklerinde eklenti yoktur. [WebAssembly eklentisi](mod-plugin.md)

### rowl.get

```lua
rowl.get: (object: string, field: string) -> any
```

Sahnedeki bir nesnenin alanını okur: `rowl.get("Lamba", "sprite.opacity")`

### rowl.on

```lua
rowl.on: (moment: Moment, handler: (event: Event) -> ()) -> ()
```

Bir an gelince işlevi çalıştırır. Olayda `name`, `line` ve seçimde `option` ile `id` bulunur. Birden çok işlev aynı anı bekleyebilir.

### rowl.play

```lua
rowl.play: (sound: string, more: Sound?) -> ()
```

Ses çalar. Kanal yazılmazsa efekttir: `rowl.play("audio/rain.ogg", { channel = "ambience", bed = "yagmur", seconds = 2 })`

### rowl.scene

```lua
rowl.scene: string
```

Şu anki sahnenin adı. İşlev değildir, doğrudan okunur.

### rowl.set

```lua
rowl.set: (object: string, field: string, value: any, seconds: number?, easing: string?) -> ()
```

Sahnedeki bir nesneyi değiştirir. Süre verilirse yer, ölçek, dönüş, opaklık, renk ve kamera yavaşça değişir; öteki alanlar hemen: `rowl.set("Kapı", "transform.position", { 400, 300 }, 1, "ease_out")`

### rowl.stop

```lua
rowl.stop: (channel: Channel, more: Stop?) -> ()
```

Bir kanalı ya da adıyla tek bir ortam sesini susturur: `rowl.stop("music", { seconds = 2 })`

### rowl.var_change

```lua
rowl.var_change: (name: string, how: Change, value: any?, key: string?) -> ()
```

Değişkeni bir işlemle değiştirir: `rowl.var_change("para", "add", 5)`. Tabloda son değer hangi ada yazılacağıdır.

### rowl.var_get

```lua
rowl.var_get: (name: string) -> any
```

Bir değişkenin şimdiki değeri.

### rowl.var_set

```lua
rowl.var_set: (name: string, value: any) -> ()
```

Değişkene yeni değer verir. Türü değişkeninkiyle aynı olmalı.

### has

```lua
has: (all: any, one: any) -> boolean
```

Listede ya da tabloda bir değerin olup olmadığını söyler. Koşullarda da kullanılır.

## Kendiliğinden çalışan işlevler

Betikte bu adla bir işlev yazarsan anı gelince kendiliğinden çalışır.

| Yazılışı | Ne |
|---|---|
| `function on_choice(option: number, id: string)` | Oyuncu seçince. Seçeneğin sırası (1'den başlar) ve kimliği |
| `function on_enter(line: number)` | Sahneye girilince. Hangi satırda olunduğu |
| `function on_exit(line: number)` | Sahneden çıkarken. Hangi satırda olunduğu |
| `function on_line(line: number)` | Her satırda. Satırın numarası, 1'den başlar |

## Kullanılan adlar

### Anlar (rowl.on)

| Yazılışı | Ne |
|---|---|
| `enter` | Sahneye girilince |
| `line` | Her satırda |
| `choice` | Oyuncu seçince |
| `exit` | Sahneden çıkarken |

### İşlemler (rowl.var_change)

| Yazılışı | Ne |
|---|---|
| `set` | Yeni değer verir |
| `add` | Ekler |
| `sub` | Çıkarır |
| `toggle` | Doğruyu yanlış, yanlışı doğru yapar; değer almaz |
| `push` | Listenin sonuna ekler |
| `remove` | Listeden değeri, tablodan adı çıkarır |
| `set_key` | Tabloda bir ada değer verir |

### Kanallar

| Yazılışı | Ne |
|---|---|
| `sound` | Efekt |
| `music` | Müzik |
| `ambience` | Ortam |
| `voice` | Seslendirme |
| `ui` | Arayüz |

### Sesin ayarları (rowl.play)

| Yazılışı | Ne |
|---|---|
| `channel` | Hangi kanalda çalacağı |
| `bed` | Ortam sesinin adı; aynı adla yenisi eskisinin yerine geçer |
| `filter` | Süzgeç: `telephone`, `underwater`, `cave` |
| `gain` | Ses düzeyi, 1 olağan |
| `pitch` | Perde, 1 olağan |
| `delay` | Kaç saniye sonra başlayacağı |
| `seconds` | Belirme ya da geçiş süresi, saniye |
| `slot` | Aynı yuvaya gelen yeni ses eskisini keser |
| `loop` | Bitince baştan başlasın mı |

### Motorun değişkenleri

| Yazılışı | Ne |
|---|---|
| `installed_mods` | Açık modların ve ek paketlerin kimlik listesi. Yalnız okunur |

## Luau'nun kendi işlevleri

Dilin kendi işlevlerinden bunlar açıktır. `math.random` kayıtla birlikte saklanan zardır.

| Kitaplık | İşlevler |
|---|---|
|  | `assert`, `error`, `getmetatable`, `has`, `ipairs`, `next`, `pairs`, `pcall`, `print`, `rawequal`, `rawget`, `rawlen`, `rawset`, `select`, `setmetatable`, `tonumber`, `tostring`, `type`, `typeof`, `unpack`, `xpcall` |
| `bit32` | `arshift`, `band`, `bnot`, `bor`, `btest`, `bxor`, `byteswap`, `countlz`, `countrz`, `extract`, `lrotate`, `lshift`, `replace`, `rrotate`, `rshift` |
| `coroutine` | `close`, `create`, `isyieldable`, `resume`, `running`, `status`, `wrap`, `yield` |
| `math` | `abs`, `acos`, `asin`, `atan`, `atan2`, `ceil`, `clamp`, `cos`, `cosh`, `deg`, `e`, `exp`, `floor`, `fmod`, `frexp`, `huge`, `isfinite`, `isinf`, `isnan`, `ldexp`, `lerp`, `log`, `log10`, `map`, `max`, `min`, `modf`, `nan`, `noise`, `phi`, `pi`, `pow`, `rad`, `random`, `round`, `sign`, `sin`, `sinh`, `sqrt`, `sqrt2`, `tan`, `tanh`, `tau` |
| `string` | `byte`, `char`, `find`, `format`, `gmatch`, `gsub`, `len`, `lower`, `match`, `pack`, `packsize`, `rep`, `reverse`, `split`, `sub`, `unpack`, `upper` |
| `table` | `clear`, `clone`, `concat`, `create`, `find`, `foreach`, `foreachi`, `freeze`, `getn`, `insert`, `isfrozen`, `maxn`, `move`, `pack`, `remove`, `sort`, `unpack` |
| `utf8` | `char`, `charpattern`, `codepoint`, `codes`, `len`, `offset` |
