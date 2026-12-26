#!/usr/bin/env python3
"""Draws the pictures of samples/frequency. Needs rsvg-convert, Pillow and numpy.

usage: art.py [name ...]"""
import io, math, random, subprocess, sys
from pathlib import Path

import numpy as np
from PIL import Image

OUT = Path(__file__).parent.parent / "frequency/assets/images"
W, H = 1920, 1080

DEFS = """<defs>
<linearGradient id="night" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#050912"/><stop offset=".55" stop-color="#0d1b2a"/><stop offset="1" stop-color="#1b3a4b"/></linearGradient>
<linearGradient id="dawn" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#27374d"/><stop offset=".45" stop-color="#7a6c80"/><stop offset=".75" stop-color="#e0a083"/><stop offset="1" stop-color="#f7d9a8"/></linearGradient>
<linearGradient id="wall" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#101a22"/><stop offset="1" stop-color="#1d2c33"/></linearGradient>
<linearGradient id="desk" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4a3527"/><stop offset=".12" stop-color="#33251d"/><stop offset="1" stop-color="#150f0d"/></linearGradient>
<linearGradient id="metal" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#46555a"/><stop offset=".08" stop-color="#2f3c41"/><stop offset="1" stop-color="#1a2327"/></linearGradient>
<linearGradient id="glass" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#0d2420"/><stop offset="1" stop-color="#06110f"/></linearGradient>
<linearGradient id="paper" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#e6d9b8"/><stop offset="1" stop-color="#b9a67e"/></linearGradient>
<radialGradient id="lamp"><stop offset="0" stop-color="#ffd38a" stop-opacity=".95"/><stop offset=".25" stop-color="#f2a65a" stop-opacity=".42"/><stop offset="1" stop-color="#f2a65a" stop-opacity="0"/></radialGradient>
<radialGradient id="moon"><stop offset="0" stop-color="#dfeef5" stop-opacity=".5"/><stop offset=".3" stop-color="#9ec3d4" stop-opacity=".16"/><stop offset="1" stop-color="#9ec3d4" stop-opacity="0"/></radialGradient>
<radialGradient id="red"><stop offset="0" stop-color="#ff5a4a" stop-opacity=".9"/><stop offset=".2" stop-color="#d9382e" stop-opacity=".35"/><stop offset="1" stop-color="#d9382e" stop-opacity="0"/></radialGradient>
<radialGradient id="sun"><stop offset="0" stop-color="#fff3cf"/><stop offset=".12" stop-color="#ffdf9e" stop-opacity=".8"/><stop offset="1" stop-color="#f7b07a" stop-opacity="0"/></radialGradient>
<radialGradient id="torch"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset=".55" stop-color="#000" stop-opacity=".45"/><stop offset="1" stop-color="#000" stop-opacity=".93"/></radialGradient>
<filter id="soft"><feGaussianBlur stdDeviation="6"/></filter><filter id="softer"><feGaussianBlur stdDeviation="22"/></filter>
<filter id="glow" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="5" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
</defs>"""


def render(body, width=W, height=H, box=None):
    box = box or (0, 0, width, height)
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{width}" height="{height}" viewBox="{" ".join(map(str, box))}">{DEFS}{body}</svg>'
    done = subprocess.run(["rsvg-convert", "-f", "png"], input=svg.encode(), capture_output=True, check=True)
    return Image.open(io.BytesIO(done.stdout)).convert("RGBA")


def film(image, seed, grain=5.0, edge=0.45):
    """Grain and darker corners, as on an old photograph."""
    pixels = np.asarray(image.convert("RGB")).astype(np.float32)
    rng = np.random.default_rng(seed)
    height, width = pixels.shape[:2]
    noise = rng.normal(0, grain, (height, width, 1))
    y, x = np.mgrid[-1:1:height * 1j, -1:1:width * 1j]
    far = np.clip((x * x * 0.75 + y * y * 0.75) - 0.25, 0, 1)[..., None]
    return Image.fromarray(np.clip((pixels + noise) * (1 - edge * far), 0, 255).astype(np.uint8))


def keep(name, image, seed=1, **how):
    film(image, seed, **how).save(OUT / f"{name}.jpg", quality=86, optimize=True, progressive=False)


def ridge(seed, base, height, step=60, rough=0.5):
    rng = random.Random(seed)
    points, y = [], base
    for x in range(-step, W + 2 * step, step):
        y += rng.uniform(-height, height) * rough + (base - y) * 0.25
        points.append((x, y))
    return f"M{-step},{H + 50} " + " ".join(f"L{x},{y:.0f}" for x, y in points) + f" L{W + step},{H + 50}Z"


def stars(seed, count, top=560):
    rng = random.Random(seed)
    return "".join(f'<circle cx="{rng.uniform(0, W):.0f}" cy="{rng.uniform(0, top) :.0f}" r="{rng.choice([.8, 1, 1.3, 2])}" fill="#cfe3ee" opacity="{rng.uniform(.15, .8):.2f}"/>' for _ in range(count))


def snow(seed, count, large=3.4):
    rng = random.Random(seed)
    return "".join(f'<circle cx="{rng.uniform(0, W):.0f}" cy="{rng.uniform(0, H):.0f}" r="{rng.uniform(.8, large):.1f}" fill="#e8f1f5" opacity="{rng.uniform(.15, .65):.2f}"/>' for _ in range(count))


