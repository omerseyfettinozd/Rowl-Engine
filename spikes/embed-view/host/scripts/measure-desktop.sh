#!/usr/bin/env bash
# K24 masaüstü ölçümü: kip × GPU × boyut × 3 koşu. Çıktı: results/linux-<gpu>-<kip>-<w>x<h>-<koşu>.json
# MODES: copy (WriteableBitmap kopyası) / shared (GPU belleği paylaşımı; yalnız Avalonia ile aynı GPU'da)
# GPU seçimi Vulkan sürücü süzgeciyle (VK_DRIVER_FILES): nvidia = ayrık RTX 5070, radv = AMD Radeon 610M iGPU (zayıf GPU vekili).
set -uo pipefail
cd "$(dirname "$0")/../.."
BIN=host/Desktop/bin/Release/net10.0
export DOTNET_ROOT=${DOTNET_ROOT:-$HOME/.cache/k41-dotnet}
declare -A ICD=([nvidia]=/usr/share/vulkan/icd.d/nvidia_icd.json [radv]=/usr/share/vulkan/icd.d/radeon_icd.json)
mkdir -p results
for mode in ${MODES:-copy}; do
for gpu in ${GPUS:-nvidia radv}; do
  for size in ${SIZES:-1280x720 1920x1080}; do
    w=${size%x*}; h=${size#*x}
    for run in ${RUNS:-1 2 3}; do
      out=results/linux-$gpu-$mode-$size-$run.json
      VK_DRIVER_FILES=${ICD[$gpu]} K24_MODE=$mode K24_BENCH=1 K24_W=$w K24_H=$h K24_SECONDS=${DURATION:-10} \
        timeout 90 "$BIN/k24-embed" 2>/dev/null | grep -o 'K24_REPORT {.*' | sed 's/^K24_REPORT //' > "$out"
      python3 -c "import json,sys; d=json.load(open('$out')); print('$mode $gpu $size $run', 'kare', d['frame_ms']['median'], 'gecikme', d['latency_ms']['median'], d['latency_ms']['p99'], 'okuma', d['readback_ms']['median'], 'cpu%', d['cpu_pct_one_core'], d['adapter'][:40])" 2>/dev/null || echo "$mode $gpu $size $run BAŞARISIZ"
    done
  done
done
done
