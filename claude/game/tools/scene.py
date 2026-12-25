#!/usr/bin/env python3
import json
import sys

import numpy as np
import shapely
import shapely.ops
import scipy.ndimage

import circuits
import survey
from city import BALCONIES, GLASS, HALL, HALLS, OLD, STOREY, chance, lakes, number, outline, polygons, ribbon, sea_shapes

REACH = 1300.0
ROOM = 47.0
NEAR_STEP = 40.0
FAR_STEP = 200.0
FAR_REACH = 7000.0
PADDOCK = (6.0, 66.0)
MOST = 1800
SKIPPED = ("grandstand", "stadium", "roof", "construction", "ruins", "tent", "bleachers", "bridge", "container", "no")
HOMES = ("house", "residential", "detached", "terrace", "semidetached_house", "farm", "bungalow", "apartments", "hut", "cabin")
WOODS = ("wood", "forest")
COASTS = {"yas_marina": (54.595, 24.46, 54.615, 24.485), "zandvoort": None}
CENTRES = {"montreal": {"centre": (-73.580, 45.493, -73.550, 45.508)}, "melbourne": {"centre": (144.950, -37.830, 144.975, -37.805)}, "interlagos": {"a": (-46.715, -23.690, -46.690, -23.675), "b": (-46.710, -23.655, -46.685, -23.640)}}
TOWER = {"interlagos": 28.0}
HEIGHTS = {"montreal": {"Biosphère": 62}}


def rings(shape, keep):
    return {"outer": outline(shape, keep), "holes": [outline(shapely.Polygon(h), keep) for h in shape.interiors if shapely.Polygon(h).area > 200]}


def shapes_of(ways, relations, place, test):
    found = []
    for refs, tags in ways.values():
        if test(tags) and len(refs) > 3 and refs[0] == refs[-1] and all(n in place for n in refs):
            found.append((shapely.Polygon([place[n] for n in refs]).buffer(0), tags))
    for members, tags in relations.values():
        if test(tags):
            parts = {role: [shapely.LineString([place[n] for n in ways[ref][0]]) for kind, ref, r in members if kind == "way" and (r or "outer") == role and ref in ways and len(ways[ref][0]) > 1 and all(n in place for n in ways[ref][0])] for role in ("outer", "inner")}
            outer, inner = (shapely.unary_union(list(shapely.ops.polygonize(shapely.unary_union(lines)))) if lines else shapely.Polygon() for lines in (parts["outer"], parts["inner"]))
            found.append((outer.difference(inner).buffer(0), tags))
    return found


def grid_of(low, high, step):
    columns, rows = (int((b - a) / step) + 1 for a, b in zip(low, high))
    return columns, np.array([[low[0] + i * step, low[1] + k * step] for k in range(rows) for i in range(columns)])


