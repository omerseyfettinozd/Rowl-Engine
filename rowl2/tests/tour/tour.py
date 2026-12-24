#!/usr/bin/env python3
"""Makes a small game that shows every feature of the player at least once.

    tests/tour/tour.py <folder with images and sounds> <new project folder>

The first folder is one with the `assets` of the converted sample `kayip_tablo`. What is to be seen
and heard is said by the lines themselves, so that somebody can check it on any device.
"""
import json
import shutil
import sys
import uuid
from pathlib import Path

SPACE = uuid.UUID("5b0c7a54-3f0e-4f0b-9b7d-2f4f6d1c9a11")
source, out = Path(sys.argv[1]), Path(sys.argv[2])
texts = {}


def key(name):
    return str(uuid.uuid5(SPACE, name))


def write(path, data):
    path = out / path
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def obj(scene, name, **parts):
    components = [
        {"id": key(f"{scene}/{name}/{kind}"), "type": f"rowl.{kind}", "data": data}
        for kind, data in parts.items()
    ]
    return {"id": key(f"{scene}/{name}"), "name": name, "components": components}


def say(scene, *lines, **more):
    """Each line is English, Turkish, and more fields."""
    all_lines = []
    for number, (english, turkish, extra) in enumerate(lines):
        ident = key(f"{scene}/line/{number}")
        texts[ident] = turkish
        all_lines.append({"content_id": ident, "text": english, **extra})
    data = {"lines": all_lines, "typewriter_enabled": True, "text_speed": 40, **more}
    return obj(scene, "Dialogue", dialogue=data)


def picture(scene, name, image, place=None, sprite=None, **more):
    whole = {"position": [0, 0], "size": [1920, 1080], **(place or {})}
    own = {"image": f"asset:images/{image}", **(sprite or {})}
    return obj(scene, name, transform=whole, sprite=own, **more)


def scene(name, objects, *ways):
    ways = [{"id": key(f"{name}>{to}{when}"), "to": key(to), "when": when} for to, when in ways]
    write(f"chapters/tour/{name}.scene.json", {
        "format": "rowl.scene/1", "id": key(name), "title": name.capitalize(),
        "chapter": key("chapter"), "objects": objects, "flow": {"next": ways},
    })


def options(scene, *all_options):
    made = []
    for number, (english, turkish, to, extra) in enumerate(all_options):
        ident = key(f"{scene}/option/{number}")
        texts[ident] = turkish
        made.append({"id": ident, "content_id": ident, "text": english, "to": key(to), **extra})
    return obj(scene, "Choice", choice={"options": made})


out.mkdir(parents=True)
for kind in ("images", "audio"):
    shutil.copytree(source / kind, out / "assets" / kind)
write("project.rowl.json", {
    "format": "rowl.project/1", "id": key("game"), "name": "Tour", "version": "1",
    "start_scene": key("light"), "resolution": [1920, 1080], "languages": ["en", "tr", "ar"],
    "script": "asset:scripts/game.luau", "revision": 0,
})
write("chapters/tour/chapter.json", {
    "format": "rowl.chapter/1", "id": key("chapter"), "title": "Tour",
    "start_scene": key("light"), "order": 0,
})
write("variables.json", {"format": "rowl.variables/1", "variables": [
    {"id": key("dice"), "name": "dice", "type": "int", "default": 0, "scope": "game"},
    {"id": key("scenes"), "name": "scenes", "type": "int", "default": 0, "scope": "game"},
]})
(out / "assets/scripts").mkdir()
(out / "assets/scripts/game.luau").write_text("""-- Runs in every scene.
rowl.on("enter", function()
    rowl.var_set("scenes", rowl.var_get("scenes") + 1)
end)
""")
write("characters/leyla.character.json", {
    "format": "rowl.character/1", "id": key("leyla"), "name": "Leyla",
    "layers": [{"name": "body", "image": "asset:images/leyla.png"}],
    "expressions": {"far": {"body": {"image": "asset:images/leyla.png", "opacity": 0.6}}},
    "speaking": {"scale": 1.04, "bob": 5}, "quiet": {"tint": "#808080"}, "turn": 0.3,
})
write("characters/husnu.character.json", {
    "format": "rowl.character/1", "id": key("husnu"), "name": "Husnu",
    "layers": [{"name": "body", "image": "asset:images/husnu.png"}],
    "speaking": {"scale": 1.04}, "quiet": {"tint": "#808080"}, "turn": 0.3,
})


def person(scene, name, x, **more):
    return obj(scene, name.capitalize(), character={"definition": key(name)},
               transform={"position": [x, 180], "size": [560, 860], "layer": 2, **more},
               sprite={"fit": "contain"})


