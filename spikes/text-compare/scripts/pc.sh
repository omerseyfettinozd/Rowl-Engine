#!/usr/bin/env bash
# PC ölçümü: iki ikili sırayla, 5 tekrar. Kullanım: scripts/pc.sh <yazı tipi klasörü> <çıktı klasörü>
set -euo pipefail
cd "$(dirname "$0")/.."
F=$1; O=$2; mkdir -p "$O"
for i in 1 2 3 4 5; do
  for e in cosmic parley; do
    taskset -c 2 ./target/release/bench-$e "$F" - > "$O/pc-paket-$e-$i.json"
    taskset -c 2 ./target/release/bench-$e system - > "$O/pc-sistem-$e-$i.json"
  done
done