def mast(x, foot, height, width=26, color="#0a1218", light=True):
    top, parts = foot - height, []
    parts.append(f'<path d="M{x - width},{foot} L{x - 3},{top} M{x + width},{foot} L{x + 3},{top}" stroke="{color}" stroke-width="{max(2, width / 7):.1f}"/>')
    rungs = max(6, int(height / 34))
    for rung in range(rungs):
        a, b = rung / rungs, (rung + 1) / rungs
        ya, yb = foot - height * a, foot - height * b
        wa, wb = width * (1 - a) + 3 * a, width * (1 - b) + 3 * b
        parts.append(f'<path d="M{x - wa:.1f},{ya:.1f} L{x + wb:.1f},{yb:.1f} M{x + wa:.1f},{ya:.1f} L{x - wb:.1f},{yb:.1f} M{x - wa:.1f},{ya:.1f} H{x + wa:.1f}" stroke="{color}" stroke-width="{max(1.2, width / 14):.1f}"/>')
    for side in (-1, 1):
        for where in (0.55, 0.92):
            parts.append(f'<path d="M{x},{foot - height * where:.0f} L{x + side * height * .42:.0f},{foot + 8}" stroke="{color}" stroke-width="1.3" opacity=".8"/>')
    if light:
        parts.append(f'<circle cx="{x}" cy="{top}" r="{width * 2.6:.0f}" fill="url(#red)"/><circle cx="{x}" cy="{top}" r="{max(3, width / 6):.0f}" fill="#ffb1a5"/>')
    return "".join(parts)


def outside():
    return f"""<rect width="{W}" height="{H}" fill="url(#night)"/>{stars(3, 260)}
<circle cx="1480" cy="210" r="420" fill="url(#moon)"/><circle cx="1480" cy="210" r="46" fill="#e6f0f4"/>
<path d="{ridge(5, 640, 70)}" fill="#10212e"/><rect y="700" width="{W}" height="380" fill="#0b1720"/>
{"".join(f'<path d="M{1480 + dx - w},{y} h{2 * w}" stroke="#bcd6e2" stroke-width="2" opacity="{o}"/>' for y, dx, w, o in [(716, 0, 60, .5), (728, 14, 90, .4), (742, -20, 60, .35), (760, 8, 120, .28), (782, -14, 80, .22), (806, 20, 150, .15)])}
{mast(1190, 760, 470, 22, "#0a141c")}{mast(1420, 780, 330, 16, "#0c1822")}
<path d="{ridge(11, 800, 46, 80)}" fill="#0c161d"/>{mast(700, 850, 700, 34, "#060c11")}
<path d="M-20,1100 V900 C300,820 620,830 900,860 S1500,960 1960,900 V1100Z" fill="#c4d6de" opacity=".18"/>
<path d="M-20,1100 V930 C300,850 620,850 960,890 S1500,1000 1960,940 V1100Z" fill="#1a2b36"/>
<path d="M250,880 V730 L300,690 H560 L610,730 V880Z" fill="#070d12"/><path d="M236,738 L300,680 H560 L624,738Z" fill="#b8cbd4" opacity=".55"/>
<path d="M520,690 V640 h18 V690Z" fill="#070d12"/><ellipse cx="560" cy="600" rx="50" ry="16" fill="#8aa3ae" opacity=".12" filter="url(#soft)"/>
<rect x="330" y="765" width="92" height="58" fill="#f4b968"/><path d="M376,765 v58 M330,794 h92" stroke="#070d12" stroke-width="5"/>
<circle cx="376" cy="794" r="230" fill="url(#lamp)" opacity=".7"/><path d="M330,823 h92 l70,110 h-240Z" fill="#f4b968" opacity=".12"/>
<rect x="500" y="770" width="56" height="110" fill="#0f1a21"/>{snow(7, 320)}"""


def view(sky, far, near, more=""):
    """What stands behind the window of the room."""
    return f'<g transform="translate(560,110)"><rect width="800" height="380" fill="url(#{sky})"/>{more}<path d="M0,300 C120,250 260,280 380,262 S640,230 800,270 V380 H0Z" fill="{far}"/><g transform="translate(0,0)">{mast(560, 320, 230, 12, near, sky == "night")}{mast(250, 330, 160, 9, near, sky == "night")}</g><path d="M0,336 C200,310 500,330 800,316 V380 H0Z" fill="{near}"/></g>'


def dials(x, y, count, gap, radius, seed):
    rng = random.Random(seed)
    parts = []
    for number in range(count):
        cx, turn = x + number * gap, rng.uniform(-130, 130)
        dx, dy = math.sin(math.radians(turn)) * radius * .7, -math.cos(math.radians(turn)) * radius * .7
        parts.append(f'<circle cx="{cx}" cy="{y}" r="{radius + 5}" fill="#10181b"/><circle cx="{cx}" cy="{y}" r="{radius}" fill="#39474c"/><circle cx="{cx - 2}" cy="{y - 2}" r="{radius * .8:.0f}" fill="#222d31"/><path d="M{cx},{y} L{cx + dx:.1f},{y + dy:.1f}" stroke="#f1e3c4" stroke-width="3"/>')
    return "".join(parts)


def console(lit=True):
    """The radio: its round glass stands at 960, 560 with a radius of 118."""
    lamp = "#f4b968" if lit else "#3a2a1c"
    marks = "".join(f'<path d="M{620 + n * 11},{724 if n % 5 else 716} V738" stroke="#1a1410" stroke-width="{1.5 if n % 5 else 3}"/>' for n in range(63))
    bulbs = "".join(f'<circle cx="{1180 + n * 40}" cy="470" r="8" fill="{c if lit else "#1b2225"}"/>' + (f'<circle cx="{1180 + n * 40}" cy="470" r="26" fill="{c}" opacity=".16"/>' if lit else "") for n, c in enumerate(["#7fe0c3", "#f4b968", "#d9534f", "#7fe0c3"]))
    slots = "".join(f'<path d="M590,{462 + n * 17} h190" stroke="#0d1315" stroke-width="8"/>' for n in range(11))
    return f"""<rect x="540" y="420" width="840" height="350" rx="16" fill="#070b0d" opacity=".6" filter="url(#soft)"/>
<rect x="540" y="410" width="840" height="350" rx="14" fill="url(#metal)"/><rect x="552" y="422" width="816" height="326" rx="8" fill="none" stroke="#5c6f75" stroke-width="1.5" opacity=".5"/>
{slots}<circle cx="960" cy="560" r="134" fill="#0c1214"/><circle cx="960" cy="560" r="126" fill="#5b6a6e"/><circle cx="960" cy="560" r="118" fill="url(#glass)"/>
<path d="M842,560 h236 M960,442 v236" stroke="#2f6b5c" stroke-width="1.5" opacity=".6"/>{"".join(f'<circle cx="960" cy="560" r="{r}" fill="none" stroke="#2f6b5c" opacity=".35"/>' for r in (40, 80))}
<path d="M872,500 A110,110 0 0 1 950,452" stroke="#fff" stroke-width="7" opacity=".1" fill="none" stroke-linecap="round"/>
{bulbs}{dials(1190, 550, 3, 72, 25, 4)}{dials(1190, 632, 3, 72, 18, 9)}
<rect x="600" y="704" width="720" height="40" rx="5" fill="{lamp}" opacity="{.92 if lit else .5}"/>{marks}"""


