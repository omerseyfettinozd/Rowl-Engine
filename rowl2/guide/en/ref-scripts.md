# Script functions

Everything scripts can use. The language is Luau. How to start is on the [Scripts](scripts.md) page.

## Functions

### rowl.call

```lua
rowl.call: (name: string, ...any) -> any
```

Calls a function in the mod's WebAssembly plugin. The game's own scripts have no plugin. [WebAssembly plugin](mod-plugin.md)

### rowl.get

```lua
rowl.get: (object: string, field: string) -> any
```

Reads a field of an object in the scene: `rowl.get("Lamp", "sprite.opacity")`

### rowl.on

```lua
rowl.on: (moment: Moment, handler: (event: Event) -> ()) -> ()
```

Runs a function when a moment comes. In the event, `name` and `line` are present, and in a choice, `option` and `id`. Several functions can wait for the same moment.

### rowl.play

```lua
rowl.play: (sound: string, more: Sound?) -> ()
```

Plays a sound. If no channel is written, it is an effect: `rowl.play("audio/rain.ogg", { channel = "ambience", bed = "rain", seconds = 2 })`

### rowl.scene

```lua
rowl.scene: string
```

The name of the current scene. It is not a function; it is read directly.

### rowl.set

```lua
rowl.set: (object: string, field: string, value: any, seconds: number?, easing: string?) -> ()
```

Changes an object in the scene. If a duration is given, place, scale, rotation, opacity, color, and camera change slowly; other fields change immediately: `rowl.set("Door", "transform.position", { 400, 300 }, 1, "ease_out")`

### rowl.stop

```lua
rowl.stop: (channel: Channel, more: Stop?) -> ()
```

Silences a channel or a single ambient sound by name: `rowl.stop("music", { seconds = 2 })`

### rowl.var_change

```lua
rowl.var_change: (name: string, how: Change, value: any?, key: string?) -> ()
```

Changes a variable with an operation: `rowl.var_change("money", "add", 5)`. For a table, the last value is the name to write to.

### rowl.var_get

```lua
rowl.var_get: (name: string) -> any
```

A variable's current value.

### rowl.var_set

```lua
rowl.var_set: (name: string, value: any) -> ()
```

Gives a new value to a variable. Its type must be the same as the variable's.

### has

```lua
has: (all: any, one: any) -> boolean
```

Says whether a value is in a list or a table. Also used in conditions.

## Functions that run by themselves

If you write a function with one of these names in a script, it runs by itself when its moment comes.

| Written as | What |
|---|---|
| `function on_choice(option: number, id: string)` | When the player chooses. The option's order (starting at 1) and ID |
| `function on_enter(line: number)` | When entering a scene. Which line you are on |
| `function on_exit(line: number)` | When leaving a scene. Which line you are on |
| `function on_line(line: number)` | At every line. The line's number, starting at 1 |

## Names that are used

### Moments (rowl.on)

| Written as | What |
|---|---|
| `enter` | When entering a scene |
| `line` | At every line |
| `choice` | When the player chooses |
| `exit` | When leaving a scene |

### Changes (rowl.var_change)

| Written as | What |
|---|---|
| `set` | Gives a new value |
| `add` | Adds |
| `sub` | Subtracts |
| `toggle` | Makes true false and false true; takes no value |
| `push` | Adds to the end of the list |
| `remove` | Removes the value from a list, the name from a table |
| `set_key` | Gives a value to a name in a table |

### Channels

| Written as | What |
|---|---|
| `sound` | Effects |
| `music` | Music |
| `ambience` | Ambience |
| `voice` | Voice |
| `ui` | Interface |

### Settings of a sound (rowl.play)

| Written as | What |
|---|---|
| `channel` | Which channel it plays on |
| `bed` | The name of the ambient sound; a new one with the same name takes the place of the old one |
| `filter` | Filter: `telephone`, `underwater`, `cave` |
| `gain` | Sound level, 1 is normal |
| `pitch` | Pitch, 1 is normal |
| `delay` | How many seconds later it starts |
| `seconds` | Fade in or transition time, in seconds |
| `slot` | A new sound in the same slot cuts off the old one |
| `loop` | Whether it starts again when it ends |

### Variables of the engine

| Written as | What |
|---|---|
| `installed_mods` | The IDs of the enabled mods and add-on packages. Read only |

## Functions of Luau itself

These functions of the language itself are available. `math.random` is the die stored with the save.

| Library | Functions |
|---|---|
|  | `assert`, `error`, `getmetatable`, `has`, `ipairs`, `next`, `pairs`, `pcall`, `print`, `rawequal`, `rawget`, `rawlen`, `rawset`, `select`, `setmetatable`, `tonumber`, `tostring`, `type`, `typeof`, `unpack`, `xpcall` |
| `bit32` | `arshift`, `band`, `bnot`, `bor`, `btest`, `bxor`, `byteswap`, `countlz`, `countrz`, `extract`, `lrotate`, `lshift`, `replace`, `rrotate`, `rshift` |
| `coroutine` | `close`, `create`, `isyieldable`, `resume`, `running`, `status`, `wrap`, `yield` |
| `math` | `abs`, `acos`, `asin`, `atan`, `atan2`, `ceil`, `clamp`, `cos`, `cosh`, `deg`, `e`, `exp`, `floor`, `fmod`, `frexp`, `huge`, `isfinite`, `isinf`, `isnan`, `ldexp`, `lerp`, `log`, `log10`, `map`, `max`, `min`, `modf`, `nan`, `noise`, `phi`, `pi`, `pow`, `rad`, `random`, `round`, `sign`, `sin`, `sinh`, `sqrt`, `sqrt2`, `tan`, `tanh`, `tau` |
| `string` | `byte`, `char`, `find`, `format`, `gmatch`, `gsub`, `len`, `lower`, `match`, `pack`, `packsize`, `rep`, `reverse`, `split`, `sub`, `unpack`, `upper` |
| `table` | `clear`, `clone`, `concat`, `create`, `find`, `foreach`, `foreachi`, `freeze`, `getn`, `insert`, `isfrozen`, `maxn`, `move`, `pack`, `remove`, `sort`, `unpack` |
| `utf8` | `char`, `charpattern`, `codepoint`, `codes`, `len`, `offset` |
