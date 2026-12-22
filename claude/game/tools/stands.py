#!/usr/bin/env python3
import json
import re
import sys

import numpy as np
import shapely

import circuits
import survey

WANTED = 9
SPACING = 260
CLEAR = 24.0


CLOSED = {"baku": [(2380, 3150, "left")]}


def smooth(values, reach):
    return survey.soften(values, reach)


def main(name):
    target = survey.ROOT / "data" / "tracks" / f"{name}.json"
    text = target.read_text()
    course = json.loads(text)
    line = survey.resample(np.array(course["path"])[:, :2], 1.0)
    size = len(line)
    street = course["type"] == "street"
    pit = course["pit"]
    ahead = np.roll(line, -4, axis=0) - np.roll(line, 4, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1)[:, None]
    right = np.c_[ahead[:, 1], -ahead[:, 0]]
    turn = smooth(circuits.bends(line, 8), 6)
    stands = course["surroundings"]["stands"]
    taken = {side: np.zeros(size, bool) for side in ("left", "right")}
    taken[pit["side"]][np.arange(pit["from_m"] - 25, pit["to_m"] + 25) % size] = True
    for first, last, side in CLOSED.get(name, []):
        taken[side][np.arange(first, last) % size] = True
    for stand in stands:
        taken[stand["side"]][np.arange(stand["at_m"] - 14, stand["at_m"] + stand["length_m"] + 14) % size] = True

    data, plane = circuits.Map(name), None
    try:
        plan, data, plane, spot, _ = circuits.survey_circuit(name)
        wet = [shapely.Polygon([spot(n) for n in refs]).buffer(0) for refs, tags in data.ways.values() if tags.get("natural") == "water" and len(refs) > 3 and all(n in data.nodes for n in refs)]
        wet = shapely.unary_union(wet)
    except (KeyError, SystemExit):
        wet = shapely.Polygon()

    def fits(at, long, side, deep):
        span = np.arange(at, at + long)
        sign = 1 if side == "right" else -1
        if taken[side][span % size].any() or (turn[span % size] * sign > 1 / 110).any():
            return False
        others = np.ones(size, bool)
        others[np.arange(at - 90, at + long + 90) % size] = False
        spots = np.vstack([line[span[::6] % size] + right[span[::6] % size] * sign * d for d in (16.0, 16.0 + deep * 0.5, 16.0 + deep)])
        gap = min(np.linalg.norm(line[others][::3] - p, axis=1).min() for p in spots)
        return gap > CLEAR and not wet.intersects(shapely.MultiPoint(spots))

    def put(at, long, side, rows, gap, bare):
        taken[side][np.arange(at - 14, at + long + 14) % size] = True
        stands.append({"at_m": int(at % size), "length_m": int(long), "gap_m": gap, "rows": rows, "side": side, **({"open": True} if bare else {})})

    away = lambda s: (s + size / 2) % size - size / 2
    if not any(-300 < away(s["at_m"]) + s["length_m"] and away(s["at_m"]) < 300 for s in stands):
        side = "left" if pit["side"] == "right" else "right"
        rows = 20 if street else 26
        runs = [(long, at) for long in range(420, 59, -30) for at in range(-long + 60, 120, 15) if fits(at, long, side, rows * 0.82)]
        if runs:
            long, at = max(runs)
            half = long // 12 * 6
            put(at, half, side, rows, 4.0 if street else 6.0, False)
            if long - half - 18 >= 48:
                put(at + half + 18, (long - half - 18) // 6 * 6, side, rows - 4, 4.0 if street else 6.0, False)
    order = np.argsort(-np.abs(turn))
    used = []
    for apex in order:
        if len(stands) >= WANTED:
            break
        if any(abs(away(apex - u)) < SPACING for u in used):
            continue
        used.append(apex)
        side = "left" if turn[apex] > 0 else "right"
        rows, bare = (12, True) if street else (18, len(used) % 3 == 0)
        spans = [(at, long) for long in (132, 108, 84, 60, 48) for at in (apex - long // 2, apex + 10, apex - long - 10, apex - long * 3 // 4, apex + 30, apex - long - 40)]
        found = next(((at, long) for at, long in spans if fits(at, long, side, rows * 0.82)), None)
        if found:
            put(int(found[0]), found[1], side, rows, 2.9 if street else 6.0, bare)
    stands.sort(key=lambda s: s["at_m"])
    seats = ",\n".join("      " + json.dumps(stand) for stand in stands)
    target.write_text(re.sub(r'"stands": \[.*?\n?    \]|"stands": \[\]', lambda _: '"stands": [\n' + seats + "\n    ]", text, count=1, flags=re.S))
    print(name, len(stands), sum(s["length_m"] for s in stands), [(s["at_m"], s["length_m"], s["side"][0]) for s in stands])


for each in sys.argv[1:]:
    main(each)
