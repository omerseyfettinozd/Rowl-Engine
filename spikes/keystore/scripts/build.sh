#!/usr/bin/env bash
# Gradle'sız APK: javac -> d8 -> aapt2 link -> classes.dex zip'le -> zipalign -> apksigner.
# Kullanım: scripts/build.sh
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
BT="$SDK/build-tools/36.0.0"
ANDROID_JAR="$SDK/platforms/android-36/android.jar"
OUT=build
mkdir -p "$OUT/classes" "$OUT/dex"
if [ ! -f "$HOME/.android/debug.keystore" ]; then
  mkdir -p "$HOME/.android"
  keytool -genkeypair -keystore "$HOME/.android/debug.keystore" -storepass android \
    -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 \
    -validity 10000 -dname "CN=Android Debug,O=Android,C=US" >/dev/null 2>&1
fi
javac --release 17 -cp "$ANDROID_JAR" -d "$OUT/classes" java/com/rowl/kstest/MainActivity.java
"$BT/d8" --min-api 28 --lib "$ANDROID_JAR" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class' | sort)
"$BT/aapt2" link -o "$OUT/base.apk" --manifest AndroidManifest.xml -I "$ANDROID_JAR"
(cd "$OUT/dex" && zip -q -0 "../base.apk" classes.dex)
"$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"
"$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android \
  --key-pass pass:android --out "$OUT/keystore-spike.apk" "$OUT/aligned.apk"
"$BT/apksigner" verify --verbose "$OUT/keystore-spike.apk" >/dev/null
ls -la "$OUT/keystore-spike.apk"
