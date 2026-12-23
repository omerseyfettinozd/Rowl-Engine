#!/usr/bin/env bash
# Honor ölçümü (adb; yalnız /data/local/tmp/rpc, bitince silinir). Önce aarch64 derlemesi gerekir.
set -euo pipefail
cd "$(dirname "$0")/.."
D=/data/local/tmp/rpc; R=target/aarch64-linux-android/release
SO=$HOME/Android/Sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so
trap 'adb shell "rm -rf $D"' EXIT
isi() { adb shell dumpsys battery | grep temperature; }
adb shell "mkdir -p $D/png"; isi
adb push $R/bench-audio $R/bench-glyph $R/bench-image $R/bench-image25 "$SO" gen/ses gen/resim gen/yazi $D/ >/dev/null 2>&1
adb shell "chmod +x $D/bench-*"
for n in libopus opus-rs rusty-opus opus1 ruopus; do adb shell "$D/bench-audio $D/ses hiz $n" > gen/honor-h-$n.json; done
adb shell "LD_LIBRARY_PATH=$D $D/bench-image $D/resim 2>/dev/null" > results/resim-honor.json
adb shell "LD_LIBRARY_PATH=$D $D/bench-image25 $D/resim" > results/resim25-honor.json
adb shell "$D/bench-glyph $D/yazi $D/png" > results/harf-honor.json
mkdir -p gen/png-honor; adb pull $D/png/. gen/png-honor/ >/dev/null; isi
