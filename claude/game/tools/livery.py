import json
import sys
import urllib.request
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data" / "livery"
OUT = ROOT / "assets" / "livery"
SOURCE = OUT / "source"
SIZE = (3392, 1008)
SCENE = (3392, 746)
OVER = 2
FINE = 4
NEAR = 9
SPECK = 9
PLATES = {"board": ((1870, 430, 2310, 690), (0, 747)), "front": ((2950, 470, 3390, 690), (448, 747))}
RING = (900, 752, 2048, 80)
TYRE = (900, 848, 2048, 128)
WRAP = 16
RIM = ((2762.6, 499.7, 104.0), (2762.0, 499.6, 166.0))
WALL = ((2761.0, 499.6, 167.0), (2745.0, 498.4, 236.0))


def rgb(text):
    text = text.lstrip("#")
    return tuple(int(text[i : i + 2], 16) for i in (0, 2, 4))


def smooth_closed(points, steps=8):
    p = np.asarray(points, float)
    a, b, c, d = np.roll(p, 1, 0), p, np.roll(p, -1, 0), np.roll(p, -2, 0)
    t = np.arange(steps)[:, None, None] / steps
    curve = 0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3)
    return curve.transpose(1, 0, 2).reshape(-1, 2)


def smooth_open(points, steps=8):
    p = np.asarray(points, float)
    p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    a, b, c, d = p[:-3], p[1:-2], p[2:-1], p[3:]
    t = np.arange(steps)[:, None, None] / steps
    curve = 0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3)
    return np.vstack([curve.transpose(1, 0, 2).reshape(-1, 2), p[-2]])


def spread(values, radius):
    reach = int(radius * 3) + 1
    bell = np.exp(-0.5 * (np.arange(-reach, reach + 1) / radius) ** 2)
    bell /= bell.sum()
    for axis in (0, 1):
        lengths = [(reach, reach) if k == axis else (0, 0) for k in (0, 1)]
        wide = np.moveaxis(np.pad(values, lengths, mode="edge"), axis, 0)
        values = np.moveaxis(sum(weight * wide[k : k + wide.shape[0] - 2 * reach] for k, weight in enumerate(bell)), 0, axis)
    return values


def swept(alpha):
    left = set(zip(*(axis.tolist() for axis in np.nonzero(alpha > 0.1))))
    while left:
        group, open_ = [], [left.pop()]
        while open_:
            y, x = open_.pop()
            group.append((y, x))
            near = {(y + j, x + i) for j in (-1, 0, 1) for i in (-1, 0, 1)} & left
            left -= near
            open_.extend(near)
        if len(group) < SPECK:
            alpha[tuple(np.array(group).T)] = 0
    return alpha


def refined(pixels, rough):
    light = pixels @ [0.299, 0.587, 0.114]
    inside, outside = np.clip(rough * 5 - 4, 0, 1), np.clip(1 - rough * 5, 0, 1)
    near = lambda weight: spread(light * weight, NEAR) / np.maximum(spread(weight, NEAR), 1e-4)
    ink, ground = near(inside), near(outside)
    gap = ink - ground
    clear = np.clip((np.abs(gap) - 25) / 25, 0, 1) * (spread(inside, NEAR) > 1e-3) * (spread(outside, NEAR) > 1e-3)
    found = np.clip((light - ground) / np.where(np.abs(gap) < 1, 1, gap), 0, 1)
    shape = found * clear + rough * (1 - clear)
    around = spread(np.clip(rough * 2, 0, 1), 2.0)
    shape = shape * np.clip(around * 8, 0, 1)
    height, width = shape.shape
    big = Image.fromarray(shape.astype(np.float32)).resize((width * FINE, height * FINE), Image.BICUBIC)
    big = np.asarray(big).astype(float)
    edge = np.clip((spread(big, FINE * 0.55) - 0.5) * FINE * 0.9 + 0.5, 0, 1)
    return swept(edge.reshape(height, FINE, width, FINE).mean((1, 3)))


def moved(image, how):
    return Image.merge("RGBA", [band.transform(SCENE, Image.AFFINE, how, Image.BICUBIC) for band in image.split()])


