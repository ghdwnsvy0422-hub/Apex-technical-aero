import json
import subprocess
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from scipy.signal import butter, fftconvolve, sosfilt

GAME = Path(__file__).resolve().parents[1]
RAW = GAME / "assets_raw/phonk"
OUT = GAME / "data/sound/anthems"
RATE = 44100
STEPS = 16
TAIL = 2.6
SCALES = {
    "minor": [0, 2, 3, 5, 7, 8, 10], "harmonic": [0, 2, 3, 5, 7, 8, 11], "phrygian": [0, 1, 3, 5, 7, 8, 10],
    "hijaz": [0, 1, 4, 5, 7, 8, 10], "hungarian": [0, 2, 3, 6, 7, 8, 11], "five": [0, 3, 5, 7, 10], "insen": [0, 1, 5, 7, 10], "blues": [0, 3, 5, 6, 7, 10],
}
GROOVES = {
    "drift": {"kick": "x..x..x.x..x..x.", "clap": "....x.......x...", "hat": "x.x.x.x.x.x.x.xx", "open": "..x...x...x...x."},
    "house": {"kick": "x...x...x...x...", "clap": "....x.......x...", "hat": "x.xxx.xxx.xxx.xx", "open": "..x...x...x...x."},
    "hard": {"kick": "x...x...x...x.x.", "clap": "....x.......x..x", "hat": "..x...x...x...x.", "open": "..x...x...x...x."},
    "funk": {"kick": "x..x..x...x..x..", "clap": "...x..x....x..x.", "hat": "x.x.x.x.x.x.x.x.", "open": "......x.......x."},
}


def band(x, low, high):
    if low:
        x = sosfilt(butter(2, low, "high", fs=RATE, output="sos"), x)
    if high:
        x = sosfilt(butter(2, high, "low", fs=RATE, output="sos"), x)
    return x


