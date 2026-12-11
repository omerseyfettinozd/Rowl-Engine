#!/usr/bin/env bash
# PC ölçümü: iki ikiliyi (rav1d ve sistem dav1d) derler, koşar, sonuçları birleştirir.
# Kullanım: scripts/pc.sh [--quick]  (ek argümanlar ikililere aynen iletilir)
set -euo pipefail
cd "$(dirname "$0")/.."

ls clips/*.ivf >/dev/null 2>&1 || { echo "HATA: önce scripts/make-clips.sh koşun"; exit 1; }

DEVICE_RAW="${DEVICE:-$(hostname)}"
DEVICE=$(printf '%s' "$DEVICE_RAW" | tr ' /' '__')
mkdir -p results

# rav1d ikilisi (varsayılan özellikler)
cargo build --release
cp target/release/video-bench target/release/video-bench-rav1d

# sistem dav1d ikilisi (yalnız PC; libdav1d + pkg-config gerekir)
cargo build --release --no-default-features --features c-dav1d
cp target/release/video-bench target/release/video-bench-cdav1d

./target/release/video-bench-rav1d --clips clips --device "$DEVICE" --out "results/$DEVICE-rav1d.json" "$@"
./target/release/video-bench-cdav1d --clips clips --device "$DEVICE" --out "results/$DEVICE-dav1d.json" "$@"
./target/release/video-bench-rav1d --merge "results/$DEVICE-rav1d.json" "results/$DEVICE-dav1d.json" --out "results/$DEVICE.json"

ls -la "results/$DEVICE.json"
