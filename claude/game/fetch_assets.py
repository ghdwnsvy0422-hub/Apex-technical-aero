#!/usr/bin/env python3
import concurrent.futures
import hashlib
import json
import pathlib
import re
import sys
import urllib.request

ROOT = pathlib.Path(__file__).parent
OUT = ROOT / "assets"
RAW = ROOT / "assets_raw"
API = "https://api.polyhaven.com/files/"
AGENT = {"User-Agent": "asset-fetch"}
TEXTURES = {
    "asphalt_track": "2k",
    "leafy_grass": "2k",
    "gravel_floor_02": "2k",
    "concrete_wall_008": "2k",
    "asphalt_pit_lane": "2k",
    "asphalt_04": "2k",
    "aerial_asphalt_01": "2k",
    "withered_grass": "2k",
    "park_dirt": "2k",
    "concrete_wall_006": "2k",
    "plastered_wall_04": "2k",
    "patterned_paving": "2k",
    "clay_roof_tiles_02": "2k",
    "yellow_stone_wall": "2k",
    "concrete_floor_worn_001": "2k",
    "sparse_grass": "2k",
    "pine_bark": "2k",
    "forest_ground_04": "2k",
}
MAPS = {"Diffuse": "diff", "nor_gl": "nor", "Rough": "rough"}
SKIES = {
    "sky.hdr": "kloofendal_48d_partly_cloudy_puresky",
    "sky_sunset.hdr": "qwantani_sunset_puresky",
    "sky_night.hdr": "qwantani_moon_noon_puresky",
    "sky_cloudy.hdr": "overcast_soil_puresky",
}
TREES = ["fir_tree_01", "jacaranda_tree", "tree_small_02", "island_tree_01", "searsia_burchellii", "searsia_lucida"]
FONT_CSS = "https://fonts.googleapis.com/css2?family="
FONTS = {
    "font_bold.ttf": "Rajdhani:wght@700",
    "font_medium.ttf": "Rajdhani:wght@600",
    "font_wide.ttf": "Montserrat:wght@800",
    "font_slant.ttf": "Exo+2:ital,wght@1,800",
    "font_narrow.ttf": "Barlow+Condensed:wght@700",
    "font_round.ttf": "Poppins:wght@600",
}


def read(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=60)


def listing(asset):
    return json.load(read(API + asset))


def font_url(family):
    return re.search(r"url\((https://[^)]+\.ttf)\)", read(FONT_CSS + family).read().decode()).group(1)


def job(url, path, md5=None):
    if path.exists():
        return path
    path.parent.mkdir(parents=True, exist_ok=True)
    digest = hashlib.md5()
    part = path.with_suffix(path.suffix + ".part")
    with read(url) as source, open(part, "wb") as sink:
        while block := source.read(1 << 20):
            digest.update(block)
            sink.write(block)
    if md5 and digest.hexdigest() != md5:
        part.unlink()
        raise RuntimeError(f"checksum mismatch: {path.name}")
    part.rename(path)
    return path


def main():
    jobs = [(font_url(family), OUT / name, None) for name, family in FONTS.items() if not (OUT / name).exists()]
    for asset, size in TEXTURES.items():
        files = listing(asset)
        for source, short in MAPS.items():
            entry = files[source][size]["jpg"]
            jobs.append((entry["url"], OUT / f"{asset}_{short}.jpg", entry["md5"]))
    for name, asset in SKIES.items():
        entry = listing(asset)["hdri"]["4k"]["hdr"]
        jobs.append((entry["url"], OUT / name, entry["md5"]))
    if "--trees" in sys.argv:
        for tree in TREES:
            files = listing(tree)
            entry = files["gltf"]["1k"]["gltf"]
            if "Alpha" in files:
                mask = files["Alpha"]["1k"]["png"]
                jobs.append((mask["url"], RAW / tree / "alpha.png", mask["md5"]))
            jobs.append((entry["url"], RAW / tree / f"{tree}.gltf", entry["md5"]))
            for name, item in entry["include"].items():
                if "_arm_" not in name:
                    jobs.append((item["url"], RAW / tree / name, item["md5"]))
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        for path in pool.map(lambda item: job(*item), jobs):
            print(path.relative_to(ROOT), path.stat().st_size)


main()
