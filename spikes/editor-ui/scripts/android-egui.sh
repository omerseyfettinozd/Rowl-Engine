#!/usr/bin/env bash
# egui adayının APK'sı: Rust cdylib + GameActivity (ekran okuyucu bunu şart koşuyor).
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
TC=$SDK/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android28-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android28-clang
export CXX_aarch64_linux_android=$TC/aarch64-linux-android28-clang++
export AR_aarch64_linux_android=$TC/llvm-ar
cargo build -p egui-app --lib --release --target aarch64-linux-android
L=target/android/egui/lib/arm64-v8a; mkdir -p "$L"
cp target/aarch64-linux-android/release/libk41_egui.so "$L/"
"$TC/llvm-strip" "$L/libk41_egui.so"
JAVA_HOME=${JAVA_HOME:-$HOME/Android/jdk-21} ANDROID_HOME=$SDK gradle -p android/egui --console=plain -q :app:assembleRelease
cp android/egui/app/build/outputs/apk/release/app-release.apk target/android/k41-egui.apk
ls -l target/android/k41-egui.apk "$L/libk41_egui.so"
