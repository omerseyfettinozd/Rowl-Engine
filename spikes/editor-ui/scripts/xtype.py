#!/usr/bin/env python3
"""XTEST ile yazar (xdotool yokken). Yalnız verilen X ekranına: xtype.py :1 click X Y | type METİN | key ctrl+a"""
import ctypes as C, sys, time

x = C.CDLL("libX11.so.6"); t = C.CDLL("libXtst.so.6")
x.XOpenDisplay.restype = C.c_void_p
x.XKeysymToKeycode.argtypes = [C.c_void_p, C.c_ulong]; x.XKeysymToKeycode.restype = C.c_ubyte
x.XChangeKeyboardMapping.argtypes = [C.c_void_p, C.c_int, C.c_int, C.POINTER(C.c_ulong), C.c_int]
x.XStringToKeysym.restype = C.c_ulong
for f in (x.XSync, x.XFlush):
    f.argtypes = [C.c_void_p, C.c_int][: 2 if f is x.XSync else 1]
t.XTestFakeKeyEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
t.XTestFakeButtonEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
t.XTestFakeMotionEvent.argtypes = [C.c_void_p, C.c_int, C.c_int, C.c_int, C.c_ulong]
d = x.XOpenDisplay(sys.argv[1].encode())
assert d, "ekran açılamadı"
SPARE = 255  # boş tuş kodu: Unicode harfler buna geçici eşlenir

def tap(code, mods=()):
    for m in mods: t.XTestFakeKeyEvent(d, m, 1, 0)
    t.XTestFakeKeyEvent(d, code, 1, 0); t.XTestFakeKeyEvent(d, code, 0, 0)
    for m in reversed(mods): t.XTestFakeKeyEvent(d, m, 0, 0)
    x.XSync(d, 0); time.sleep(0.03)

def mapped(keysym):
    syms = (C.c_ulong * 2)(keysym, keysym)
    x.XChangeKeyboardMapping(d, SPARE, 2, syms, 1); x.XSync(d, 0); time.sleep(0.08)
    return SPARE

cmd, *args = sys.argv[2:]
if cmd == "click":
    t.XTestFakeMotionEvent(d, -1, int(args[0]), int(args[1]), 0)
    t.XTestFakeButtonEvent(d, 1, 1, 0); t.XTestFakeButtonEvent(d, 1, 0, 0); x.XSync(d, 0)
elif cmd == "type":
    for ch in args[0]:
        cp = ord(ch)
        tap(mapped(cp if 0x20 <= cp < 0x7f else 0x01000000 + cp))
elif cmd == "key":
    *mods, key = args[0].split("+")
    names = {"ctrl": "Control_L", "shift": "Shift_L"}
    code = lambda n: x.XKeysymToKeycode(d, x.XStringToKeysym(n.encode()))
    tap(code(key), [code(names[m]) for m in mods])
time.sleep(0.2)
