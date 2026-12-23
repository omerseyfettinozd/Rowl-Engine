# rowl-script

Luau betikleri, koşul değerlendirme ve kotalar.

Luau scripting, condition evaluation and quotas.

```lua
-- assets/scripts/shop.luau
function on_enter()
  rowl.var_set("gold", rowl.var_get("gold") + 5)
end
function on_line(line) print("line", line) end
function on_exit() end
```

- Nothing is kept between two calls except the variables, so saves and steps back stay right.
- A call that fails or takes longer than 5 ms changes nothing and becomes a story problem.
- No files, network, clock or random numbers.