by = lambda name: {"speaker_character": key(name)}
scene("light", [
    picture("light", "Sky", "bogaz_gunduz.jpg", {"size": [2200, 1080]}, {"parallax": [0.4, 1]}),
    person("light", "leyla", 1200, enter={"effect": "slide", "duration": 0.8, "direction": "right"}),
    obj("light", "Camera", camera={"position": [80, 0], "zoom": 1.05, "pan_duration": 3,
                                   "zoom_duration": 3}),
    obj("light", "Music", music={"track": "asset:audio/gymnopedie1.ogg", "gain": 0.7}),
    obj("light", "Rain", ambience={"track": "asset:audio/yagmur_gok.ogg", "gain": 0.5}),
    say("light",
        ("Music and rain are heard. The camera moves slowly to the right.",
         "Müzik ve yağmur duyulur. Kamera yavaşça sağa kayar.", {}),
        ("Letters: <b>bold</b>, <i>slanted</i>, <u>underlined</u>, <color=#ffcc44>gold</color>, "
         "<size=48>large</size>, <wave speed=2 amplitude=4>waves</wave>, "
         "<shake intensity=3>shaking</shake>.",
         "Harfler: <b>kalın</b>, <i>eğik</i>, <u>altı çizili</u>, <color=#ffcc44>altın</color>, "
         "<size=48>büyük</size>, <wave speed=2 amplitude=4>dalga</wave>, "
         "<shake intensity=3>titreme</shake>.", {}),
        ("She is half clear now.", "Şimdi yarı saydam.", {"expression": "far"}),
        **by("leyla")),
], ("dark", None))
scene("dark", [
    picture("dark", "Sky", "bogaz_ay.jpg"),
    picture("dark", "Lamp", "arzuhalci.jpg",
            {"position": [120, 120], "size": [480, 320], "layer": 1, "rotation": -4}, None,
            animation={"tracks": [{"channel": "y", "keys": [
                {"at": 0, "value": 0}, {"at": 1.5, "value": 40, "easing": "ease_in_out"}]}],
                "repeat": "back_and_forth"}),
    person("dark", "leyla", 1240), person("dark", "husnu", 700),
    obj("dark", "Change", transition={
        "effect": "iris", "duration": 1.2, "vignette": {"intensity": 0.7, "radius": 0.5},
        "tint": {"color": "#203060", "opacity": 0.25}}),
    obj("dark", "Music", music={"track": "asset:audio/nokturn_mi_minor.ogg",
                                "transition": "crossfade", "duration": 2}),
    obj("dark", "Camera", camera={}),
    obj("dark", "Script", script={"code": """function on_line(line)
    if line == 2 then
        rowl.set("Camera", "camera.shake", {intensity = 14, duration = 0.8, frequency = 25})
        rowl.set("Lamp", "sprite.opacity", 0, 1.5, "ease_out")
    elseif line == 3 then
        rowl.var_set("dice", math.random(6))
        rowl.stop("ambience", {seconds = 2})
        rowl.set("Lamp", "sprite.opacity", 1, 1)
    end
end"""}),
    say("dark",
        ("A circle opened. The music changed, the rain goes on. The picture floats.",
         "Bir daire açıldı. Müzik değişti, yağmur sürüyor. Resim yüzüyor.", {}),
        ("The picture shakes and goes away.", "Ekran sarsılır, resim kaybolur.", {}),
        ("The rain ends. The dice show {dice}; load this line and they show the same.",
         "Yağmur diner. Zar {dice} geldi; bu satırı yükle, yine aynı gelir.", {}),
        **by("husnu")),
    options("dark",
            ("Go on", "Devam et", "end", {}),
            ("Only with a six", "Yalnız altı gelirse", "end",
             {"when": "dice == 6", "if_false": "locked"}),
            ("Once more", "Baştan", "light", {})),
])
scene("end", [
    picture("end", "Room", "atolye.jpg"),
    obj("end", "Change", transition={"effect": "dissolve", "duration": 1,
                                     "flash": {"color": "#ffffff", "duration": 0.6,
                                               "intensity": 0.8}}),
    say("end", ("You saw {scenes} scenes. The game ends here.",
                "{scenes} sahne gördün. Oyun burada biter.", {})),
])
write("locales/tr.json", {"format": "rowl.locale/1", "locale": "tr",
                          "entries": {ident: {"text": text} for ident, text in texts.items()}})
write("locales/ar.json", {"format": "rowl.locale/1", "locale": "ar", "entries": {
    key("light/line/0"): {"text": "تُسمع الموسيقى والمطر. تتحرك الكاميرا ببطء إلى اليمين."}}})
