"""Makes color.ttf, a font with every kind of COLRv1 paint, and expected.json, what its letters
must look like. The numbers come from the formulas of the W3C (Compositing and Blending Level 1)
and not from any drawing library. Needs fonttools.

A letter is 1000 units high and wide. In a letter for a mode the lower layer covers x 0..600 and
the upper one x 400..1000.
"""

import json
from pathlib import Path

from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables.otTables import CompositeMode, ExtendMode, PaintFormat as P

LOWER, UPPER = (200, 100, 50), (60, 180, 120)
RED, BLUE = (255, 0, 0), (0, 0, 255)
PALETTE = [LOWER, UPPER, RED, BLUE]
INK = 0xFFFF

glyphs, colors, cmap = {}, {}, {}


def box(x0, y0, x1, y1):
    pen = TTGlyphPen(None)
    pen.moveTo((x0, y0))
    for point in [(x0, y1), (x1, y1), (x1, y0)]:
        pen.lineTo(point)
    pen.closePath()
    return pen.glyph()


def add(name, char, paint=None, glyph=None):
    glyphs[name] = glyph or box(0, 0, 1000, 1000)
    if char:
        cmap[ord(char)] = name
    if paint:
        colors[name] = paint


def solid(index, alpha=1.0):
    return {"Format": P.PaintSolid, "PaletteIndex": index, "Alpha": alpha}


def inside(glyph, paint):
    return {"Format": P.PaintGlyph, "Glyph": glyph, "Paint": paint}


def line(extend, *stops):
    stops = [{"StopOffset": at, "PaletteIndex": index, "Alpha": 1.0} for at, index in stops]
    return {"Extend": extend, "ColorStop": stops}


add(".notdef", None)
add("left", None, glyph=box(0, 0, 600, 1000))
add("right", None, glyph=box(400, 0, 1000, 1000))
add("all", None)
add("half", None, glyph=box(0, 0, 500, 1000))
add("space", " ", glyph=TTGlyphPen(None).glyph())


# Blending. Colors are from 0 to 1, `b` is below and `s` above.
def dodge(b, s):
    return 0 if b == 0 else 1 if s == 1 else min(1, b / (1 - s))


def burn(b, s):
    return 1 if b == 1 else 0 if s == 0 else 1 - min(1, (1 - b) / s)


def hard(b, s):
    return 2 * b * s if s <= 0.5 else 1 - 2 * (1 - b) * (1 - s)


def soft(b, s):
    if s <= 0.5:
        return b - (1 - 2 * s) * b * (1 - b)
    d = ((16 * b - 12) * b + 4) * b if b <= 0.25 else b**0.5
    return b + (2 * s - 1) * (d - b)


def lum(c):
    return 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]


def set_lum(c, wanted):
    c = [x + wanted - lum(c) for x in c]
    now, low, high = lum(c), min(c), max(c)
    if low < 0:
        c = [now + (x - now) * now / (now - low) for x in c]
    if high > 1:
        c = [now + (x - now) * (1 - now) / (high - now) for x in c]
    return c


def sat(c):
    return max(c) - min(c)


def set_sat(c, wanted):
    low, high = min(c), max(c)
    return [(x - low) * wanted / (high - low) if high > low else 0 for x in c]


def each(formula):
    return lambda b, s: [formula(x, y) for x, y in zip(b, s)]


MIX = {
    "SCREEN": each(lambda b, s: b + s - b * s),
    "OVERLAY": each(lambda b, s: hard(s, b)),
    "DARKEN": each(min),
    "LIGHTEN": each(max),
    "COLOR_DODGE": each(dodge),
    "COLOR_BURN": each(burn),
    "HARD_LIGHT": each(hard),
    "SOFT_LIGHT": each(soft),
    "DIFFERENCE": each(lambda b, s: abs(b - s)),
    "EXCLUSION": each(lambda b, s: b + s - 2 * b * s),
    "MULTIPLY": each(lambda b, s: b * s),
    "HSL_HUE": lambda b, s: set_lum(set_sat(s, sat(b)), lum(b)),
    "HSL_SATURATION": lambda b, s: set_lum(set_sat(b, sat(s)), lum(b)),
    "HSL_COLOR": lambda b, s: set_lum(s, lum(b)),
    "HSL_LUMINOSITY": lambda b, s: set_lum(b, lum(s)),
}
# How much of the upper and of the lower layer is left, by what the other one covers.
COMPOSE = {
    "CLEAR": (lambda b: 0, lambda s: 0),
    "SRC": (lambda b: 1, lambda s: 0),
    "DEST": (lambda b: 0, lambda s: 1),
    "SRC_OVER": (lambda b: 1, lambda s: 1 - s),
    "DEST_OVER": (lambda b: 1 - b, lambda s: 1),
    "SRC_IN": (lambda b: b, lambda s: 0),
    "DEST_IN": (lambda b: 0, lambda s: s),
    "SRC_OUT": (lambda b: 1 - b, lambda s: 0),
    "DEST_OUT": (lambda b: 0, lambda s: 1 - s),
    "SRC_ATOP": (lambda b: b, lambda s: 1 - s),
    "DEST_ATOP": (lambda b: 1 - b, lambda s: s),
    "XOR": (lambda b: 1 - b, lambda s: 1 - s),
    "PLUS": (lambda b: 1, lambda s: 1),
}