def room(light="lamp", sky="night"):
    far, near = ("#10212e", "#081017") if sky == "night" else ("#5b5468", "#2a2833")
    more = f'<g transform="scale(.42)">{stars(8, 130, 500)}</g><g transform="translate(380,0) scale(.42)">{stars(9, 130, 500)}</g>' if sky == "night" else '<circle cx="640" cy="280" r="260" fill="url(#sun)"/>'
    lit = light != "dark"
    parts = [f'<rect width="{W}" height="{H}" fill="url(#wall)"/>']
    parts += [f'<path d="M{x},0 V800" stroke="#0a1116" stroke-width="3" opacity=".5"/>' for x in range(60, W, 170)]
    parts.append(view(sky, far, near, more))
    parts.append('<path d="M548,98 h824 v404 h-824Z M560,110 v380 h800 v-380Z" fill="#33434a" fill-rule="evenodd"/><path d="M826,110 v380 M1094,110 v380" stroke="#33434a" stroke-width="12"/><path d="M530,502 h860 v18 h-860Z" fill="#40525a"/>')
    # A map with pins on the left, a clock without hands and a shelf on the right.
    parts.append('<g transform="rotate(-1.5 270 320)"><rect x="110" y="170" width="330" height="290" fill="#8d8462"/><path d="M130,300 C190,220 240,330 300,270 S400,300 424,230 M140,410 C200,370 260,440 330,390 S410,420 424,380" stroke="#5a5240" stroke-width="3" fill="none"/><circle cx="286" cy="300" r="7" fill="#b13a30"/><path d="M286,300 L380,210 M286,300 L180,390" stroke="#b13a30" stroke-width="1.6"/></g>')
    parts.append('<circle cx="1580" cy="230" r="66" fill="#0c1317"/><circle cx="1580" cy="230" r="58" fill="#cfc7ae"/><circle cx="1580" cy="230" r="5" fill="#20191a"/>' + "".join(f'<circle cx="{1580 + 48 * math.sin(math.radians(a)):.1f}" cy="{230 - 48 * math.cos(math.radians(a)):.1f}" r="2.6" fill="#20191a"/>' for a in range(0, 360, 30)))
    parts.append('<rect x="1480" y="520" width="360" height="12" fill="#2b2019"/>' + "".join(f'<rect x="{1500 + n * 34}" y="{520 - h}" width="28" height="{h}" fill="{c}"/>' for n, (h, c) in enumerate([(92, "#5c3a31"), (104, "#2f4a4a"), (84, "#6b5a36"), (98, "#3c3f55"), (90, "#5c3a31"), (106, "#28383d"), (80, "#6b5a36")])))
    parts.append(f'<path d="M-10,740 H1930 V1090 H-10Z" fill="url(#desk)"/><path d="M-10,740 H1930 V752 H-10Z" fill="#6f4f37" opacity="{.7 if lit else .25}"/>')
    parts.append(console(lit))
    # The logbook, the phone, a drawer. The cup is a picture of its own, since it can fall.
    parts.append('<g transform="translate(170,800) skewX(-14)"><rect x="0" y="0" width="330" height="150" rx="4" fill="#2a1e18"/><rect x="8" y="-6" width="154" height="148" fill="url(#paper)"/><rect x="166" y="-6" width="154" height="148" fill="url(#paper)"/>' + "".join(f'<path d="M{20 + s * 158},{14 + n * 17} h{118 - (n * 37) % 50}" stroke="#6e6045" stroke-width="2.4"/>' for s in (0, 1) for n in range(7)) + '</g>')
    parts.append('<g transform="translate(1360,836) skewX(12)"><rect width="104" height="150" rx="14" fill="#080b0d"/><rect x="7" y="9" width="90" height="132" rx="8" fill="#13232b"/></g>')
    parts.append('<rect x="800" y="960" width="330" height="150" rx="5" fill="#241a15" stroke="#0d0907" stroke-width="4"/><rect x="920" y="1010" width="90" height="16" rx="8" fill="#8b7b5e"/>')
    # The lamp.
    parts.append('<path d="M1700,900 L1690,650 L1600,560" stroke="#1a2225" stroke-width="13" fill="none" stroke-linejoin="round"/><ellipse cx="1702" cy="905" rx="78" ry="16" fill="#11181a"/><path d="M1530,590 L1610,520 L1668,580 L1590,660Z" fill="#8f3d2f"/>')
    if light == "lamp":
        parts.append('<path d="M1530,590 L1590,660 L1420,960 L1010,900Z" fill="#ffcf87" opacity=".13" filter="url(#softer)"/><circle cx="1556" cy="636" r="430" fill="url(#lamp)" opacity=".75"/>')
    if light == "dark":
        parts.append(f'<rect width="{W}" height="{H}" fill="#030608" opacity=".72"/><rect width="{W}" height="{H}" fill="#1b0a0a" opacity=".25"/>{console(False).replace("url(#metal)", "#10171a") if False else ""}<circle cx="140" cy="90" r="620" fill="url(#red)" opacity=".5"/><circle cx="140" cy="90" r="16" fill="#ff8a7a"/>')
    if sky == "dawn":
        parts.append(f'<path d="M560,110 H1360 L1760,1080 H700Z" fill="#f7c48e" opacity=".14" filter="url(#softer)"/><rect width="{W}" height="{H}" fill="#f2b27a" opacity=".07"/>')
    return "".join(parts)


