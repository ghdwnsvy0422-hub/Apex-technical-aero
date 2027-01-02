import gzip
import json
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
OUT = HOME / "dist/web"
HALF = HOME / "dist/phone"
CIRCUITS = ["spielberg", "monza", "monaco"]
SHELL = ["index.html", "host.js", "system.js", "manifest.json"]


def build():
    subprocess.run(["cargo", "build", "--bin", "web", "--features", "web", "--target", "wasm32-unknown-unknown", "--profile", "web", "-j4"], cwd=HOME, check=True)
    made = HOME / "target/wasm32-unknown-unknown/web/web.wasm"
    subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", OUT, made], check=True)


def wanted():
    found = [sorted(HOME.glob(pattern)) for pattern in (HOME / "web/files.txt").read_text().split()]
    empty = [pattern for pattern, files in zip((HOME / "web/files.txt").read_text().split(), found) if not files]
    if empty:
        sys.exit(f"nothing matches {', '.join(empty)}")
    return [str(path.relative_to(HOME)) for files in found for path in files if path.is_file()]


def newer(source, target):
    return not target.exists() or target.stat().st_mtime < source.stat().st_mtime


def squeeze(job):
    source, name = job
    target = OUT / f"{name}.gz"
    target.parent.mkdir(parents=True, exist_ok=True)
    if newer(source, target):
        with source.open("rb") as whole, gzip.GzipFile(target, "wb", 6, mtime=0) as small:
            shutil.copyfileobj(whole, small, 1 << 20)
    return [name, target.stat().st_size]


def made_for_phones():
    HALF.mkdir(parents=True, exist_ok=True)
    examples = HOME / "target/release/examples"
    subprocess.run(["cargo", "build", "--release", "--example", "keep_circuits", "--example", "small_skies", "--example", "phone_cars", "-j4"], cwd=HOME, check=True)
    subprocess.run([examples / "phone_cars"], cwd=HOME, check=True)
    missing = [sky for sky in sorted((HOME / "assets").glob("sky*.hdr")) if newer(sky, HALF / sky.name)]
    if missing:
        subprocess.run([examples / "small_skies", HALF, *missing], cwd=HOME, check=True)
    circuits = [name for name in CIRCUITS if newer(examples / "keep_circuits", HALF / f"{name}.bin")]
    if circuits:
        subprocess.run([examples / "keep_circuits", HALF, *circuits], cwd=HOME, check=True)


def gather():
    for name in SHELL:
        shutil.copy(HOME / "web" / name, OUT / name)
    sound = HOME / "data/sound"
    now = [(HOME / name, name) for name in wanted()]
    now += [(sound / f"{name}.ogg", f"assets/songs/{name}.ogg") for name in ("theme", "finish")]
    later = [(sky, f"assets/{sky.name}") for sky in sorted(HALF.glob("sky*.hdr"))]
    later += [(HALF / f"{name}.bin", f"assets/circuits/{name}.bin") for name in CIRCUITS]
    later += [(sound / f"anthems/{name}.ogg", f"assets/songs/{name}.ogg") for name in CIRCUITS]
    with ThreadPoolExecutor(4) as pool:
        first, rest = list(pool.map(squeeze, now)), list(pool.map(squeeze, later))
    listed = {OUT / f"{name}.gz" for name, *_ in first + rest}
    for old in OUT.rglob("*.gz"):
        if old not in listed:
            old.unlink()
    (OUT / "files.json").write_text(json.dumps([*first, *[[*part, 1] for part in rest]]))
    for told, parts in (("first", first), ("later", rest)):
        print(f"{told}: {len(parts)} files, {sum(size for _, size in parts) / 1e6:.1f} MB")


if __name__ == "__main__":
    if "--files" not in sys.argv:
        build()
    made_for_phones()
    gather()