def mixed(mode, below, above):
    """Color, not multiplied with the alpha, and alpha at a place with these layers."""
    b, s = [x / 255 for x in LOWER], [x / 255 for x in UPPER]
    fs, fb = COMPOSE.get(mode, COMPOSE["SRC_OVER"])
    if mode in MIX and below:
        s = MIX[mode](b, s)
    fs, fb = above * fs(below), below * fb(above)
    alpha = min(1, fs + fb)
    color = [min(1, fs * y + fb * x) for x, y in zip(b, s)]
    return [round(255 * x) for x in color] + [round(255 * alpha)]


expected = {}
for number, mode in enumerate(CompositeMode):
    char = chr(0xE000 + number)
    layers = {
        "Format": P.PaintComposite,
        "SourcePaint": inside("right", solid(1)),
        "CompositeMode": mode,
        "BackdropPaint": inside("left", solid(0)),
    }
    add(f"mode{number}", char, layers)
    places = {"200": (1, 0), "500": (1, 1), "800": (0, 1)}
    expected[char] = {
        "name": mode.name,
        "at": {f"{x},500": mixed(mode.name, *cover) for x, cover in places.items()},
    }


def fade(at):
    """From red to blue."""
    at = min(1, max(0, at))
    return [round(255 * (1 - at)), 0, round(255 * at), 255]


def gradient(char, name, paint, places):
    """Places are x in the middle of the height, or x and y."""
    add(name, char, inside("all", paint))
    places = {at if isinstance(at, tuple) else (at, 500): color for at, color in places.items()}
    expected[char] = {"name": name, "at": {f"{x},{y}": color for (x, y), color in places.items()}}


ENDS = [(0, 2), (1, 3)]
across = {"Format": P.PaintLinearGradient, "x0": 250, "y0": 0, "x1": 750, "y1": 0, "x2": 250, "y2": 100}
for char, extend, at in [
    ("a", ExtendMode.PAD, lambda t: t),
    ("b", ExtendMode.REPEAT, lambda t: t % 1),
    ("c", ExtendMode.REFLECT, lambda t: abs((t + 1) % 2 - 1)),
]:
    places = {x: fade(at((x - 250) / 500)) for x in (100, 400, 500, 600, 900)}
    gradient(char, f"line{char}", {**across, "ColorLine": line(extend, *ENDS)}, places)
rings = {"Format": P.PaintRadialGradient, "x0": 500, "y0": 500, "r0": 100, "x1": 500, "y1": 500, "r1": 400}
places = {x: fade((abs(x - 500) - 100) / 300) for x in (50, 200, 300, 500, 800, 950)}
gradient("d", "radial", {**rings, "ColorLine": line(ExtendMode.PAD, *ENDS)}, places)
# It begins on the right and goes up first.
sweep = {"Format": P.PaintSweepGradient, "centerX": 500, "centerY": 500, "startAngle": 0, "endAngle": 360}
places = {200: fade(0.5), (500, 800): fade(0.25), (500, 200): fade(0.75), (800, 800): fade(0.125)}
gradient("e", "sweep", {**sweep, "ColorLine": line(ExtendMode.PAD, *ENDS)}, places)
# Moved by half its width and seen through.
moved = {"Format": P.PaintTranslate, "dx": 500, "dy": 0, "Paint": inside("half", solid(2, 0.5))}
add("moved", "f", moved)
expected["f"] = {"name": "moved", "at": {"250,500": [0, 0, 0, 0], "750,500": [128, 0, 0, 128]}}
# Half in its own color, half in that of the text.
own = [inside("left", solid(2)), inside("right", solid(INK))]
add("ink", "g", {"Format": P.PaintColrLayers, "Layers": own})
add("only_ink", "h", inside("half", solid(INK)))

# Emoji: a face, a heart, a skin tone, and what they become together.
add("face", "\U0001F469", inside("all", solid(0)))
add("heart", "\u2764", inside("all", solid(2)))
add("tone", "\U0001F3FD", inside("all", solid(1)))
add("joiner", "\u200D", glyph=TTGlyphPen(None).glyph())
add("emoji_style", "\uFE0F", glyph=TTGlyphPen(None).glyph())
add("face_tone", None, inside("all", solid(3)))
add("face_heart", None, inside("half", solid(3)))

build = FontBuilder(1000, isTTF=True)
build.setupGlyphOrder(list(glyphs))
build.setupCharacterMap(cmap)
build.setupGlyf(glyphs)
empty = {"space", "joiner", "emoji_style"}
starts = {"right": 400}
wide = {name: 0 if name in empty else 1000 for name in glyphs}
build.setupHorizontalMetrics({name: (wide[name], starts.get(name, 0)) for name in glyphs})
build.setupHorizontalHeader(ascent=1000, descent=0)
build.setupNameTable({"familyName": "Rowl Color Test", "styleName": "Regular"})
build.setupOS2(sTypoAscender=1000, sTypoDescender=0, usWinAscent=1000, usWinDescent=0)
build.setupPost()
font = build.font
font["COLR"] = buildCOLR(colors, version=1, glyphMap=font.getReverseGlyphMap())
font["CPAL"] = buildCPAL([[(r / 255, g / 255, b / 255, 1.0) for r, g, b in PALETTE]])
addOpenTypeFeaturesFromString(
    font,
    """languagesystem DFLT dflt;
    feature ccmp {
        sub face tone by face_tone;
        sub face joiner heart emoji_style by face_heart;
        sub face joiner heart by face_heart;
        sub heart emoji_style by heart;
    } ccmp;""",
)
font["head"].created = font["head"].modified = 0
here = Path(__file__).parent
font.recalcTimestamp = False
font.save(here / "color.ttf")
(here / "expected.json").write_text(json.dumps(expected, indent=1) + "\n")
