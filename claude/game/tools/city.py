#!/usr/bin/env python3
import gzip
import json
import math
import pathlib
import re
import sys

import numpy as np
import shapely
import shapely.ops
from concurrent.futures import ThreadPoolExecutor

import scipy.ndimage

import circuits
import survey

STEP = 10.0
FAR_STEP = 100.0
FAR_REACH = 7000.0
STOREY = 3.1
ROAD_ROOM = 9.4
SHORE_ROOM = 8.2
PIT_ROOM = (6.0, 41.5)
MARGIN = 420.0
BEHIND = 60.0
OLD, BALCONIES, GLASS, HALL = range(4)
HALLS = ("retail", "industrial", "warehouse", "exhibition_center", "exhibition_centre", "parking", "garage", "garages", "stadium", "supermarket", "sports_hall", "convention_centre", "hangar", "train_station", "transportation", "casino")
TOWNS = {
    "baku": {"green": 0.35, "flag": "azerbaijan", "storeys": 5, "most": 16, "old": 0.80, "avenue": "tree", "sea": True},
    "las_vegas": {"green": 0.0, "flag": "united_states", "storeys": 3, "most": 30, "old": 0.10, "avenue": "palm", "sea": False},
    "singapore": {"green": 0.85, "flag": "singapore", "storeys": 8, "most": 30, "old": 0.15, "avenue": "tree", "sea": True},
    "jeddah": {"green": 0.05, "flag": "saudi_arabia", "storeys": 3, "most": 8, "old": 0.05, "avenue": "palm", "sea": True, "without": ("Diamond Tower", "Sail Tower")},
    "madrid": {"green": 0.3, "flag": "spain", "storeys": 4, "most": 12, "old": 0.05, "avenue": "tree", "sea": False},
    "miami": {"green": 0.8, "flag": "united_states", "storeys": 1, "most": 5, "old": 0.75, "avenue": "palm", "sea": False},
}
LANDMARKS = {
    "baku": [
        {"kind": "flame", "ring_of": "Tower 1", "tall": 182}, {"kind": "flame", "ring_of": "Tower 3", "tall": 161}, {"kind": "flame", "ring_of": "Tower 2", "tall": 165},
        {"kind": "keep", "ring_of": "Q\u0131z Qalas\u0131", "tall": 29.5, "size": 8.2},
        {"kind": "rampart", "from_m": 2470, "to_m": 3120, "side": "left", "tall": 8.0},
    ],
    "las_vegas": [
        {"kind": "sphere", "ring_of": "Sphere", "size": 78.5, "tall": 112},
        {"kind": "lattice", "ring_of": "Eiffel Tower", "tall": 165, "turn": 45},
        {"kind": "wheel", "at": [-559, 920], "size": 79, "tall": 167, "turn": 5},
    ],
    "singapore": [
        {"kind": "wheel", "at": [-123, -254], "size": 75, "tall": 165, "turn": 52},
        {"kind": "deck", "ring_of": "SkyPark", "tall": 207},
        {"kind": "leaning", "at": [-457, -970], "size": 36, "tall": 194, "turn": 45},
        {"kind": "leaning", "at": [-391, -898], "size": 36, "tall": 194, "turn": 27},
        {"kind": "leaning", "at": [-375, -796], "size": 36, "tall": 194, "turn": 9},
    ],
    "miami": [{"kind": "stadium", "ring_of": "Hard Rock Stadium", "size": 122, "tall": 46, "turn": 0}],
}
REPLACED = {"singapore": ("Marina Bay Sands Tower 1", "Marina Bay Sands Tower 2", "Marina Bay Sands Tower 3", "Singapore Flyer")}
RELIEF = "https://s3.amazonaws.com/elevation-tiles-prod/skadi/N43/N43E007.hgt.gz"


def number(text):
    found = re.match(r"\s*([\d.]+)", text or "")
    if found:
        return float(found.group(1))
    return 1.0 if (text or "").strip().upper() == "RDC" else None


