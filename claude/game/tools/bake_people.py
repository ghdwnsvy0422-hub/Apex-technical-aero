import hashlib
import json
import re
import struct
import subprocess
import sys
from pathlib import Path

GAME = Path(__file__).resolve().parent.parent
BONES = [
    ("Pelvis", None), ("Spine", 0), ("Spine1", 1), ("Spine2", 2), ("Neck", 3), ("Head", 4),
    ("L Clavicle", 4), ("L UpperArm", 6), ("L Forearm", 7), ("L Hand", 8), ("L Finger0", 9), ("L Finger2", 9), ("L Finger21", 11),
    ("R Clavicle", 4), ("R UpperArm", 13), ("R Forearm", 14), ("R Hand", 15), ("R Finger0", 16), ("R Finger2", 16), ("R Finger21", 18),
    ("L Thigh", 0), ("L Calf", 20), ("L Foot", 21), ("L Toe0", 22),
    ("R Thigh", 0), ("R Calf", 24), ("R Foot", 25), ("R Toe0", 26),
]
NAMES = [name for name, _ in BONES]
UPPER = set(range(2, 20))
HEAD, HANDS = 5, (9, 16)
SLOTS = 32
SHEET = (1536, 1024)
ALIKE = {"keffiyeh": "opacity"}
CELLS = {"body": (0, 0, 1024, 1024), "head": (1024, 0, 512, 512), "opacity": (1024, 512, 512, 512)}
SEAT = 0.42


def plain(name):
    return re.sub(r"^Bip\d+\s*", "", name).strip()


def group(name):
    name = plain(name)
    if name in NAMES:
        return NAMES.index(name)
    hand = name[:1]
    if "Finger" in name:
        digit = name.split("Finger")[1]
        if digit[0] == "0":
            return NAMES.index(f"{hand} Finger0")
        return NAMES.index(f"{hand} Finger2" if len(digit) == 1 else f"{hand} Finger21")
    return HEAD


def rigid(np, matrix):
    out = np.eye(4)
    turn = np.array([list(row)[:3] for row in list(matrix)[:3]], dtype=float)
    out[:3, :3] = turn / np.linalg.norm(turn, axis=0)
    out[:3, 3] = [row[3] for row in list(matrix)[:3]]
    return out


