#!/usr/bin/env python3
"""Lisans denetimi (karar 11): Rust bağımlılıkları (cargo metadata) ve NuGet paketleri (nuspec).
İzinli liste: docs/design/faz0-yol-haritasi.md §2 kural 4."""
import glob, json, os, re, subprocess, xml.etree.ElementTree as ET

OK = {"MIT", "Apache-2.0", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "ISC", "BSL-1.0", "Unicode-3.0", "CC0-1.0",
      "MPL-2.0", "MIT-0", "0BSD", "Unicode-DFS-2016", "Apache-2.0 WITH LLVM-exception", "Unlicense"}
ROOT = os.path.join(os.path.dirname(__file__), "..")

def allowed(expr):
    """SPDX ifadesi: OR'da biri, AND'de hepsi izinli olmalı (MIT/Apache-2.0 eski yazımı = OR)."""
    e = expr.replace("/", " OR ").strip()
    tokens = re.findall(r"\(|\)|\bOR\b|\bAND\b|[^()\s]+(?:\s+WITH\s+[^()\s]+)?", e)
    py = " ".join({"OR": "or", "AND": "and", "(": "(", ")": ")"}.get(t, str(t in OK)) for t in tokens)
    return bool(tokens) and eval(py)

def rust(pkg):
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--manifest-path", f"{ROOT}/Cargo.toml"]))
    tree = subprocess.check_output(["cargo", "tree", "--manifest-path", f"{ROOT}/Cargo.toml", "-p", pkg, "-e", "normal",
                                    "--target", "all", "--prefix", "none", "-f", "{p}"], text=True)
    names = {tuple(l.split()[:2]) for l in tree.splitlines() if l}
    bad, n = [], 0
    for p in meta["packages"]:
        if (p["name"], "v" + p["version"]) in names and p["source"]:
            n += 1
            if not allowed(p["license"] or ""):
                bad.append(f"{p['name']} {p['version']}: {p['license']}")
    print(f"Rust {pkg}: {n} bağımlılık, liste dışı {len(bad)}: {bad}")

def nuget(lock):
    deps = set()
    for fw in json.load(open(lock))["dependencies"].values():
        for name, d in fw.items():
            if d.get("type") != "Project":
                deps.add((name.lower(), d["resolved"].lower()))
    counts, unclear = {}, []
    for name, ver in sorted(deps):
        spec = glob.glob(os.path.expanduser(f"~/.nuget/packages/{name}/{ver}/*.nuspec"))
        lic = None
        if spec:
            for el in ET.parse(spec[0]).getroot().iter():
                if el.tag.endswith("}license") or el.tag == "license":
                    lic = el.text if el.get("type") == "expression" else f"dosya:{el.text}"
                elif el.tag.endswith("licenseUrl") and lic is None:
                    lic = "url:" + el.text
        if lic and allowed(lic):
            counts[lic] = counts.get(lic, 0) + 1
        else:
            unclear.append(f"{name} {ver}: {lic}")
    print(f"NuGet {os.path.relpath(lock, ROOT)}: {len(deps)} paket, izinli {counts}; elle bakılacak: {unclear}")

for p in ("egui-app", "native"):
    rust(p)
for l in ("avalonia/Desktop/packages.lock.json", "avalonia/Android/packages.lock.json"):
    nuget(f"{ROOT}/{l}")
