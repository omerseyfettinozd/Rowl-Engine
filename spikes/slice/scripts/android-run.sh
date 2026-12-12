#!/usr/bin/env bash
# Autoplay olcumu: APK'yi kurar, debug.slice.autoplay=1 ile baslatir, SLICE_REPORT'u
# logcat'ten results/'a alir; sonra ayni surecte 3 kez HOME -> geri donus yapar.
# Kullanim: scripts/android-run.sh          (SLICE_LOOPS=3 varsayilan)
#           SLICE_LOOPS=5 scripts/android-run.sh
#           SLICE_BACKEND=gl scripts/android-run.sh
# Betik adb kilidini kendi alir (flock /tmp/claude-1000/honor.lock).
set -euo pipefail
if [ -z "${SLICE_LOCKED:-}" ]; then
  mkdir -p /tmp/claude-1000
  SLICE_LOCKED=1 exec flock /tmp/claude-1000/honor.lock bash "$0" "$@"
fi
cd "$(dirname "$0")/.."
P=com.rowl.sliceplayer
ACT=$P/android.app.NativeActivity
APK=target/android/slice-player.apk
mkdir -p results
if [ ! -f "$APK" ]; then
  scripts/android.sh build
fi
S=${SERIAL:-}
if [ -z "$S" ]; then
  S=$(adb devices | awk '$2=="device" && $1 !~ /^emulator-/ {print $1; exit}')
fi
if [ -z "$S" ]; then
  echo "SLICE_HATA bagli fiziksel Android cihazi bulunamadi; adb devices ciktisini denetleyin" >&2
  exit 1
fi
A="adb -s $S"
cleanup_props() {
  $A shell setprop debug.slice.autoplay "''" >/dev/null 2>&1 || true
  $A shell setprop debug.slice.loops "''" >/dev/null 2>&1 || true
  $A shell setprop debug.slice.backend "''" >/dev/null 2>&1 || true
}
trap cleanup_props EXIT
model=$($A shell getprop ro.product.model | tr -d '\r')
LOOPS=${SLICE_LOOPS:-3}
echo "== $S $model autoplay loops=$LOOPS backend=${SLICE_BACKEND:-auto}"
$A install -r "$APK" >/dev/null
$A shell input keyevent KEYCODE_WAKEUP
$A shell setprop debug.slice.autoplay 1
$A shell setprop debug.slice.loops "$LOOPS"
if [ -n "${SLICE_BACKEND:-}" ]; then
  $A shell setprop debug.slice.backend "$SLICE_BACKEND"
else
  $A shell setprop debug.slice.backend "''"
fi
$A shell am force-stop $P
$A logcat -c
$A shell am start -W -n $ACT >/dev/null
RAW="results/autoplay-$model-raw.txt"
for i in $(seq 1 120); do
  if $A logcat -d -s slice:I | grep -q SLICE_REPORT; then
    break
  fi
  sleep 1
done
$A logcat -d -s slice:I | grep SLICE_REPORT > "$RAW" || true
if [ ! -s "$RAW" ]; then
  echo "SLICE_HATA SLICE_REPORT bulunamadi; ham cikti bos: $RAW" >&2
  $A shell am force-stop $P >/dev/null 2>&1 || true
  exit 1
fi
JSON="results/autoplay-$model.json"
python3 - "$RAW" "$JSON" "$model" <<'PY'
import json, sys
raw_path, out_path, model = sys.argv[1:4]
report = None
with open(raw_path, encoding="utf-8", errors="replace") as f:
    for line in f:
        marker = "SLICE_REPORT "
        idx = line.rfind(marker)
        if idx >= 0:
            try:
                report = json.loads(line[idx + len(marker):])
            except json.JSONDecodeError:
                continue
if report is None:
    raise SystemExit(f"SLICE_HATA SLICE_REPORT JSON bulunamadı: {raw_path}")
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(report, f, ensure_ascii=False, indent=2)
    f.write("\n")
def fmt(name):
    s = report.get(name) or {}
    if not s.get("n"):
        return f"{name}: ornek yok"
    return (f"{name}: n={s['n']} medyan {s['median_ms']:.2f} ms p99 {s['p99_ms']:.2f} ms "
            f"min {s['min_ms']:.2f} ms max {s['max_ms']:.2f} ms")
print(f"== cihaz {model} arka uc {report.get('adapter_backend')} adaptor {report.get('adapter_name')}")
print(f"== acilis-ilk kare {report.get('startup_to_first_frame_ms')} ms, sunulan kare {report.get('frames_presented')}")
print(f"== {fmt('input_to_present_ms')}")
print(f"== {fmt('frame_work_ms')}")
print(f"== duragan kare {report.get('frames_presented_while_idle')} VmHWM {report.get('vm_hwm_mb')} MB")
PY
echo "== lifecycle: 3 kez HOME -> geri (surec autoplay sonrasi acik kalir)"
$A shell setprop debug.slice.autoplay "''"
$A shell setprop debug.slice.loops "''"
for i in 1 2 3; do
  $A shell input keyevent KEYCODE_HOME
  sleep 3
  $A shell am start -n $ACT >/dev/null
  sleep 3
done
$A exec-out screencap -p > "results/lifecycle-$model.png" || true
$A shell dumpsys meminfo $P > "results/lifecycle-$model-meminfo.txt" || true
$A shell am force-stop $P >/dev/null 2>&1 || true
echo "== autoplay raporu: $JSON (ham: $RAW)"
echo "== lifecycle ekran goruntusu: results/lifecycle-$model.png"
