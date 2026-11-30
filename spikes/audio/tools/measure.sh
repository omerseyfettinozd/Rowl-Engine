#!/usr/bin/env bash
# Tüm ölçümler, hoparlörsüz (ROWL_MUTE=1: aygıta sessizlik gider, karışım kaydedilir).
# Kullanım: tools/measure.sh [kira rodio cpal]   — sonuçlar results/*.txt
set -uo pipefail
cd "$(dirname "$0")/.."
export ROWL_MUTE=1
C=${*:-kira rodio cpal ma}
for b in $C; do
  bin=./target/release/$b-spike
  for buf in "" 256; do
    for f in gen/long_10min.ogg gen/long_10min.opus; do
      ROWL_BUF=$buf $bin latency $f 2>/dev/null | grep RESULT
    done
    ROWL_BUF=$buf $bin latency-sfx 2>/dev/null | grep RESULT
  done
done | tee results/latency.txt
for b in $C; do
  for f in gen/long_30s.ogg gen/long_10min.ogg gen/long_30s.opus gen/long_10min.opus; do
    ./target/release/$b-spike memory $f 2>/dev/null | grep RESULT
  done
done | tee results/memory.txt
for b in $C; do
  for fmt in ogg opus; do
    ROWL_FMT=$fmt ./target/release/$b-spike scenario --wav results/$b-scenario-$fmt.wav 2>/dev/null | grep -E "RESULT"
  done
done | tee results/scenario.txt
