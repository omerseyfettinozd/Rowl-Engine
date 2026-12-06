#!/usr/bin/env bash
# Linux ölçümü: kip × uzunluk × 3 koşu, tam ekran, otomatik senaryo. Çıktı: results/linux/
set -euo pipefail
cd "$(dirname "$0")/.."
export MSBuildEnableWorkloadResolver=false
dotnet publish Desktop -c Release -r linux-x64 --self-contained -p:PublishAot=true -o target/publish --nologo -v q
mkdir -p results/linux
for run in ${RUNS:-1 2 3}; do
  for chars in ${CHARS:-500 5400 20000}; do
    for mode in ${MODES:-textbox edit lines}; do
      f=$PWD/results/linux/$mode-$chars-$run.json
      rm -f "$f"
      { cat /proc/loadavg; hyprctl monitors -j | grep -E '"(width|height|refreshRate|scale)"'; } > "${f%.json}.load"
      K41_MODE=$mode K41_CHARS=$chars K41_BENCH=1 K41_FULLSCREEN=1 K41_OUT=$f \
        timeout 300 target/publish/k41-text 2> "target/$mode-$chars-$run.err" || { echo "$mode $chars $run: HATA"; tail -5 "target/$mode-$chars-$run.err"; }
      echo "$mode $chars $run: $(python3 -c 'import json,sys;d=json.load(open(sys.argv[1]));print(d.get("key_ms"),d.get("key_typed"),d.get("error",""))' "$f" 2>/dev/null || echo yok)"
      sleep 1
    done
  done
done
