import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter1d
from scipy.signal import butter, sosfiltfilt

GAME = Path(__file__).resolve().parent.parent
RATE = 44100
HOP = 256
SIZE = 4096
LOUDNESS = 0.16
PIECES = {
    "away": {"firing": 441.0, "spans": [(1.75, 6.2), (7.0, 8.6)], "range": (400, 490)},
    "toward": {"firing": 686.8, "spans": [(12.2, 15.9), (16.85, 17.15)], "range": (600, 760)},
}


def read(path):
    command = ["ffmpeg", "-v", "quiet", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.run(command, capture_output=True, check=True).stdout, np.float32).astype(float)


def pitch(sound, low, high):
    window = np.hanning(SIZE)
    frames = 1 + (len(sound) - SIZE) // HOP
    wanted = np.arange(low, high, 0.5)
    turns = np.exp(-2j * np.pi * np.outer(np.arange(SIZE) / RATE, wanted))
    seconds = np.exp(-2j * np.pi * np.outer(np.arange(SIZE) / RATE, wanted * 2))
    score = np.empty((frames, len(wanted)))
    for k in range(frames):
        part = sound[k * HOP:k * HOP + SIZE] * window
        score[k] = np.log(abs(part @ turns) + 1e-6) + 0.6 * np.log(abs(part @ seconds) + 1e-6)
    step = 8
    best = score[0].copy()
    back = np.zeros((frames, len(wanted)), int)
    for k in range(1, frames):
        shifted = np.stack([np.roll(best, m) - abs(m) * 0.05 for m in range(-step, step + 1)])
        choice = shifted.argmax(0)
        back[k] = np.clip(np.arange(len(wanted)) - (choice - step), 0, len(wanted) - 1)
        best = shifted.max(0) + score[k]
    path = [int(best.argmax())]
    for k in range(frames - 1, 0, -1):
        path.append(back[k][path[-1]])
    return wanted[np.array(path[::-1])]


def straightened(sound, firing, low, high):
    middles = np.arange(1 + (len(sound) - SIZE) // HOP) * HOP + SIZE / 2
    pace = gaussian_filter1d(np.interp(np.arange(len(sound)), middles, pitch(sound, low, high)), RATE * 0.02)
    for _ in range(3):
        phase = np.cumsum(pace) / RATE
        turned = sound * np.exp(-2j * np.pi * phase)
        slow = butter(3, 22, fs=RATE, output="sos")
        carrier = sosfiltfilt(slow, turned.real) + 1j * sosfiltfilt(slow, turned.imag)
        drift = gaussian_filter1d(np.unwrap(np.angle(carrier)), RATE * 0.004)
        pace = pace + np.gradient(drift) * RATE / (2 * np.pi)
    phase = np.cumsum(pace) / RATE
    start = np.ceil(phase[0])
    count = int((phase[-1] - start) / firing * RATE)
    return np.interp(np.interp(start + np.arange(count) * firing / RATE, phase, np.arange(len(sound))), np.arange(len(sound)), sound), pace


def levelled(sound):
    loud = np.sqrt(gaussian_filter1d(sound ** 2, RATE * 0.12))
    return sound / np.maximum(loud, loud.max() * 0.05) * LOUDNESS


def main(source):
    recording = read(source)
    recording = sosfiltfilt(butter(2, 90, "high", fs=RATE, output="sos"), recording)
    for name, piece in PIECES.items():
        parts = []
        period = RATE / piece["firing"]
        for start, end in piece["spans"]:
            sound, pace = straightened(recording[int(start * RATE):int(end * RATE)], piece["firing"], *piece["range"])
            whole = int(int(len(sound) / period) * period)
            print(name, (start, end), f"{pace.min():.0f}-{pace.max():.0f} Hz, {len(sound) / RATE:.2f} s")
            parts.append(levelled(sound)[:whole])
        longest = max(parts, key=len)
        target = GAME / "data" / "sound" / f"engine_{name}.pcm"
        target.write_bytes((np.clip(longest, -1, 1) * 32767).round().astype("<i2").tobytes())
        print(target.name, len(longest))


if __name__ == "__main__":
    main(sys.argv[1])
