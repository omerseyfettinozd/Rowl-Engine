#!/usr/bin/env python3
"""AT-SPI ağacını (ekran okuyucunun gördüğü) pid'e göre sayar: atspi_dump.py PID"""
import sys, collections, gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

pid = int(sys.argv[1])
desktop = Atspi.get_desktop(0)
roles, samples, total = collections.Counter(), {}, 0
def walk(node, depth=0):
    global total
    if node is None or depth > 120 or total > 5000:
        return
    total += 1
    role = node.get_role_name()
    roles[role] += 1
    if node.get_name() and len(samples.setdefault(role, [])) < 3:
        samples[role].append(node.get_name()[:40])
    for i in range(node.get_child_count()):
        walk(node.get_child_at_index(i), depth + 1)
found = False
for i in range(desktop.get_child_count()):
    app = desktop.get_child_at_index(i)
    if app and app.get_process_id() == pid:
        found = True
        walk(app)
print("uygulama ağaçta:", found, "düğüm:", total)
for r, n in roles.most_common():
    print(f"  {r}: {n} {samples.get(r, '')}")
