#!/usr/bin/env python3
import json
import math
import pathlib
import sys
import time
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ElementTree

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "assets_raw" / "osm"
AGENT = {"User-Agent": "asset-fetch"}
SPACING = 2.0
MARK_GAP = 5.0
CIRCUITS = {
    "monaco": {
        "relation": "148194",
        "skip": ["Sortie des stands"],
        "box": [7.415, 43.729, 7.435, 43.744],
        "clockwise": True,
        "tall": {
            "Casino de Monte-Carlo": 21.0, "Auditorium Rainier III": 15.0, "Monte Carlo Star": 24.0, "Fairmont Monte Carlo": 26.0,
            "Hôtel Hermitage": 28.0, "Yacht Club de Monaco": 19.0,
        },
        "palaces": [
            ("Casino de Monte-Carlo", (544, 457), 22.0),
            ("Hôtel de Paris", (499, 440), 23.0),
            ("Café de Paris", (530, 504), 13.0),
            ("Hôtel Métropole", (535, 653), 28.0),
            ("Métropole Monte-Carlo", (562, 667), 19.0),
        ],
    },
}


def fetch(url, path):
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        for attempt in range(4):
            try:
                with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=60) as reply:
                    path.write_bytes(reply.read())
                break
            except OSError:
                if attempt == 3:
                    raise
                time.sleep(2 ** (attempt + 1))
        time.sleep(1)
    return path


def read_map(name, box):
    nodes, ways, relations = {}, {}, {}
    west, south, east, north = box
    for i in range(math.ceil((east - west) / 0.005 - 1e-6)):
        for k in range(math.ceil((north - south) / 0.005 - 1e-6)):
            corner = (west + i * 0.005, south + k * 0.005)
            area = ",".join(f"{v:.3f}" for v in (*corner, corner[0] + 0.005, corner[1] + 0.005))
            tile = fetch(f"https://www.openstreetmap.org/api/0.6/map?bbox={area}", RAW / name / f"{i}_{k}.osm")
            for item in ElementTree.parse(tile).getroot():
                tags = {tag.get("k"): tag.get("v") for tag in item.findall("tag")}
                key = item.get("id")
                if item.tag == "node":
                    nodes[key] = (float(item.get("lon")), float(item.get("lat")), tags)
                elif item.tag == "way":
                    ways[key] = ([n.get("ref") for n in item.findall("nd")], tags)
                elif item.tag == "relation":
                    relations[key] = ([(m.get("type"), m.get("ref"), m.get("role")) for m in item.findall("member")], tags)
    return nodes, ways, relations


class Plane:
    def __init__(self, lon, lat):
        self.lon, self.lat = lon, lat
        self.x, self.y = 111320 * math.cos(math.radians(lat)), 110574

    def put(self, lon, lat):
        return np.array([(lon - self.lon) * self.x, (lat - self.lat) * self.y])

    def back(self, points):
        return np.c_[points[:, 0] / self.x + self.lon, points[:, 1] / self.y + self.lat]


def join(ways, keys, place):
    left = {key: [place(n) for n in ways[key][0]] for key in keys}
    path = left.pop(keys[0])
    while left:
        def gap(item):
            line = item[1]
            return min(np.linalg.norm(line[0] - path[-1]), np.linalg.norm(line[-1] - path[-1]))
        key, line = min(left.items(), key=gap)
        if gap((key, line)) > np.linalg.norm(path[0] - path[-1]) + 1e-6 and len(left) <= 2:
            break
        if np.linalg.norm(line[-1] - path[-1]) < np.linalg.norm(line[0] - path[-1]):
            line = line[::-1]
        path += line[1:] if np.linalg.norm(line[0] - path[-1]) < 1e-6 else line
        del left[key]
    if np.linalg.norm(path[0] - path[-1]) < 1e-6:
        path.pop()
    return np.array(path), list(left)


def resample(points, gap):
    closed = np.vstack([points, points[:1]])
    passed = np.r_[0, np.cumsum(np.linalg.norm(np.diff(closed[:, :2], axis=0), axis=1))]
    count = round(passed[-1] / gap)
    at = np.arange(count) * passed[-1] / count
    return np.stack([np.interp(at, passed, closed[:, k]) for k in range(closed.shape[1])], axis=1)


