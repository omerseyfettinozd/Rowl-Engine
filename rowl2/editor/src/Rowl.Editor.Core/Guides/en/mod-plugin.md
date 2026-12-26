# WebAssembly plugin

For a calculation where Luau is too slow, your mod can carry a WebAssembly file. Most mods do not need it.

The plugin only does calculations: it cannot see files, the internet, the clock, or the story, and it remembers nothing between two calls. So it gives the same result on every device and does not break saves.

## Calling

Add the `.wasm` file to your project and select it as {{Export.Mod.Plugin}} in the {{Panel.Export}} panel. From a script:

```lua
local morse = rowl.call("morse", "The lighthouse is here")
```

## Contract

Values go and come as JSON. The plugin exports these:

| Name | What it does |
|---|---|
| `memory` | The plugin's memory |
| `rowl_alloc(size: i32) -> i32` | Makes room for values; 0 if there is no room |
| `name(at: i32, size: i32) -> i64` | Your function. At that address it finds the values as a JSON list. It returns the address of the answer in the upper 32 bits and its length in the lower 32 bits; 0 if there is no answer |

`rowl.fail(at: i32, size: i32)` can be imported: it ends the call with a message shown to the author. Any other import is rejected. If the compiler puts `_initialize`, that is called first.

## Limits

- File at most 8 MB, memory 16 MB, values and answer 1 MB.
- 20 million steps per call. Steps are counted, not time; it ends at the same place on a slow phone too.

An example written in Rust, with its build script: `samples/signal/plugin` in the engine source.
