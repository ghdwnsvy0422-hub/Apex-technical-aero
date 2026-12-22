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

import survey

STEP = 10.0
FAR_STEP = 100.0
FAR_REACH = 7000.0
STOREY = 3.1
ROAD_ROOM = 9.4
SHORE_ROOM = 8.2
PIT_ROOM = (6.0, 41.5)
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


def main(name):
    plan, plane, (nodes, ways, relations), members, line, height, _, _ = survey.trace(name)
    course = json.loads((survey.ROOT / "data" / "tracks" / f"{name}.json").read_text())
    place = {key: tuple(plane.put(*node[:2])) for key, node in nodes.items()}
    west, south = plane.put(plan["box"][0], plan["box"][1])
    east, north = plane.put(plan["box"][2], plan["box"][3])
    frame = shapely.box(west, south, east, north)
    relief = np.frombuffer(gzip.open(survey.fetch(RELIEF, survey.RAW / name / "N43E007.hgt.gz")).read(), ">i2").reshape(3601, 3601).astype(float)

    columns, rows = int((east - west) / STEP) + 1, int((north - south) / STEP) + 1
    grid = np.array([[west + i * STEP, south + k * STEP] for k in range(rows) for i in range(columns)])
    cuts = np.array_split(np.arange(len(grid)), 16)
    with ThreadPoolExecutor(4) as pool:
        parts = pool.map(lambda job: survey.ign_heights(plane.back(grid[job[1]]), survey.RAW / name / f"ground_{job[0]}.json"), enumerate(cuts))
        ground = np.concatenate(list(parts))
    ground = np.where(ground < -50, 0, ground).reshape(rows, columns)

    def bare(points):
        x = np.clip((points[:, 0] - west) / STEP, 0, columns - 1.001)
        y = np.clip((points[:, 1] - south) / STEP, 0, rows - 1.001)
        i, k = x.astype(int), y.astype(int)
        u, v = x - i, y - k
        return (ground[k, i] * (1 - u) + ground[k, i + 1] * u) * (1 - v) + (ground[k + 1, i] * (1 - u) + ground[k + 1, i + 1] * u) * v

    track = shapely.LinearRing(line)
    sea = [part for face in sea_shapes(ways, place, frame) for part in polygons(face.difference(track.buffer(SHORE_ROOM))) if part.area > 400]
    land = frame.difference(shapely.unary_union(sea)).buffer(0)
    keep_off = track.buffer(ROAD_ROOM)
    pit = course["pit"]
    if pit:
        span = np.arange(round(pit["from_m"]), round(pit["to_m"]))
        ahead = np.roll(line, -4, axis=0) - np.roll(line, 4, axis=0)
        ahead /= np.linalg.norm(ahead, axis=1)[:, None]
        right = np.c_[ahead[:, 1], -ahead[:, 0]]
        near, far = (line[span % len(line)] + right[span % len(line)] * d for d in PIT_ROOM)
        keep_off = keep_off.union(shapely.Polygon(np.vstack([near, far[::-1]])).buffer(0))
    for stand in course["surroundings"].get("stands", []):
        ahead = np.roll(line, -4, axis=0) - np.roll(line, 4, axis=0)
        ahead /= np.linalg.norm(ahead, axis=1)[:, None]
        sign = 1 if stand["side"] == "right" else -1
        aside = np.c_[ahead[:, 1], -ahead[:, 0]] * sign
        span = np.arange(round(stand["at_m"]) - 2, round(stand["at_m"] + stand["length_m"]) + 2)
        near, far = (line[span % len(line)] + aside[span % len(line)] * d for d in (6.0, 14.0 + stand["gap_m"] + stand["rows"] * 0.82))
        keep_off = keep_off.union(shapely.Polygon(np.vstack([near, far[::-1]])).buffer(0))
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
            known.append((whole.centroid.x, whole.centroid.y, min(levels, 13), whole.area))
    known = np.array(known)

    def guess(spot, area):
        away = np.linalg.norm(known[:, :2] - spot, axis=1)
        weight = 1 / (away + 25) ** 2 * np.exp(-np.abs(np.log(known[:, 3] / area)) * 0.8)
        near = np.argsort(-weight)[:7]
        typical = np.sum(known[near, 2] * weight[near]) / np.sum(weight[near])
        shift = math.sin(spot[0] * 12.9898 + spot[1] * 78.233) * 43758.5453 % 1.0 * 2.4 - 1.2
        return round(np.clip(typical + shift, 2 if area < 90 else 3, 13))

    found = []
    placed = []
    for refs, tags in shapes:
        if len(refs) < 4 or any(n not in place for n in refs) or tags["building"] in ("roof", "construction"):
            continue
        whole = shapely.Polygon([place[n] for n in refs]).buffer(0).intersection(frame)
        over = whole.intersection(lid).area > 60
        body = whole.difference(keep_off.difference(lid) if over else keep_off)
        for part in polygons(body.buffer(-0.12).intersection(land.buffer(-1.0))):
            if part.area < 24:
                continue
            index = shapely.STRtree(placed)
            for k in index.query(part):
                part = part.difference(placed[k].buffer(0.15))
            for piece in polygons(part):
                piece = shapely.Polygon(piece.exterior).simplify(0.3)
                if piece.area < 24 or not piece.is_valid:
                    continue
                placed.append(piece)
                spots = np.array([p for p in piece.exterior.coords] + [piece.representative_point().coords[0]])
                feet = bare(spots)
                levels = number(tags.get("building:levels"))
                tall = plan["tall"].get(tags.get("name")) or number(tags.get("height"))
                if tall is None and levels is not None:
                    tall = levels * STOREY + 1.2
                if tall is None:
                    tall = guess(spots[-1], piece.area) * STOREY + 1.2
                found.append({
                    "ring": outline(piece, 0.0), "low": round(float(feet.min()), 1), "high": round(float(feet.max()), 1),
                    "tall": round(float(tall), 1), "kind": tags["building"], "over": bool(over), "name": tags.get("name", ""),
                })

    for name, at, tall in plan["palaces"]:
        spot = shapely.Point(at)
        nearest = min(range(len(found)), key=lambda k: shapely.Polygon(found[k]["ring"]).distance(spot))
        found[nearest].update(name=name, tall=tall, kind="palace")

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
            for part in shapely.ops.linemerge(edge).geoms if edge.geom_type == "MultiLineString" else [edge]:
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
    count = int(2 * FAR_REACH / FAR_STEP) + 1
    wide = np.array([[-FAR_REACH + i * FAR_STEP, -FAR_REACH + k * FAR_STEP] for k in range(count) for i in range(count)])
    city = {
        "ground": {"west": round(west, 2), "south": round(south, 2), "step": STEP, "columns": columns, "heights": [round(float(v), 1) for v in ground.ravel()]},
        "far": {"west": -FAR_REACH, "south": -FAR_REACH, "step": FAR_STEP, "columns": count, "heights": [round(float(v)) for v in pick(relief, plane.back(wide), 3600)]},
        "sea": [{"outer": outline(face), "holes": [ring(h.coords[:-1]) for h in face.interiors]} for face in sea],
        "quays": quays,
        "piers": piers,
        "pools": areas(lambda t: t.get("leisure") == "swimming_pool", 20),
        "parks": areas(lambda t: t.get("leisure") in ("park", "garden") or t.get("landuse") in ("grass", "forest", "meadow", "orchard", "flowerbed") or t.get("natural") in ("wood", "scrub", "heath")),
        "roads": roads,
        "trees": [[*spot, palm] for spot, palm in zip(trees, leaves)],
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


main(sys.argv[1])
