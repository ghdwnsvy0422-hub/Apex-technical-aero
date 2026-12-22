import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter1d
from scipy.signal import butter, sosfiltfilt

GAME = Path(__file__).resolve().parent.parent
RAW = GAME / "assets_raw" / "sound"
LOUDNESS = 0.12
PEAK = 0.95
PIECES = {
    "crowd_calm": {"source": 691975, "rate": 22050, "span": (0.8, 13.0), "low": 160, "steady": 1.5},
    "crowd_cheer": {"source": 649156, "rate": 22050, "span": (8.0, 22.0), "low": 160, "steady": 1.5},
    "wheel_gun": {"source": 349398, "rate": 44100, "span": (3.19, 3.84), "low": 200, "fade": 0.12},
}


def read(path, rate):
    command = ["ffmpeg", "-v", "quiet", "-i", str(path), "-ac", "1", "-ar", str(rate), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.run(command, capture_output=True, check=True).stdout, np.float32).astype(float)


def main():
    for name, piece in PIECES.items():
        rate = piece["rate"]
        sound = read(RAW / str(piece["source"]) / f"{piece['source']}.mp3", rate)
        sound = sosfiltfilt(butter(2, piece["low"], "high", fs=rate, output="sos"), sound)
        start, end = (int(second * rate) for second in piece["span"])
        sound = sound[start:end]
        if "steady" in piece:
            sound = sound / np.sqrt(gaussian_filter1d(sound ** 2, rate * piece["steady"], mode="reflect"))
        if "fade" in piece:
            count = int(piece["fade"] * rate)
            sound[-count:] *= np.cos(np.linspace(0, np.pi / 2, count)) ** 2
            sound[:32] *= np.linspace(0, 1, 32)
        sound *= LOUDNESS / sound.std()
        target = GAME / "data" / "sound" / f"{name}.pcm"
        target.write_bytes((np.clip(sound, -PEAK, PEAK) * 32767).round().astype("<i2").tobytes())
        print(target.name, len(sound), f"{len(sound) / rate:.2f} s, peak {abs(sound).max():.2f}")


if __name__ == "__main__":
    main()