def soften(values, sigma):
    reach = int(sigma * 4) + 1
    weight = np.exp(-0.5 * (np.arange(-reach, reach + 1) / sigma) ** 2)
    weight /= weight.sum()
    return sum(np.roll(values, k, axis=0) * w for k, w in zip(range(-reach, reach + 1), weight))


def ign_heights(places, cache):
    if cache.exists():
        return np.array(json.loads(cache.read_text()))
    found = []
    for at in range(0, len(places), 150):
        part = places[at:at + 150]
        ask = urllib.parse.urlencode({
            "resource": "ign_rge_alti_wld", "zonly": "true", "delimiter": "|",
            "lon": "|".join(f"{p[0]:.6f}" for p in part), "lat": "|".join(f"{p[1]:.6f}" for p in part),
        })
        url = f"https://data.geopf.fr/altimetrie/1.0/calcul/alti/rest/elevation.json?{ask}"
        for attempt in range(4):
            try:
                with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=60) as reply:
                    found += json.load(reply)["elevations"]
                break
            except OSError:
                if attempt == 3:
                    raise
                time.sleep(2 ** (attempt + 1))
        time.sleep(0.25)
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps(found))
    return np.array(found)


def trace(name):
    plan = CIRCUITS[name]
    nodes, ways, relations = read_map(name, plan["box"])
    members = relations[plan["relation"]][0]
    start = next(ref for kind, ref, role in members if role == "start-finish")
    plane = Plane(*nodes[start][:2])
    place = lambda n: plane.put(*nodes[n][:2])
    keys = [ref for kind, ref, role in members if kind == "way" and ref in ways and role != "pit_lane" and ways[ref][1].get("name") not in plan["skip"]]
    path, unused = join(ways, keys, place)
    x, y = path.T
    turning = np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y)
    if (turning < 0) != plan["clockwise"]:
        path = path[::-1]
    line = resample(path, 1.0)
    line = resample(soften(line, 4.0), 1.0)
    line = np.roll(line, -int(np.argmin(np.linalg.norm(line, axis=1))), axis=0)
    height = ign_heights(plane.back(line[::3]), RAW / name / "heights.json")
    height = np.interp(np.arange(len(line)), np.arange(len(height)) * 3, height, period=len(line))
    under = [place(n) for key in keys if ways[key][1].get("tunnel") == "yes" for n in ways[key][0]]
    return plan, plane, (nodes, ways, relations), members, line, height, under, unused


def tunnels(line, ways, keys, place):
    spans = []
    for key in keys:
        if ways[key][1].get("tunnel") == "yes":
            ends = [int(np.argmin(np.linalg.norm(line - place(ways[key][0][k]), axis=1))) for k in (0, -1)]
            spans.append((min(ends), max(ends)))
    spans.sort()
    merged = []
    for a, b in spans:
        if merged and a - merged[-1][1] < 15:
            merged[-1] = (merged[-1][0], b)
        else:
            merged.append((a, b))
    return merged


def main(name):
    plan, plane, (nodes, ways, relations), members, line, height, _, unused = trace(name)
    place = lambda n: plane.put(*nodes[n][:2])
    keys = [ref for kind, ref, role in members if kind == "way" and ref in ways and role == ""]
    covered = tunnels(line, ways, keys, place)
    for a, b in covered:
        a, b = a - 12, b + 12
        inside = np.arange(a, b)
        height[inside % len(line)] = np.interp(inside, [a, b], [height[a % len(line)], height[b % len(line)]])
    height = soften(height, 14.0)
    marks = resample(np.c_[line, height], MARK_GAP)
    target = ROOT / "data" / "tracks" / f"{name}.json"
    text = target.read_text()
    course = json.loads(text)
    course["path"] = [[round(float(v), 2) for v in mark] for mark in marks]
    rows = ",\n".join("    " + ", ".join(json.dumps(m) for m in course["path"][i:i + 6]) for i in range(0, len(marks), 6))
    course["path"] = "PATH"
    target.write_text(json.dumps(course, indent=2, ensure_ascii=False).replace('"PATH"', "[\n" + rows + "\n  ]") + "\n")
    print(name, "length", len(line), "marks", len(marks), "tunnels", covered, "unused", unused, "height", height.min(), height.max())


if __name__ == "__main__":
    main(sys.argv[1])
