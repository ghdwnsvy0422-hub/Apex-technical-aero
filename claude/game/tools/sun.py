import json
import math
import pathlib

PLACES = {
    "melbourne": (-37.85, 144.97, 11.0, 67, 15.0), "shanghai": (31.34, 121.22, 8.0, 74, 15.0), "suzuka": (34.84, 136.54, 9.0, 88, 14.0),
    "bahrain": (26.03, 50.51, 3.0, 102, 15.0), "jeddah": (21.63, 39.10, 3.0, 109, 15.0), "miami": (25.96, -80.24, -4.0, 123, 16.0),
    "montreal": (45.50, -73.52, -4.0, 144, 16.0), "monaco": (43.73, 7.42, 2.0, 158, 15.0), "barcelona": (41.57, 2.26, 2.0, 165, 15.0),
    "spielberg": (47.22, 14.76, 2.0, 179, 15.0), "silverstone": (52.07, -1.02, 1.0, 186, 15.0), "spa": (50.44, 5.97, 2.0, 200, 15.0),
    "budapest": (47.58, 19.25, 2.0, 207, 15.0), "zandvoort": (52.39, 4.54, 2.0, 235, 15.0), "monza": (45.62, 9.28, 2.0, 249, 15.0),
    "madrid": (40.47, -3.61, 2.0, 256, 15.0), "baku": (40.37, 49.85, 4.0, 269, 15.0), "singapore": (1.29, 103.86, 8.0, 284, 16.0),
    "austin": (30.13, -97.64, -5.0, 298, 15.0), "mexico": (19.40, -99.09, -6.0, 305, 14.0), "interlagos": (-23.70, -46.70, -3.0, 312, 14.0),
    "las_vegas": (36.11, -115.17, -8.0, 325, 14.0), "lusail": (25.49, 51.45, 3.0, 333, 14.0), "yas_marina": (24.47, 54.60, 4.0, 340, 14.0),
}
AIR = {
    "bahrain": (1.9, 0.40), "jeddah": (1.8, 0.34), "lusail": (1.9, 0.40), "yas_marina": (1.8, 0.34), "shanghai": (2.2, 0.42), "singapore": (1.7, 0.30),
    "las_vegas": (0.8, 0.10), "mexico": (1.5, 0.24), "miami": (1.2, 0.14), "monza": (1.5, 0.22), "madrid": (1.1, 0.12), "baku": (1.4, 0.20),
    "austin": (0.9, 0.06), "melbourne": (0.8, 0.0), "spielberg": (0.7, 0.0), "silverstone": (1.1, 0.08), "spa": (1.4, 0.12), "zandvoort": (1.3, 0.12),
}
LIT = {"bahrain", "jeddah", "singapore", "las_vegas", "lusail", "yas_marina"}
LOWEST, HIGHEST = 30.0, 64.0


def sun(lat, lon, zone, day, hour):
    turn = 2 * math.pi / 365 * (day - 1 + (hour - 12) / 24)
    drift = 229.18 * (0.000075 + 0.001868 * math.cos(turn) - 0.032077 * math.sin(turn) - 0.014615 * math.cos(2 * turn) - 0.040849 * math.sin(2 * turn))
    tilt = 0.006918 - 0.399912 * math.cos(turn) + 0.070257 * math.sin(turn) - 0.006758 * math.cos(2 * turn) + 0.000907 * math.sin(2 * turn) - 0.002697 * math.cos(3 * turn) + 0.00148 * math.sin(3 * turn)
    minutes = hour * 60 + drift + 4 * lon - 60 * zone
    away = math.radians(minutes / 4 - 180)
    lat = math.radians(lat)
    up = math.asin(math.sin(lat) * math.sin(tilt) + math.cos(lat) * math.cos(tilt) * math.cos(away))
    east = -math.cos(tilt) * math.sin(away)
    north = math.sin(tilt) * math.cos(lat) - math.cos(tilt) * math.sin(lat) * math.cos(away)
    return math.degrees(up), math.degrees(math.atan2(east, north)) % 360


def main():
    found = {}
    for name, (lat, lon, zone, day, hour) in PLACES.items():
        up, towards = sun(lat, lon, zone, day, hour)
        late = next(h / 20 for h in range(280, 500) if sun(lat, lon, zone, day, h / 20)[0] < 4.0)
        haze, veil = AIR.get(name, (1.0, 0.0))
        found[name] = {"height": round(min(max(up, LOWEST), HIGHEST), 1), "towards": round(towards, 1), "evening": round(sun(lat, lon, zone, day, late)[1], 1), "haze": haze, "veil": veil, "lit": name in LIT}
        print(f"{name:12} {up:5.1f} {towards:5.0f} evening {found[name]['evening']:5.0f}")
    path = pathlib.Path(__file__).parent.parent / "data" / "airs.json"
    path.write_text("{\n" + ",\n".join(f"  {json.dumps(name)}: {json.dumps(air)}" for name, air in found.items()) + "\n}\n")


if __name__ == "__main__":
    main()
