#!/usr/bin/env python3
"""results/android-*/ ham dosyalarından tablo."""
import glob, json, re, statistics as st, sys, os
d = sys.argv[1]
names = ["egui", "avalonia11", "avalonia12"]
rows = {n: [json.load(open(f)) for f in sorted(glob.glob(f"{d}/{n}-bench-*.json")) if os.path.getsize(f)] for n in names}
def get(o, k):
    for p in k.split("."):
        o = (o or {}).get(p)
    return o
print("| ölçü | egui | Avalonia 11 | Avalonia 12 |\n|---|---|---|---|")
for k in ["first_frame_in_process_ms", "select_ms.median", "select_ms.p99", "key_ms.median", "key_ms.p99",
          "field_to_scene_ms.median", "field_to_scene_ms.p99", "undo_ms.median", "scroll_frame_ms.median",
          "scroll_frame_ms.p99", "frame_cpu_ms.median", "ui_thread_ms.key.median", "bridge_render_ms.median"]:
    cells = []
    for r in rows.values():
        v = [x for x in (get(o, k) for o in r) if x is not None]
        cells.append(f"{st.median(v):.1f}" if v else "—")
    print(f"| {k} | " + " | ".join(cells) + " |")
def med(pattern, rx, n):
    v = []
    for f in glob.glob(f"{d}/{n}-{pattern}"):
        m = re.search(rx, open(f).read())
        if m:
            v.append(int(m[1]))
    return str(int(st.median(v))) if v else "—"
for label, pat, rx in [("am start TotalTime (ms)", "start-[0-9].txt", r"TotalTime: (\d+)"),
                       ("bellek PSS, senaryo sonu (kB)", "meminfo-bench-*.txt", r"TOTAL PSS:\s+(\d+)"),
                       ("bellek PSS, boşta (kB)", "meminfo-idle.txt", r"TOTAL PSS:\s+(\d+)")]:
    print(f"| {label} | " + " | ".join(med(pat, rx, n) for n in names) + " |")
