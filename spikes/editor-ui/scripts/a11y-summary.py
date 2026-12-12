#!/usr/bin/env python3
"""uiautomator dökümü (ekran okuyucunun gördüğü düğümler) özeti."""
import sys, xml.etree.ElementTree as ET
for f in sys.argv[1:]:
    nodes = list(ET.parse(f).getroot().iter("node"))
    named = [(n.get("text") or n.get("content-desc")).replace("\n", " ")[:24]
             for n in nodes if n.get("text") or n.get("content-desc")]
    focusable = sum(n.get("focusable") == "true" for n in nodes)
    edits = sum("EditText" in n.get("class", "") for n in nodes)
    print(f"{f.split('/')[-1]}: düğüm {len(nodes)}, adlı {len(named)}, odaklanabilir {focusable}, EditText {edits}: {named[:12]}")
