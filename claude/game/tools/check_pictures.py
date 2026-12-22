import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

GAME = Path(__file__).resolve().parent.parent
SCENES = {
    "home": (["--menu=main"], (0.10, 0.60)),
    "road": (["--start=300", "--cars=3"], (0.20, 0.75)),
    "cockpit": (["--start=300", "--view=cockpit"], (0.12, 0.75)),
    "monaco": (["--track=monaco", "--view=tv", "--start=200"], (0.15, 0.75)),
    "night": (["--time=night", "--start=300"], (0.04, 0.55)),
}


def faults(picture, bounds):
    light = np.asarray(picture.convert("L"), dtype=float) / 255
    colours = len(np.unique(np.asarray(picture.convert("RGB")).reshape(-1, 3) // 8, axis=0))
    rows = np.abs(np.diff(light, axis=0)).mean() + np.abs(np.diff(light, axis=1)).mean()
    found = []
    if not bounds[0] <= light.mean() <= bounds[1]:
        found.append(f"brightness {light.mean():.2f} is outside {bounds}")
    if colours < 300:
        found.append(f"only {colours} colours")
    if rows < 0.01:
        found.append(f"hardly any detail ({rows:.4f})")
    if (light > 0.98).mean() > 0.25:
        found.append("a quarter of the picture is burnt out")
    return found


def main():
    wanted = sys.argv[1:] or list(SCENES)
    broken = 0
    with tempfile.TemporaryDirectory() as folder:
        for name in wanted:
            options, bounds = SCENES[name]
            path = Path(folder) / f"{name}.png"
            made = subprocess.run([GAME / "target/debug/apex", "--size=640x360", "--quality=high", f"--shot={path}", *options], cwd=GAME, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            found = faults(Image.open(path), bounds) if path.exists() else made.stdout.strip().split("\n")[-3:]
            broken += bool(found)
            print(name, "; ".join(found) or "ok", flush=True)
    return broken > 0


if __name__ == "__main__":
    sys.exit(main())