def land(name, plan, plane, course, low, high):
    path = survey.resample(np.array(course["path"]), 4.0)
    rough = circuits.survey_circuit(name)[4]
    base = circuits.datum(plan, survey.soften(circuits.relief(name, plane.back(rough)), plan.get("calm", 32.0)))
    columns, places = grid_of(low, high, NEAR_STEP)
    height = circuits.relief(name, plane.back(places)) - base
    height = scipy.ndimage.gaussian_filter(height.reshape(-1, columns), 0.8).ravel()
    for part in np.array_split(np.arange(len(places)), max(1, len(places) // 3000)):
        away = np.linalg.norm(places[part][:, None] - path[None, :, :2], axis=2)
        weight = 1 / (away + 1.0) ** 4
        road = (weight @ path[:, 2]) / weight.sum(axis=1)
        share = np.clip((away.min(axis=1) - 40) / 200, 0, 1)
        share = share * share * (3 - 2 * share)
        height[part] = road * (1 - share) + height[part] * share
    wide, spots = grid_of((-FAR_REACH, -FAR_REACH), (FAR_REACH, FAR_REACH), FAR_STEP)
    distant = circuits.relief(name, plane.back(spots)) - base
    pack = lambda west, south, step, count, values: {"west": round(float(west), 2), "south": round(float(south), 2), "step": step, "columns": count, "heights": [round(float(v), 1) for v in values]}
    return pack(low[0], low[1], NEAR_STEP, columns, height), pack(-FAR_REACH, -FAR_REACH, FAR_STEP, wide, distant)


def style(tags, tall, area, spot):
    kind = tags["building"]
    if kind in HALLS or kind in ("barn", "farm_auxiliary", "shed", "service", "manufacture", "commercial") and tall < 15 or area > 1500 and tall < 16:
        return HALL
    if kind in ("office", "commercial", "hotel") and tall > 12 or tall > 44:
        return GLASS
    return OLD if kind in HOMES and tall < 20 or chance(spot) < 0.6 and tall < 16 else BALCONIES


def skyline(name, plane, frame):
    if name not in CENTRES:
        return []
    nodes, ways, relations = {}, {}, {}
    for part, box in CENTRES[name].items():
        for known, found in zip((nodes, ways, relations), survey.read_map(f"{name}_{part}", box)):
            known.update(found)
    place = {key: tuple(plane.put(*node[:2])) for key, node in nodes.items()}
    towers, seen = [], []
    known = lambda tags: number(tags.get("height")) or (number(tags.get("building:levels")) or 0) * STOREY
    shapes = shapes_of(ways, relations, place, lambda tags: ("building" in tags or "building:part" in tags) and known(tags) > TOWER.get(name, 55.0))
    for shape, tags in sorted(shapes, key=lambda item: -known(item[1])):
        for part in polygons(shape):
            part = shapely.Polygon(part.exterior).simplify(2.0)
            if part.is_empty or not part.is_valid or part.area < 150 or part.intersects(frame) or any(part.intersection(other).area > 0.3 * part.area for other in seen):
                continue
            seen.append(part)
            towers.append({"ring": outline(part, 0.0), "tall": round(float(known(tags)), 1), "look": GLASS})
    return towers


def main(name):
    course = json.loads((survey.ROOT / "data" / "tracks" / f"{name}.json").read_text())
    plan, data, plane, _, _ = circuits.survey_circuit(name)
    place = {key: tuple(plane.put(*node[:2])) for key, node in data.nodes.items()}
    line = survey.resample(np.array(course["path"])[:, :2], 1.0)
    track = shapely.LinearRing(line)
    low, high = line.min(axis=0) - REACH, line.max(axis=0) + REACH
    frame = shapely.box(*low, *high)
    ahead = np.roll(line, -4, axis=0) - np.roll(line, 4, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1)[:, None]
    right = np.c_[ahead[:, 1], -ahead[:, 0]]

    def strip(first, last, side, near, far):
        span = np.arange(round(first), round(last)) % len(line)
        sign = 1 if side == "right" else -1
        return ribbon(*(line[span] + right[span] * sign * d for d in (near, far)))

    pit = course["pit"]
    seats = [strip(s["at_m"] - 2, s["at_m"] + s["length_m"] + 2, s["side"], 6.0, 24.0 + s["gap_m"] + s["rows"] * 0.82) for s in course["surroundings"].get("stands", [])]
    keep_off = shapely.unary_union([track.buffer(ROOM), strip(pit["from_m"] - 30, pit["to_m"] + 30, pit["side"], *PADDOCK), *seats])

    wet = lakes(data.ways, data.relations, place, frame)
    if name in COASTS:
        known = COASTS[name]
        seen = shapely.box(*plane.put(*known[:2]), *plane.put(*known[2:])).intersection(frame) if known else frame
        wet = [*wet, *sea_shapes(data.ways, place, seen)]
    water = shapely.unary_union(wet).buffer(0).difference(track.buffer(ROOM + 3)).buffer(-1.5).buffer(1.5)
    water = [part.simplify(1.2) for part in polygons(water) if part.area > 500]
    dry = frame.difference(shapely.unary_union(water).buffer(3.0)) if water else frame

    woods = shapely.unary_union([shape for shape, _ in shapes_of(data.ways, data.relations, place, lambda t: t.get("natural") == "wood" or t.get("landuse") == "forest")]).intersection(dry).buffer(0)
    woods = [part.simplify(3.0) for part in polygons(woods) if part.area > 600]

    found = []
    for shape, tags in shapes_of(data.ways, data.relations, place, lambda t: "building" in t and t["building"] not in SKIPPED and t.get("leisure") not in ("stadium", "bleachers")):
        body = shape.intersection(dry).difference(keep_off)
        for part in polygons(body.buffer(-0.3).buffer(0.3, join_style="mitre")):
            part = shapely.Polygon(part.exterior).simplify(0.8)
            if part.is_empty or not part.is_valid or part.area < 28 or part.area < 0.5 * shape.area:
                continue
            spot = part.representative_point().coords[0]
            away = part.distance(track)
            tall = HEIGHTS.get(name, {}).get(tags.get("name")) or number(tags.get("height"))
            if not tall:
                levels = number(tags.get("building:levels"))
                big = part.area > 1200
                guess = 1 + (chance(spot) > 0.4) if tags["building"] in HOMES or part.area < 220 else 2 + round(chance(spot) * 2)
                tall = (levels or (2.4 if big else guess)) * STOREY + 0.8
            if away > REACH - 100 or tall < 24 and part.area < np.interp(away, [100, 250, 500, 900], [28, 60, 200, 700]):
                continue
            found.append((part.area ** 0.5 * tall ** 0.5 / (away + 60), part, {"ring": outline(part, 0.0), "tall": round(float(tall), 1), "look": style(tags, tall, part.area, spot)}))
    found.sort(key=lambda item: -item[0])
    kept, tree = [], []
    for _, part, block in found:
        if len(kept) == MOST:
            break
        if tree and any(part.intersection(tree[k]).area > 2 for k in shapely.STRtree(tree).query(part)):
            continue
        kept.append(block)
        tree.append(part)
    trees = [[round(v, 1) for v in place[key]] for key, node in data.nodes.items() if node[2].get("natural") == "tree"]
    trees = [spot for spot in trees if 8 < track.distance(shapely.Point(spot)) < 500]
    ground, far = land(name, plan, plane, course, low, high)
    scene = {
        "lakes": [rings(part, 0.0) for part in water],
        "woods": [rings(part, 0.0) for part in woods],
        "trees": trees[:4000],
        "buildings": kept,
        "skyline": skyline(name, plane, frame),
        "ground": ground,
        "far": far,
    }
    target = survey.ROOT / "data" / "scenes" / f"{name}.json"
    target.parent.mkdir(exist_ok=True)
    line_of = lambda value: json.dumps(value, separators=(",", ":"))
    body = ",\n".join(f'"{key}": ' + ("[\n" + ",\n".join(map(line_of, value)) + "\n]" if isinstance(value, list) else line_of(value)) for key, value in scene.items())
    target.write_text("{\n" + body + "\n}\n")
    print(name, "buildings", len(kept), "of", len(found), "lakes", len(water), round(sum(p.area for p in water)), "woods", len(woods), round(sum(p.area for p in woods)), "trees", len(trees), "size", target.stat().st_size)


for name in sys.argv[1:]:
    main(name)
