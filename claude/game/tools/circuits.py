#!/usr/bin/env python3
import collections
import json
import math
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from scipy import sparse
from scipy.sparse.linalg import spsolve as sparse_solve
from PIL import Image

import survey

LEVEL = 14
STOP = 9.0
STAND_REACH = 75.0
GARAGE = 7.0
GARAGES = 44
LEVEL_DECK = 24.0
DIP = 140.0
RISE = 300.0
CIRCUITS = {
    "melbourne": {"title": "Albert Park Circuit", "length": 5278, "laps": 58, "width": 13, "relation": 280443, "clockwise": True, "kind": "countryside", "calm": 90, "floor": 2.2, "sea": 0, "least": 30},
    "shanghai": {"title": "Shanghai International Circuit", "length": 5451, "laps": 56, "width": 14, "relation": 2094941, "clockwise": True, "kind": "countryside", "calm": 120, "floor": 2.2, "sea": 0},
    "suzuka": {"title": "Suzuka Circuit", "length": 5807, "laps": 53, "width": 12, "without": [183309794, 183391637], "start": (34.8431, 136.5407), "clockwise": True, "kind": "countryside", "overpass": 6.5},
    "bahrain": {"title": "Bahrain International Circuit", "length": 5412, "laps": 57, "width": 14, "relation": 284538, "start": (26.0325, 50.5106), "clockwise": True, "kind": "countryside", "calm": 50},
    "jeddah": {"banks": [{"from_m": 2305, "to_m": 2608, "angle_deg": -12}], "title": "Jeddah Corniche Circuit", "length": 6174, "laps": 50, "width": 12, "without": [1121870473, 1257884704, 1257884703, 1359884764, 1359884765], "start": "pits", "pit": [1121870473], "clockwise": False, "kind": "street", "calm": 150, "floor": 2.2, "sea": 0},
    "miami": {"title": "Miami International Autodrome", "length": 5412, "laps": 57, "width": 13, "start": "pits", "clockwise": False, "kind": "street", "calm": 150, "floor": 2.2, "sea": 0},
    "montreal": {"title": "Circuit Gilles Villeneuve", "length": 4361, "laps": 70, "width": 12, "relation": 284595, "clockwise": True, "kind": "countryside", "calm": 110},
    "barcelona": {"title": "Circuit de Barcelona-Catalunya", "length": 4657, "laps": 66, "width": 13, "relation": 284540, "clockwise": True, "kind": "countryside", "calm": 45},
    "spielberg": {"title": "Red Bull Ring", "length": 4326, "laps": 71, "width": 13, "without": [1077423714, 823820476, 289111668], "start": "pits", "pit": [289111668], "clockwise": True, "kind": "countryside", "least": 15},
    "silverstone": {"title": "Silverstone Circuit", "length": 5891, "laps": 52, "width": 14, "without": [227820536, 227820535, 227332439, 169733771, 1588401721, 227820537, 227838385, 227902927], "start": (52.0689, -1.0222), "clockwise": True, "kind": "countryside", "calm": 60},
    "spa": {"title": "Circuit de Spa-Francorchamps", "length": 7004, "laps": 44, "width": 13, "relation": 284560, "clockwise": True, "kind": "countryside"},
    "budapest": {"title": "Hungaroring", "length": 4381, "laps": 70, "width": 13, "start": (47.5789, 19.2486), "clockwise": True, "kind": "countryside"},
    "zandvoort": {"banks": [{"from_m": 722, "to_m": 864, "angle_deg": -19}, {"from_m": 3560, "to_m": 3838, "angle_deg": 18}], "title": "Circuit Zandvoort", "length": 4259, "laps": 72, "width": 12, "relation": 13545573, "clockwise": True, "kind": "countryside", "calm": 30, "sea": 0},
    "monza": {"title": "Autodromo Nazionale Monza", "length": 5793, "laps": 53, "width": 12, "relation": 284565, "clockwise": True, "kind": "countryside", "calm": 50},
    "madrid": {"banks": [{"from_m": 2386, "to_m": 2872, "angle_deg": 13.5}], "title": "Madring", "length": 5416, "laps": 57, "width": 12, "relation": 18813472, "start": (40.4655, -3.6153), "clockwise": True, "kind": "street", "least": 15},
    "baku": {"title": "Baku City Circuit", "length": 6003, "laps": 51, "width": 11, "relation": 11266687, "clockwise": False, "kind": "street", "calm": 60, "sea": -28},
    "singapore": {"title": "Marina Bay Street Circuit", "length": 4927, "laps": 62, "width": 12, "relation": 421263, "clockwise": False, "kind": "street", "calm": 220, "floor": 2.5, "sea": 0},
    "austin": {"title": "Circuit of the Americas", "length": 5513, "laps": 56, "width": 14, "relation": 6537729, "clockwise": False, "kind": "countryside", "least": 16},
    "mexico": {"title": "Autodromo Hermanos Rodriguez", "length": 4304, "laps": 71, "width": 13, "relation": 16251935, "clockwise": True, "kind": "countryside", "calm": 120},
    "interlagos": {"title": "Autodromo Jose Carlos Pace", "length": 4309, "laps": 71, "width": 13, "without": [189535481, 638329117], "start": "pits", "clockwise": False, "kind": "countryside"},
    "las_vegas": {"title": "Las Vegas Strip Circuit", "length": 6201, "laps": 50, "width": 13, "relation": 16696508, "without": [1364789153], "clockwise": False, "kind": "street", "calm": 90},
    "lusail": {"title": "Lusail International Circuit", "length": 5419, "laps": 57, "width": 13, "relation": 21297662, "without": [196193732, 1037707300, 1004121313], "start": "pits", "pit": [196193732], "clockwise": True, "kind": "countryside", "calm": 70},
    "yas_marina": {"title": "Yas Marina Circuit", "length": 5281, "laps": 58, "width": 13, "relation": 11378665, "start": "pits", "clockwise": False, "kind": "countryside", "calm": 120, "floor": 2.2, "sea": 0, "least": 17},
}