class Painter:
    def __init__(self, spec):
        self.spec = spec
        self.colours = {name: rgb(value) for name, value in spec["colours"].items()}
        self.sx, self.tx, self.sy, self.ty = spec.get("align", [1, 0, 1, 0])
        image = Image.open(SOURCE / f"{spec['image']}.webp").convert("RGBA")
        if image.width != SCENE[0]:
            raise SystemExit(f"{spec['image']}: expected width {SCENE[0]}, got {image.width}")
        image = image.crop((0, 0, *SCENE))
        flat = Image.new("RGBA", SCENE, (0, 0, 0, 255))
        flat.alpha_composite(image)
        self.photo = flat.convert("RGB")
        self.fonts = {}

    def colour(self, name):
        if name == "carbon":
            return (9, 9, 10, 0)
        return (*(self.colours[name] if name in self.colours else rgb(name)), 255)

    def place(self, points):
        p = np.asarray(points, float).reshape(-1, 2)
        return p * [self.sx, self.sy] + [self.tx, self.ty]

    def coverage(self, item):
        big = (SCENE[0] * OVER, SCENE[1] * OVER)
        mask = Image.new("L", big)
        draw = ImageDraw.Draw(mask)
        curved = item.get("s", 0)
        if "w" in item:
            p = self.place(item["p"])
            p = (smooth_open(p) if curved else p) * OVER
            width = item["w"] * OVER
            draw.line([tuple(q) for q in p], fill=255, width=round(width), joint="curve")
        else:
            p = self.place(item["p"])
            p = (smooth_closed(p) if curved else p) * OVER
            draw.polygon([tuple(q) for q in p], fill=255)
        return mask.resize(SCENE, Image.BOX)

    def fill(self, canvas, item, left):
        mask = self.coverage(item)
        if left and "fx" in item:
            cx, slope = item["fx"] * self.sx + self.tx, item.get("slope", 0)
            mask = mask.transform(SCENE, Image.AFFINE, (-1, 0, 2 * cx, -2 * slope, 1, 2 * slope * cx), Image.BICUBIC)
        first = np.array(self.colour(item["c"]), float)
        if "to" in item:
            last = np.array(self.colour(item["to"]), float)
            (x0, y0), (x1, y1) = self.place(item["g"])
            yy, xx = np.mgrid[0 : SCENE[1], 0 : SCENE[0]]
            t = ((xx - x0) * (x1 - x0) + (yy - y0) * (y1 - y0)) / ((x1 - x0) ** 2 + (y1 - y0) ** 2)
            t = np.clip(t, 0, 1)[..., None]
            paint = Image.fromarray((first * (1 - t) + last * t).round().astype(np.uint8), "RGBA")
        else:
            paint = Image.new("RGBA", SCENE, tuple(int(v) for v in first))
        canvas.paste(paint, (0, 0), mask)

    def patch(self, item, left):
        x0, y0, x1, y1 = item["r"]
        crop = self.photo.crop((x0, y0, x1, y1))
        kind = item.get("m", "light")
        if kind == "pick":
            crop = crop.resize((crop.width * 3, crop.height * 3), Image.LANCZOS)
            pixels = np.asarray(crop).astype(float)
            seen = np.array([rgb(entry[0]) for entry in item["p"]], float)
            best = ((pixels[:, :, None] - seen) ** 2).sum(-1).argmin(-1)
            table = np.zeros((len(seen), 4), np.uint8)
            for k, entry in enumerate(item["p"]):
                name = entry[2] if left and len(entry) > 2 else entry[1]
                if name:
                    table[k] = self.colour(name)
            data = table[best].astype(float)
            data[..., :3] *= data[..., 3:] / 255
            data = data.reshape(y1 - y0, 3, x1 - x0, 3, 4).mean((1, 3))
        else:
            pixels = np.asarray(crop).astype(float)
            value = {
                "light": lambda p: p.min(-1),
                "dark": lambda p: 255 - p.max(-1),
                "red": lambda p: p[..., 0] - p[..., 1:].max(-1),
                "blue": lambda p: p[..., 2] - p[..., 0],
                "pink": lambda p: p[..., 0] - p[..., 1],
            }[kind](pixels)
            low, high = item.get("t", [None, None])
            low = np.percentile(value, 30) if low is None else low
            high = np.percentile(value, 98) if high is None else high
            level = (value - low) / max(high - low, 1)
            cut = item.get("cut", 0.5)
            alpha = refined(pixels, np.clip((level - cut) / 0.4 + 0.5, 0, 1))
            data = np.empty((*alpha.shape, 4))
            data[..., :3] = np.array(self.colour(item.get("lc", item["c"]) if left else item["c"])[:3]) * alpha[..., None]
            data[..., 3] = alpha * 255
            if "rim" in item:
                colour, width = item["rim"]
                wide = Image.fromarray((alpha * 255).round().astype(np.uint8)).filter(ImageFilter.MaxFilter(width * 2 + 1))
                around = np.asarray(wide).astype(float)[..., None] / 255 * (1 - alpha[..., None])
                data += around * np.array([*self.colour(colour)[:3], 255.0])
        return data, (x0, y0)

    def lettering(self, item, left):
        size = item["h"] * 4
        key = (item["f"], size)
        if key not in self.fonts:
            path = str(ROOT / "assets" / f"font_{item['f']}.ttf")
            probe = ImageFont.truetype(path, 400)
            box = probe.getbbox("H")
            self.fonts[key] = ImageFont.truetype(path, round(400 * size / (box[3] - box[1])))
        font = self.fonts[key]
        box = font.getbbox(item["t"], anchor="ls")
        pad = 12
        width, height = box[2] - box[0] + pad * 2, box[3] - box[1] + pad * 2
        mask = Image.new("L", (width, height))
        ImageDraw.Draw(mask).text((pad - box[0], pad - box[1]), item["t"], fill=255, font=font, anchor="ls")
        mask = mask.resize((max(round(width / 4 * item.get("wide", 1)), 1), max(round(height / 4), 1)), Image.LANCZOS)
        alpha = np.asarray(mask).astype(float) / 255
        slope = item.get("slope", 0)
        extra = int(abs(slope) * alpha.shape[1] / 2) + 2
        alpha = np.pad(alpha, ((extra, extra), (0, 0)))
        image = Image.fromarray((alpha * 255).astype(np.uint8))
        cx = image.width / 2
        image = image.transform(image.size, Image.AFFINE, (1, 0, 0, -slope, 1, slope * cx), Image.BICUBIC)
        alpha = np.asarray(image).astype(float) / 255
        data = np.empty((*alpha.shape, 4))
        data[..., :3] = np.array(self.colour(item.get("lc", item["c"]) if left else item["c"])[:3]) * alpha[..., None]
        data[..., 3] = alpha * 255
        x, y = item["at"]
        return data, (round(x - image.width / 2), round(y - image.height / 2))

    def ink(self, canvas, item, left):
        data, (x, y) = self.lettering(item, left) if "t" in item and "f" in item else self.patch(item, left)
        layer = Image.fromarray(np.clip(data, 0, 255).round().astype(np.uint8), "RGBA")
        full = Image.new("RGBA", SCENE)
        full.paste(layer, (x, y))
        if "clip" in item:
            mask = Image.new("L", SCENE)
            ImageDraw.Draw(mask).polygon([tuple(p) for p in item["clip"]], fill=255)
            full = ImageChops.multiply(full, Image.merge("RGBA", [mask] * 4))
        if left and item.get("flip", 1):
            slope = item.get("slope", 0)
            cx = item.get("fx", x + layer.width / 2)
            full = moved(full, (-1, 0, 2 * cx, -2 * slope, 1, 2 * slope * cx))
        if "shift" in item:
            full = ImageChops.offset(full, *item["shift"])
        if (self.sx, self.sy) != (1, 1):
            full = moved(full, (1 / self.sx, 0, -self.tx / self.sx, 0, 1 / self.sy, -self.ty / self.sy))
        top = np.asarray(full).astype(float)
        base = np.asarray(canvas).astype(float)
        cover = top[..., 3:] / 255
        mixed = base * (1 - cover)
        mixed[..., :3] += top[..., :3]
        mixed[..., 3:] += top[..., 3:]
        canvas.paste(Image.fromarray(np.clip(mixed, 0, 255).round().astype(np.uint8), "RGBA"))

    def scenes(self, left, inked):
        spec = self.spec
        names = ["body", *PLATES]
        plates = spec.get("plates", {})
        scenes = {n: Image.new("RGBA", SCENE, self.colour(spec["base"] if n == "body" else plates.get(n, "carbon"))) for n in names}
        side = spec.get("left", {}) if left else {}
        for item in side.get("fills", spec["fills"]):
            self.fill(scenes[item.get("on", "body")], item, left)
        if inked:
            for item in side.get("inks", spec["inks"]):
                self.ink(scenes[item.get("on", "body")], item, left)
        return scenes

    def strip(self, circles, box, item):
        x0, y0, width, height = box
        inner, outer = (np.array(c) for c in circles)
        turn = np.arange(-WRAP, width + WRAP) / width * 2 * np.pi
        t = (np.arange(height) + 0.5) / height
        shape = outer + (inner - outer) * t[:, None]
        x = shape[:, :1] + shape[:, 2:] * np.cos(turn)
        y = shape[:, 1:2] - shape[:, 2:] * np.sin(turn)
        photo = self.photo if item.get("own", 1) else Painter({"image": item["from"], "colours": {}}).photo
        if item.get("own", 1):
            x, y = (x - self.tx) / self.sx, (y - self.ty) / self.sy
        pixels = np.asarray(photo).astype(float)
        fx, fy = np.floor(x).astype(int), np.floor(y).astype(int)
        u, v = (x - fx)[..., None], (y - fy)[..., None]
        at = lambda i, j: pixels[np.clip(fy + j, 0, SCENE[1] - 1), np.clip(fx + i, 0, SCENE[0] - 1)]
        return (at(0, 0) * (1 - u) + at(1, 0) * u) * (1 - v) + (at(0, 1) * (1 - u) + at(1, 1) * u) * v

    def ring(self, sheet):
        x, y, width, height = RING
        area = (x - WRAP, y)
        ring = self.spec.get("ring")
        out = Image.new("RGBA", (width + WRAP * 2, height), (12, 12, 13, 0))
        if ring:
            pixels = self.strip(RIM, RING, ring)
            if "p" in ring:
                seen = np.array([rgb(entry[0]) for entry in ring["p"]], float)
                order = ((pixels[:, :, None] - seen) ** 2).sum(-1)
                weight = np.exp(-(order - order.min(-1, keepdims=True)) / ring.get("soft", 900))
                weight /= weight.sum(-1, keepdims=True)
                table = np.array([self.colour(entry[1]) if entry[1] else (12, 12, 13, 0) for entry in ring["p"]], float)
                out = Image.fromarray((weight @ table).round().astype(np.uint8), "RGBA")
            elif "c" in ring:
                data = np.asarray(out).copy()
                data[:] = self.colour(ring["c"])
                out = Image.fromarray(data)
            if "band" in ring:
                data = np.asarray(out).copy()
                radius = 1 - (np.arange(height) + 0.5) / height
                data[(radius < ring["band"][0]) | (radius > ring["band"][1])] = (12, 12, 13, 0)
                out = Image.fromarray(data)
        sheet.paste(out, area)

    def tyre(self, sheet):
        x, y, width, height = TYRE
        pixels = self.strip(WALL, TYRE, {"own": 0, "from": self.spec["tyre"]}).min(-1)
        alpha = np.clip((pixels - 105) / 60, 0, 1)
        data = (alpha * 255).round().astype(np.uint8)
        sheet.paste(Image.merge("RGBA", [Image.fromarray(data)] * 3 + [Image.new("L", (data.shape[1], height), 255)]), (x - WRAP, y))

    def sheet(self, left, inked=True):
        scenes = self.scenes(left, inked)
        sheet = Image.new("RGBA", SIZE, (9, 9, 10, 0))
        sheet.paste(scenes["body"], (0, 0))
        for name, (box, at) in PLATES.items():
            sheet.paste(scenes[name].crop(box), at)
        self.ring(sheet)
        self.tyre(sheet)
        return sheet


def fetch(spec):
    path = SOURCE / f"{spec['image']}.webp"
    if path.exists():
        return
    request = urllib.request.Request(spec["url"], headers={"User-Agent": "asset-fetch"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        path.write_bytes(reply.read())


def build(path):
    spec = json.loads(path.read_text())
    painter = Painter(spec)
    for name, left in (("right", False), ("left", True)):
        painter.sheet(left).save(OUT / f"{path.stem}_{name}.png", compress_level=3)
        ground = painter.sheet(left, False)
        ground.resize((SIZE[0] // 4, SIZE[1] // 4), Image.BOX).save(OUT / f"{path.stem}_{name}_ground.png")
    return path.stem


def main():
    SOURCE.mkdir(parents=True, exist_ok=True)
    wanted = set(sys.argv[1:])
    paths = [p for p in sorted(DATA.glob("*.json")) if not wanted or p.stem in wanted]
    for path in sorted(DATA.glob("*.json")):
        fetch(json.loads(path.read_text()))
    with ProcessPoolExecutor(4) as pool:
        for name in pool.map(build, paths):
            print(name)


if __name__ == "__main__":
    main()
