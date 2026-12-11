#!/usr/bin/env bash
# APK'yı kurar, başlatır, 10 sn bekler, KS_REPORT satırını results/honor.json'a yazar.
# Kullanım: scripts/run.sh
set -euo pipefail
cd "$(dirname "$0")/.."
APK=build/keystore-spike.apk
[ -f "$APK" ] || scripts/build.sh
mkdir -p /tmp/claude-1000 results
(
  flock -x 9
  devices=$(adb devices | awk 'NR>1 && $2=="device"{print $1}')
  if [ -z "$devices" ]; then
    echo "HATA: adb cihazı yok"
    exit 1
  fi
  for s in $devices; do
    model=$(adb -s "$s" shell getprop ro.product.model | tr -d '\r')
    echo "== $s $model"
    adb -s "$s" install -r "$APK" >/dev/null
    adb -s "$s" shell input keyevent KEYCODE_WAKEUP || true
    adb -s "$s" logcat -c || true
    adb -s "$s" shell am force-stop com.rowl.kstest || true
    adb -s "$s" shell am start -W -n com.rowl.kstest/com.rowl.kstest.MainActivity
    sleep 10
    adb -s "$s" logcat -d -s KSTEST:I > results/honor-logcat.txt || true
    grep 'KS_REPORT' results/honor-logcat.txt | head -n 1 | sed 's/.*KS_REPORT //' > results/honor.json || true
    if [ ! -s results/honor.json ]; then
      cat results/honor-logcat.txt
      echo "HATA: KS_REPORT bulunamadı"
      exit 1
    fi
    python3 -m json.tool results/honor.json >/dev/null
    ls -la results/honor.json
  done
) 9>/tmp/claude-1000/honor.lock