def radio():
    marks = "".join(f'<path d="M{260 + n * 28},{812 if n % 5 else 790} V846" stroke="#2a1c10" stroke-width="{3 if n % 5 else 6}"/>' for n in range(51))
    figures = "".join(f'<text x="{260 + n * 140}" y="776" font-family="JetBrains Mono,monospace" font-size="30" font-weight="700" fill="#2a1c10" text-anchor="middle">{4.0 + n * .1:.1f}</text>' for n in range(11))
    return f"""<rect width="{W}" height="{H}" fill="#141c1f"/><rect x="60" y="40" width="1800" height="1000" rx="30" fill="url(#metal)"/>
<rect x="84" y="64" width="1752" height="952" rx="18" fill="none" stroke="#62757b" stroke-width="2" opacity=".5"/>
{"".join(f'<circle cx="{x}" cy="{y}" r="13" fill="#141b1e"/><path d="M{x - 8},{y - 5} L{x + 8},{y + 5}" stroke="#5d6d72" stroke-width="3"/>' for x in (110, 1810) for y in (92, 988))}
{"".join(f'<path d="M170,{190 + n * 34} h360" stroke="#0b1113" stroke-width="16" stroke-linecap="round"/>' for n in range(13))}
<circle cx="960" cy="380" r="292" fill="#0b1113"/><circle cx="960" cy="380" r="276" fill="#66777b"/><circle cx="960" cy="380" r="262" fill="#0b1113"/><circle cx="960" cy="380" r="252" fill="url(#glass)"/>
{"".join(f'<path d="M{960 + d},{380 - math.sqrt(252 ** 2 - d * d):.0f} V{380 + math.sqrt(252 ** 2 - d * d):.0f} M{960 - math.sqrt(252 ** 2 - d * d):.0f},{380 + d} H{960 + math.sqrt(252 ** 2 - d * d):.0f}" stroke="#2f6b5c" stroke-width="{3 if d == 0 else 1.4}" opacity=".45"/>' for d in range(-200, 201, 50))}
<path d="M780,250 A220,220 0 0 1 930,164" stroke="#fff" stroke-width="16" opacity=".09" fill="none" stroke-linecap="round"/>
{dials(1450, 240, 2, 200, 66, 21)}{dials(1450, 460, 2, 200, 48, 22)}
<rect x="200" y="726" width="1520" height="150" rx="12" fill="#0b1113"/><rect x="212" y="738" width="1496" height="126" rx="6" fill="#efb463"/><rect x="212" y="738" width="1496" height="40" fill="#fff" opacity=".12"/>
{marks}{figures}<rect width="{W}" height="{H}" fill="#f2a65a" opacity=".05"/><circle cx="960" cy="800" r="900" fill="url(#lamp)" opacity=".22"/>"""


def scribble(rng, x, y, width, color, weight=3.2):
    """A line of somebody's hand that nobody can read."""
    parts, at = [], x
    while at < x + width:
        word = rng.uniform(40, 120)
        path = f"M{at:.0f},{y}"
        step = at
        while step < at + word:
            path += f" q{rng.uniform(3, 6):.1f},{-rng.uniform(8, 24):.1f} {rng.uniform(7, 12):.1f},{rng.uniform(-3, 3):.1f}"
            step += 10
        parts.append(f'<path d="{path}" stroke="{color}" stroke-width="{weight}" fill="none" stroke-linecap="round"/>')
        at += word + rng.uniform(18, 30)
    return "".join(parts)


def logbook():
    rng = random.Random(12)
    lines = "".join(f'<path d="M{x},{190 + n * 62} h680" stroke="#8c9a94" stroke-width="1.6" opacity=".7"/>' for x in (230, 1010) for n in range(13))
    hand = "".join(scribble(rng, 240, 186 + n * 62, rng.uniform(420, 620), "#2d3440") for n in range(12))
    right = "".join(scribble(rng, 1024, 186 + n * 62, 600 - n * 14, "#2d3440", 3.2 + n * .22) for n in range(8))
    return f"""<rect width="{W}" height="{H}" fill="#20160f"/>{"".join(f'<path d="M0,{y} C500,{y + 14} 1300,{y - 12} 1920,{y + 6}" stroke="#120b07" stroke-width="3" fill="none" opacity=".7"/>' for y in range(40, H, 58))}
<rect x="150" y="70" width="1640" height="960" rx="12" fill="#000" opacity=".5" filter="url(#softer)"/><rect x="160" y="70" width="1600" height="930" rx="10" fill="#3b2118"/>
<path d="M184,92 H950 V980 H184Z" fill="url(#paper)"/><path d="M970,92 H1736 V980 H970Z" fill="url(#paper)"/><path d="M900,92 H1020 V980 H900Z" fill="#4c3d25" opacity=".28" filter="url(#soft)"/>
{lines}<path d="M330,92 V980 M1116,92 V980" stroke="#a8483c" stroke-width="2" opacity=".5"/>{hand}{right}
<path d="M1180,720 C1300,640 1500,650 1560,740 S1420,880 1290,850 S1130,760 1240,700 S1530,690 1500,800" stroke="#7d1f18" stroke-width="7" fill="none" stroke-linecap="round"/>
<circle cx="1500" cy="260" r="900" fill="url(#lamp)" opacity=".28"/>"""


