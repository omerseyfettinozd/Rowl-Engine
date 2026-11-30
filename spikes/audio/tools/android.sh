#!/usr/bin/env bash
# K6 Android: derle → APK → kur → çalıştır → logcat'ten sonuç topla.
# Kullanım:
#   tools/android.sh build            # yalnız APK (target/android/rowl-audio-spike.apk)
#   tools/android.sh run [plan.txt]   # kur + (isteğe bağlı plan gönder) + başlat + PLAN_DONE'a kadar sonuçları yaz
#   tools/android.sh stop             # uygulamayı kapat (am force-stop)
# Ortam: ANDROID_SERIAL (ör. AU3NVB5827001753), NDK=~/Android/Sdk/ndk/28.2.13676358
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=${NDK:-$SDK/ndk/28.2.13676358}
BT=$SDK/build-tools/36.0.0
API=26
PKG=com.rowl.audiospike
TRIPLE=aarch64-linux-android
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
OUT=target/android
APK=$OUT/rowl-audio-spike.apk

build() {
  export CC_aarch64_linux_android=$TC/${TRIPLE}${API}-clang
  export CXX_aarch64_linux_android=$TC/${TRIPLE}${API}-clang++
  export AR_aarch64_linux_android=$TC/llvm-ar
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$CC_aarch64_linux_android
  export ANDROID_NDK_HOME=$NDK ANDROID_NDK_ROOT=$NDK
  [ -f assets/gen/long_10min.opus ] || tools/gen_assets.sh
  cargo build --release --target $TRIPLE -p audio-android
  rm -rf $OUT/stage && mkdir -p $OUT/stage/lib/arm64-v8a
  cp target/$TRIPLE/release/libaudio_android.so $OUT/stage/lib/arm64-v8a/
  $BT/aapt2 link -o $OUT/base.apk --manifest android/apk/AndroidManifest.xml \
     -I $SDK/platforms/android-36/android.jar -A assets
  (cd $OUT/stage && zip -q -r ../base.apk lib)
  $BT/zipalign -f -p 4 $OUT/base.apk $OUT/aligned.apk
  KS=$HOME/.android/debug.keystore
  [ -f "$KS" ] || keytool -genkeypair -keystore "$KS" -storepass android -alias androiddebugkey \
     -keypass android -keyalg RSA -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
  $BT/apksigner sign --ks "$KS" --ks-pass pass:android --out $APK $OUT/aligned.apk
  ls -la $APK
}

run() {
  adb install -r $APK >/dev/null
  if [ -n "${1:-}" ]; then
    adb shell mkdir -p /sdcard/Android/data/$PKG/files
    adb push "$1" /sdcard/Android/data/$PKG/files/plan.txt >/dev/null
  else
    adb shell rm -f /sdcard/Android/data/$PKG/files/plan.txt
  fi
  adb shell am force-stop $PKG
  adb logcat -c
  LOG=$OUT/logcat.txt
  adb logcat -v brief -s RowlAudio:I > $LOG &
  LP=$!
  adb shell am start -n $PKG/android.app.NativeActivity >/dev/null
  until grep -q PLAN_DONE $LOG; do sleep 2; done
  kill $LP
  sed 's/^I\/RowlAudio( *[0-9]*): common: //' $LOG
}

case "${1:-build}" in
  build) build ;;
  run) shift; run "${1:-}" ;;
  stop) adb shell am force-stop $PKG ;;
  *) echo "kullanım: $0 build|run [plan]|stop"; exit 2 ;;
esac
