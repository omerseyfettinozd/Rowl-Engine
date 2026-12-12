#!/usr/bin/env bash
# Masaustu autoplay olcumu: --demo'yu SLICE_AUTOPLAY=1 ile kosar, SLICE_REPORT'u
# results/pc-autoplay.json'a cikarir. Kullanim: scripts/pc-run.sh  (SLICE_LOOPS=3 varsayilan)
set -euo pipefail
cd "$(dirname "$0")/.."   # spikes/slice
mkdir -p results
cargo build --offline -p slice-player --release
SAVE=$(mktemp -d)
SLICE_AUTOPLAY=1 SLICE_LOOPS="${SLICE_LOOPS:-3}" ./target/release/slice-player --game game --save-dir "$SAVE" \
  | tee results/pc-autoplay-raw.txt
python3 - results/pc-autoplay-raw.txt results/pc-autoplay.json <<'PY'
import json, sys
raw_path, out_path = sys.argv[1:3]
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
    raise SystemExit(f"SLICE_HATA SLICE_REPORT bulunamadı: {raw_path}")
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(report, f, ensure_ascii=False, indent=2)
    f.write("\n")
def fmt(name):
    s = report.get(name) or {}
    if not s.get("n"):
        return f"{name}: ornek yok"
    return (f"{name}: n={s['n']} medyan {s['median_ms']:.2f} ms p99 {s['p99_ms']:.2f} ms "
            f"min {s['min_ms']:.2f} ms max {s['max_ms']:.2f} ms")
print(f"== arka uc {report.get('adapter_backend')} adaptor {report.get('adapter_name')}")
print(f"== acilis-ilk kare {report.get('startup_to_first_frame_ms')} ms, sunulan kare {report.get('frames_presented')}")
print(f"== {fmt('input_to_present_ms')}")
print(f"== {fmt('frame_work_ms')}")
print(f"== duragan kare {report.get('frames_presented_while_idle')} VmHWM {report.get('vm_hwm_mb')} MB")
PY
echo "== rapor: results/pc-autoplay.json"
