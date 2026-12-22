import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = 1024
SIZES = [16, 24, 32, 48, 64, 128, 256]
BACK = (17, 20, 28, 255)
ROAD = (92, 99, 116, 255)
LINE = (255, 196, 0, 255)
KERB = [(222, 32, 38, 255), (245, 245, 245, 255)]
FOOT = 900
BEND = 600
TALL = 1.1


def arch(radius, first=0.0, last=1.0, steps=60):
    turns = [math.pi * (1 + first + (last - first) * k / steps) for k in range(steps + 1)]
    return [(SIZE / 2 + radius * math.cos(turn), BEND + radius * TALL * math.sin(turn)) for turn in turns]


def band(pen, outside, inside, colour):
    outer, inner = arch(outside), arch(inside)
    pen.polygon([(outer[0][0], FOOT), *outer, (outer[-1][0], FOOT), (inner[-1][0], FOOT), *reversed(inner), (inner[0][0], FOOT)], fill=colour)


def main(path):
    picture = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    pen = ImageDraw.Draw(picture)
    pen.rounded_rectangle([0, 0, SIZE - 1, SIZE - 1], 200, fill=BACK)
    band(pen, 420, 130, ROAD)
    band(pen, 340, 280, LINE)
    for k in range(7):
        part = k / 7, (k + 1) / 7
        pen.polygon([*arch(195, *part), *reversed(arch(125, *part))], fill=KERB[k % 2])
    picture.save(path, sizes=[(size, size) for size in SIZES])


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "data/windows/apex.ico")
