#!/usr/bin/env bash
# Askıya alma testi (Honor): her aday müziği 45 sn çalar; 10. sn'de ekran kapanır, 22. sn'de açılır.
# FLOW satırları saniyede karıştırılan kare sayısını gösterir: ekran açılınca ~48000'e dönmeli.
set -euo pipefail
cd "$(dirname "$0")/.."
PKG=com.rowl.audiospike
PLAN=results/android-plan-resume.txt
printf "cpal flow 45\nkira flow 45\nrodio flow 45\nma flow 45\n" > $PLAN
adb install -r target/android/rowl-audio-spike.apk >/dev/null
adb shell mkdir -p /sdcard/Android/data/$PKG/files
adb push $PLAN /sdcard/Android/data/$PKG/files/plan.txt >/dev/null
adb shell am force-stop $PKG; adb logcat -c
LOG=target/android/resume-logcat.txt
adb logcat -v brief -s RowlAudio:I > $LOG & LP=$!
adb shell am start -n $PKG/android.app.NativeActivity >/dev/null
for c in cpal kira rodio ma; do
  until grep -q "STEP $c flow" $LOG; do sleep 0.5; done
  sleep 10; echo "[$c] ekran kapanıyor"; adb shell input keyevent KEYCODE_SLEEP
  sleep 12; echo "[$c] ekran açılıyor"; adb shell input keyevent KEYCODE_WAKEUP; adb shell wm dismiss-keyguard || true
  sleep 1; adb shell am start -n $PKG/android.app.NativeActivity >/dev/null   # öne getir
done
until grep -q PLAN_DONE $LOG; do sleep 1; done
kill $LP; adb shell am force-stop $PKG
sed 's/^I\/RowlAudio( *[0-9]*): common: //' $LOG | grep -E "STEP|FLOW|LIFECYCLE"
