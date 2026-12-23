#!/usr/bin/env python3
"""Koşu JSON'larını (birden çok tekrar) ortanca tabloya çevirir: tablo.py cosmic*.json parley*.json"""
import json, sys, statistics as st
R = {}
for p in sys.argv[1:]:
    d = json.load(open(p)); R.setdefault(d["engine"], []).append(d)
med = lambda e, f: st.median(f(d) for d in R[e])
for k in ("create_ms", "cold_ms", "rss_end_kb", "hwm_kb"):
    print(f"{k:12}", *(f"{e}={med(e, lambda d: d[k]):.2f}" for e in R))
print("koşu", {e: len(v) for e, v in R.items()}, *(f"\n{e}: {R[e][0]['info']}" for e in R))
print(f"{'durum':14}" + "".join(f"| {e}: dizgi  p99  ilk  kaydır glif rtl yok satır gen " for e in R))
for c in next(iter(R.values()))[0]["cases"]:
    s = f"{c:14}"
    for e in R:
        x = R[e][0]["cases"][c]; g = lambda k: med(e, lambda d: d["cases"][c][k])
        s += f"| {g('median_us'):8.1f} {g('p99_us'):7.1f} {g('first_us'):8.0f} {g('rewrap_us'):6.1f} {x['glyphs']:5} {x['rtl']:4} {x['notdef']:3} {x['lines']:3} {x['width']:7.1f} "
    print(s)
for e in R:
    print(e, {c: x["fonts"] for c, x in R[e][0]["cases"].items()})
