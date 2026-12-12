#!/usr/bin/env bash
# Honor ölçümü: açılış ×3, otomatik senaryo, bellek, ekran görüntüsü, erişilebilirlik ağacı.
# Kullanım: scripts/android-measure.sh <seri>
set -uo pipefail
cd "$(dirname "$0")/.."
A="adb -s $1"; R=${R:-results/android-honor}; mkdir -p "$R" screenshots
declare -A APK=([egui]=target/android/k41-egui.apk [avalonia11]=target/android/k41-avalonia11.apk [avalonia12]=target/android/k41-avalonia12.apk)
declare -A ACT=([egui]=com.rowl.k41egui/.MainActivity [avalonia11]=com.rowl.k41avalonia/.MainActivity [avalonia12]=com.rowl.k41avalonia/.MainActivity)
$A shell input keyevent KEYCODE_WAKEUP
for n in ${NAMES:-egui avalonia11 avalonia12}; do
  P=${ACT[$n]%/*}
  $A install -r "${APK[$n]}" | tail -1
  $A shell setprop debug.k41.bench 0
  for i in 1 2 3; do
    $A shell am force-stop $P; command sleep 2; $A logcat -c
    $A shell am start -W -n "${ACT[$n]}" > "$R/$n-start-$i.txt"; command sleep 4
    $A logcat -d | grep -E 'K41_|Displayed com.rowl' > "$R/$n-start-$i.log"
    grep -h TotalTime "$R/$n-start-$i.txt"
  done
  $A shell dumpsys meminfo $P > "$R/$n-meminfo-idle.txt"
  $A exec-out screencap -p > "screenshots/honor-$n${SUF:-}.png"
  $A shell uiautomator dump /sdcard/k41.xml >/dev/null; $A exec-out cat /sdcard/k41.xml > "$R/$n-a11y.xml"; $A shell rm /sdcard/k41.xml
  # Otomatik senaryo
  for i in 1 2 3; do
    $A shell am force-stop $P; command sleep 2; $A logcat -c
    $A shell setprop debug.k41.bench 1
    $A shell am start -n "${ACT[$n]}" >/dev/null
    for _ in $(seq 1 120); do
      $A logcat -d -s k41:I | grep -q 'K41_REPORT {' && break; command sleep 2
    done
    $A logcat -d -s k41:I | grep -o 'K41_REPORT {.*' | sed 's/^K41_REPORT //' > "$R/$n-bench-$i.json"
    $A shell dumpsys meminfo $P | grep -E 'TOTAL PSS|TOTAL:' | head -1 | tee "$R/$n-meminfo-bench-$i.txt"
    head -c 250 "$R/$n-bench-$i.json"; echo
    $A shell setprop debug.k41.bench 0
  done
  $A shell am force-stop $P
done
