#!/usr/bin/env python3
"""results/linux-<güç>-<aday>-<koşu>.json dosyalarından koşuların ortancasını tablo yapar."""
import json, glob, sys, statistics as st, re, os

rows = {}
for f in sorted(glob.glob(os.path.join(os.path.dirname(__file__), "..", "results", "*.json"))):
    m = re.match(r"(.*)-(\d)\.json", os.path.basename(f))
    if m:
        rows.setdefault(m[1], []).append(json.load(open(f)))

def get(d, k):
    for part in k.split("."):
        d = (d or {}).get(part)
    return d

KEYS = ["first_frame_from_exec_ms", "select_ms.median", "select_ms.p99", "key_ms.median", "key_ms.p99",
        "field_to_scene_ms.median", "field_to_scene_ms.p99", "undo_ms.median", "scroll_frame_ms.median",
        "scroll_frame_ms.p99", "baseline_ms.median", "frame_cpu_ms.median", "frame_cpu_ms.p99",
        "ui_thread_ms.select.median", "ui_thread_ms.key.median", "ui_thread_ms.field.median",
        "draw_ms.baseline.median", "draw_ms.select.median", "draw_ms.key.median", "draw_ms.field.median",
        "bridge_render_ms.median", "rss_peak_kb"]
print("| ölçü | " + " | ".join(rows) + " |")
print("|---|" + "---|" * len(rows))
for k in KEYS:
    cells = []
    for runs in rows.values():
        v = [x for x in (get(r, k) for r in runs) if x is not None]
        cells.append(f"{st.median(v):.1f}" if v else "—")
    print(f"| {k} | " + " | ".join(cells) + " |")
