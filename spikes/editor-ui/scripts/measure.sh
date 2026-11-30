#!/usr/bin/env bash
# Linux ölçümü: her aday 3 koşu, tam ekran, otomatik senaryo. Çıktı: results/linux-*.json
# Kullanım: scripts/measure.sh [low|high]   (wgpu güç tercihi: low = tümleşik GPU)
set -euo pipefail
cd "$(dirname "$0")/.."
P=${1:-low}
export WGPU_POWER_PREF=$P MSBuildEnableWorkloadResolver=false
OUT=target/publish
cargo build --release -p egui-app -p native
dotnet publish avalonia/Desktop -c Release -r linux-x64 --self-contained -p:PublishAot=true -o $OUT/avalonia-aot --nologo -v q
dotnet publish avalonia/Desktop -c Release -r linux-x64 --self-contained -p:PublishReadyToRun=true -o $OUT/avalonia-r2r --nologo -v q
mkdir -p results
declare -A BIN=([egui]=target/release/k41-egui [avalonia-aot]=$OUT/avalonia-aot/k41-avalonia [avalonia-r2r]=$OUT/avalonia-r2r/k41-avalonia)
for run in 1 2 3; do
  for name in egui avalonia-aot avalonia-r2r; do
    f=results/linux-$P-$name-$run.json
    rm -f "target/layout-$name"
    { cat /proc/loadavg; hyprctl monitors -j | grep -E "\"(width|height|refreshRate|scale)\""; } > "${f%.json}.load"
    K41_BENCH=1 K41_FULLSCREEN=1 K41_LAYOUT="$PWD/target/layout-$name" K41_OUT="$PWD/$f" \
      K41_T0_NS=$(date +%s%N) timeout 120 "${BIN[$name]}" &
    pid=$!
    sleep 3
    grep -oE '/[^ ]*(libvulkan_radeon|libnvidia-glcore|libnvidia-eglcore|radeonsi|libgallium|libGLX_nvidia)[^ /]*' /proc/$(pgrep -f "^${BIN[$name]}" | head -1)/maps 2>/dev/null \
      | sed 's|.*/||' | sort -u > "${f%.json}.gpu" || true
    wait $pid || true
    echo "$name $run: $(head -c 200 "$f")"
    sleep 2
  done
done