def clock(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def pitch(note):
    return 440.0 * 2 ** ((note - 69) / 12)


def pulse(freq, t, sharp=6.0):
    return np.tanh(np.sin(2 * np.pi * freq * t) * sharp)


def kick(hard):
    t = clock(0.34)
    sweep = 47 + 190 * np.exp(-t * 42) + 900 * np.exp(-t * 320)
    body = np.sin(2 * np.pi * np.cumsum(sweep) / RATE) * np.exp(-t * (9 if hard else 11))
    return np.tanh(body * (5.5 if hard else 3.4)) * np.minimum(1, (0.34 - t) * 40)


def clap(rng):
    t = clock(0.30)
    noise = rng.normal(size=len(t))
    shape = sum(np.where(t >= d, np.exp(-(t - d) * (170 if d < 0.03 else 20)), 0) for d in (0, 0.011, 0.021, 0.031))
    return np.tanh(band(noise * shape, 850, 6500) * 1.5)


def hat(rng, long):
    t = clock(0.26 if long else 0.055)
    return band(rng.normal(size=len(t)), 7200, 15500) * np.exp(-t * (13 if long else 75))


def cowbell(freq, seconds, slide):
    t = clock(seconds + 0.22)
    bend = freq * (1 + (slide - 1) * np.exp(-t * 38))
    turn = np.cumsum(bend) / RATE
    raw = np.sign(np.sin(2 * np.pi * turn)) * 0.62 + np.sign(np.sin(2 * np.pi * turn * 1.4815)) * 0.38
    shape = 0.62 * np.exp(-t * 26) + 0.38 * np.exp(-t * 5.2)
    return np.tanh(band(raw * shape, freq * 0.75, min(freq * 6.5, 9000)) * 2.6) * np.minimum(1, (t[-1] - t) * 60)


def bass(freqs, seconds):
    t = clock(seconds)
    glide = freqs[1] + (freqs[0] - freqs[1]) * np.exp(-t * 24)
    turn = 2 * np.pi * np.cumsum(glide) / RATE
    return np.tanh((np.sin(turn) + 0.18 * np.sin(2 * turn)) * 3.0) * np.minimum(1, t * 300) * np.minimum(1, (seconds - t) * 90) * (0.35 + 0.65 * np.exp(-t * 1.6))


def pluck(freq, seconds, bright, rng):
    count, delay = int(seconds * RATE), max(int(RATE / freq), 2)
    out = np.zeros(count + delay)
    out[:delay] = band(rng.uniform(-1, 1, delay + 400), None, bright)[-delay:]
    at = delay
    while at < count:
        end = min(at + delay, len(out))
        width = end - at
        before = out[at - delay:at - delay + width]
        late = np.concatenate([[out[at - delay - 1] if at > delay else 0.0], before[:-1]])
        out[at:end] = 0.4985 * (before + late)
        at = end
    return out[:count] * np.minimum(1, (count - np.arange(count)) / 900)


def voice(kind, freq, seconds, rng):
    t = clock(seconds)
    fade = np.minimum(1, (seconds - t) * 30)
    if kind in ("koto", "oud", "guitar"):
        tone = pluck(freq, seconds + 0.5, {"koto": 9000, "oud": 2600, "guitar": 4500}[kind], rng)
        if kind == "oud":
            tone += 0.5 * np.pad(pluck(freq * 1.004, seconds + 0.46, 2600, rng), (int(0.04 * RATE), 0))[:len(tone)]
        return np.tanh(tone * 1.8)
    if kind == "wood":
        return (np.sin(2 * np.pi * freq * t) * np.exp(-t * 9) + 0.5 * np.sin(2 * np.pi * freq * 3.93 * t) * np.exp(-t * 24)) * fade
    if kind == "bell":
        return sum(a * np.sin(2 * np.pi * freq * r * t) * np.exp(-t * d) for r, a, d in ((0.5, 0.5, 1.4), (1, 1, 2.2), (1.19, 0.6, 3), (1.5, 0.4, 3.4), (2, 0.6, 4.2), (2.74, 0.3, 6), (3.76, 0.2, 9))) * 0.45 * fade
    sway = 1 + 0.006 * np.sin(2 * np.pi * 5.6 * t) * np.minimum(1, t * 6)
    turn = np.cumsum(freq * sway) / RATE
    saw = lambda k: 2 * ((turn * k) % 1) - 1
    if kind == "bow":
        return band(saw(1), 280, 4200) * np.minimum(1, t * 14) * fade
    if kind == "reed":
        return band(saw(1) + saw(1.006) + 0.6 * saw(2.003), 220, 5200) * 0.5 * np.minimum(1, t * 30) * fade
    if kind == "horn":
        wah = np.minimum(1, t * 12)
        return (band(saw(1) + saw(1.004), 90, 900) * 0.8 + band(saw(1) + saw(0.997), 400, 3200) * 0.5 * wah) * np.minimum(1, t * 40) * fade
    if kind == "drone":
        mouth = 0.5 + 0.5 * np.sin(2 * np.pi * 3.0 * t)
        return (band(saw(0.5), 60, 700) + band(saw(0.5), 700, 1900) * mouth * 1.6) * np.minimum(1, t * 20) * fade
    return sum(saw(r) for r in (0.988, 0.995, 1, 1.006, 1.013)) * 0.28 * np.exp(-t * 3) * np.minimum(1, t * 200) * fade


def room(rng, seconds, dark):
    t = clock(seconds)
    ends = [band(rng.normal(size=len(t)) * np.exp(-t * 5.5 / seconds), 260, dark) for _ in range(2)]
    return np.stack([e / np.sqrt((e**2).sum()) for e in ends], 1)


class Desk:
    def __init__(self, length):
        self.dry, self.wet, self.low = (np.zeros((length, 2)) for _ in range(3))

    def put(self, sound, at, gain, pan=0.0, wet=0.0, low=False):
        at = int(at * RATE)
        sound = sound[:len(self.dry) - at]
        spread = np.stack([sound * np.sqrt(0.5 * (1 - pan)), sound * np.sqrt(0.5 * (1 + pan))], 1) * gain * 1.414
        (self.low if low else self.dry)[at:at + len(sound)] += spread
        self.wet[at:at + len(sound)] += spread * wet


def shouts():
    path = RAW / "825452.mp3"
    raw = np.frombuffer(subprocess.run(["ffmpeg", "-v", "quiet", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout, np.float32).astype(float)
    level = np.sqrt(np.convolve(raw**2, np.ones(882) / 882, "same"))
    loud = level > level.max() * 0.22
    starts = [k for k in np.flatnonzero(loud[1:] & ~loud[:-1]) if not loud[max(k - 2600, 0):k].any()]
    cuts = [raw[max(k - 300, 0):k + int(0.42 * RATE)] for k in starts]
    return [c / abs(c).max() * np.minimum(1, (len(c) - np.arange(len(c))) / 2500) for c in cuts if len(c) > 9000]


def riff(text):
    return [(k, int(c)) for k, c in enumerate(text) if c != "."]


def compose(name, want, bars, calls):
    rng = np.random.default_rng(zlib.crc32(name.encode()))
    beat = 60.0 / want["bpm"]
    step, bar = beat / 4, beat * 4
    total = sum(bars.values())
    desk = Desk(int((total * bar + TAIL) * RATE))
    scale, root, groove = SCALES[want["scale"]], want["root"], GROOVES[want["groove"]]
    note = lambda degree: root + scale[degree % len(scale)] + 12 * (degree // len(scale))
    drop, slow, rush, end = np.cumsum(list(bars.values()))
    hard = want["groove"] == "hard"
    boom, slap, tick, wash = kick(hard), clap(rng), hat(rng, False), hat(rng, True)
    beats = []

    def melody(at, text, low, bells, long=1.0):
        steps = riff(text)
        for n, (k, degree) in enumerate(steps):
            gap = (steps[n + 1][0] if n + 1 < len(steps) else STEPS) - k
            when, last = at + k * step * long, gap * step * long
            desk.put(voice(want["voice"], pitch(note(degree) + 12 + low), min(last * 0.95, 1.6), rng), when, 0.30, -0.45, 0.45)
            if bells:
                slide = 2 ** (-2 / 12) if n and gap > 1 and k % 8 == 0 else 1.0
                desk.put(cowbell(pitch(note(degree) + 24), min(last, 0.4), slide), when, bells, 0.22, 0.22)

    for b in range(total):
        at, text = b * bar, want["riff"][b % 2]
        if b < drop:
            melody(at, text, 0, 0.10 if b == 0 else 0.17)
            if b == drop - 1:
                for k in range(8):
                    desk.put(slap, at + k * step * 1.5, 0.05 + 0.035 * k, 0, 0.3)
            continue
        if b == slow:
            melody(at, text, -12, 0.0, 1.0)
            desk.put(boom, at, 1.0, 0, 0.5, True)
            desk.put(bass([pitch(note(0)), pitch(note(0) - 12)], bar * 0.96), at, 0.34, 0, 0, True)
            desk.put(calls[zlib.crc32(name.encode()) % len(calls)], at + beat * 3, 0.55, 0, 0.8)
            continue
        fierce = b >= rush
        melody(at, text, 0 if fierce else -12, 0.40 if fierce else 0.34)
        base = note(want["bass"][(b - drop) % 4])
        base = base - 12 if base > 43 else base
        for k, mark in enumerate(groove["kick"]):
            if mark == "x":
                desk.put(boom, at + k * step, 0.95, 0, 0, True)
                beats.append(at + k * step)
        hits = [k for k, mark in enumerate(groove["kick"]) if mark == "x"]
        for n, k in enumerate(hits):
            last = ((hits[n + 1] if n + 1 < len(hits) else STEPS) - k) * step
            up = 12 if n == len(hits) - 1 and b % 2 else 0
            desk.put(bass([pitch(base + (7 if n % 3 == 2 else 0)), pitch(base + up)], last), at + k * step, 0.46, 0, 0, True)
        for k in range(STEPS):
            if groove["clap"][k] == "x":
                desk.put(slap, at + k * step, 0.50, 0.05, 0.25)
            if groove["hat"][k] == "x":
                desk.put(tick, at + k * step, 0.26 + 0.10 * (k % 4 == 0), 0.3 if k % 2 else -0.3)
            if groove["open"][k] == "x":
                desk.put(wash, at + k * step, 0.20, -0.2)
        if fierce:
            for k in range(6):
                desk.put(tick, at + 14 * step + k * step / 3, 0.18 + 0.04 * k, 0.4 - k * 0.15)
        if b in (drop, rush) or b % 2:
            desk.put(calls[(b * 7 + zlib.crc32(name.encode())) % len(calls)], at + (0 if b in (drop, rush) else 14 * step), 0.36, 0.1, 0.5)
    rise = clock(bar)
    for at, gain in ((drop * bar - bar, 0.16), (rush * bar - bar * 0.5, 0.18)):
        span = bar if at == drop * bar - bar else bar * 0.5
        t = clock(span)
        sweep = np.sin(2 * np.pi * np.cumsum(300 * 2 ** (t / span * 3.2)) / RATE) * 0.25
        desk.put((band(rng.normal(size=len(t)), 1200, 9000) + sweep) * (t / span) ** 2 * np.minimum(1, (span - t) * 60), at, gain, 0, 0.4)
    for at in (drop * bar, rush * bar, end * bar):
        t = clock(1.6)
        hit = np.tanh(np.sin(2 * np.pi * np.cumsum(32 + 60 * np.exp(-t * 9)) / RATE) * 3) * np.exp(-t * 2.6)
        desk.put(hit, at, 0.55, 0, 0, True)
        desk.put(band(rng.normal(size=len(t)), 2500, 13000) * np.exp(-t * 3.2), at, 0.17, 0, 0.5)
    desk.put(boom, end * bar, 1.0, 0, 0.4, True)
    desk.put(cowbell(pitch(note(0) + 24), 0.5, 1.0), end * bar, 0.5, 0, 0.9)

    echo = room(rng, 1.9, 6500)
    wet = np.stack([fftconvolve(desk.wet[:, c], echo[:, c])[:len(desk.wet)] for c in range(2)], 1)
    duck = np.ones(len(desk.dry))
    dip = 1 - 0.62 * np.exp(-clock(0.22) * 15)
    for at in beats:
        k = int(at * RATE)
        duck[k:k + len(dip)] = np.minimum(duck[k:k + len(dip)], dip[:len(duck) - k])
    upper = desk.dry + wet * 0.55
    opening = int(drop * bar * RATE)
    for c in range(2):
        dull = band(upper[:opening, c], None, 1500)
        share = np.linspace(0, 1, opening) ** 2
        upper[:opening, c] = (dull * (1 - share) + upper[:opening, c] * share) * 1.25
    mixed = upper * duck[:, None] + desk.low
    mixed = np.stack([band(mixed[:, c], 26, 15800) for c in range(2)], 1)
    mixed = np.tanh(mixed * 1.25) / np.tanh(1.25)
    loud = np.sqrt((mixed[opening:int(slow * bar * RATE)] ** 2).mean())
    mixed = np.tanh(mixed * 0.25 / loud)
    gap = slice(int((drop * bar - beat * 0.5) * RATE), opening)
    mixed[gap] *= np.linspace(1, 0, gap.stop - gap.start)[:, None] ** 3
    fade = int(TAIL * RATE)
    mixed[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 1.5
    return mixed / abs(mixed).max() * 0.44


def make(job):
    name, want, bars = job
    sound = compose(name, want, bars, shouts())
    OUT.mkdir(parents=True, exist_ok=True)
    command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "5", str(OUT / f"{name}.ogg")]
    subprocess.run(command, input=sound.astype("<f4").tobytes(), check=True)
    return name, len(sound) / RATE


def main():
    data = json.loads((GAME / "data/anthems.json").read_text(encoding="utf-8"))
    chosen = sys.argv[1:] or list(data["circuits"])
    with ProcessPoolExecutor(2) as pool:
        for name, seconds in pool.map(make, [(name, data["circuits"][name], data["bars"]) for name in chosen]):
            print(name, round(seconds, 1))


if __name__ == "__main__":
    main()
