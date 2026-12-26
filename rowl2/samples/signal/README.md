# Fener İşareti / Signal to the Sea

`samples/lighthouse` oyunu için örnek mod: bir seçenek, iki sahne, bir resim, İngilizce çevirisi, bir betik ve bir WASM eklentisi.

A sample mod for the game in `samples/lighthouse`: an option, two scenes, a picture, a translation, a script and a WebAssembly plugin.

| | |
|---|---|
| `mod/` | Modun oyundan farkı / what the mod changes |
| `plugin/morse.rs` | Eklentinin kaynağı / source of the plugin |
| `plugin/build.sh` | `mod/assets/plugins/morse.wasm` dosyasını yapar / builds it |

Editörde: oyunu aç, ana ekrandan “mod başlat”, `mod/` içindekileri yeni projeye kopyala. Komut satırında:

```bash
cd rowl2
cargo run -p rowl-pack -- samples/lighthouse /tmp/signal --mod sample.signal --name "Fener İşareti" --author Rowl
cp -r samples/signal/mod/. /tmp/signal/
cargo run -p rowl-pack -- /tmp/signal /tmp/out --key /tmp/author.key --players /tmp/players --for mod
cargo run -p rowl-player -- samples/lighthouse --window --mod "/tmp/out/Signal to the Sea-1.0.0.rowlmod"
```

Oyunun paketi aynı anahtarla imzalanırsa bu dosya bir ek pakettir (DLC): oyuncuya sorulmadan açılır.

Signed with the key of the game, the file is an additional package (DLC) and needs no question.
