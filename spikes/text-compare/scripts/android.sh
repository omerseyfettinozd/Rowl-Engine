#!/usr/bin/env bash
# Telefon ölçümü (adb, yalnız /data/local/tmp/rtc). Kullanım: scripts/android.sh <yazı tipi klasörü> <çıktı klasörü>
set -euo pipefail
cd "$(dirname "$0")/.."
F=$1; O=$2; D=/data/local/tmp/rtc; mkdir -p "$O"
adb shell "mkdir -p $D/fonts $D/png $D/png2"
adb push "$F"/* $D/fonts/ >/dev/null 2>&1
adb push target/aarch64-linux-android/release/bench-{cosmic,parley} $D/ >/dev/null
adb shell "chmod +x $D/bench-*"
for i in 1 2 3 4 5; do
  for e in cosmic parley; do
    p=-; [ "$i" = 1 ] && p=$D/png
    adb shell "$D/bench-$e $D/fonts $p" > "$O/honor-paket-$e-$i.json"
    adb shell "$D/bench-$e system $p" > "$O/honor-sistem-$e-$i.json"
    p2=-; [ "$i" = 1 ] && p2=$D/png2
    adb shell "AYARLI=1 $D/bench-$e system $p2" > "$O/honor-ayarli-$e-$i.json"
  done
done
adb pull $D/png "$O/" >/dev/null; adb pull $D/png2 "$O/" >/dev/null
adb shell "rm -r $D"