def corridor():
    parts = [f'<rect width="{W}" height="{H}" fill="#0c1317"/><path d="M0,0 H1920 L1230,340 H690Z" fill="#0a1014"/><path d="M0,1080 H1920 L1230,760 H690Z" fill="#1b2326"/><path d="M0,0 L690,340 V760 L0,1080Z" fill="#17242a"/><path d="M1920,0 L1230,340 V760 L1920,1080Z" fill="#141f24"/><rect x="690" y="340" width="540" height="420" fill="#1d2b30"/>']
    parts.append('<rect x="860" y="410" width="200" height="350" fill="#0b1114"/><rect x="870" y="420" width="180" height="340" fill="#2d3f45"/><rect x="910" y="460" width="100" height="90" fill="#0d1b24"/><circle cx="1030" cy="600" r="7" fill="#c9a96a"/>')
    rng = random.Random(31)
    # Shelves with tapes on the left, smaller the further away they are.
    for row in range(5):
        a, b = 130 + row * 165, 392 + row * 66
        parts.append(f'<path d="M0,{a + 128} L690,{b + 50} V{b + 56} L0,{a + 146}Z" fill="#33251c"/>')
        for number in range(17):
            t0, t1 = 1 - (1 - number / 17) ** 1.35, 1 - (1 - (number + .82) / 17) ** 1.35
            x0, x1 = 690 * t0, 690 * t1
            foot = lambda x: a + 128 + (b + 50 - a - 128) * x / 690
            tall = lambda x: (108 - 66 * x / 690)
            color = rng.choice(["#6b5a40", "#5a4a38", "#7a684a", "#4a4338", "#6d3b2f"])
            parts.append(f'<path d="M{x0:.0f},{foot(x0):.0f} V{foot(x0) - tall(x0):.0f} L{x1:.0f},{foot(x1) - tall(x1):.0f} V{foot(x1):.0f}Z" fill="{color}"/>')
            parts.append(f'<path d="M{x0 + (x1 - x0) * .2:.0f},{foot(x0) - tall(x0) * .68:.0f} L{x0 + (x1 - x0) * .8:.0f},{foot(x1) - tall(x1) * .7:.0f} V{foot(x1) - tall(x1) * .42:.0f} L{x0 + (x1 - x0) * .2:.0f},{foot(x0) - tall(x0) * .4:.0f}Z" fill="#cbbd95" opacity=".8"/>')
    # The fuse box on the right, open.
    parts.append('<path d="M1430,300 L1650,222 V760 L1430,690Z" fill="#0a0f11"/><path d="M1444,318 L1634,252 V734 L1444,670Z" fill="#39484d"/>' + "".join(f'<path d="M{1470 + c * 56},{392 + r * 104 - c * 12} l34,-10 v56 l-34,8Z" fill="{"#d8c9a0" if (r, c) != (1, 1) else "#07090a"}"/>' for r in range(3) for c in range(3)) + '<path d="M1650,222 L1770,300 V840 L1650,760Z" fill="#2c3a3f"/>')
    parts.append('<circle cx="960" cy="300" r="700" fill="url(#red)" opacity=".34"/><circle cx="960" cy="318" r="12" fill="#ff8a7a"/><path d="M0,0 H1920 V1080 H0Z" fill="#050809" opacity=".28"/><ellipse cx="760" cy="640" rx="1250" ry="760" fill="url(#torch)"/>')
    return "".join(parts)


def tower():
    parts = [f'<rect width="{W}" height="{H}" fill="url(#night)"/>{stars(17, 200, 900)}']
    for n in range(13):
        a, b = n / 13, (n + 1) / 13
        width = lambda t: 330 * (1 - t) ** 1.15 + 14
        y = lambda t: 1130 - 1080 * t ** .82
        for left, right in ((width(a), width(b)),):
            parts.append(f'<path d="M{960 - left:.0f},{y(a):.0f} L{960 - right:.0f},{y(b):.0f} M{960 + left:.0f},{y(a):.0f} L{960 + right:.0f},{y(b):.0f}" stroke="#060b10" stroke-width="{26 * (1 - a) + 5:.0f}"/><path d="M{960 - left:.0f},{y(a):.0f} L{960 + right:.0f},{y(b):.0f} M{960 + left:.0f},{y(a):.0f} L{960 - right:.0f},{y(b):.0f} M{960 - left:.0f},{y(a):.0f} H{960 + left:.0f}" stroke="#0a131a" stroke-width="{13 * (1 - a) + 2.5:.0f}"/>')
    parts.append('<circle cx="960" cy="52" r="330" fill="url(#red)"/><circle cx="960" cy="52" r="11" fill="#ffc3ba"/><path d="M960,600 C1100,760 1400,800 1960,820" stroke="#04080b" stroke-width="16" fill="none"/><path d="M-20,1100 V1010 C400,960 1400,970 1960,1020 V1100Z" fill="#24343e"/>')
    parts.append(f'<rect x="1210" y="700" width="170" height="220" rx="6" fill="#0a1217"/><rect x="1222" y="712" width="146" height="196" rx="4" fill="#33434a"/><path d="M1295,770 l-26,46 h24 l-10,42 38,-56 h-26 l12,-32Z" fill="#f4b968"/>{snow(23, 420, 5)}')
    return "".join(parts)


def sea():
    glitter = "".join(f'<path d="M{1180 + dx - w},{y} h{2 * w}" stroke="#ffe6b5" stroke-width="{3 + (y - 660) / 60:.1f}" opacity="{o}"/>' for y, dx, w, o in [(670, 0, 130, .8), (690, 20, 180, .6), (714, -30, 120, .55), (744, 10, 220, .45), (780, -20, 160, .4), (822, 36, 260, .3), (872, -10, 200, .25), (930, 24, 320, .18)])
    return f"""<rect width="{W}" height="700" fill="url(#dawn)"/><circle cx="1180" cy="640" r="640" fill="url(#sun)"/><circle cx="1180" cy="636" r="54" fill="#fff6dc"/>
{"".join(f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="#f9d2b0" opacity=".25" filter="url(#softer)"/>' for x, y, rx, ry in [(400, 250, 420, 30), (1300, 180, 520, 26), (800, 380, 460, 22), (1660, 400, 340, 24)])}
<rect y="650" width="{W}" height="430" fill="#4a5568"/><rect y="650" width="{W}" height="430" fill="#e0a083" opacity=".22"/>{glitter}
<path d="M-20,660 C160,560 330,540 470,600 S620,650 700,660Z" fill="#3a3c4e"/>{mast(330, 575, 210, 11, "#2b2d3d", False)}{mast(430, 600, 130, 8, "#2b2d3d", False)}
<path d="M1010,820 H1290 L1250,872 H1060Z" fill="#1f2230"/><path d="M1128,820 V730 H1200 V820Z" fill="#2b2f40"/><rect x="1142" y="744" width="42" height="30" fill="#f7d9a8"/><path d="M1108,820 V690" stroke="#1f2230" stroke-width="6"/>
<path d="M930,892 C1040,868 1240,868 1380,896" stroke="#ffe6b5" stroke-width="5" fill="none" opacity=".4"/>
{"".join(f'<path d="M{x},{y} q14,-14 26,0 q12,-14 26,0" stroke="#2b2d3d" stroke-width="4" fill="none"/>' for x, y in [(760, 300), (840, 260), (900, 330)])}"""


