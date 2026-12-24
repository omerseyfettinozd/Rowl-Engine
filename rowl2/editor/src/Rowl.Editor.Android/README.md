# Rowl.Editor.Android

Editörün Android girişi. Çözümde değil: .NET'in Android iş yükünü ister, kapı onsuz da koşar.
The way into the editor on Android. Not in the solution, because it needs the Android workload of .NET.

```bash
src/Rowl.Editor.Android/build.sh editor.apk            # telefon / phone
src/Rowl.Editor.Android/build.sh editor.apk x86_64     # emülatör / emulator
src/Rowl.Editor.Android/build.sh editor.apk arm64-v8a ~/.cache/rowl-players
```

Üçüncü değer `players.sh` ile üretilen oyuncuların klasörüdür; onunla telefondan da oyun çıkar (APK ~47 MB yerine ~96 MB).
The third one is the folder that `players.sh` filled; with it, games can be exported on the phone too.

- .NET 10 + `android` iş yükü (`~/.dotnet` ya da `DOTNET`), JDK 21 (`~/.local/share/jdk-21` ya da `JAVA_HOME_21`), NDK 28.2.
- Motor gerçek dosya ister; Android bunu yalnız uygulamanın kendi klasöründe verir. Projeler oraya kopyalanır, "Klasöre ver" ile geri çıkar.
- Uzun metinler sistemin `EditText` kutusudur (ADR 0006). O sırada üstüne Avalonia içeriği çizilemez.
- Android 9'da `adb shell input tap` parmak sayılmaz; `adb emu event mouse x y 0 1` kullan.
