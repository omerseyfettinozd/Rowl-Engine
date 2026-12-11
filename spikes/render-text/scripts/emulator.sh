#!/usr/bin/env bash
# K26 alt sınır taklidi emülatörde wgpu ölçümü: AVD yoksa oluştur, Vulkan'ı kapatarak
# başlat, x86_64 APK kur, debug.rt.backend=auto ile koş, GL seçildiğini doğrula,
# meminfo al, emülatörü kapat. Var olan başka AVD'lere dokunulmaz; adb hep
# -s emulator-5554 ile konuşur. Kullanım: scripts/emulator.sh
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_HOME=$SDK ANDROID_SDK_ROOT=$SDK
EMULATOR=$SDK/emulator/emulator
AVD=rowl-alt-sinir
SERIAL=emulator-5554
P=com.rowl.rtspike
ACT=$P/android.app.NativeActivity
APK=target/android/rt-spike.apk
EMU_PID=
mkdir -p results
cleanup_emulator() {
  if [ -n "$EMU_PID" ]; then
    adb -s "$SERIAL" emu kill >/dev/null 2>&1 || true
    for _ in $(seq 1 10); do
      kill -0 "$EMU_PID" 2>/dev/null || break
      sleep 1
    done
    kill "$EMU_PID" >/dev/null 2>&1 || true
    wait "$EMU_PID" 2>/dev/null || true
    EMU_PID=
  fi
}
trap cleanup_emulator EXIT
if [ ! -x "$EMULATOR" ]; then
  echo "RT_HATA emulator bulunamadı: $EMULATOR" >&2
  exit 1
fi
AVDMANAGER=$SDK/cmdline-tools/latest/bin/avdmanager
if [ ! -x "$AVDMANAGER" ]; then
  AVDMANAGER=$(find "$SDK/cmdline-tools" -maxdepth 3 -name avdmanager -type f 2>/dev/null | sort | tail -n 1)
fi
if [ -z "$AVDMANAGER" ] || [ ! -x "$AVDMANAGER" ]; then
  echo "RT_HATA avdmanager bulunamadı; denetleyin: $SDK/cmdline-tools" >&2
  exit 1
fi
SYS_IMG="system-images;android-36;google_apis_playstore;x86_64"
IMG_DIR=$SDK/system-images/android-36/google_apis_playstore/x86_64
if [ ! -d "$IMG_DIR" ]; then
  IMG_DIR=$(find "$SDK/system-images" -maxdepth 3 -type d -path "*google_apis_playstore/x86_64" 2>/dev/null | sort | head -n 1)
  if [ -z "$IMG_DIR" ]; then
    echo "RT_HATA kurulu x86_64 google_apis_playstore sistem görüntüsü bulunamadı: $SDK/system-images" >&2
    exit 1
  fi
  REL=${IMG_DIR#"$SDK"/}
  SYS_IMG=${REL//\//;}
fi
if ! "$AVDMANAGER" list avd 2>/dev/null | grep -q "^[[:space:]]*Name: $AVD"; then
  echo "== AVD oluşturuluyor: $AVD ($SYS_IMG)"
  printf 'no\n' | "$AVDMANAGER" create avd -n "$AVD" -k "$SYS_IMG" --abi x86_64
fi
AVD_DIR=${ANDROID_AVD_HOME:-$HOME/.android/avd}/$AVD.avd
if [ -f "$AVD_DIR/config.ini" ]; then
  if grep -q '^hw.ramSize=' "$AVD_DIR/config.ini"; then
    sed -i 's/^hw.ramSize=.*/hw.ramSize=3072/' "$AVD_DIR/config.ini"
  else
    echo 'hw.ramSize=3072' >> "$AVD_DIR/config.ini"
  fi
  if grep -q '^hw.cpu.ncore=' "$AVD_DIR/config.ini"; then
    sed -i 's/^hw.cpu.ncore=.*/hw.cpu.ncore=2/' "$AVD_DIR/config.ini"
  else
    echo 'hw.cpu.ncore=2' >> "$AVD_DIR/config.ini"
  fi
fi
if [ ! -f "$APK" ] || ! unzip -l "$APK" 2>/dev/null | grep -q "lib/x86_64/librt_wgpu.so"; then
  ABI=x86_64 scripts/android.sh build
fi
if adb devices | awk -v s="$SERIAL" '$1==s {found=1} END{exit !found}'; then
  echo "RT_HATA $SERIAL zaten kullanımda; başka bir emülatöre dokunmamak için çıkılıyor" >&2
  exit 1
fi
echo "== emülatör başlatılıyor: $AVD"
"$EMULATOR" -avd rowl-alt-sinir -no-window -gpu swiftshader_indirect -feature -Vulkan -no-snapshot -memory 3072 -cores 2 >results/emulator-$AVD-console.txt 2>&1 &
EMU_PID=$!
boot=
for _ in $(seq 1 90); do
  if ! kill -0 "$EMU_PID" 2>/dev/null; then
    echo "RT_HATA emülatör süreci erken çıktı; günlük: results/emulator-$AVD-console.txt" >&2
    exit 1
  fi
  boot=$(adb -s "$SERIAL" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r' || true)
  if [ "$boot" = 1 ]; then
    break
  fi
  sleep 2
done
if [ "$boot" != 1 ]; then
  echo "RT_HATA emülatör açılışı zamanında tamamlanamadı (sys.boot_completed=1 olmadı)" >&2
  exit 1
fi
adb -s "$SERIAL" shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1 || true
adb -s "$SERIAL" shell wm dismiss-keyguard >/dev/null 2>&1 || true
adb -s "$SERIAL" install -r "$APK" >/dev/null
adb -s "$SERIAL" shell setprop debug.rt.seconds 20
adb -s "$SERIAL" shell setprop debug.rt.backend auto
adb -s "$SERIAL" shell am force-stop $P
adb -s "$SERIAL" logcat -c
adb -s "$SERIAL" shell am start -W -n $ACT >/dev/null
sleep 5
adb -s "$SERIAL" shell dumpsys meminfo $P > "results/emulator-$AVD-meminfo.txt" || true
for _ in $(seq 1 90); do
  if adb -s "$SERIAL" logcat -d -s rt:I | grep -q RT_REPORT; then
    break
  fi
  sleep 1
done
adb -s "$SERIAL" logcat -d -s rt:I | grep RT_REPORT > "results/emulator-$AVD.txt" || true
if [ ! -s "results/emulator-$AVD.txt" ]; then
  adb -s "$SERIAL" logcat -d > "results/emulator-$AVD-logcat.txt" 2>&1 || true
  echo "RT_HATA RT_REPORT bulunamadı; emülatör raporu alınamadı" >&2
  exit 1
fi
backend=$(grep -o '"adapter_backend": "[^"]*"' "results/emulator-$AVD.txt" | head -n 1 || true)
echo "== seçilen arka uç: $backend"
if ! grep -q '"adapter_backend": "gl"' "results/emulator-$AVD.txt"; then
  echo "RT_HATA seçilen arka uç GL olmalıydı, bulunan: $backend" >&2
  exit 1
fi
adb -s "$SERIAL" shell setprop debug.rt.seconds "''" >/dev/null 2>&1 || true
adb -s "$SERIAL" shell setprop debug.rt.backend "''" >/dev/null 2>&1 || true
adb -s "$SERIAL" shell am force-stop $P >/dev/null 2>&1 || true
echo "== emülatör raporu: results/emulator-$AVD.txt"
echo "== meminfo: results/emulator-$AVD-meminfo.txt"
cleanup_emulator