# The voice: only what the glass of the radio shows. Everything in front of nothing.
def wave(kind):
    size, mid = 640, 320
    rng = random.Random(kind)
    points = []
    for x in range(20, 621, 3):
        u = (x - mid) / 300
        near = max(0.0, 1 - u * u)
        y = {
            "calm": math.sin(u * 13) * 60 * near,
            "listens": math.sin(u * 26) * 14 * near ** 2,
            "near": (math.sin(u * 19) * 110 + math.sin(u * 43) * 50) * near ** 1.3,
            "angry": (rng.uniform(-1, 1) * 190) * near ** .7,
            "afraid": (math.sin(u * 60) * 46 + rng.uniform(-24, 24)) * near,
            "gone": 0.0 if rng.random() > .02 else rng.uniform(-30, 30),
        }[kind]
        points.append(f"{x},{mid + y:.1f}")
    color = {"angry": "#ff8d7a", "afraid": "#cfe3a0", "gone": "#4f8f7d"}.get(kind, "#8ff0d2")
    eyes = {"near": '<ellipse cx="232" cy="250" rx="26" ry="34"/><ellipse cx="408" cy="250" rx="26" ry="34"/>'}.get(kind, "")
    return f'<polyline points="{" ".join(points)}" fill="none" stroke="{color}" stroke-width="7" stroke-linejoin="round" filter="url(#glow)"/><g fill="#05100d" stroke="{color}" stroke-width="6" filter="url(#glow)">{eyes}</g>'


# The man on duty, from the chest up. 900 by 1100; every layer has the size of the whole.
SKIN, SHADE = "#c99a78", "#9d6f56"


def body():
    return f"""<path d="M40,1110 C50,900 150,800 330,760 L570,760 C750,800 850,900 860,1110Z" fill="#24404a"/><path d="M40,1110 C50,900 150,800 330,760 L390,1110Z" fill="#1a3039"/>
<path d="M330,770 L450,930 L570,770 L540,700 H360Z" fill="#d6c7a4"/><path d="M450,930 V1110" stroke="#122228" stroke-width="8"/><path d="M330,770 L450,930 L380,980 L286,800Z M570,770 L450,930 L520,980 L614,800Z" fill="#2f5460"/>
<path d="M366,620 H534 V760 C500,810 400,810 366,760Z" fill="{SHADE}"/>
<path d="M290,400 C284,240 360,170 450,170 S616,240 610,400 C612,560 540,680 450,690 S288,560 290,400Z" fill="{SKIN}"/><path d="M290,400 C284,240 360,170 420,172 C350,260 340,520 430,688 C350,670 288,560 290,400Z" fill="{SHADE}" opacity=".55"/>
<path d="M292,470 C300,610 380,694 450,694 S600,610 608,470 C590,560 560,590 520,588 C490,566 410,566 380,588 C340,590 310,560 292,470Z" fill="#3a2a24"/>
<path d="M452,400 C446,450 436,480 424,496 C440,510 462,510 474,502" stroke="{SHADE}" stroke-width="7" fill="none" stroke-linecap="round"/>
<path d="M276,350 C262,190 350,104 450,104 S640,190 624,350 C600,300 560,282 450,282 S300,300 276,350Z" fill="#8f3d2f"/><path d="M270,350 C290,292 360,270 450,270 S610,292 630,350 C634,316 632,296 622,276 C560,238 340,238 278,276 C268,296 266,316 270,350Z" fill="#a94c3a"/>
<path d="M262,430 C240,180 340,70 450,70 S660,180 638,430" stroke="#10171a" stroke-width="20" fill="none"/><rect x="228" y="380" width="66" height="130" rx="28" fill="#10171a"/><rect x="606" y="380" width="66" height="130" rx="28" fill="#10171a"/><rect x="238" y="396" width="20" height="98" rx="10" fill="#33434a"/>"""


def eyes(kind):
    if kind == "shut":
        return "".join(f'<path d="M{x - 26},410 q26,14 52,0" stroke="#2a1c18" stroke-width="7" fill="none" stroke-linecap="round"/>' for x in (382, 518))
    tall, look, dark = {"calm": (13, 0, 9), "wide": (22, 0, 8), "tired": (8, 3, 8), "side": (13, 0, 9), "you": (16, 0, 11)}[kind]
    side = -11 if kind == "side" else 0
    brow = {"calm": (0, 0), "wide": (-16, -9), "tired": (4, -8), "side": (-6, 4), "you": (-4, 3)}[kind]
    parts = []
    for x, sign in ((382, 1), (518, -1)):
        parts.append(f'<ellipse cx="{x}" cy="408" rx="27" ry="{tall}" fill="#efe6d6"/><circle cx="{x + side}" cy="{408 + look}" r="{dark}" fill="#1c2b30"/><circle cx="{x + side + 3}" cy="{405 + look}" r="3" fill="#fff"/>')
        parts.append(f'<path d="M{x - 28},{408 - tall * .4:.0f} q28,{-tall} 56,0" stroke="#2a1c18" stroke-width="6" fill="none"/>')
        inner, outer = brow[1] * sign, -brow[1] * sign
        parts.append(f'<path d="M{x - 34},{360 + brow[0] + (outer if sign > 0 else inner * -1 + 0) * 0 + (-brow[1] if sign < 0 else brow[1]) * -1} Q{x},{342 + brow[0]} {x + 34},{360 + brow[0] + (-brow[1] if sign < 0 else brow[1])}" stroke="#3a2a24" stroke-width="12" fill="none" stroke-linecap="round"/>')
    return "".join(parts)


