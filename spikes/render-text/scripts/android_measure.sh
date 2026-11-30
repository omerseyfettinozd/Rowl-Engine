#!/usr/bin/env bash
# Android ölçümü (wgpu APK): 3× sınırsız, 1× vsync, askı/devam. Kullanım: scripts/android_measure.sh <seri> <etiket>
set -uo pipefail
cd "$(dirname "$0")/.."
S=$1; L=$2; A="adb -s $S"; P=com.rowl.rtspike; ACT=$P/android.app.NativeActivity
R=results/android-$L; mkdir -p "$R"
$A install -r target/android/rt-spike.apk >/dev/null
$A shell input keyevent KEYCODE_WAKEUP
run() { # $1=ad $2=saniye $3=vsync
  $A shell setprop debug.rt.seconds "$2"; $A shell setprop debug.rt.vsync "$3"
  $A shell am force-stop $P; sleep 1; $A logcat -c
  $A shell am start -W -n $ACT > "$R/$1-amstart.txt"
  sleep 4; $A shell dumpsys meminfo $P > "$R/$1-meminfo.txt"
  [ "$1" = unthrottled-1 ] && $A exec-out screencap -p > "screenshots/android-$L.png"
  sleep $(( $2 - 2 ))
  for i in $(seq 1 20); do $A logcat -d -s rt:I | grep -q RT_REPORT && break; sleep 1; done
  $A logcat -d -s rt:I > "$R/$1-log.txt"
}
for i in 1 2 3; do run unthrottled-$i 10 0; done
run vsync 10 1
# Askı/devam: 30 sn koşu; 8. sn ana ekran, 12. sn geri; 16. sn ekran kapat, 20. sn aç.
$A shell setprop debug.rt.seconds 30; $A shell setprop debug.rt.vsync 1
$A shell am force-stop $P; sleep 1; $A logcat -c
$A shell am start -W -n $ACT > "$R/resume-amstart.txt"
sleep 8; $A shell input keyevent KEYCODE_HOME
sleep 4; $A shell am start -n $ACT >/dev/null
sleep 3; $A exec-out screencap -p > "screenshots/android-$L-after-home.png"
sleep 1; $A shell input keyevent KEYCODE_POWER
sleep 4; $A shell input keyevent KEYCODE_WAKEUP; sleep 1; $A shell wm dismiss-keyguard
sleep 3; $A exec-out screencap -p > "screenshots/android-$L-after-screen.png"
sleep 12; $A logcat -d -s rt:I > "$R/resume-log.txt"
$A shell am force-stop $P
$A shell setprop debug.rt.seconds ""; $A shell setprop debug.rt.vsync ""
