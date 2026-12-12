#!/usr/bin/env python3
"""Lisans ve unsafe sayımı: her arka ucun (Linux hedefi) normal bağımlılık ağacı.
unsafe = Rust kaynaklarında `unsafe` sözcüğü geçen satır sayısı (yorumlar dahil kaba ölçü)."""
import json, re, subprocess, sys, pathlib
ALLOWED = {"MIT", "Apache-2.0", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "ISC", "BSL-1.0",
           "Unicode-3.0", "CC0-1.0", "MPL-2.0", "Apache-2.0 WITH LLVM-exception", "Unlicense", "0BSD"}
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"]))
pkgs = {p["id"]: p for p in meta["packages"]}
def ok(lic):
    if not lic: return False
    # "A OR B": biri izinliyse yeter; "A AND B": hepsi izinli olmalı.
    for alt in re.split(r"\s+OR\s+|/", lic.replace("(", "").replace(")", "")):
        if all(x.strip() in ALLOWED for x in re.split(r"\s+AND\s+", alt)): return True
    return False
word = re.compile(r"\bunsafe\b")
def unsafe_lines(root):
    n = 0
    for f in pathlib.Path(root).rglob("*.rs"):
        if "/tests/" in str(f) or "/examples/" in str(f) or "/benches/" in str(f): continue
        try: n += sum(1 for l in f.read_text(errors="ignore").splitlines() if word.search(l))
        except Exception: pass
    return n
out = {}
for crate in ["wgpu-app", "sdl-app"]:
    tree = subprocess.check_output(["cargo", "tree", "-p", crate, "-e", "normal", "--prefix", "none",
                                    "--target", "x86_64-unknown-linux-gnu", "-f", "{p}"], text=True)
    names = sorted({l.split(" (")[0].strip() for l in tree.splitlines() if l.strip()})
    rows, bad, total, own = [], [], 0, 0
    for nm in names:
        name, ver = nm.split(" v")
        p = next(p for p in pkgs.values() if p["name"] == name and p["version"] == ver)
        root = pathlib.Path(p["manifest_path"]).parent
        u = unsafe_lines(root)
        local = p.get("source") is None
        if local: own += u
        else: total += u
        if not local and not ok(p.get("license")): bad.append(f"{name} {ver}: {p.get('license')}")
        rows.append((u, name, ver, p.get("license")))
    rows.sort(reverse=True)
    out[crate] = {"crates": len(names), "unsafe_lines_deps": total, "unsafe_lines_own": own,
                  "top_unsafe": [f"{n} {v}: {u}" for u, n, v, _ in rows[:8]], "license_problems": bad}
print(json.dumps(out, indent=2, ensure_ascii=False))