def mouth(kind):
    return {
        "calm": '<path d="M412,566 q38,8 76,0" stroke="#5e2f28" stroke-width="8" fill="none" stroke-linecap="round"/>',
        "smile": '<path d="M406,560 q44,30 88,0" stroke="#5e2f28" stroke-width="8" fill="none" stroke-linecap="round"/>',
        "low": '<path d="M412,574 q38,-14 76,0" stroke="#5e2f28" stroke-width="8" fill="none" stroke-linecap="round"/>',
        "open": '<ellipse cx="450" cy="568" rx="30" ry="15" fill="#3a1512"/><path d="M426,562 q24,-8 48,0" stroke="#d8c7b4" stroke-width="6" fill="none"/>',
        "wide": '<ellipse cx="450" cy="572" rx="24" ry="22" fill="#3a1512"/>',
    }[kind]


def den():
    """The room of the template for finding things: a door, a chest of drawers, a plant, a picture."""
    boards = "".join(f'<path d="M{x},800 L{960 + (x - 960) * 2.1:.0f},1080" stroke="#7d5638" stroke-width="3" opacity=".6"/>' for x in range(-100, 2100, 150))
    drawers = "".join(f'<rect x="700" y="{596 + n * 88}" width="420" height="76" rx="6" fill="#9a6a45" stroke="#6e4a30" stroke-width="4"/><circle cx="910" cy="{634 + n * 88}" r="10" fill="#e6c98f"/>' for n in range(3))
    leaves = "".join(f'<path d="M420,640 Q{420 + dx * .4:.0f},{640 - up * .9:.0f} {420 + dx},{640 - up} Q{420 + dx * .8:.0f},{640 - up * .3:.0f} 420,640Z" fill="{c}"/>' for dx, up, c in [(-150, 190, "#3f7a5a"), (-80, 270, "#4f8f69"), (55, 300, "#3f7a5a"), (95, 260, "#5aa077"), (160, 170, "#4f8f69"), (-170, 90, "#5aa077"), (175, 80, "#3f7a5a")])
    return f"""<rect width="{W}" height="800" fill="#e3c9a0"/>{"".join(f'<rect x="{x}" width="60" height="800" fill="#d9bb8e" opacity=".55"/>' for x in range(0, W, 120))}
<rect y="770" width="{W}" height="34" fill="#8a5e3e"/><rect y="800" width="{W}" height="280" fill="#a8744a"/>{boards}
<ellipse cx="960" cy="960" rx="520" ry="86" fill="#b3483a"/><ellipse cx="960" cy="960" rx="430" ry="66" fill="none" stroke="#f0d9a8" stroke-width="8"/>
<rect x="1330" y="216" width="324" height="590" rx="8" fill="#6e4a30"/><rect x="1352" y="238" width="280" height="568" fill="#4d7a86"/>
{"".join(f'<rect x="{x}" y="{y}" width="104" height="{h}" rx="6" fill="#3f6773"/>' for x in (1378, 1502) for y, h in ((268, 200), (500, 270)))}<circle cx="1608" cy="530" r="15" fill="#e6c98f"/><path d="M1608,560 v22" stroke="#22383f" stroke-width="9" stroke-linecap="round"/>
<path d="M690,570 H1130 V590 H690Z" fill="#6e4a30"/><rect x="690" y="588" width="440" height="272" fill="#83583a"/>{drawers}<path d="M704,860 v26 M1116,860 v26" stroke="#5a3b26" stroke-width="18"/>
<rect x="770" y="200" width="280" height="210" fill="#6e4a30"/><rect x="788" y="218" width="244" height="174" fill="#9cc7d6"/><path d="M788,392 L870,290 L930,350 L972,306 L1032,392Z" fill="#4f7f6a"/><circle cx="980" cy="256" r="20" fill="#fff0c2"/>
{leaves}<path d="M350,640 H490 L470,800 H370Z" fill="#c26a45"/><rect x="340" y="628" width="160" height="30" rx="8" fill="#d67d55"/>
<path d="M0,0 H620 L280,1080 H0Z" fill="#fff3d0" opacity=".16"/>"""


def glitch(source, seed):
    """The room as if its picture had been torn: rows that slid, and colors that came apart."""
    rng = np.random.default_rng(seed)
    pixels = np.asarray(source.convert("RGB")).copy()
    y = 0
    while y < H:
        tall = int(rng.integers(4, 70))
        if rng.random() < .6:
            pixels[y:y + tall] = np.roll(pixels[y:y + tall], int(rng.integers(-260, 260)), axis=1)
        if rng.random() < .4:
            pixels[y:y + tall, :, 0] = np.roll(pixels[y:y + tall, :, 0], int(rng.integers(-40, 40)), axis=1)
        if rng.random() < .14:
            pixels[y:y + tall] = (pixels[y:y + tall] * .3 + np.array([20, 120, 95])).astype(np.uint8)
        y += tall
    return Image.fromarray((pixels * .72).astype(np.uint8))


def small(body, name, size=256):
    render(body, size, size).save(OUT / f"{name}.png", optimize=True)


def static_sheet():
    """Snow of a glass without a signal: eight pictures in a row, to be laid over the round glass."""
    rng = np.random.default_rng(5)
    side, sheet = 256, Image.new("RGBA", (256 * 8, 256))
    y, x = np.mgrid[-1:1:side * 1j, -1:1:side * 1j]
    round_ = np.clip((0.98 - np.hypot(x, y)) * 30, 0, 1)
    for number in range(8):
        coarse = np.kron(rng.random((128, 128)), np.ones((2, 2)))
        alpha = np.clip((coarse - .62) * 2.4, 0, 1) * round_ * 150
        tile = np.zeros((side, side, 4), np.uint8)
        tile[..., :3] = (143, 240, 210)
        tile[..., 3] = alpha
        sheet.paste(Image.fromarray(tile), (side * number, 0))
    sheet.save(OUT / "static.png", optimize=True)


