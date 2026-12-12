#!/usr/bin/env bash
# slice-player'i Android icin derler, APK'yi (Gradle'siz) paketler; `run` ile telefona kurar.
# Kullanim: scripts/android.sh [build|run]   (varsayilan ABI: arm64-v8a)
#           ABI=x86_64 scripts/android.sh build   (emulator APK'si)
# Oyun dizini: SLICE_GAME (varsayilan: spikes/slice/game). game/assets/fonts yoksa
# samples/first_light'tan gecici bir game dizini kurulur.
# Telefona dokunan adb adimlari flock altindadir (betik kilidi kendi alir).
set -euo pipefail
if [ -z "${SLICE_LOCKED:-}" ]; then
  mkdir -p /tmp/claude-1000
  SLICE_LOCKED=1 exec flock /tmp/claude-1000/honor.lock bash "$0" "$@"
fi
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
BT=$SDK/build-tools/36.0.0
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
ABI=${ABI:-arm64-v8a}
case "$ABI" in
  arm64-v8a)
    RUST_TARGET=aarch64-linux-android
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android26-clang
    export CC_aarch64_linux_android=$TC/aarch64-linux-android26-clang
    export CXX_aarch64_linux_android=$TC/aarch64-linux-android26-clang++
    TRIPLE=aarch64-linux-android
    export AR_aarch64_linux_android=$TC/llvm-ar
    ;;
  x86_64)
    RUST_TARGET=x86_64-linux-android
    export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$TC/x86_64-linux-android26-clang
    export CC_x86_64_linux_android=$TC/x86_64-linux-android26-clang
    export CXX_x86_64_linux_android=$TC/x86_64-linux-android26-clang++
    TRIPLE=x86_64-linux-android
    export AR_x86_64_linux_android=$TC/llvm-ar
    ;;
  *)
    echo "SLICE_HATA desteklenmeyen ABI=$ABI (beklenen: arm64-v8a veya x86_64)" >&2
    exit 2
    ;;
esac
SLICE_ROOT="$PWD"
REPO="$PWD/../.."
GAME_DIR=${SLICE_GAME:-$SLICE_ROOT/game}
BUILD_GAME="$GAME_DIR"
if [ ! -d "$GAME_DIR/assets/fonts" ]; then
  echo "SLICE_UYARI $GAME_DIR/assets/fonts yok; ornekler samples/first_light'tan aliniyor" >&2
  STAGE=target/android/game-staging
  mkdir -p "$STAGE/assets"
  cp -r "$REPO/samples/first_light/Assets/fonts" "$STAGE/assets/"
  cp -r "$REPO/samples/first_light/Assets/images" "$STAGE/assets/"
  BUILD_GAME="$STAGE"
fi
OUT=target/android; mkdir -p "$OUT/apk/lib/$ABI"
cargo build -p slice-player --lib --release --target "$RUST_TARGET"
cp "target/$RUST_TARGET/release/libslice_player.so" "$OUT/apk/lib/$ABI/"
"$TC/llvm-strip" "$OUT/apk/lib/$ABI/libslice_player.so"
# Luau (C++) libc++_shared ister.
cp "$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/$TRIPLE/libc++_shared.so" "$OUT/apk/lib/$ABI/"
"$BT/aapt2" link -o "$OUT/base.apk" --manifest android/AndroidManifest.xml -I "$SDK/platforms/android-36/android.jar" -A "$BUILD_GAME"
(cd "$OUT/apk" && zip -q -0 -r ../base.apk "lib/$ABI")
"$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"
"$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out "$OUT/slice-player.apk" "$OUT/aligned.apk"
ls -la "$OUT/slice-player.apk" "$OUT/apk/lib/$ABI/libslice_player.so"
[ "${1:-build}" = run ] || exit 0
for s in $(adb devices | awk 'NR>1 && $2=="device"{print $1}'); do
  if [ "$ABI" = x86_64 ]; then
    case "$s" in emulator-*) ;; *) continue ;; esac
  fi
  model=$(adb -s "$s" shell getprop ro.product.model | tr -d '\r')
  echo "== $s $model"
  adb -s "$s" install -r "$OUT/slice-player.apk" >/dev/null
  adb -s "$s" shell input keyevent KEYCODE_WAKEUP
  adb -s "$s" logcat -c
  adb -s "$s" shell am force-stop com.rowl.sliceplayer
  adb -s "$s" shell am start -W -n com.rowl.sliceplayer/android.app.NativeActivity
  echo "== autoplay olcumu icin: scripts/android-run.sh"
done
