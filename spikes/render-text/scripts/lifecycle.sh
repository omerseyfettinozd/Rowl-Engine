#!/usr/bin/env bash
# Yaşam döngüsü ölçümü: 40 sn koşu, 5 kez HOME -> 3 sn -> am start -> 3 sn.
# Kullanım: scripts/lifecycle.sh                    (varsayılan arka uç: auto)
#           RT_BACKEND=gl scripts/lifecycle.sh
# İsteğe bağlı: SERIAL=<adb seri no> (varsayılan: ilk fiziksel cihaz)
set -euo pipefail
if [ -z "${RT_LOCKED:-}" ]; then
  mkdir -p /tmp/claude-1000
  RT_LOCKED=1 exec flock /tmp/claude-1000/honor.lock bash "$0" "$@"
fi
cd "$(dirname "$0")/.."
P=com.rowl.rtspike
ACT=$P/android.app.NativeActivity
APK=target/android/rt-spike.apk
mkdir -p results
if [ ! -f "$APK" ] || ! unzip -l "$APK" 2>/dev/null | grep -q "lib/arm64-v8a/librt_wgpu.so"; then
  scripts/android.sh build
fi
S=${SERIAL:-}
if [ -z "$S" ]; then
  S=$(adb devices | awk '$2=="device" && $1 !~ /^emulator-/ {print $1; exit}')
fi
if [ -z "$S" ]; then
  echo "RT_HATA bağlı fiziksel Android cihazı bulunamadı; adb devices çıktısını denetleyin" >&2
  exit 1
fi
A="adb -s $S"
cleanup_props() {
  adb -s "$S" shell setprop debug.rt.seconds "''" >/dev/null 2>&1 || true
  adb -s "$S" shell setprop debug.rt.backend "''" >/dev/null 2>&1 || true
}
trap cleanup_props EXIT
model=$($A shell getprop ro.product.model | tr -d '\r')
echo "== $S $model"
$A install -r "$APK" >/dev/null
$A shell input keyevent KEYCODE_WAKEUP
$A shell setprop debug.rt.seconds 40
if [ -n "${RT_BACKEND:-}" ]; then
  $A shell setprop debug.rt.backend "$RT_BACKEND"
else
  $A shell setprop debug.rt.backend "''"
fi
$A shell am force-stop $P
$A logcat -c
$A shell am start -W -n $ACT >/dev/null
sleep 5
for i in 1 2 3 4 5; do
  $A shell input keyevent KEYCODE_HOME
  sleep 3
  $A shell am start -n $ACT >/dev/null
  sleep 3
done
$A shell dumpsys meminfo $P > "results/lifecycle-$model-meminfo.txt" || true
for i in $(seq 1 30); do
  if $A logcat -d -s rt:I | grep -q RT_REPORT; then
    break
  fi
  sleep 1
done
$A logcat -d -s rt:I | grep RT_REPORT > "results/lifecycle-$model.txt" || true
if [ ! -s "results/lifecycle-$model.txt" ]; then
  echo "RT_HATA RT_REPORT bulunamadı; sonuç dosyası boş: results/lifecycle-$model.txt" >&2
  exit 1
fi
$A shell am force-stop $P >/dev/null 2>&1 || true
echo "== lifecycle raporu: results/lifecycle-$model.txt"
echo "== meminfo: results/lifecycle-$model-meminfo.txt"
