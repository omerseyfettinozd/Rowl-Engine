#!/usr/bin/env bash
# Yaşam döngüsü ölçümü: 40 sn koşu, 5 kez HOME -> 3 sn -> am start -> 3 sn.
# Kullanım: scripts/lifecycle.sh                    (varsayılan arka uç: auto)
#           RT_BACKEND=gl scripts/lifecycle.sh
#           KEEP_DEVICE=1 scripts/lifecycle.sh      (K19: cihazı tutup yalnız yüzeyi yenile)
#           KEEP_DEVICE=1 RT_BACKEND=vulkan scripts/lifecycle.sh
# İsteğe bağlı: SERIAL=<adb seri no> (varsayılan: ilk fiziksel cihaz)
# A/B: baz koşu ile KEEP_DEVICE=1 koşusu ayrı sonuç dosyalarına yazılır.
# Telefona dokunan her adb komutu aşağıdaki tek flock bloğu içindedir
# (betik, kilidi kendi alır; özyinelemeli exec ile tüm koşu kilit altında).
set -euo pipefail
if [ -z "${RT_LOCKED:-}" ]; then
  mkdir -p /tmp/claude-1000
  RT_LOCKED=1 exec flock /tmp/claude-1000/honor.lock bash "$0" "$@"
fi
case "${KEEP_DEVICE:-0}" in
  0|1) ;;
  *)
    echo "RT_HATA KEEP_DEVICE yalnız 0 veya 1 olabilir (verilen: ${KEEP_DEVICE})" >&2
    exit 2
    ;;
esac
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
  adb -s "$S" shell setprop debug.rt.keep_device "''" >/dev/null 2>&1 || true
}
trap cleanup_props EXIT
model=$($A shell getprop ro.product.model | tr -d '\r')
SUFFIX=""
if [ "${KEEP_DEVICE:-0}" = "1" ]; then
  SUFFIX="-keepdevice"
fi
REPORT="results/lifecycle-$model$SUFFIX.txt"
MEMINFO="results/lifecycle-$model$SUFFIX-meminfo.txt"
SUMMARY="results/lifecycle-$model$SUFFIX-summary.json"
echo "== $S $model keep_device=${KEEP_DEVICE:-0}"
$A install -r "$APK" >/dev/null
$A shell input keyevent KEYCODE_WAKEUP
$A shell setprop debug.rt.seconds 40
if [ -n "${RT_BACKEND:-}" ]; then
  $A shell setprop debug.rt.backend "$RT_BACKEND"
else
  $A shell setprop debug.rt.backend "''"
fi
if [ "${KEEP_DEVICE:-0}" = "1" ]; then
  $A shell setprop debug.rt.keep_device 1
else
  $A shell setprop debug.rt.keep_device "''"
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
$A shell dumpsys meminfo $P > "$MEMINFO" || true
for i in $(seq 1 30); do
  if $A logcat -d -s rt:I | grep -q RT_REPORT; then
    break
  fi
  sleep 1
done
$A logcat -d -s rt:I | grep RT_REPORT > "$REPORT" || true
if [ ! -s "$REPORT" ]; then
  echo "RT_HATA RT_REPORT bulunamadı; sonuç dosyası boş: $REPORT" >&2
  $A shell am force-stop $P >/dev/null 2>&1 || true
  exit 1
fi
$A shell am force-stop $P >/dev/null 2>&1 || true
# Özet: ilk çevrim ısınma sayılmaz; kalan çevrimlerde medyan/p99/min/max.
# Ham RT_REPORT yukarıdaki .txt dosyasında aynen kalır.
python3 - "$REPORT" "$SUMMARY" "${KEEP_DEVICE:-0}" "$model" <<'PY'
import json, math, statistics as st, sys

report_path, summary_path, keep_device_raw, model = sys.argv[1:5]
report = None
with open(report_path, encoding="utf-8", errors="replace") as f:
    for line in f:
        marker = "RT_REPORT "
        idx = line.rfind(marker)
        if idx >= 0:
            try:
                report = json.loads(line[idx + len(marker):])
            except json.JSONDecodeError:
                continue
if report is None:
    raise SystemExit(f"RT_HATA RT_REPORT JSON bulunamadı: {report_path}")

entries = report.get("lifecycle") or []
warmup, rest = entries[:1], entries[1:]

def stats(key, xs):
    vals = [float(e[key]) for e in xs if isinstance(e.get(key), (int, float))]
    if not vals:
        return {"n": 0}
    ordered = sorted(vals)
    p99 = ordered[max(0, min(len(ordered) - 1, math.ceil(0.99 * len(ordered)) - 1))]
    return {
        "n": len(vals),
        "median_ms": round(st.median(vals), 2),
        "p99_ms": round(p99, 2),
        "min_ms": round(min(vals), 2),
        "max_ms": round(max(vals), 2),
    }

summary = {
    "model": model,
    "keep_device": keep_device_raw == "1",
    "requested_backend": report.get("requested_backend"),
    "adapter_backend": report.get("adapter_backend"),
    "auto_fell_back_to_gl": report.get("auto_fell_back_to_gl"),
    "resumes": report.get("resumes"),
    "warmup_skipped": len(warmup),
    "surface_only_count": sum(1 for e in rest if e.get("surface_only") is True),
    "full_reinit_count": sum(1 for e in rest if e.get("full_reinit") is True),
    "surface_drop_ms": stats("surface_drop_ms", rest),
    "surface_recreate_ms": stats("surface_recreate_ms", rest),
    "first_frame_after_resume_ms": stats("first_frame_after_resume_ms", rest),
    "suspended_duration_ms": stats("suspended_duration_ms", rest),
    "warmup_entry": warmup[0] if warmup else None,
    "lifecycle_after_warmup": rest,
}
with open(summary_path, "w", encoding="utf-8") as f:
    json.dump(summary, f, ensure_ascii=False, indent=2)
    f.write("\n")
for key in ("surface_drop_ms", "surface_recreate_ms", "first_frame_after_resume_ms", "suspended_duration_ms"):
    s = summary[key]
    if s.get("n"):
        print(
            f"== {key}: n={s['n']} medyan {s['median_ms']:.2f} ms "
            f"p99 {s['p99_ms']:.2f} ms min {s['min_ms']:.2f} ms max {s['max_ms']:.2f} ms"
        )
print(
    f"== yüzey-yalnız {summary['surface_only_count']} çevrim, "
    f"tam-yeniden-kurulum {summary['full_reinit_count']} çevrim (ısınma sonrası)"
)
PY
echo "== lifecycle raporu: $REPORT"
echo "== lifecycle özeti: $SUMMARY"
echo "== meminfo: $MEMINFO"