def pick(raster, places, per_degree):
    x = (places[:, 0] - 7) * per_degree
    y = (44 - places[:, 1]) * per_degree
    i, k = np.floor(x).astype(int), np.floor(y).astype(int)
    u, v = x - i, y - k
    at = lambda a, b: raster[np.clip(b, 0, raster.shape[0] - 1), np.clip(a, 0, raster.shape[1] - 1)]
    return (at(i, k) * (1 - u) + at(i + 1, k) * u) * (1 - v) + (at(i, k + 1) * (1 - u) + at(i + 1, k + 1) * u) * v


def chance(spot):
    return math.sin(spot[0] * 12.9898 + spot[1] * 78.233) * 43758.5453 % 1.0


def ring(points, keep=0.25):
    line = shapely.LineString(points).simplify(keep)
    return [[round(x, 2), round(y, 2)] for x, y in line.coords]


def polygons(shape):
    if shape.is_empty:
        return []
    parts = shape.geoms if hasattr(shape, "geoms") else [shape]
    return [part for part in parts if part.geom_type == "Polygon"]


def outline(polygon, keep=0.25):
    whole = shapely.geometry.polygon.orient(polygon.simplify(keep), 1.0)
    return ring(whole.exterior.coords[:-1], 0.0) if len(whole.exterior.coords) > 3 else []


def sea_shapes(ways, place, frame):
    coast = []
    for nodes, tags in ways.values():
        if tags.get("natural") == "coastline" and all(n in place for n in nodes):
            coast.append(shapely.LineString([place[n] for n in nodes]))
    lines = shapely.ops.linemerge(coast)
    faces = list(shapely.ops.polygonize(shapely.unary_union([frame.exterior, lines.intersection(frame)])))
    sea = []
    for face in faces:
        votes = 0.0
        for line in coast:
            for a, b in zip(line.coords, line.coords[1:]):
                span = math.dist(a, b)
                if span < 0.5:
                    continue
                middle = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
                normal = ((b[1] - a[1]) / span, -(b[0] - a[0]) / span)
                for sign in (1, -1):
                    if face.contains(shapely.Point(middle[0] + normal[0] * sign * 0.2, middle[1] + normal[1] * sign * 0.2)):
                        votes += sign * span
        if votes > 0:
            sea.append(face)
    return sea


def ribbon(near, far):
    return shapely.unary_union([shapely.MultiPoint([*near[i:i + 7], *far[i:i + 7]]).convex_hull for i in range(0, len(near) - 1, 6)])


def tidy(shape):
    return shapely.Polygon(shape.exterior, [h for h in shape.interiors if shapely.Polygon(h).area > 60]).simplify(0.8)


def lakes(ways, relations, place, frame):
    found = []
    wet = lambda tags: tags.get("natural") == "water" or tags.get("waterway") == "riverbank"
    for refs, tags in ways.values():
        if wet(tags) and len(refs) > 3 and refs[0] == refs[-1] and all(n in place for n in refs):
            found.append(shapely.Polygon([place[n] for n in refs]).buffer(0))
    for members, tags in relations.values():
        if wet(tags):
            edges = {role: [shapely.LineString([place[n] for n in ways[ref][0]]) for kind, ref, r in members if kind == "way" and (r or "outer") == role and ref in ways and len(ways[ref][0]) > 1 and all(n in place for n in ways[ref][0])] for role in ("outer", "inner")}
            outer, inner = (shapely.unary_union(list(shapely.ops.polygonize(shapely.ops.linemerge(lines) if len(lines) > 1 else lines))) for lines in (edges["outer"], edges["inner"]))
            found.append(outer.difference(inner).buffer(0))
    return [tidy(part) for shape in polygons(shapely.unary_union(found).intersection(frame)) for part in polygons(shape.buffer(0)) if part.area > 60]


