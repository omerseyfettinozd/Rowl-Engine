#!/usr/bin/env bash
# Makes an APK of a packed game, without Gradle:
#   apps/rowl-player-android/build.sh <game.rowlpkg> <game.apk> [arm64-v8a|x86_64]
# x86_64 is for emulators. With TRIAL=1 the game plays by itself and the log tells how fast it was.
# Signs with the debug key of this computer, so it is only for tests.
set -euo pipefail
# In Turkish the capital of i is another letter.
export LC_ALL=C
game=$(realpath "$1") out=$(realpath -m "$2") abi=${3:-arm64-v8a}
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../.."
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
ndk=${ANDROID_NDK_HOME:-$sdk/ndk/28.2.13676358}
tools=$sdk/build-tools/36.0.0
bin=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
case $abi in
  arm64-v8a) target=aarch64-linux-android ;;
  x86_64) target=x86_64-linux-android ;;
  *) echo "unknown: $abi" >&2; exit 2 ;;
esac
# API 28 is Android 9, the oldest one that is supported.
name=${target//-/_}
export "CC_$name=$bin/${target}28-clang" "CXX_$name=$bin/${target}28-clang++" "AR_$name=$bin/llvm-ar"
export "CARGO_TARGET_${name^^}_LINKER=$bin/${target}28-clang"
# Opus is built with CMake, which looks for these.
export ANDROID_NDK_HOME=$ndk ANDROID_NDK_ROOT=$ndk
command -v ninja >/dev/null || PATH=$PATH:$(dirname "$(ls "$sdk"/cmake/*/bin/ninja | tail -1)")
cargo build --locked --release -p rowl-player-android --target "$target" ${TRIAL:+--features trial}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/apk/lib/$abi" "$work/assets"
"$bin/llvm-strip" -o "$work/apk/lib/$abi/librowl_player_android.so" \
  "target/$target/release/librowl_player_android.so"
# Luau and Basis Universal are C++.
"$bin/llvm-strip" -o "$work/apk/lib/$abi/libc++_shared.so" \
  "$ndk/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/$target/libc++_shared.so"
cp "$game" "$work/assets/game.rowlpkg"
# Neither the game nor the libraries may be compressed: both are read where they lie.
"$tools/aapt2" link -o "$work/base.apk" --manifest "$here/AndroidManifest.xml" \
  -I "$sdk/platforms/android-36/android.jar" -A "$work/assets" -0 rowlpkg
(cd "$work/apk" && zip -q -0 -r ../base.apk lib)
"$tools/zipalign" -P 16 -f 4 "$work/base.apk" "$work/aligned.apk"
"$tools/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out "$out" "$work/aligned.apk"
rm -f "$out.idsig"
ls -la "$out"
