#!/usr/bin/env bash
# wgpu adayını Android (aarch64) için derler, APK'yı (Gradle'sız) paketler; telefon bağlıysa koşturur.
# Kullanım: scripts/android.sh [build|run]
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
BT=$SDK/build-tools/36.0.0
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
OUT=target/android; mkdir -p "$OUT/apk/lib/arm64-v8a"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android26-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android26-clang
export AR_aarch64_linux_android=$TC/llvm-ar
cargo build -p wgpu-app --lib --release --target aarch64-linux-android --features embed
cp target/aarch64-linux-android/release/librt_wgpu.so "$OUT/apk/lib/arm64-v8a/"
"$TC/llvm-strip" "$OUT/apk/lib/arm64-v8a/librt_wgpu.so"
"$BT/aapt2" link -o "$OUT/base.apk" --manifest android/AndroidManifest.xml -I "$SDK/platforms/android-36/android.jar"
(cd "$OUT/apk" && zip -q -0 -r ../base.apk lib)
"$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"
"$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out "$OUT/rt-spike.apk" "$OUT/aligned.apk"
ls -la "$OUT/rt-spike.apk" "$OUT/apk/lib/arm64-v8a/librt_wgpu.so"
[ "${1:-build}" = run ] || exit 0
for s in $(adb devices | awk 'NR>1 && $2=="device"{print $1}'); do
  model=$(adb -s "$s" shell getprop ro.product.model | tr -d '\r')
  echo "== $s $model"
  adb -s "$s" install -r "$OUT/rt-spike.apk" >/dev/null
  adb -s "$s" shell input keyevent KEYCODE_WAKEUP
  adb -s "$s" logcat -c
  adb -s "$s" shell am force-stop com.rowl.rtspike
  adb -s "$s" shell am start -W -n com.rowl.rtspike/android.app.NativeActivity | tee "results/android-$model-amstart.txt"
  sleep 3.5; adb -s "$s" exec-out screencap -p > "screenshots/android-$model.png" || true
  sleep 2; adb -s "$s" shell dumpsys meminfo com.rowl.rtspike > "results/android-$model-meminfo.txt" || true
  sleep 8; adb -s "$s" logcat -d -s rt:I | grep RT_REPORT > "results/android-$model.txt" || true
done