def main(only):
    OUT.mkdir(parents=True, exist_ok=True)
    pictures = {
        "outside": lambda: keep("outside", render(outside()), 1),
        "room": lambda: keep("room", render(room()), 2),
        "room-dark": lambda: keep("room-dark", render(room("dark")), 3, grain=7),
        "room-dawn": lambda: keep("room-dawn", render(room("none", "dawn")), 4, edge=.3),
        "radio": lambda: keep("radio", render(radio()), 5),
        "logbook": lambda: keep("logbook", render(logbook()), 6),
        "corridor": lambda: keep("corridor", render(corridor()), 7, grain=7),
        "tower": lambda: keep("tower", render(tower()), 8),
        "sea": lambda: keep("sea", render(sea()), 9, edge=.25),
        "torn": lambda: keep("torn", glitch(render(room()), 3), 10, grain=10),
        "static": static_sheet,
        "needle": lambda: render('<rect x="16" y="0" width="8" height="140" rx="4" fill="#c0281e"/><path d="M4,0 h32 l-12,20 h-8Z" fill="#c0281e"/>', 40, 140).save(OUT / "needle.png"),
        "cup": lambda: render('<path d="M620,850 h70 l-7,86 h-56Z" fill="#7c3b30"/><path d="M690,866 c34,-4 34,46 -4,44" stroke="#7c3b30" stroke-width="9" fill="none"/><ellipse cx="655" cy="850" rx="35" ry="9" fill="#2a1611"/>', 240, 200, (610, 836, 120, 100)).save(OUT / "cup.png", optimize=True),
        "fuse": lambda: small('<rect x="58" y="96" width="140" height="64" rx="10" fill="#d8c9a0"/><rect x="40" y="88" width="42" height="80" rx="8" fill="#a9b4b7"/><rect x="174" y="88" width="42" height="80" rx="8" fill="#a9b4b7"/><path d="M92,128 q36,-22 72,0" stroke="#7d5a2c" stroke-width="5" fill="none"/>', "fuse"),
        "tape": lambda: small('<rect x="28" y="62" width="200" height="132" rx="12" fill="#3a3532"/><rect x="46" y="78" width="164" height="56" rx="5" fill="#cbbd95"/><circle cx="92" cy="156" r="20" fill="#0c0f10"/><circle cx="164" cy="156" r="20" fill="#0c0f10"/><circle cx="92" cy="156" r="8" fill="#cbbd95"/><circle cx="164" cy="156" r="8" fill="#cbbd95"/><path d="M62,98 h100 M62,114 h70" stroke="#6b2d25" stroke-width="5"/>', "tape"),
        "nermin": lambda: small(f'<rect width="256" height="256" fill="#2f5460"/><path d="M20,260 C30,196 80,180 128,180 S226,196 236,260Z" fill="#7a684a"/><path d="M66,120 C56,40 200,40 190,120 L196,190 H60Z" fill="#c9c5bd"/><ellipse cx="128" cy="124" rx="46" ry="56" fill="{SKIN}"/><path d="M80,112 C90,70 166,70 176,112 C150,92 110,90 80,112Z" fill="#c9c5bd"/><g fill="none" stroke="#20191a" stroke-width="5"><circle cx="108" cy="124" r="16"/><circle cx="148" cy="124" r="16"/><path d="M124,124 h8"/></g><path d="M112,156 q16,8 32,0" stroke="#5e2f28" stroke-width="5" fill="none"/>', "nermin"),
        "icon": lambda: render('<rect width="512" height="512" rx="96" fill="#0d1b24"/><circle cx="256" cy="256" r="188" fill="#66777b"/><circle cx="256" cy="256" r="170" fill="url(#glass)"/>' + f'<g transform="translate(76,76) scale(.5625)">{wave("near")}</g>', 512, 512).save(OUT / "icon.png", optimize=True),
    }
    for kind in ("calm", "listens", "near", "angry", "afraid", "gone"):
        pictures[f"voice-{kind}"] = lambda kind=kind: render(wave(kind), 640, 640).save(OUT / f"voice-{kind}.png", optimize=True)
    pictures["aras-body"] = lambda: render(body(), 720, 880, (0, 0, 900, 1100)).save(OUT / "aras-body.png", optimize=True)
    for kind in ("calm", "wide", "tired", "side", "you", "shut"):
        pictures[f"aras-eyes-{kind}"] = lambda kind=kind: render(eyes(kind), 720, 880, (0, 0, 900, 1100)).save(OUT / f"aras-eyes-{kind}.png", optimize=True)
    for kind in ("calm", "smile", "low", "open", "wide"):
        pictures[f"aras-mouth-{kind}"] = lambda kind=kind: render(mouth(kind), 720, 880, (0, 0, 900, 1100)).save(OUT / f"aras-mouth-{kind}.png", optimize=True)
    # The same hand made the pictures of two templates.
    templates = OUT.parent.parent.parent.parent / "templates"
    face = lambda: render('<rect width="256" height="256" fill="#e8a87c"/><path d="M20,260 C30,200 80,184 128,184 S226,200 236,260Z" fill="#41658a"/><path d="M58,190 C40,60 216,60 198,190Z" fill="#3a2a24"/><rect x="108" y="160" width="40" height="40" fill="#b98262"/><ellipse cx="128" cy="126" rx="46" ry="54" fill="#dfae8a"/><path d="M80,118 C84,66 172,66 176,118 C150,100 128,84 80,118Z" fill="#3a2a24"/><circle cx="110" cy="128" r="6" fill="#20191a"/><circle cx="146" cy="128" r="6" fill="#20191a"/><path d="M110,152 q18,14 36,0" stroke="#7a3b30" stroke-width="5" fill="none" stroke-linecap="round"/>', 256, 256).save(templates / "phone/assets/images/ada.png", optimize=True)
    key = lambda: render('<g fill="none" stroke="#d9a441" stroke-width="22"><circle cx="82" cy="128" r="44"/><path d="M126,128 H222 M184,128 v40 M216,128 v32"/></g>', 256, 256).save(templates / "room/assets/images/key.png", optimize=True)
    pictures |= {"ada": face, "key": key, "den": lambda: film(render(den()), 12, grain=3, edge=.2).save(templates / "room/assets/images/room.jpg", quality=84, optimize=True)}
    for name, draw in pictures.items():
        if not only or name in only:
            draw()


main(sys.argv[1:])
