import subprocess
from pathlib import Path

import numpy as np
from scipy.signal import butter, sosfiltfilt

GAME = Path(__file__).resolve().parent.parent
RAW = GAME / "assets_raw"
OUT = GAME / "data" / "sound"
RATE = 44100
PEAK = 0.95
LOUDNESS = 0.13
TUNES = {"theme": ("pursuit.wav", 108.0), "finish": ("qazi_full.wav", 232.0)}
CHIMES = {
    "move": [{"from": "menu/878241.mp3", "span": (0.0, 0.10), "gain": 1.0, "speed": 1.12}],
    "change": [{"from": "menu/884046.mp3", "span": (0.012, 0.075), "gain": 1.0, "low": 900}],
    "accept": [
        {"from": "menu/118243.mp3", "span": (0.425, 0.65), "gain": 0.8, "low": 500},
        {"from": "menu/879509.mp3", "span": (0.148, 0.30), "gain": 1.0, "low": 700},
        {"from": "menu/648729.mp3", "span": (0.60, 0.90), "gain": 0.3},
        {"from": "menu/507466.mp3", "span": (0.25, 0.60), "gain": 0.6, "at": 0.02},
    ],
    "back": [{"from": "menu/118243.mp3", "span": (0.07, 0.30), "gain": 1.0, "speed": 0.86}],
    "start": [
        {"from": "sound/410894.mp3", "span": (17.15, 19.25), "gain": 1.0, "fade": 1.3},
        {"from": "menu/648729.mp3", "span": (0.60, 1.10), "gain": 0.9},
    ],
}
LOUDEST = {"move": 0.13, "change": 0.12, "accept": 0.23, "back": 0.17, "start": 0.55}


def read(path, channels):
    command = ["ffmpeg", "-v", "quiet", "-i", str(path), "-ac", str(channels), "-ar", str(RATE), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.run(command, capture_output=True, check=True).stdout, np.float32).astype(float).reshape(-1, channels)


def layer(piece):
    sound = read(RAW / piece["from"], 1)[:, 0]
    start, end = (int(second * RATE) for second in piece["span"])
    sound = sound[start:end]
    if "low" in piece:
        sound = sosfiltfilt(butter(2, piece["low"], "high", fs=RATE, output="sos"), sound)
    if "speed" in piece:
        sound = np.interp(np.arange(0, len(sound) - 1, piece["speed"]), np.arange(len(sound)), sound)
    fade = min(int(piece.get("fade", 0.04) * RATE), len(sound) // 2 if "fade" not in piece else len(sound))
    sound[-fade:] *= np.cos(np.linspace(0, np.pi / 2, fade)) ** 2
    sound[:24] *= np.linspace(0, 1, 24)
    return sound / abs(sound).max() * piece["gain"], int(piece.get("at", 0.0) * RATE)


def chime(name):
    layers = [layer(piece) for piece in CHIMES[name]]
    sound = np.zeros(max(at + len(part) for part, at in layers))
    for part, at in layers:
        sound[at:at + len(part)] += part
    return sound / abs(sound).max() * LOUDEST[name]


def radio():
    time = np.arange(int(0.26 * RATE)) / RATE
    beep = lambda at: np.where((time > at) & (time < at + 0.075), np.sin(2 * np.pi * 1180 * (time - at)) * np.minimum(1, np.minimum(time - at, at + 0.075 - time) / 0.004), 0)
    hiss = sosfiltfilt(butter(2, [900, 3800], "band", fs=RATE, output="sos"), np.random.default_rng(3).normal(size=len(time)))
    return beep(0.0) * 0.055 + beep(0.095) * 0.055 + hiss * 0.012 * np.minimum(1, (time[-1] - time) / 0.08)


def main():
    for name in CHIMES:
        (OUT / f"menu_{name}.pcm").write_bytes((chime(name) * 32767).round().astype("<i2").tobytes())
    (OUT / "menu_radio.pcm").write_bytes((radio() * 32767).round().astype("<i2").tobytes())
    for name, (source, seconds) in TUNES.items():
        whole = read(RAW / "music" / source, 2)
        sound, tail = whole[:int(seconds * RATE)], whole[int(seconds * RATE):]
        sound[:len(tail)] += tail
        sound *= min(LOUDNESS / sound.std(), PEAK / abs(sound).max())
        command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "4", str(OUT / f"{name}.ogg")]
        subprocess.run(command, input=sound.astype("<f4").tobytes(), check=True)


main()
