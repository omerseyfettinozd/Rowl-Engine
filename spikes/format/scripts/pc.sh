#!/usr/bin/env bash
# PC ölçümü: release ikilisini derler, koşar, sonucu results/<cihaz>.json altına yazar.
# Kullanım: scripts/pc.sh [--quick]
# Ek argümanlar (--quick, --device ad, --workdir dizin) ikiliye aynen iletilir.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release

DEVICE_RAW="${DEVICE:-$(hostname)}"
DEVICE=$(printf '%s' "$DEVICE_RAW" | tr ' /' '__')

mkdir -p results export work
./target/release/format-bench \
  --device "$DEVICE" \
  --out "results/$DEVICE.json" \
  --workdir work \
  --export export \
  "$@"

ls -la "results/$DEVICE.json"