class Figure:
    def __init__(self, root, want):
        import bpy
        import numpy as np
        self.np, self.bpy, self.want = np, bpy, want
        name = want["name"]
        self.folder = next(root.glob(f"Assets/Avatars/*/{name}"))
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.fbx(filepath=str(self.folder / "Export" / f"{name}.fbx"))
        arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
        self.body = next(o for o in bpy.data.objects if o.type == "MESH")
        self.axes = np.array([[0, 1, 0, 0], [0, 0, 1, 0], [1, 0, 0, 0], [0, 0, 0, 1]], dtype=float)
        bones = {plain(b.name): b for b in arm.data.bones}
        self.bind = np.array([self.axes @ rigid(np, arm.matrix_world @ bones[n].matrix_local) for n in NAMES])
        self.place = self.axes @ np.array(self.body.matrix_world)
        joint = lambda n: (self.axes @ rigid(np, arm.matrix_world @ bones[n].matrix_local))[:3, 3]
        self.grips = []
        for side in "LR":
            wrist, knuckle, tip, thumb = (joint(f"{side} {n}") for n in ("Hand", "Finger2", "Finger22", "Finger0"))
            along = (knuckle - wrist) / np.linalg.norm(knuckle - wrist)
            curl = (tip - knuckle) - along * (tip - knuckle).dot(along)
            palm = curl / np.linalg.norm(curl)
            grip = np.eye(4)
            grip[:3, 0], grip[:3, 1], grip[:3, 2] = along, np.cross(palm, along), palm
            grip[:3, 3] = knuckle
            self.grips.append(grip)
        self.groups = [group(g.name) for g in self.body.vertex_groups]
        self.levels = [self.simpler(share, 4 if k < 3 else 1) for k, share in enumerate(want["levels"])]
        whole = self.levels[0]["pos"][:, 1]
        for shape in self.levels[3:]:
            shape["pos"][:, 1] = self.np.interp(shape["pos"][:, 1], (shape["pos"][:, 1].min(), shape["pos"][:, 1].max()), (whole.min(), whole.max()))
        floor = min(self.levels[0]["pos"][:, 1])
        assert abs(floor) < 0.03, (name, floor)
        self.measure()

    def simpler(self, faces, most):
        for more in range(8):
            made = self.level(faces and faces * (1 + more * 0.25), most)
            if faces is None or len(made["faces"]) >= faces * 0.85:
                break
        return made

    def level(self, faces, most):
        np, bpy, body = self.np, self.bpy, self.body
        for modifier in list(body.modifiers):
            body.modifiers.remove(modifier)
        whole = sum(len(p.vertices) - 2 for p in body.data.polygons)
        fine = faces is None or faces >= whole
        if not fine:
            modifier = body.modifiers.new("fewer", "DECIMATE")
            modifier.ratio = faces / whole
        shown = body.evaluated_get(bpy.context.evaluated_depsgraph_get())
        mesh = shown.to_mesh()
        mesh.calc_loop_triangles()
        kinds = [ALIKE.get(k, k if k in CELLS else None) for k in (m.name.split(".")[0].split("_")[-1] for m in mesh.materials)]
        uvs = mesh.uv_layers.active.data
        places, corners, faces_out = {}, [], []
        for face in mesh.loop_triangles:
            kind = kinds[face.material_index]
            if kind is None:
                continue
            x, y, w, h = CELLS[kind]
            row = []
            for loop in face.loops:
                vertex = mesh.loops[loop].vertex_index
                u, v = uvs[loop].uv
                u, v = (x + min(max(u, 0.0), 1.0) * w) / SHEET[0], (y + (1.0 - min(max(v, 0.0), 1.0)) * h) / SHEET[1]
                normal = mesh.corner_normals[loop].vector if fine else mesh.vertices[vertex].normal
                key = (vertex, round(u * 8192), round(v * 8192), *(round(c * 40) for c in normal))
                if key not in places:
                    places[key] = len(corners)
                    corners.append((vertex, u, v, tuple(normal)))
                row.append(places[key])
            faces_out.append(row)
        turn = self.place[:3, :3] / np.linalg.norm(self.place[:3, :3], axis=0)
        pos = np.array([list(mesh.vertices[c[0]].co) + [1.0] for c in corners]) @ self.place.T
        normal = np.array([c[3] for c in corners]) @ turn.T
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
        weights = np.zeros((len(corners), len(BONES)))
        for k, corner in enumerate(corners):
            for g in mesh.vertices[corner[0]].groups:
                weights[k, self.groups[g.group]] += g.weight
        keep = np.argsort(-weights, axis=1)[:, :4]
        share = np.take_along_axis(weights, keep, axis=1)
        share[:, most:] = 0.0
        share /= np.maximum(share.sum(axis=1, keepdims=True), 1e-9)
        faces_out = np.array(faces_out)
        uv = np.array([[c[1], c[2]] for c in corners])
        shown.to_mesh_clear()
        out = {"pos": pos[:, :3], "normal": normal, "uv": uv, "bones": keep, "share": share, "faces": faces_out}
        out["tangent"] = self.tangents(out)
        return out

    def tangents(self, level):
        np = self.np
        a, b, c = (level["faces"][:, k] for k in range(3))
        p, uv = level["pos"], level["uv"]
        e1, e2, d1, d2 = p[b] - p[a], p[c] - p[a], uv[b] - uv[a], uv[c] - uv[a]
        area = d1[:, 0] * d2[:, 1] - d2[:, 0] * d1[:, 1]
        sign = np.where(area < 0, -1.0, 1.0)[:, None]
        along = (e1 * d2[:, 1:2] - e2 * d1[:, 1:2]) * sign
        total, hand = np.zeros_like(p), np.zeros(len(p))
        for k in (a, b, c):
            np.add.at(total, k, along)
            np.add.at(hand, k, sign[:, 0])
        n = level["normal"]
        total -= n * (total * n).sum(axis=1, keepdims=True)
        total /= np.maximum(np.linalg.norm(total, axis=1, keepdims=True), 1e-9)
        return np.concatenate([total, np.where(hand < 0, -1.0, 1.0)[:, None]], axis=1)

    def measure(self):
        np, fine = self.np, self.levels[0]
        joint = self.bind[HEAD][:3, 3]
        self.size = 0.8 if joint[1] < 1.4 else 1.0
        self.skull = joint + np.array([-0.022, 0.105, 0.0]) * self.size
        self.tall = float(fine["pos"][:, 1].max())

    def pose(self, clip, clips):
        np = self.np
        lower = track(np, clips, clip["lower"], self.want["body"], clip)
        turns, spots = lower
        if clip.get("upper"):
            above, _ = track(np, clips, clip["upper"], self.want["body"], {**clip, **{"from": clip.get("upper_from", clip["from"])}})
            mixed = turns.copy()
            for k, (_, parent) in enumerate(BONES):
                if k in UPPER:
                    local = np.swapaxes(above[:, parent], 1, 2) @ above[:, k]
                    mixed[:, k] = mixed[:, parent] @ local
            turns = mixed
        frames = len(turns)
        turns = self.axes[:3, :3] @ turns
        spots = spots @ self.axes[:3, :3].T
        bind = self.bind
        legs = {side: (NAMES.index(f"{side} Thigh"), NAMES.index(f"{side} Calf"), NAMES.index(f"{side} Foot"), NAMES.index(f"{side} Toe0")) for side in "LR"}
        long = lambda p: np.linalg.norm(p[..., 1, :] - p[..., 0, :], axis=-1)
        own = sum(np.linalg.norm(bind[b][:3, 3] - bind[a][:3, 3]) for a, b in ((20, 21), (21, 22)))
        rig = sum(np.linalg.norm(spots[0, b] - spots[0, a]) for a, b in ((20, 21), (21, 22)))
        scale = own / rig
        sole = min(spots[:, 22, 1].min(), spots[:, 26, 1].min())
        middle = spots[:, 0].mean(axis=0) * [1, 0, 1]
        root = (spots[:, 0] - middle) * scale + [0, bind[22][1, 3] - sole * scale, 0]
        feet = {f: (spots[:, f] - middle) * scale + [0, bind[22][1, 3] - sole * scale, 0] for f in (22, 26)}

        def solve(shift):
            world = np.zeros((frames, len(BONES), 4, 4))
            world[:, :, 3, 3] = 1.0
            world[:, :, :3, :3] = turns
            for k, (_, parent) in enumerate(BONES):
                if parent is None:
                    world[:, k, :3, 3] = root + [0, shift, 0]
                    continue
                offset = np.linalg.inv(bind[parent])[:3, :3] @ (bind[k][:3, 3] - bind[parent][:3, 3])
                world[:, k, :3, 3] = world[:, parent, :3, 3] + np.einsum("fij,j->fi", world[:, parent, :3, :3], offset)
            for hip, knee, foot, toe in legs.values():
                for f in range(frames):
                    h, old, goal = world[f, hip, :3, 3], world[f, knee, :3, 3], feet[foot][f]
                    a = np.linalg.norm(bind[knee][:3, 3] - bind[hip][:3, 3])
                    b = np.linalg.norm(bind[foot][:3, 3] - bind[knee][:3, 3])
                    way = goal - h
                    far = min(np.linalg.norm(way), (a + b) * 0.9995)
                    way /= np.linalg.norm(way)
                    along = (a * a - b * b + far * far) / (2 * far)
                    out = (old - h) - way * (old - h).dot(way)
                    out /= max(np.linalg.norm(out), 1e-6)
                    new = h + way * along + out * np.sqrt(max(a * a - along * along, 0.0))
                    end = h + way * far
                    before = world[f, foot, :3, 3].copy()
                    world[f, hip, :3, :3] = between(np, old - h, new - h) @ world[f, hip, :3, :3]
                    world[f, knee, :3, :3] = between(np, before - old, end - new) @ world[f, knee, :3, :3]
                    world[f, knee, :3, 3] = new
                    slide = end - before
                    world[f, foot, :3, 3] = end
                    world[f, toe, :3, 3] += slide
            return world

        world = solve(0.0)
        if clip.get("seat"):
            fine = self.levels[1]
            posed = self.skin(fine, world[0])
            near = (np.isin(fine["bones"][:, 0], (0, 20, 24))) & (np.linalg.norm((posed - world[0, 0, :3, 3])[:, [0, 2]], axis=1) < 0.13)
            world = solve(SEAT - posed[near][:, 1].min() + 0.012)
            world[:, :, 1, 3] -= SEAT
        return world

    def skin(self, level, world):
        np = self.np
        move = world @ np.linalg.inv(self.bind)
        p = np.concatenate([level["pos"], np.ones((len(level["pos"]), 1))], axis=1)
        each = np.einsum("nkij,nj->nki", move[level["bones"]][:, :, :3, :], p)
        return (each * level["share"][:, :, None]).sum(axis=1)

    def palette(self, world):
        np = self.np
        out = np.zeros((len(world), SLOTS, 3, 4), dtype=np.float32)
        out[:, : len(BONES)] = (world @ np.linalg.inv(self.bind))[:, :, :3]
        size = np.diag([self.size] * 3 + [1.0])
        hat = np.eye(4)
        hat[:3, 3] = self.skull
        hat = hat @ size
        out[:, 28] = (world[:, HEAD] @ np.linalg.inv(self.bind[HEAD]) @ hat)[:, :3]
        for slot, hand, grip in zip((29, 30), HANDS, self.grips):
            out[:, slot] = (world[:, hand] @ np.linalg.inv(self.bind[hand]) @ grip)[:, :3]
        out[:, 31] = np.linalg.inv(hat)[:3]
        return out

    def sheets(self, out, number):
        from PIL import Image, ImageDraw, ImageFilter
        np = self.np
        names = lambda part: [part, *(k for k, v in ALIKE.items() if v == part)]
        load = lambda part, kind: next((p for n in names(part) for p in sorted((self.folder / "Textures").glob(f"*_{n}_{kind}.tga"))), None)
        colour, relief = Image.new("RGB", SHEET, (90, 80, 72)), Image.new("RGB", SHEET, (128, 128, 0))
        cut = Image.new("L", (512, 512), 255)
        for part, (x, y, w, h) in CELLS.items():
            if source := load(part, "color"):
                image = Image.open(source)
                if part == "opacity" and "A" in image.getbands():
                    cut = image.getchannel("A").resize((w, h), Image.LANCZOS)
                    solid = np.array(image.convert("RGBA").resize((w, h), Image.LANCZOS)).astype(float)
                    a = solid[..., 3:] / 255.0
                    mean = (solid[..., :3] * a).sum((0, 1)) / max(a.sum(), 1.0)
                    colour.paste(Image.fromarray((solid[..., :3] * np.clip(a * 2, 0, 1) + mean * (1 - np.clip(a * 2, 0, 1))).astype(np.uint8)), (x, y))
                else:
                    colour.paste(image.convert("RGB").resize((w, h), Image.LANCZOS), (x, y))
            if source := load(part, "normal"):
                relief.paste(Image.open(source).convert("RGB").resize((w, h), Image.LANCZOS), (x, y))
        base = np.array(colour).astype(float) / 255.0
        mask = np.zeros(SHEET[::-1])
        cloth = self.want.get("cloth")
        fine = self.levels[0]
        if cloth:
            mask = self.cloth(base, cloth, Image, ImageDraw, ImageFilter)
            linear = np.where(base <= 0.04045, base / 12.92, ((base + 0.055) / 1.055) ** 2.4)
            grey = linear @ [0.2126, 0.7152, 0.0722]
            mean = np.average(grey, weights=mask + 1e-9)
            even = np.clip((grey / mean) ** cloth.get("keep", 0.75) * 0.25, 0.0, 1.0)
            soft = np.array(Image.fromarray((mask * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(5))).astype(float)[..., None] / 255.0
            even = np.where(even <= 0.0031308, even * 12.92, 1.055 * even ** (1 / 2.4) - 0.055)[..., None]
            base = base * (1 - soft) + even * soft
        trousers = self.want.get("trousers")
        if trousers:
            legs = self.islands({20, 21, 24, 25}, Image, ImageDraw, ImageFilter)
            grey = (base @ [0.3, 0.6, 0.1])[..., None]
            level = np.average(grey[..., 0], weights=legs + 1e-9)
            dark = np.array(trousers) * (grey / level) ** 0.8
            base = base * (1 - legs[..., None]) + dark * legs[..., None]
        Image.fromarray((np.clip(base, 0, 1) * 255 + 0.5).astype(np.uint8)).save(out / f"{number:02}_colour.jpg", quality=88, subsampling=0)
        r, g, _ = relief.split()
        Image.merge("RGB", (r, g, Image.fromarray((mask * 255).astype(np.uint8)))).save(out / f"{number:02}_relief.jpg", quality=88, subsampling=0)
        cut.save(out / f"{number:02}_cut.png", optimize=True)

    def pieces(self):
        np, fine = self.np, self.levels[0]
        spot = {}
        parent = list(range(len(fine["pos"])))

        def root(k):
            while parent[k] != k:
                parent[k] = parent[parent[k]]
                k = parent[k]
            return k

        for k, (p, uv) in enumerate(zip(fine["pos"], fine["uv"])):
            key = (*np.round(p * 2000).astype(int), *np.round(uv * 4096).astype(int))
            if key in spot:
                parent[k] = root(spot[key])
            else:
                spot[key] = k
        for a, b, c in fine["faces"]:
            parent[root(b)] = root(a)
            parent[root(c)] = root(a)
        groups = {}
        for face in fine["faces"]:
            if fine["uv"][face, 0].max() * SHEET[0] <= 1025:
                groups.setdefault(root(face[0]), []).append(face)
        return groups.values()

    def islands(self, wanted, Image, ImageDraw, ImageFilter, spread=5):
        np, fine = self.np, self.levels[0]
        paper = Image.new("L", SHEET, 0)
        pen = ImageDraw.Draw(paper)
        main = fine["bones"][:, 0]
        for faces in self.pieces():
            faces = np.array(faces)
            inside = np.isin(main[faces], list(wanted)).mean()
            if inside > 0.5:
                for face in faces:
                    pen.polygon([tuple(fine["uv"][k] * SHEET) for k in face], fill=255)
        return np.array(paper.filter(ImageFilter.MaxFilter(spread))).astype(float) / 255.0

    def cloth(self, base, cloth, Image, ImageDraw, ImageFilter):
        np = self.np
        wanted = {0, 1, 2, 3, 4, 6, 7, 8, 13, 14, 15} if cloth["on"] == "top" else {0, 1, 2, 3, 4, 6, 7, 8, 13, 14, 15, 20, 21, 24, 25}
        region = self.islands(wanted, Image, ImageDraw, ImageFilter, 11)
        fine = self.levels[0]
        hands = np.isin(fine["bones"][:, 0], (9, 10, 11, 12, 16, 17, 18, 19))
        spots = (fine["uv"][hands] * SHEET).astype(int)
        spots = spots[spots[:, 0] < 1024]
        skin = np.median(base[np.clip(spots[:, 1], 0, 1023), spots[:, 0]], axis=0)
        tone = lambda c: np.stack([c[..., 0] / (c.sum(-1) + 0.05), c[..., 1] / (c.sum(-1) + 0.05)], axis=-1)
        away = np.linalg.norm(tone(base) - tone(skin), axis=-1)
        light = np.abs(base.sum(-1) - skin.sum()) / 3.0
        bare = (away < cloth.get("skin", 0.06)) & (light < 0.34)
        bare = Image.fromarray((bare * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(9))
        mask = region * (1.0 - np.array(bare) / 255.0)
        return np.array(Image.fromarray((mask * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(5)).filter(ImageFilter.GaussianBlur(0.8))).astype(float) / 255.0


def between(np, a, b):
    a, b = a / max(np.linalg.norm(a), 1e-9), b / max(np.linalg.norm(b), 1e-9)
    v, c = np.cross(a, b), a.dot(b)
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / max(1.0 + c, 1e-6)


def track(np, clips, name, body, clip):
    data = clips / f"{body}_{name}.npz"
    with np.load(data) as kept:
        names = [plain(n) for n in kept["names"]]
        whole = kept["m"][:, [names.index(n) for n in NAMES]].astype(float)
    turns = whole[..., :3] / np.linalg.norm(whole[..., :3], axis=-2, keepdims=True)
    spots = whole[..., 3]
    frames = clip["frames"]
    stride = clip["seconds"] * 10.0 / frames
    count = len(turns)
    first = clip["from"] * 10.0
    fade = frames // 4

    def at(t):
        t = min(max(t, 0.0), count - 1.001)
        k, s = int(t), t - int(t)
        return turns[k] * (1 - s) + turns[k + 1] * s, spots[k] * (1 - s) + spots[k + 1] * s

    out = []
    for k in range(frames):
        turn, spot = at(first + k * stride)
        if k >= frames - fade:
            share = (k - (frames - fade)) / fade
            other = at(first + (k - frames) * stride)
            turn, spot = turn * (1 - share) + other[0] * share, spot * (1 - share) + other[1] * share
        out.append((turn, spot))
    turns = np.array([t for t, _ in out])
    u, _, v = np.linalg.svd(turns)
    return u @ v, np.array([s for _, s in out])


def record(root, clips, path):
    import bpy
    import numpy as np
    kept = clips / (path.name.split(".")[0] + ".npz")
    if kept.exists():
        return
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(path))
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    end = int(max(a.frame_range[1] for a in bpy.data.actions))
    names = [b.name for b in arm.pose.bones if "Nub" not in b.name]
    rows = []
    for frame in range(1, end + 1, 3):
        bpy.context.scene.frame_set(frame)
        rows.append([np.array(arm.matrix_world @ arm.pose.bones[n].matrix)[:3] for n in names])
    np.savez_compressed(kept, names=np.array(names), m=np.array(rows, dtype=np.float32))


def bytes_of(np, figure, plan, clips):
    out = [struct.pack("<5f", *figure.skull, figure.size, figure.tall)]
    for level in figure.levels:
        count = len(level["pos"])
        vertex = np.zeros(count, dtype=[("pos", "<f4", 3), ("normal", "i1", 4), ("tangent", "i1", 4), ("uv", "<u2", 2), ("bones", "u1", 4), ("share", "u1", 4)])
        vertex["pos"] = level["pos"]
        vertex["normal"][:, :3] = np.round(level["normal"] * 127)
        vertex["tangent"] = np.round(level["tangent"] * 127)
        vertex["uv"] = np.round(np.clip(level["uv"], 0, 1) * 65535)
        vertex["bones"] = level["bones"]
        share = np.round(level["share"] * 255).astype(int)
        share[:, 0] += 255 - share.sum(axis=1)
        vertex["share"] = share
        faces = level["faces"].astype("<u2")
        out += [struct.pack("<2I", count, faces.size), vertex.tobytes(), faces.tobytes()]
    for clip in plan:
        world = figure.pose(clip, clips)
        out.append(figure.palette(world).astype("<f2").tobytes())
    return b"".join(out)


def main():
    wheel, root, work = (Path(p).resolve() for p in sys.argv[1:4])
    job = sys.argv[4:]
    data = json.loads((GAME / "data" / "people.json").read_text())
    out = GAME / "assets" / "people"
    if not job:
        for folder in (work / "clips", work / "parts", out):
            folder.mkdir(parents=True, exist_ok=True)
        run = lambda jobs: [task.wait() for task in [subprocess.Popen([sys.executable, __file__, *map(str, (wheel, root, work)), *j], stdout=subprocess.DEVNULL) for j in jobs]]
        assert not any(run([["clips", str(k)] for k in range(4)]))
        assert not any(run([["figures", str(k)] for k in range(4)]))
        parts = [(work / "parts" / f"{k:02}.bin").read_bytes() for k in range(len(data["figures"]))]
        stamp = hashlib.blake2b(digest_size=8)
        for part in (*parts, *(p.read_bytes() for p in sorted(out.glob("*_*.*g")))):
            stamp.update(part)
        (out / "people.bin").write_bytes(stamp.digest() + b"".join(parts))
        print(len(parts), "figures", sum(map(len, parts)) // 1024, "KB")
        return
    sys.path.insert(0, str(wheel))
    import numpy as np
    kind, share = job[0], int(job[1])
    if kind == "clips":
        folder = root / "Assets/Animations/all_animations_max_motextr_static"
        names = sorted({c[k] for c in data["clips"] for k in ("lower", "upper") if c.get(k)})
        paths = [folder / f"{body}_{name}.max.fbx" for name in names for body in "mf"]
        for path in paths[share::4]:
            record(root, work / "clips", path)
        return
    for number, want in list(enumerate(data["figures"]))[share::4]:
        figure = Figure(root, {**want, "levels": [None, *data["levels"][1:]]})
        plan = [{**clip, "frames": data["frames"]} for clip in data["clips"] if want["kind"] in clip["for"]]
        (work / "parts" / f"{number:02}.bin").write_bytes(bytes_of(np, figure, plan, work / "clips"))
        figure.sheets(out, number)


if __name__ == "__main__":
    main()
