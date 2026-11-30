#!/usr/bin/env python3
"""Her aday ikilisi için: bağımlılık ağacındaki lisanslar ve `unsafe` satır sayısı.
Kullanım: python3 -I tools/audit.py [hedef-üçlü]   (varsayılan x86_64-unknown-linux-gnu)
- unsafe: .rs dosyalarında (yalnız normal bağımlılıklar; bindgen ön-üretim klasörleri hariç) `unsafe` sözcüğü geçen satırlar (tests/benches/examples hariç).
- C: paket içindeki .c/.h satırları (Rust denetimi dışında kalan kod; ayrı sütun).
"""
import json, os, re, subprocess, sys

TRIPLE = sys.argv[1] if len(sys.argv) > 1 else "x86_64-unknown-linux-gnu"
ALLOWED = {"MIT", "Apache-2.0", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "ISC", "BSL-1.0",
           "Unicode-3.0", "CC0-1.0", "MPL-2.0", "Unlicense", "0BSD", "MIT-0", "Apache-2.0 WITH LLVM-exception"}
BINS = ["kira-spike", "rodio-spike", "cpal-spike", "ma-spike"]
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", TRIPLE], cwd=root))
pk = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

def reach(pid):
    seen, st = set(), [pid]
    while st:
        x = st.pop()
        if x in seen: continue
        seen.add(x)
        for d in nodes[x]["deps"]:
            if any(k["kind"] is None for k in d["dep_kinds"]):  # yalnız ikiliye giren bağımlılıklar
                st.append(d["pkg"])
    return seen

cache = {}
def count(pid):
    if pid in cache: return cache[pid]
    d = os.path.dirname(pk[pid]["manifest_path"])
    u = c = 0
    for dp, dn, fn in os.walk(d):
        dn[:] = [x for x in dn if x not in ("tests", "benches", "examples", "target", ".git", "doc", "docs", "pregen_bindings")]
        for f in fn:
            p = os.path.join(dp, f)
            try:
                if f.endswith(".rs"):
                    u += sum(1 for l in open(p, errors="ignore") if re.search(r"\bunsafe\b", l) and not l.strip().startswith("//"))
                elif f.endswith((".c", ".h", ".cpp", ".cc")):
                    c += sum(1 for _ in open(p, errors="ignore"))
            except OSError: pass
    cache[pid] = (u, c)
    return cache[pid]

def lic_ok(l):
    if not l: return False
    # "A OR B" → biri izinliyse yeter; "A AND B" → hepsi izinli olmalı
    for alt in re.split(r"\s+OR\s+|/", l.replace("(", "").replace(")", "")):
        if all(x.strip() in ALLOWED for x in re.split(r"\s+AND\s+", alt)):
            return True
    return False

for b in BINS:
    pid = next(i for i, p in pk.items() if p["name"] == b)
    deps = sorted(reach(pid) - {pid}, key=lambda i: pk[i]["name"])
    own_u, _ = count(pid)
    tot_u = tot_c = 0
    bad = []
    top = []
    for d in deps:
        p = pk[d]
        if p["source"] is None: continue  # common (yerel)
        u, c = count(d)
        tot_u += u; tot_c += c
        if not lic_ok(p.get("license")): bad.append(f'{p["name"]}={p.get("license")}')
        top.append((u, c, p["name"]))
    top.sort(reverse=True)
    print(f"== {b} [{TRIPLE}] crates={len(deps)} own_unsafe={own_u} dep_unsafe_lines={tot_u} dep_C_lines={tot_c}")
    print("   en çok unsafe: " + ", ".join(f"{n}:{u}" for u, c, n in top[:6]))
    if any(c for u, c, n in top): print("   C kodu: " + ", ".join(f"{n}:{c}" for u, c, n in sorted(top, key=lambda t: -t[1]) if c)[:300])
    print("   lisans dışı: " + (", ".join(bad) if bad else "yok"))
common = next(i for i, p in pk.items() if p["name"] == "common")
print(f"== common own_unsafe={count(common)[0]}")
