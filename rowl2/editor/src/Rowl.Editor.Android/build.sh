#!/usr/bin/env bash
# Makes the APK of the editor:
#   src/Rowl.Editor.Android/build.sh <editor.apk> [arm64-v8a|x86_64] [folder of players.sh]
# Without players the editor cannot make games.
# x86_64 is for emulators. Signs with a debug key, so it is only for tests.
# Needs .NET 10 with the Android workload (DOTNET, or ~/.dotnet) and JDK 21 (JAVA_HOME_21, or
# ~/.local/share/jdk-21).
set -euo pipefail
# In Turkish the capital of i is another letter.
export LC_ALL=C DOTNET_CLI_TELEMETRY_OPTOUT=1
out=$(realpath -m "$1") abi=${2:-arm64-v8a} players=${3:+$(realpath "$3")}
here=$(cd "$(dirname "$0")" && pwd)
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
ndk=${ANDROID_NDK_HOME:-$sdk/ndk/28.2.13676358}
dotnet=${DOTNET:-$HOME/.dotnet/dotnet}
jdk=${JAVA_HOME_21:-$HOME/.local/share/jdk-21}
bin=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
case $abi in
  arm64-v8a) target=aarch64-linux-android rid=android-arm64 ;;
  x86_64) target=x86_64-linux-android rid=android-x64 ;;
  *) echo "unknown: $abi" >&2; exit 2 ;;
esac
# API 28 is Android 9, the oldest one that is supported.
name=${target//-/_}
export "CC_$name=$bin/${target}28-clang" "CXX_$name=$bin/${target}28-clang++" "AR_$name=$bin/llvm-ar"
export "CARGO_TARGET_${name^^}_LINKER=$bin/${target}28-clang"
export ANDROID_NDK_HOME=$ndk ANDROID_NDK_ROOT=$ndk
# A name that nothing has would only be noticed on the phone, so the linker looks for them.
(cd "$here/../../.." && cargo rustc --locked --release -p rowl-ffi --lib --crate-type cdylib \
  --target "$target" -- -C link-arg=-Wl,-z,defs)

libraries=$here/obj/engine-$abi
rm -rf "$libraries"
mkdir -p "$libraries/$abi"
"$bin/llvm-strip" -o "$libraries/$abi/librowl_ffi.so" "$here/../../../target/$target/release/librowl_ffi.so"
# Luau and Basis Universal are C++.
"$bin/llvm-strip" -o "$libraries/$abi/libc++_shared.so" \
  "$ndk/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/$target/libc++_shared.so"
# The locks in the repository are for computers; what phones need besides would be added to them.
export DOTNET_ROOT=$(dirname "$dotnet")
made=(-p:RuntimeIdentifier="$rid" -p:AndroidSdkDirectory="$sdk" -p:JavaSdkDirectory="$jdk"
  -p:EngineLibraries="$libraries/" -p:Players="$players" -p:NuGetLockFilePath=obj/android.lock.json)
"$dotnet" restore "$here" "${made[@]}"
# The terms of all that is inside of it. The parts of .NET for phones come with the workload.
newest() { compgen -G "$DOTNET_ROOT/packs/$1/*" | sort -V | tail -1; }
(cd "$here/../../.." && cargo xtask notices "$here/obj/NOTICES.txt" \
  --editor "$here/obj/android.lock.json" \
  "$(newest "Microsoft.NETCore.App.Runtime.Mono.$rid")" \
  "$(newest "Microsoft.Android.Runtime.*.android")" \
  "$(newest "Microsoft.Android.Runtime.Mono.*.$rid")")
"$dotnet" build "$here" -c Release "${made[@]}"
cp "$here/bin/Release/net10.0-android/$rid/com.rowl.editor-Signed.apk" "$out"
ls -la "$out"
