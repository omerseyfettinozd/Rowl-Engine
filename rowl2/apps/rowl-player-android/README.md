# rowl-player-android

Oyunu telefonda oynatır. Oyun, APK'nın içinde `assets/game.rowlpkg` olarak durur ve oradan okunur.

```bash
./players.sh oyuncular android     # oyunsuz oyuncu: oyuncular/android/player.apk
cargo run --release -p rowl-pack -- <proje klasörü> <çıktı klasörü> \
    --key anahtar.key --players oyuncular --for android
```

Editörün “Dışa aktar” paneli de aynısını yapar: oyunu, adını, kimliğini ve simgesini hazır APK'ya koyup imzalar.

- En eski sistem Android 9 (API 28).
- Vulkan önce penceresiz yoklanır; yoksa, çalışmazsa ya da yazılımla taklit ediliyorsa OpenGL ES kullanılır.
- Günlük: `adb logcat -s RustStdoutStderr`.
- `TRIAL=1` ile derlenen oyuncu kendi oynar; sonuç günlükte ve `/sdcard/Android/data/com.rowl.player/files/trial.json` dosyasında (Honor günlük tutmaz).
