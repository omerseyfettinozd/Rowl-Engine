# api

Modların, betiklerin ve ekranların dayandığı her şey. Motor yazar, elle değiştirilmez:

```bash
ROWL_BLESS=1 cargo test -p rowl-stage --test api
```

- `rowl-api.json`: betik işlevleri, bildirim izinleri, bileşen alanları, dosya biçimleri, ekran parçaları ve eylemleri.
- `rowl.d.luau`: aynı işlevlerin türleri; `luau-lsp` kullanan editörler için.
- `released.json`: oyuncularda olan son yayımın `rowl-api.json` kopyası. İlk yayımla birlikte konur.

`released.json` varken kapı şunu ister:

- bir şey eklenirse `rowl_mods::API` içindeki ikinci sayı artar,
- bir şey kalkar ya da değişirse birinci sayı artar. Sona eklenen isteğe bağlı (`?`) parametre eklemedir.
