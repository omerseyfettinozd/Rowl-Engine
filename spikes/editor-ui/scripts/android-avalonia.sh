#!/usr/bin/env bash
# Avalonia adayının APK'sı. .NET android iş yükü gerekir (DOTNET ile yolu verilebilir).
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
TC=$SDK/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android28-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android28-clang
export AR_aarch64_linux_android=$TC/llvm-ar
cargo build -p native --release --target aarch64-linux-android
L=target/android/native/arm64-v8a; mkdir -p "$L"
cp target/aarch64-linux-android/release/libk41_native.so "$L/"
"$TC/llvm-strip" "$L/libk41_native.so"
DOTNET=${DOTNET:-$HOME/.cache/k41-dotnet/dotnet}
export DOTNET_ROOT=$(dirname "$DOTNET")
"$DOTNET" publish avalonia/Android -c Release -p:AndroidSdkDirectory="$SDK" -p:JavaSdkDirectory="${JAVA_HOME:-$HOME/Android/jdk-21}" \
  -o target/android/avalonia --nologo -v q ${EXTRA:-}
cp target/android/avalonia/com.rowl.k41avalonia-Signed.apk target/android/k41-avalonia.apk
ls -l target/android/k41-avalonia.apk "$L/libk41_native.so"