class Map:
    def __init__(self, name):
        self.nodes, self.ways, self.relations = {}, {}, {}
        for part in ("race", "full"):
            path = survey.RAW / name / f"{part}.json"
            if not path.exists():
                continue
            for item in json.loads(path.read_text())["elements"]:
                key = item["id"]
                if item["type"] == "node":
                    known = self.nodes.get(key)
                    self.nodes[key] = (item["lon"], item["lat"], item.get("tags") or (known[2] if known else {}))
                elif item["type"] == "way" and "nodes" in item:
                    self.ways[key] = (item["nodes"], item.get("tags") or self.ways.get(key, ((), {}))[1])
                elif item["type"] == "relation":
                    self.relations[key] = ([(m["type"], m["ref"], m["role"]) for m in item["members"]], item.get("tags", {}))


def in_pits(tags, role=""):
    words = " ".join([tags.get("raceway", ""), tags.get("service", ""), role, tags.get("name", "").replace("Pit Straight", "").replace("dos Boxes", "")]).lower()
    return "pit" in words.replace("_", " ").split() or "pit_lane" in words or "box" in words or "pitstraat" in words or "bokszutca" in words


def loop(data, plan, spot):
    unwanted = set(plan.get("without", []))
    if "relation" in plan:
        members = data.relations[plan["relation"]][0]
        keys = [ref for kind, ref, role in members if kind == "way" and ref in data.ways and "pit" not in role and not in_pits(data.ways[ref][1], role)]
    else:
        keys = [key for key, (_, tags) in data.ways.items() if tags.get("highway") == "raceway" and not in_pits(tags) and not any(w in tags.get("name", "") for w in ("Kart", "Stowe Circuit", "Limestone"))]
    keys = [key for key in dict.fromkeys(keys) if key not in unwanted]
    uses = collections.Counter()
    for key in keys:
        refs = data.ways[key][0]
        for i, ref in enumerate(refs):
            uses[ref] += 1 if i in (0, len(refs) - 1) else 2
    pieces = []
    for key in keys:
        refs = data.ways[key][0]
        part = [refs[0]]
        for ref in refs[1:]:
            part.append(ref)
            if uses[ref] != 2 or ref == refs[-1]:
                pieces.append((part, data.ways[key][1].get("oneway") == "yes"))
                part = [ref]
    chains = [(part, [(at, True)]) for at, (part, _) in enumerate(pieces)]
    size_of = lambda part: sum(math.dist(spot(a), spot(b)) for a, b in zip(part, part[1:]))
    while True:
        ends = collections.defaultdict(list)
        for i, (part, _) in enumerate(chains):
            ends[part[0]].append(i)
            ends[part[-1]].append(i)
        dead = {ends[ref][0] for ref in ends if len(ends[ref]) == 1}
        if dead and len(dead) < len(chains):
            chains = [chain for i, chain in enumerate(chains) if i not in dead]
            continue
        pair = next((v for v in ends.values() if len(v) == 2 and v[0] != v[1] and len(chains) > 2), None)
        if pair is None:
            break
        flip = lambda chain: (chain[0][::-1], [(at, not way) for at, way in chain[1][::-1]])
        one, two = chains[pair[0]], chains[pair[1]]
        meet = next(ref for ref in (one[0][0], one[0][-1]) if len(ends[ref]) == 2 and ref in (two[0][0], two[0][-1]))
        one = one if one[0][-1] == meet else flip(one)
        two = two if two[0][0] == meet else flip(two)
        chains = [chain for i, chain in enumerate(chains) if i not in pair] + [(one[0] + two[0][1:], one[1] + two[1])]
    links = collections.defaultdict(list)
    for at, (part, _) in enumerate(chains):
        links[part[0]].append((part[-1], size_of(part), at, True))
        links[part[-1]].append((part[0], size_of(part), at, False))
    best = [plan["length"] * 0.02, None]

    def walk(first, here, used, seen, size, left):
        left[0] -= 1
        if left[0] < 0 or size > plan["length"] * 1.02:
            return
        for there, more, at, forward in links[here]:
            if any(at == u for u, _ in used):
                continue
            if there == first:
                gap = abs(size + more - plan["length"])
                if gap < best[0]:
                    best[:] = [gap, [*used, (at, forward)]]
            elif there not in seen:
                walk(first, there, [*used, (at, forward)], seen | {there}, size + more, left)

    sys.setrecursionlimit(5000)
    for first in sorted(links, key=lambda ref: math.hypot(*spot(ref))):
        walk(first, first, [], {first}, 0.0, [200000])
        if best[1]:
            break
    if best[1] is None:
        raise SystemExit("no closed loop of the right length")
    refs = []
    votes = 0.0
    steps = []
    for at, forward in best[1]:
        chain = chains[at][1]
        steps += chain if forward else [(k, not way) for k, way in chain[::-1]]
    for at, forward in steps:
        part, one_way = pieces[at]
        refs += (part if forward else part[::-1])[:-1]
        votes += (len(part) if forward else -len(part)) if one_way else 0
    points = np.array([spot(ref) for ref in refs])
    x, y = points.T
    turning = np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y)
    backwards = votes < 0 if plan["title"] == "Suzuka Circuit" else (turning < 0) != plan["clockwise"]
    return points[::-1] if backwards else points, best[0]


