#!/usr/bin/env python3
"""results/<dizin>/<kip>-<uzunluk>-<koşu>.json dosyalarından tablo (koşuların ortancası)."""
import glob, json, os, re, statistics as st, sys
d = sys.argv[1]
modes, sizes = os.environ.get("MODES", "textbox edit lines").split(), [500, 5400, 20000]
names = {"textbox": "TextBox", "edit": "AvaloniaEdit", "lines": "satır satır", "native": "Android EditText"}
def get(o, k):
    for p in k.split("."):
        o = (o or {}).get(p)
    return o
keys = ["key_ms.median", "key_ms.p99", "key_draw_ms.median", "key_ui_ms.median", "key_mid_ms.median", "key_mid_ms.p99",
        "scroll_frame_ms.median", "scroll_frame_ms.p99", "baseline_ms.median", "first_frame_in_process_ms",
        "key_typed", "key_mid_typed", "rss_peak_kb"]
for size in sizes:
    runs = {m: [json.load(open(f)) for f in sorted(glob.glob(f"{d}/{m}-{size}-[0-9].json")) if os.path.getsize(f)] for m in modes}
    print(f"\n**{size} karakter** ({'/'.join(str(len(r)) for r in runs.values())} koşu)\n")
    print("| ölçü | " + " | ".join(names[m] for m in modes) + " |")
    print("|" + "---|" * (len(modes) + 1))
    rows = []
    for k in keys:
        cells = []
        for r in runs.values():
            v = [x for x in (get(o, k) for o in r) if x is not None]
            cells.append(f"{st.median(v):.1f}" if v else "—")
        rows.append((k, cells))
    pss = []
    for m in modes:
        v = [int(x[1]) for f in glob.glob(f"{d}/{m}-{size}-[0-9].meminfo") if (x := re.search(r"TOTAL PSS:\s+(\d+)", open(f).read()))]
        pss.append(str(int(st.median(v))) if v else None)
    if any(pss):
        rows.append(("bellek PSS, senaryo sonu (kB)", [p or "—" for p in pss]))
    for k, cells in rows:
        print(f"| {k} | " + " | ".join(cells) + " |")
