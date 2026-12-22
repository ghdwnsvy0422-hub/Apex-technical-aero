import io
import json
import urllib.request
from pathlib import Path

import resvg_py
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "assets" / "logos"
OUT = ROOT / "assets" / "logos.png"
CELL = (1024, 512)
MARGIN = 40
DRAWN = 2048


def fetch(url, path):
    if path.exists():
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    request = urllib.request.Request(url, headers={"User-Agent": "asset-fetch"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        data = reply.read()
    if b"<svg" not in data[:2000]:
        raise SystemExit(f"{url}: SVG가 아닙니다")
    path.write_bytes(data)


def bled(picture):
    base = Image.new("RGBA", picture.size, (0, 0, 0, 0))
    for size in (2, 4, 8, 16, 32, 64):
        small = picture.convert("RGBa").resize((picture.width // size, picture.height // size), Image.BOX)
        layer = small.resize(picture.size, Image.BILINEAR).convert("RGBA")
        opaque = layer.getchannel("A").point(lambda a: 255 if a > 0 else 0)
        base = Image.composite(base, layer, base.getchannel("A").point(lambda a: 255 if a > 0 else 0))
        base.putalpha(Image.composite(Image.new("L", picture.size, 255), base.getchannel("A"), opaque))
    solid = picture.getchannel("A").point(lambda a: 255 if a > 250 else 0)
    colour = Image.composite(picture, base, solid)
    colour.putalpha(picture.getchannel("A"))
    return colour


def drawn(path):
    picture = Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_path=str(path), width=DRAWN, height=DRAWN)))).convert("RGBA")
    picture = picture.crop(picture.getchannel("A").getbbox())
    share = min((CELL[0] - MARGIN * 2) / picture.width, (CELL[1] - MARGIN * 2) / picture.height)
    picture = picture.convert("RGBa").resize((round(picture.width * share), round(picture.height * share)), Image.LANCZOS).convert("RGBA")
    cell = Image.new("RGBA", CELL, (0, 0, 0, 0))
    cell.paste(picture, ((CELL[0] - picture.width) // 2, (CELL[1] - picture.height) // 2))
    return bled(cell)


def main():
    spec = json.loads((ROOT / "data" / "garages.json").read_text())
    sheet = Image.new("RGBA", (CELL[0] * 2, CELL[1] * len(spec["teams"])), (0, 0, 0, 0))
    for row, team in enumerate(spec["teams"]):
        for column, ground in enumerate(("dark", "light")):
            path = SOURCE / f"{team['logo']}_{team[ground]}.svg"
            fetch(spec["url"].format(team=team["logo"], kind=team[ground]), path)
            sheet.paste(drawn(path), (column * CELL[0], row * CELL[1]))
    sheet.save(OUT)
    print(OUT.relative_to(ROOT), sheet.size)


if __name__ == "__main__":
    main()
