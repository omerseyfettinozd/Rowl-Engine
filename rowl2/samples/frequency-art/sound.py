#!/usr/bin/env python3
"""Makes the sounds and the music of samples/frequency. Needs ffmpeg and numpy.

usage: sound.py [name ...]"""
import subprocess, sys
from pathlib import Path

import numpy as np

OUT = Path(__file__).parent.parent / "frequency/assets/audio"
RATE = 48000


def time(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def noise(seconds, seed, low=0.0, high=24000.0, slope=0.0):
    """Noise between two pitches, made of whole turns so that it can go round without a click."""
    count = int(seconds * RATE)
    rng = np.random.default_rng(seed)
    pitch = np.fft.rfftfreq(count, 1 / RATE)
    level = np.where(pitch > 0, np.maximum(pitch, 1) ** -slope, 0)
    level *= 1 / (1 + (low / np.maximum(pitch, 1e-3)) ** 6) / (1 + (pitch / high) ** 6)
    made = np.fft.irfft(level * np.exp(2j * np.pi * rng.random(len(pitch))), count)
    return made / np.abs(made).max()


def around(seconds, pitch):
    """The nearest pitch that ends where it began."""
    return round(pitch * seconds) / seconds


def note(pitch, seconds, attack, release, parts=((1, 1), (2, .3), (3, .12))):
    t = time(seconds)
    shape = np.minimum(1, t / attack) * np.minimum(1, (seconds - t) / release)
    return sum(level * np.sin(2 * np.pi * pitch * part * t) for part, level in parts) * np.clip(shape, 0, 1) ** 1.5


def lay(into, sound, at):
    """Puts a sound into a piece that goes round: what is too long comes in again at the start."""
    where = (int(at * RATE) + np.arange(len(sound))) % len(into)
    np.add.at(into, where, sound)


def room(sound, seconds, seed, much):
    """The echo of a room, going round as well."""
    t = time(min(seconds, len(sound) / RATE))
    tail = np.zeros(len(sound))
    tail[:len(t)] = np.random.default_rng(seed).normal(0, 1, len(t)) * np.exp(-t * 6 / seconds)
    wet = np.fft.irfft(np.fft.rfft(sound) * np.fft.rfft(tail), len(sound))
    return sound * (1 - much) + wet / np.abs(wet).max() * np.abs(sound).max() * much


def both(sound, seconds, much, seed=1):
    return np.stack([room(sound, seconds, seed, much), room(sound, seconds, seed + 1, much)])


def tone(name):
    return 440 * 2 ** (("C C#D D#E F F#G G#A A#B ".index(name[:-1].ljust(2)) // 2 - 9) / 12 + int(name[-1]) - 4)


def night():
    seconds = 48
    song = np.zeros(seconds * RATE)
    for bar, chord in enumerate([("A2", "E3", "C4"), ("F2", "C3", "A3"), ("D2", "A2", "F3"), ("E2", "B2", "G3")]):
        for name in chord:
            for off in (-.4, .4):
                lay(song, note(tone(name) + off, 15, 4, 5) * .16, bar * 12)
    for at, name in [(3, "E5"), (7, "C5"), (16, "A4"), (21, "C5"), (28, "F5"), (32, "E5"), (40, "B4"), (43.5, "G4")]:
        lay(song, note(tone(name), 4, .01, 3.9, ((1, 1), (2, .15), (4.01, .06))) * .13, at)
    return both(song, 5, .5) + noise(seconds, 4, 40, 700, .8) * .03


def closer():
    seconds = 32
    t = time(seconds)
    song = sum(np.sin(2 * np.pi * around(seconds, pitch) * t) * level for pitch, level in [(55, .3), (58.3, .22), (82.4, .1), (110.6, .07)])
    song *= .7 + .3 * np.sin(2 * np.pi * t / 8)
    for beat in range(32):
        for late, level in ((0, .5), (.24, .32)):
            u = time(.4)
            lay(song, np.sin(2 * np.pi * (44 * u + 3 * np.exp(-u * 30) * -1)) * np.exp(-u * 13) * level, beat + late)
    for at, name in [(5, "A#5"), (13, "A5"), (21, "A#5"), (26, "E5")]:
        lay(song, note(tone(name), 5, 1.5, 3) * .05, at)
    return both(song, 4, .35) + noise(seconds, 9, 300, 2600, .5) * .025


def morning():
    seconds = 40
    song = np.zeros(seconds * RATE)
    for bar, chord in enumerate([("C3", "G3", "E4"), ("A2", "E3", "C4"), ("F2", "C3", "A3"), ("G2", "D3", "B3")]):
        for name in chord:
            lay(song, note(tone(name), 13, 3, 4) * .14, bar * 10)
        for step, name in enumerate([chord[2], chord[1], chord[2], chord[1]]):
            lay(song, note(tone(name) * 2, 3.5, .01, 3.4, ((1, 1), (2, .25), (3, .08))) * .12, bar * 10 + step * 2.5)
    return both(song, 4, .45)


def wind():
    t = time(24)
    swell = .6 + .25 * np.sin(2 * np.pi * t / 12) + .15 * np.sin(2 * np.pi * t / 8 + 1)
    return np.stack([noise(24, seed, 90, 620, .7) * swell for seed in (1, 2)])


def hiss():
    t = time(12)
    crackle = np.where(np.abs(noise(12, 7)) > .78, noise(12, 8), 0)
    return noise(12, 6, 500, 5200, .3) * (.8 + .2 * np.sin(2 * np.pi * t / 4)) + crackle * .6


def waves():
    t = time(20)
    return np.stack([noise(20, seed, 60, 2600, .6) * (.25 + .75 * (.5 - .5 * np.cos(2 * np.pi * (t / 10 + late))) ** 2) for seed, late in ((3, 0), (4, .06))])


def click():
    t = time(.12)
    return noise(.12, 3, 800, 7000) * np.exp(-t * 90) + np.sin(2 * np.pi * 190 * t) * np.exp(-t * 60) * .6


def caught():
    t = time(.9)
    return (np.sin(2 * np.pi * 660 * t) + np.sin(2 * np.pi * 990 * t) * .5 * (t > .12)) * np.exp(-t * 5)


def buzz():
    t = time(.75)
    return np.sign(np.sin(2 * np.pi * 148 * t)) * noise(.75, 5, 60, 900) * ((t < .25) | ((t > .4) & (t < .65)))


def power():
    t = time(2.2)
    fall = np.sin(2 * np.pi * np.cumsum(120 * np.exp(-t * 1.6) + 22) / RATE) * np.exp(-t * 1.5)
    return fall + noise(2.2, 2, 200, 4000) * np.exp(-t * 26) * .9


def tear():
    t = time(.7)
    held = np.repeat(np.random.default_rng(8).uniform(-1, 1, 140), 240)[:len(t)]
    return (held * .5 + noise(.7, 9, 300, 6000) * .5) * np.exp(-t * 3.4)


def morse():
    """V A R D A: he is said to have sent it for eleven nights."""
    unit, song = .09, []
    codes = {"V": "...-", "A": ".-", "R": ".-.", "D": "-.."}
    for letter in "VARDA":
        for sign in codes[letter]:
            t = time(unit if sign == "." else unit * 3)
            edge = np.minimum(1, np.minimum(t, t[-1] - t) / .006)
            song += [np.sin(2 * np.pi * 640 * t) * edge, np.zeros(int(unit * RATE))]
        song.append(np.zeros(int(unit * 2 * RATE)))
    song = np.concatenate(song)
    return song * .7 + np.random.default_rng(1).normal(0, .03, len(song))


# What it is, how loud its loudest moment may be, and how good the file is.
ALL = {
    "night": (night, .5), "closer": (closer, .6), "morning": (morning, .5), "wind": (wind, .4),
    "hiss": (hiss, .3), "waves": (waves, .4), "click": (click, .5), "caught": (caught, .4),
    "buzz": (buzz, .35), "power": (power, .7), "tear": (tear, .4), "morse": (morse, .35),
}


def main(only):
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (make, peak) in ALL.items():
        if only and name not in only:
            continue
        sound = np.atleast_2d(make())
        sound = (sound / np.abs(sound).max() * peak).astype("<f4")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", str(len(sound)), "-i", "-", "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "3", str(OUT / f"{name}.ogg")], input=sound.T.tobytes(), check=True)


main(sys.argv[1:])
