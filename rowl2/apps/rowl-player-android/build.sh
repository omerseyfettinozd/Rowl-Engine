#!/usr/bin/env bash
# Makes the player for phones, without Gradle; `rowl-pack --for android` puts games into it:
#   apps/rowl-player-android/build.sh <player.apk> [arm64-v8a] [x86_64]
# x86_64 is for emulators. With TRIAL=1 the game plays by itself and the log tells how fast it was.
set -euo pipefail
# In Turkish the capital of i is another letter.
export LC_ALL=C
out=$(realpath -m "$1")
shift
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../.."
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
ndk=${ANDROID_NDK_HOME:-$sdk/ndk/28.2.13676358}
tools=$sdk/build-tools/36.0.0
bin=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
# Opus is built with CMake, which looks for these.
export ANDROID_NDK_HOME=$ndk ANDROID_NDK_ROOT=$ndk
command -v ninja >/dev/null || PATH=$PATH:$(dirname "$(ls "$sdk"/cmake/*/bin/ninja | tail -1)")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for abi in "${@:-arm64-v8a}"; do
  case $abi in
    arm64-v8a) target=aarch64-linux-android ;;
    x86_64) target=x86_64-linux-android ;;
    *) echo "unknown: $abi" >&2; exit 2 ;;
  esac
  # API 28 is Android 9, the oldest one that is supported.
  name=${target//-/_}
  export "CC_$name=$bin/${target}28-clang" "CXX_$name=$bin/${target}28-clang++" "AR_$name=$bin/llvm-ar"
  export "CARGO_TARGET_${name^^}_LINKER=$bin/${target}28-clang"
  cargo build --locked --release -p rowl-player-android --target "$target" ${TRIAL:+--features trial}
  mkdir -p "$work/apk/lib/$abi"
  "$bin/llvm-strip" -o "$work/apk/lib/$abi/librowl_player_android.so" \
    "target/$target/release/librowl_player_android.so"
  # Luau and Basis Universal are C++.
  "$bin/llvm-strip" -o "$work/apk/lib/$abi/libc++_shared.so" \
    "$ndk/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/$target/libc++_shared.so"
done
"$tools/aapt2" compile --dir "$here/res" -o "$work/res.zip"
"$tools/aapt2" link -o "$work/player.apk" --manifest "$here/AndroidManifest.xml" \
  -I "$sdk/platforms/android-36/android.jar" "$work/res.zip"
# rowl-pack puts each part where Android wants it, and signs the whole.
(cd "$work/apk" && zip -q -r ../player.apk lib)
mkdir -p "$(dirname "$out")"
mv "$work/player.apk" "$out"
ls -la "$out"
