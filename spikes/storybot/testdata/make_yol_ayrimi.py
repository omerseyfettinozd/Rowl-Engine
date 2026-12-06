#!/usr/bin/env python3
"""Writes testdata/yol-ayrimi: a small K1-format story with deliberate problems for the bot to find.

Planted problems (the bot must report all of them):
- `orphan` scene is unreachable and links to a missing scene (`nowhere`).
- `cave`: every option is false in reachable states → choice_all_false.
- `secret`: one edge condition is outside the subset (Luau library call) → story is "scripted" (K25).
- `village` → "Margot ile konuş" needs flags from two exclusive branches → never available.
- `inn` has no exit and ends the game (counts as an ending, sets a persistent flag).
- `secret` is only reachable on a second playthrough (persistent `ending_a_seen`).
"""
import json
import os

D = os.path.join(os.path.dirname(os.path.abspath(__file__)), "yol-ayrimi")


def scene(sid, title, comps=(), nxt=()):
    return {"format": "rowl.scene/1", "id": sid, "title": title,
            "objects": [{"id": sid + "-dlg", "name": "Dialogue", "active": True, "components": [
                {"type": "rowl.dialogue", "enabled": True, "data": {"speaker": "Evelyn", "lines": [{"text": title}]}}] + list(comps)}],
            "flow": {"next": list(nxt)}}


def ops(*o):
    return {"type": "rowl.set_variables", "enabled": True, "data": {"ops": list(o)}}


def choice(*o):
    return {"type": "rowl.choice", "enabled": True, "data": {"options": list(o)}}


def opt(i, label, to, when=None, **k):
    return dict({"id": i, "label": label, "text": label, "to": to, "when": when}, **k)


def edge(i, to, when=None):
    return {"id": i, "to": to, "when": when}


S = [
    scene("crossroads", "Yol Ayrımı", [choice(
        opt("o1", "Çayıra git", "meadow"),
        opt("o2", "Sırta tırman", "ridge"),
        opt("o3", "Gizli patika", "secret", "ending_a_seen", if_false="locked", locked_hint="Önce bir sonu gör"))]),
    scene("meadow", "Çayır", [ops({"var": "gold", "op": "add", "value": 10},
                                  {"var": "inventory", "op": "push", "value": "fener"},
                                  {"var": "affinity", "op": "set_key", "key": "margot", "value": 5})], [edge("e1", "village")]),
    scene("ridge", "Sırt", [ops({"var": "met_margot", "op": "set", "value": True},
                                {"var": "gold", "op": "add", "value": 3})], [edge("e2", "village")]),
    scene("village", "Köy", [choice(
        opt("v1", "Hanı satın al", "inn", "gold >= 10"),
        opt("v2", "Margot ile konuş", "margot_talk", "met_margot and affinity.margot ~= nil", if_false="locked"),
        opt("v3", "Feneri yak", "cave", 'has(inventory, "fener")'),
        opt("v4", "Yola devam", "ending_b"))]),
    scene("inn", "Han", [ops({"var": "ending_a_seen", "op": "set", "value": True})]),
    scene("margot_talk", "Margot", [], [edge("e3", "ending_b")]),
    scene("cave", "Mağara", [choice(
        opt("c1", "Hazineyi al", "ending_b", "gold > 100"),
        opt("c2", "Kapıyı aç", "ending_b", 'route == "x"'))]),
    scene("secret", "Gizli Patika", [], [edge("e4", "ending_b", 'string.lower(route) == "x"'), edge("e6", "ending_b")]),
    scene("ending_b", "Son B"),
    scene("orphan", "Unutulmuş Sahne", [], [edge("e5", "nowhere")]),
]

os.makedirs(os.path.join(D, "scenes"), exist_ok=True)
for s in S:
    with open(os.path.join(D, "scenes", s["id"] + ".json"), "w") as f:
        json.dump(s, f, ensure_ascii=False, indent=1)
with open(os.path.join(D, "project.rowl.json"), "w") as f:
    json.dump({"format": "rowl.project/1", "name": "Yol Ayrımı", "start_scene": "crossroads", "default_if_false": "hidden"},
              f, ensure_ascii=False, indent=1)
with open(os.path.join(D, "variables.json"), "w") as f:
    json.dump({"format": "rowl.variables/1", "variables": [
        {"name": "gold", "type": "int", "default": 0},
        {"name": "met_margot", "type": "bool", "default": False},
        {"name": "route", "type": "string", "default": ""},
        {"name": "inventory", "type": "list<string>", "default": []},
        {"name": "affinity", "type": "map<string,int>", "default": {}},
        {"name": "ending_a_seen", "type": "bool", "default": False, "scope": "persistent"}]}, f, ensure_ascii=False, indent=1)
