# rowl-player-android

Oyunu telefonda oynatır. Oyun, APK'nın içinde `assets/game.rowlpkg` olarak durur ve oradan okunur.

```bash
cargo run --release -p rowl-pack -- <proje klasörü> oyun.rowlpkg --key anahtar.key
apps/rowl-player-android/build.sh oyun.rowlpkg oyun.apk            # telefon
apps/rowl-player-android/build.sh oyun.rowlpkg oyun.apk x86_64     # emülatör
```

- En eski sistem Android 9 (API 28).
- Vulkan önce penceresiz yoklanır; yoksa, çalışmazsa ya da yazılımla taklit ediliyorsa OpenGL ES kullanılır.
- Günlük: `adb logcat -s RustStdoutStderr`.
- `TRIAL=1` ile derlenen oyuncu kendi oynar; sonuç günlükte ve `/sdcard/Android/data/com.rowl.player/files/trial.json` dosyasında (Honor günlük tutmaz).