def level(name, plan, plane, course):
    path = survey.resample(np.array(course["path"]), 4.0)
    rough = circuits.survey_circuit(name)[4]
    base = circuits.datum(plan, survey.soften(circuits.relief(name, plane.back(rough)), plan.get("calm", 32.0)))
    lowest = 1.3 if TOWNS[name]["sea"] else 4.0

    def near(places, columns, step):
        land = circuits.relief(name, plane.back(places)) - base
        land = scipy.ndimage.gaussian_filter(land.reshape(-1, columns), BEHIND / step).ravel()
        out = np.empty(len(places))
        for part in np.array_split(np.arange(len(places)), max(1, len(places) // 4000)):
            away = np.linalg.norm(places[part][:, None] - path[None, :, :2], axis=2)
            weight = 1 / (away + 1.0) ** 4
            road = (weight @ path[:, 2]) / weight.sum(axis=1)
            share = np.clip((away.min(axis=1) - 40) / 220, 0, 1)
            share = share * share * (3 - 2 * share)
            out[part] = road * (1 - share) + land[part] * share
        return np.maximum(out, lowest)

    def far(places):
        land = circuits.relief(name, plane.back(places)) - base
        return land if TOWNS[name]["sea"] else np.maximum(land, lowest)

    return near, far


def look(town, tags, tall, area, chance):
    kind = tags["building"]
    if tall < 32 and (kind in HALLS or tags.get("amenity") in ("parking", "exhibition_centre", "conference_centre") or (area > 5000 and tall < 24)):
        return HALL
    if kind in ("office", "commercial", "hotel") and tall > 14 or tall > 44 and chance < 0.72:
        return GLASS
    return OLD if tall < 34 and chance < town["old"] else BALCONIES


def main(name):
    course = json.loads((survey.ROOT / "data" / "tracks" / f"{name}.json").read_text())
    town = TOWNS.get(name)
    if town:
        plan, data, plane, _, _ = circuits.survey_circuit(name)
        nodes, ways, relations = data.nodes, data.ways, data.relations
        line = survey.resample(np.array(course["path"])[:, :2], 1.0)
        (west, south), (east, north) = line.min(axis=0) - MARGIN, line.max(axis=0) + MARGIN
        step, most = 20.0, town["most"]
    else:
        plan, plane, (nodes, ways, relations), members, line, height, _, _ = survey.trace(name)
        west, south = plane.put(plan["box"][0], plan["box"][1])
        east, north = plane.put(plan["box"][2], plan["box"][3])
        step, most = STEP, 13
    place = {key: tuple(plane.put(*node[:2])) for key, node in nodes.items()}
    frame = shapely.box(west, south, east, north)
    columns, rows = int((east - west) / step) + 1, int((north - south) / step) + 1
    grid = np.array([[west + i * step, south + k * step] for k in range(rows) for i in range(columns)])
    if town:
        near_land, far_land = level(name, plan, plane, course)
        ground = near_land(grid, columns, step).reshape(rows, columns)
    else:
        relief = np.frombuffer(gzip.open(survey.fetch(RELIEF, survey.RAW / name / "N43E007.hgt.gz")).read(), ">i2").reshape(3601, 3601).astype(float)
        far_land = lambda places: pick(relief, plane.back(places), 3600)
        cuts = np.array_split(np.arange(len(grid)), 16)
        with ThreadPoolExecutor(4) as pool:
            parts = pool.map(lambda job: survey.ign_heights(plane.back(grid[job[1]]), survey.RAW / name / f"ground_{job[0]}.json"), enumerate(cuts))
            ground = np.concatenate(list(parts))
        ground = np.where(ground < -50, 0, ground).reshape(rows, columns)

    def bare(points):
        x = np.clip((points[:, 0] - west) / step, 0, columns - 1.001)
        y = np.clip((points[:, 1] - south) / step, 0, rows - 1.001)
        i, k = x.astype(int), y.astype(int)
        u, v = x - i, y - k
        return (ground[k, i] * (1 - u) + ground[k, i + 1] * u) * (1 - v) + (ground[k + 1, i] * (1 - u) + ground[k + 1, i + 1] * u) * v

    track = shapely.LinearRing(line)
    waters = lakes(ways, relations, place, frame) if town else []
    faces = sea_shapes(ways, place, frame) if not town or town["sea"] else []
    if town and town["sea"]:
        wide = [w for w in waters if w.area > 3000]
        waters = [w for w in waters if w.area <= 3000]
        faces = [tidy(part) for part in polygons(shapely.unary_union([*faces, *wide]).buffer(0)) if part.area > 1500]
    room = course["width_m"] / 2 + 3.4 if town else ROAD_ROOM
    sea = [part for face in faces for part in polygons(face.difference(track.buffer(SHORE_ROOM + (4.0 if town else 0.0)))) if part.area > 400]
    land = frame.difference(shapely.unary_union(sea)).buffer(0)
    keep_off = track.buffer(room)
    pit = course["pit"]
    if pit:
        ramp = 30 if town else 0
        span = np.arange(round(pit["from_m"]) - ramp, round(pit["to_m"]) + ramp)
        ahead = np.roll(line, -4, axis=0) - np.roll(line, 4, axis=0)
        ahead /= np.linalg.norm(ahead, axis=1)[:, None]
        right = np.c_[ahead[:, 1], -ahead[:, 0]]
        near, far = (line[span % len(line)] + right[span % len(line)] * (d if pit["side"] == "right" else -d) for d in PIT_ROOM)
        keep_off = keep_off.union(ribbon(near, far))
    for stand in course["surroundings"].get("stands", []):
        ahead = np.roll(line, -4, axis=0) - np.roll(line, 4, axis=0)
        ahead /= np.linalg.norm(ahead, axis=1)[:, None]
        sign = 1 if stand["side"] == "right" else -1
        aside = np.c_[ahead[:, 1], -ahead[:, 0]] * sign
        span = np.arange(round(stand["at_m"]) - 2, round(stand["at_m"] + stand["length_m"]) + 2)
        near, far = (line[span % len(line)] + aside[span % len(line)] * d for d in (6.0, 14.0 + stand["gap_m"] + stand["rows"] * 0.82))
        keep_off = keep_off.union(ribbon(near, far))
    tunnel = course["surroundings"].get("tunnel")
    lid = shapely.LineString(line[int(tunnel["from_m"]) + 3:int(tunnel["to_m"]) - 3]).buffer(ROAD_ROOM) if tunnel else shapely.Polygon()

    shapes = []
    for key, (members_, tags) in relations.items():
        if "building" in tags and tags.get("type") == "multipolygon":
            for kind, ref, role in members_:
                if kind == "way" and role == "outer" and ref in ways:
                    shapes.append((ways[ref][0], {**ways[ref][1], **tags}))
    shapes += [(refs, tags) for refs, tags in ways.values() if "building" in tags]
    known = []
    for refs, tags in shapes:
        levels = number(tags.get("building:levels"))
        if levels and len(refs) > 3 and all(n in place for n in refs):
            whole = shapely.Polygon([place[n] for n in refs])
            known.append((whole.centroid.x, whole.centroid.y, min(levels, most), whole.area))
    known = np.array(known)

    def guess(spot, area):
        low = 1 if town and area < 400 and town["storeys"] < 4 else 2 if area < 90 else 3
        if town and len(known) < 40:
            return round(np.clip(town["storeys"] * (0.7 + 0.8 * chance(spot)), low, most))
        away = np.linalg.norm(known[:, :2] - spot, axis=1)
        weight = 1 / (away + 25) ** 2 * np.exp(-np.abs(np.log(known[:, 3] / area)) * 0.8)
        near = np.argsort(-weight)[:7]
        typical = np.sum(known[near, 2] * weight[near]) / np.sum(weight[near])
        shift = chance(spot) * 2.4 - 1.2
        return round(np.clip(typical + shift, low, most))

    found = []
    placed = []
    for refs, tags in shapes:
        if len(refs) < 4 or any(n not in place for n in refs) or tags["building"] in ("roof", "construction") or tags.get("name") in (town or {}).get("without", ()):
            continue
        whole = shapely.Polygon([place[n] for n in refs]).buffer(0).intersection(frame)
        over = whole.intersection(lid).area > 60
        body = whole.difference(keep_off.difference(lid) if over else keep_off)
        for part in polygons(body.buffer(-0.12).intersection(land.buffer(-1.0))):
            if part.area < 24:
                continue
            tall_tags = number(tags.get("height")) or (number(tags.get("building:levels")) or 0) * STOREY
            if town and tall_tags < 45 and part.area < np.interp(part.distance(track), [90, 200, 400, 401], [30, 110, 320, 900]):
                continue
            index = shapely.STRtree(placed)
            for k in index.query(part):
                part = part.difference(placed[k].buffer(0.15))
            for piece in polygons(part):
                piece = shapely.Polygon(piece.exterior).simplify(0.6 if town else 0.3)
                if piece.area < 24 or not piece.is_valid:
                    continue
                placed.append(piece)
                spots = np.array([p for p in piece.exterior.coords] + [piece.representative_point().coords[0]])
                feet = bare(spots)
                levels = number(tags.get("building:levels"))
                tall = plan.get("tall", {}).get(tags.get("name")) or (town or {}).get("tall", {}).get(tags.get("name")) or number(tags.get("height")) or None
                if tall is None and levels is not None:
                    tall = levels * STOREY + 1.2
                if tall is None:
                    tall = guess(spots[-1], piece.area) * STOREY + 1.2
                found.append({
                    "ring": outline(piece, 0.0), "low": round(float(feet.min()), 1), "high": round(float(feet.max()), 1),
                    "tall": round(float(tall), 1), "kind": tags["building"], "over": bool(over), "name": tags.get("name", ""),
                    **({"look": look(town, tags, tall, piece.area, chance(spots[0]))} if town else {}),
                })

    for title, at, tall in plan.get("palaces", []):
        spot = shapely.Point(at)
        nearest = min(range(len(found)), key=lambda k: shapely.Polygon(found[k]["ring"]).distance(spot))
        found[nearest].update(name=title, tall=tall, kind="palace")

    gone = set(REPLACED.get(name, ()))
    marks = []
    for mark in LANDMARKS.get(name, []):
        mark = dict(mark)
        owner = mark.pop("ring_of", None)
        if owner:
            mine = max((b for b in found if b["name"] == owner), key=lambda b: shapely.Polygon(b["ring"]).area)
            gone.add(owner)
            middle = shapely.Polygon(mine["ring"]).centroid
            mark["at"] = [round(middle.x, 1), round(middle.y, 1)]
            mark["ring"] = mine["ring"]
        marks.append(mark)
    found = [b for b in found if b["name"] not in gone]

    def areas(test, least=30):
        out = []
        for refs, tags in ways.values():
            if test(tags) and len(refs) > 3 and refs[0] == refs[-1] and all(n in place for n in refs):
                for part in polygons(shapely.Polygon([place[n] for n in refs]).buffer(0).intersection(land)):
                    if part.area > least:
                        out.append(outline(part))
        return out

    quays = []
    for face in sea:
        for loop in [face.exterior, *face.interiors]:
            edge = shapely.LineString(loop.coords).difference(frame.exterior.buffer(0.5))
            whole = shapely.ops.linemerge(edge) if edge.geom_type == "MultiLineString" else edge
            for part in getattr(whole, "geoms", [whole]):
                if part.is_empty:
                    continue
                points = shapely.geometry.polygon.orient(face, 1.0)
                spot = part.interpolate(min(1.0, part.length / 2))
                ahead = part.interpolate(min(1.0, part.length / 2) + 0.4)
                left = shapely.Point(spot.x - (ahead.y - spot.y) * 0.8, spot.y + (ahead.x - spot.x) * 0.8)
                coords = list(part.coords)
                quays.append(ring(coords[::-1] if points.contains(left) else coords, 0.3))
    piers = [ring([place[n] for n in refs]) for refs, tags in ways.values() if tags.get("man_made") == "pier" and all(n in place for n in refs)]
    roads = [
        {"line": ring([place[n] for n in refs]), "wide": {"residential": 6.0, "primary": 9.0, "secondary": 8.0, "tertiary": 7.0}.get(tags["highway"], 5.0)}
        for refs, tags in ways.values()
        if tags.get("highway") in ("primary", "secondary", "tertiary", "residential", "unclassified", "service", "living_street") and tags.get("tunnel") != "yes" and tags.get("covered") != "yes" and all(n in place for n in refs)
    ]
    trees = [[round(v, 1) for v in place[key]] for key, node in nodes.items() if node[2].get("natural") == "tree"]
    leaves = [1 if "palm" in str(node[2]).lower() or "phoenix" in str(node[2]).lower() or "washingtonia" in str(node[2]).lower() else 0 for node in nodes.values() if node[2].get("natural") == "tree"]
    if town:
        for refs, tags in ways.values():
            if tags.get("natural") == "tree_row" and all(n in place for n in refs):
                row = shapely.LineString([place[n] for n in refs]) if len(refs) > 1 else None
                for k in range(int(row.length / 9) + 1 if row else 0):
                    spot = row.interpolate(k * 9)
                    trees.append([round(spot.x, 1), round(spot.y, 1)])
                    leaves.append(1 if "palm" in str(tags).lower() else 0)
        kept = [k for k, spot in enumerate(trees) if track.distance(shapely.Point(spot)) < 260]
        trees, leaves = [trees[k] for k in kept], [leaves[k] for k in kept]
        reach = track.buffer(300)
        roads = [r for r in roads if len(r["line"]) > 1 and reach.intersects(shapely.LineString(r["line"]))]
    count = int(2 * FAR_REACH / FAR_STEP) + 1
    wide = np.array([[-FAR_REACH + i * FAR_STEP, -FAR_REACH + k * FAR_STEP] for k in range(count) for i in range(count)])
    city = {
        "ground": {"west": round(west, 2), "south": round(south, 2), "step": step, "columns": columns, "heights": [round(float(v), 1) for v in ground.ravel()]},
        "far": {"west": -FAR_REACH, "south": -FAR_REACH, "step": FAR_STEP, "columns": count, "heights": [round(float(v)) for v in far_land(wide)]},
        "sea": [{"outer": outline(face), "holes": [ring(h.coords[:-1]) for h in face.interiors]} for face in sea],
        "quays": quays,
        "piers": piers,
        "pools": areas(lambda t: t.get("leisure") == "swimming_pool", 20) + [outline(shapely.Polygon(w.exterior), 1.0) for w in waters],
        "parks": areas(lambda t: t.get("leisure") in ("park", "garden") or t.get("landuse") in ("grass", "forest", "meadow", "orchard", "flowerbed") or t.get("natural") in ("wood", "scrub", "heath")),
        "roads": roads,
        "trees": [[*spot, palm] for spot, palm in zip(trees, leaves)],
        **({"avenue": town["avenue"], "flag": town["flag"], "green": town["green"], "landmarks": marks} if town else {}),
        "buildings": found,
    }
    target = survey.ROOT / "data" / "cities" / f"{name}.json"
    target.parent.mkdir(exist_ok=True)
    body = ",\n".join(
        f'"{key}": ' + ("[\n" + ",\n".join(json.dumps(item, ensure_ascii=True, separators=(",", ":")) for item in value) + "\n]" if isinstance(value, list) else json.dumps(value, separators=(",", ":")))
        for key, value in city.items()
    )
    target.write_text("{\n" + body + "\n}\n")
    tall = [b["tall"] for b in found]
    print("buildings", len(found), "over", [(b["name"], b["tall"]) for b in found if b["over"]], "heights", np.percentile(tall, [10, 50, 90, 100]))
    print("sea", [(round(f.area), len(f.interiors)) for f in sea], "quays", len(quays), "piers", len(piers), "parks", len(city["parks"]), "roads", len(roads), "trees", len(trees), sum(leaves), "size", target.stat().st_size)


if __name__ == "__main__":
    main(sys.argv[1])