def relief(name, places):
    count = 2 ** LEVEL
    x = (places[:, 0] + 180) / 360 * count
    y = (1 - np.arcsinh(np.tan(np.radians(places[:, 1]))) / math.pi) / 2 * count
    tiles = {(int(a), int(b)) for a, b in zip(x, y)} | {(int(a + 1 / 256), int(b + 1 / 256)) for a, b in zip(x, y)}

    def load(tile):
        path = survey.fetch(f"https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{LEVEL}/{tile[0]}/{tile[1]}.png", survey.RAW / name / "relief" / f"{tile[0]}_{tile[1]}.png")
        r, g, b = (np.asarray(Image.open(path).convert("RGB"), dtype=float)[..., k] for k in range(3))
        return tile, r * 256 + g + b / 256 - 32768

    with ThreadPoolExecutor(4) as pool:
        heights = dict(pool.map(load, sorted(tiles)))
    px, py = x * 256 - 0.5, y * 256 - 0.5
    i, k = np.floor(px).astype(int), np.floor(py).astype(int)
    u, v = px - i, py - k

    def at(a, b):
        out = np.zeros(len(a))
        for tile in {(p, q) for p, q in zip(a // 256, b // 256)}:
            mine = (a // 256 == tile[0]) & (b // 256 == tile[1])
            sheet = heights.get(tile)
            if sheet is None:
                sheet = heights[tile] = load(tile)[1]
            out[mine] = sheet[b[mine] % 256, a[mine] % 256]
        return out

    return (at(i, k) * (1 - u) + at(i + 1, k) * u) * (1 - v) + (at(i, k + 1) * (1 - u) + at(i + 1, k + 1) * u) * v


def pit_ways(data, plan):
    roles = {ref: role for members, _ in data.relations.values() for kind, ref, role in members if kind == "way"}
    chosen = plan.get("pit") or [key for key, (_, tags) in data.ways.items() if tags.get("highway") in ("raceway", "service") and in_pits(tags, roles.get(key, ""))]
    return [data.ways[key][0] for key in chosen if all(ref in data.nodes for ref in data.ways[key][0])]


def pit_middle(data, plan):
    longest = max((np.array([data.nodes[ref][1::-1] for ref in refs]) for refs in pit_ways(data, plan)), key=lambda path: np.sum(np.linalg.norm(np.diff(path, axis=0), axis=1)))
    steps = np.r_[0, np.cumsum(np.linalg.norm(np.diff(longest, axis=0), axis=1))]
    return tuple(float(np.interp(steps[-1] * 0.5, steps, longest[:, k])) for k in (0, 1))


def dense(points, gap=9.0):
    out = []
    for a, b in zip(points, np.roll(points, -1, axis=0)):
        count = max(int(np.linalg.norm(b - a) / gap), 1)
        out.extend(a + (b - a) * k / count for k in range(count))
    return np.array(out)


def fair(points, stiffness=2.0e4, reach=1.0):
    points = dense(points)
    closed = np.vstack([points, points[:1]])
    passed = np.r_[0, np.cumsum(np.linalg.norm(np.diff(closed, axis=0), axis=1))]
    size = round(passed[-1])
    gap = passed[-1] / size
    at = passed[:-1] / gap
    low, share = at.astype(int) % size, at % 1
    rows = np.arange(len(points))
    pick = sparse.csr_matrix((np.r_[1 - share, share], (np.r_[rows, rows], np.r_[low, (low + 1) % size])), shape=(len(points), size))
    step = sparse.diags([-np.ones(size), np.ones(size - 1), [1.0]], [0, 1, 1 - size], format="csr") / gap
    stiff = stiffness * (step @ step @ step).T @ (step @ step @ step)
    weight = np.ones(len(points))
    for _ in range(12):
        held = pick.T @ sparse.diags(weight)
        line = sparse_solve((stiff + held @ pick).tocsc(), held @ points)
        away = np.linalg.norm(pick @ line - points, axis=1)
        if away.max() < reach:
            break
        weight *= np.where(away > reach * 0.9, 2.5, 1.0)
    return survey.resample(line, 1.0), float(away.max())


def rounder(line, least):
    for _ in range(60):
        turn = np.abs(bends(line, 4))
        if turn.max() < 1 / least:
            break
        share = np.clip(survey.soften((turn > 1 / (least * 1.1)).astype(float), 5.0) * 3, 0, 1)[:, None]
        line = line * (1 - share) + survey.soften(line, 3.0) * share
    return survey.resample(line, 1.0)


def roomy(line, plan):
    room = plan["width"] + 5.5
    line = rounder(line, plan.get("least", 10.5))
    for _ in range(80):
        size = len(line)
        push = np.zeros_like(line)
        for i in range(size):
            others = (i + np.arange(60, size - 60)) % size
            away = line[i] - line[others]
            gap = np.linalg.norm(away, axis=1)
            k = int(np.argmin(gap))
            if gap[k] < room:
                ahead = line[(others[k] + 3) % size] - line[others[k] - 3]
                here = line[(i + 3) % size] - line[i - 3]
                slant = abs(np.dot(ahead, here)) / (np.linalg.norm(ahead) * np.linalg.norm(here))
                if slant > 0.8 or plan["title"] != "Suzuka Circuit":
                    push[i] = away[k] / max(gap[k], 0.1) * (room - gap[k]) * 0.5
        if not push.any():
            break
        line = rounder(survey.resample(line + survey.soften(push, 6.0) * 1.3, 1.0), plan.get("least", 10.5))
    return line


def survey_circuit(name):
    plan = CIRCUITS[name]
    data = Map(name)
    start = plan.get("start")
    if "relation" in plan:
        for kind, ref, role in data.relations[plan["relation"]][0]:
            if kind == "node" and role in ("start", "start-finish") and ref in data.nodes:
                start = data.nodes[ref][1::-1]
    if start == "pits":
        start = pit_middle(data, plan)
    plane = survey.Plane(start[1], start[0])
    spot = lambda ref: tuple(plane.put(*data.nodes[ref][:2]))
    points, off = loop(data, plan, spot)
    line, away = fair(np.asarray(points, float))
    line = roomy(line, plan)
    first = int(np.argmin(np.linalg.norm(line, axis=1)))
    print(name, "start is", round(float(np.linalg.norm(line[first])), 1), "m off the road, bent", round(away, 1), "m, length", len(line), "official", plan["length"])
    line = np.roll(line, -first, axis=0)
    return plan, data, plane, spot, line


def project(line, points):
    ahead = np.roll(line, -2, axis=0) - np.roll(line, 2, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1)[:, None]
    out = []
    for p in points:
        at = int(np.argmin(np.linalg.norm(line - p, axis=1)))
        away = p - line[at]
        out.append((at, float(away[0] * ahead[at][1] - away[1] * ahead[at][0])))
    return np.array(out)


def bends(line, spread=6):
    a, b, c = np.roll(line, spread, axis=0), line, np.roll(line, -spread, axis=0)
    u, v = b - a, c - b
    cross = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
    return -2 * cross / (np.linalg.norm(u, axis=1) * np.linalg.norm(v, axis=1) * np.linalg.norm(c - a, axis=1))


def pits(data, plan, spot, line):
    size = len(line)
    near = []
    for refs in pit_ways(data, plan):
        path = np.array([spot(ref) for ref in refs])
        marks = project(line, survey.resample(np.vstack([path, path[::-1]]), 5.0) if len(path) > 1 else path)
        for at, d in marks:
            at = at - size if at > size / 2 else at
            if abs(at) < 700 and 6 < abs(d) < 70:
                near.append((at, d))
    if not near:
        return None
    near = np.array(near)
    side = 1 if np.sum(near[:, 1] > 0) > len(near) / 2 else 0
    mine = near[(near[:, 1] > 0) == (side == 1)][:, 0]
    low, high = float(mine.min()), float(mine.max())
    sign = 1 if side else -1
    turn = bends(line, 10) * sign
    good = lambda s: turn[int(s) % size] < 1 / 75 and turn[int(s) % size] > -1 / 60
    room = 0
    a = b = 0
    while a > low - 60 and good(a - 1):
        a -= 1
    while b < high + 60 and good(b + 1):
        b += 1
    low, high = a, b
    need = GARAGES * GARAGE + 40
    if high - low < need:
        spare = need - (high - low)
        low, high = low - spare / 2, high + spare / 2
    middle = float(np.clip(np.median(mine), low + need / 2, high - need / 2))
    return {
        "side": "right" if side else "left", "from_m": round(low), "to_m": round(high), "building_at_m": round(middle - GARAGES * GARAGE / 2),
        "garages": GARAGES, "lane_speed_kph": 60 if size < 3500 else 80,
    }


def grandstands(data, spot, line, pit, width):
    size = len(line)
    shapes = []
    for key, (refs, tags) in data.ways.items():
        if tags.get("building") in ("grandstand", "stadium") or tags.get("leisure") == "bleachers" or tags.get("amenity") == "grandstand" or tags.get("man_made") == "grandstand":
            if len(refs) > 3 and all(ref in data.nodes for ref in refs):
                shapes.append(np.array([spot(ref) for ref in refs]))
    for members, tags in data.relations.values():
        if tags.get("building") == "grandstand":
            for kind, ref, role in members:
                if kind == "way" and role == "outer" and ref in data.ways and all(n in data.nodes for n in data.ways[ref][0]):
                    shapes.append(np.array([spot(n) for n in data.ways[ref][0]]))
    found = []
    for shape in shapes:
        marks = project(line, survey.resample(shape[:-1], 3.0))
        if np.min(np.abs(marks[:, 1])) > STAND_REACH or len(marks) < 6:
            continue
        side = 1 if np.median(marks[:, 1]) > 0 else 0
        anchor = marks[np.argmin(np.abs(marks[:, 1])), 0]
        along = (marks[:, 0] - anchor + size / 2) % size - size / 2
        close = np.abs(marks[:, 1]) < np.min(np.abs(marks[:, 1])) + 45
        a, b = float(along[close].min()), float(along[close].max())
        deep = float(np.percentile(np.abs(marks[close, 1]), 92) - np.percentile(np.abs(marks[close, 1]), 8))
        if b - a >= 18 and b - a < 500:
            found.append({"at": anchor + a, "long": b - a, "side": side, "rows": int(np.clip(deep / 0.82, 6, 26))})
    found.sort(key=lambda f: -f["long"] * f["rows"])
    kept = []
    taken = [np.zeros(size, bool), np.zeros(size, bool)]
    if pit:
        taken[pit["side"] == "right"][np.arange(pit["from_m"] - 25, pit["to_m"] + 25) % size] = True
    turn = bends(line, 10)
    for stand in found:
        span = np.arange(round(stand["at"]), round(stand["at"] + stand["long"]))
        sign = 1 if stand["side"] else -1
        free = ~taken[stand["side"]][span % size] & (turn[span % size] * sign < 1 / 90)
        runs, first = [], None
        for i, ok in enumerate([*free, False]):
            if ok and first is None:
                first = i
            if not ok and first is not None:
                runs.append((i - first, first))
                first = None
        for long, at in sorted(runs, reverse=True)[:2]:
            if long < 24 or len(kept) >= 26:
                continue
            taken[stand["side"]][np.arange(span[at] - 12, span[at] + long + 12) % size] = True
            kept.append({"at_m": int(span[at] % size), "length_m": int(long // 6 * 6), "gap_m": 6.0, "rows": stand["rows"], "side": "right" if stand["side"] else "left"})
    return sorted(kept, key=lambda s: s["at_m"])


def crossing(data, spot, line):
    size = len(line)
    best = (math.inf, 0, 0)
    for i in range(size - 60):
        gap = np.linalg.norm(line[i + 60:min(size, i + size - 60)] - line[i], axis=1)
        k = int(np.argmin(gap))
        best = min(best, (float(gap[k]), i, i + 60 + k))
    gap, first, second = best
    if gap > 1.5:
        raise SystemExit("the road never crosses itself")
    heading = lambda at: (line[(at + 2) % size] - line[at - 2]) / np.linalg.norm(line[(at + 2) % size] - line[at - 2])
    found = []
    for refs, tags in data.ways.values():
        if tags.get("highway") != "raceway" or tags.get("bridge", "no") == "no" or int(tags.get("layer", 1)) < 1:
            continue
        a, b = (np.array(spot(ref)) for ref in (refs[0], refs[-1]))
        away = np.linalg.norm((a + b) / 2 - line[first])
        if away < 40:
            along = (b - a) / np.linalg.norm(b - a)
            found.append((float(away), [abs(float(np.dot(along, heading(at)))) for at in (first, second)]))
    if not found:
        raise SystemExit("the map has no bridge at the crossing")
    likeness = min(found)[1]
    if abs(likeness[0] - likeness[1]) < 0.2:
        raise SystemExit("the map does not say which road is on the bridge")
    return (second, first) if likeness[0] > likeness[1] else (first, second)


def separate(height, lower, upper, gap):
    size = len(height)
    middle = (height[lower] + height[upper]) / 2
    out = height.copy()
    for at, level, reach, trend in ((lower, middle - gap / 2, DIP, 100), (upper, middle + gap / 2, RISE, 150)):
        away = (np.arange(size) - at + size / 2) % size - size / 2
        slope = (height[(at + trend) % size] - height[at - trend]) / (2 * trend)
        share = 1 - np.clip((np.abs(away) - LEVEL_DECK) / (reach - LEVEL_DECK), 0, 1)
        share = share ** 3 * (share * (share * 6 - 15) + 10)
        out += share * (level + slope * away - height)
    return out


def datum(plan, height):
    return plan["sea"] if "sea" in plan else round(float(np.min(height))) - 12


def main(name):
    plan, data, plane, spot, line = survey_circuit(name)
    height = relief(name, plane.back(line))
    height = survey.soften(height, plan.get("calm", 32.0))
    height = np.maximum(height - datum(plan, height), plan.get("floor", -1e9))
    if "overpass" in plan:
        lower, upper = crossing(data, spot, line)
        height = separate(height, lower, upper, plan["overpass"])
        print("  road at", upper, "m crosses over the road at", lower, "m")
    marks = survey.resample(np.c_[line, height], survey.MARK_GAP)
    target = survey.ROOT / "data" / "tracks" / f"{name}.json"
    kept = json.loads(target.read_text()) if target.exists() else {}
    pit = pits(data, plan, spot, line)
    stands = grandstands(data, spot, line, pit, plan["width"])
    slope = np.abs(np.diff(marks[:, 2])) / survey.MARK_GAP
    course = {
        "schema_version": 1, "id": name, "name": plan["title"], "type": "street" if plan["kind"] == "street" else "permanent",
        "width_m": plan["width"], "race_laps": plan["laps"], "official_m": plan["length"], "sector_count": 3, "path": "PATH",
        **({"banks": plan["banks"]} if "banks" in plan else {}),
        "surroundings": {"kind": plan["kind"], **{key: kept["surroundings"][key] for key in ("runoff", "dry", "watered") if key in kept.get("surroundings", {})}, "stands": "STANDS", "screens": kept.get("surroundings", {}).get("screens", []), "gantries_m": kept.get("surroundings", {}).get("gantries_m", [])},
        "pit": {**pit, **({"house": kept["pit"]["house"]} if "house" in (kept.get("pit") or {}) else {})} if pit else pit,
    }
    path = [[round(float(v), 2) for v in mark] for mark in marks]
    rows = ",\n".join("    " + ", ".join(json.dumps(m) for m in path[i:i + 6]) for i in range(0, len(path), 6))
    seats = ",\n".join("      " + json.dumps(stand) for stand in stands)
    text = json.dumps(course, indent=2, ensure_ascii=False).replace('"PATH"', "[\n" + rows + "\n  ]").replace('"STANDS"', "[\n" + seats + "\n    ]" if stands else "[]")
    target.write_text(text + "\n")
    print("  height", round(height.min(), 1), round(height.max(), 1), "steepest", round(slope.max() * 100, 1), "%, pit", pit and (pit["side"], pit["from_m"], pit["to_m"]), "stands", len(stands), sum(s["length_m"] for s in stands))


if __name__ == "__main__":
    for each in sys.argv[1:]:
        main(each)
