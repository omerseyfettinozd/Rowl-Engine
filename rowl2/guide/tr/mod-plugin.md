# WebAssembly eklentisi

Luau'nun yavaş kaldığı bir hesap için modun bir WebAssembly dosyası taşıyabilir. Çoğu mod için gerekmez.

Eklenti yalnız hesap yapar: dosya, internet, saat ve hikâyeyi göremez, iki çağrı arasında hiçbir şey hatırlamaz. Bu yüzden her cihazda aynı sonucu verir ve kayıtları bozmaz.

## Çağırmak

`.wasm` dosyasını projene ekle ve **Dışa aktar** panelinde **WebAssembly eklentisi** olarak seç. Betikten:

```lua
local mors = rowl.call("morse", "Fener burada")
```

## Sözleşme

Değerler JSON olarak gider ve gelir. Eklenti şunları dışa açar:

| Ad | Ne yapar |
|---|---|
| `memory` | Eklentinin belleği |
| `rowl_alloc(size: i32) -> i32` | Değerler için yer verir; yer yoksa 0 |
| `ad(at: i32, size: i32) -> i64` | Senin işlevin. O adreste JSON listesi olarak değerleri bulur. Cevabın adresini üst 32 bitte, uzunluğunu alt 32 bitte döndürür; cevap yoksa 0 |

`rowl.fail(at: i32, size: i32)` içe alınabilir: çağrıyı, yazara görünen bir iletiyle bitirir. Başka içe alma reddedilir. Derleyicinin koyduğu `_initialize` varsa önce o çağrılır.

## Sınırlar

- Dosya en çok 8 MB, bellek 16 MB, değerler ve cevap 1 MB.
- Çağrı başına 20 milyon adım. Süre değil adım sayılır; yavaş telefonda da aynı yerde biter.

Rust ile yazılmış, derleme betiğiyle birlikte örnek: motorun kaynağındaki `samples/signal/plugin`.
