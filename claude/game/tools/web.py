import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
OUT = HOME / "dist/web"
SHELL = ["index.html", "host.js", "system.js"]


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


def gather():
    (OUT / "assets").mkdir(parents=True, exist_ok=True)
    for name in SHELL:
        shutil.copy(HOME / "web" / name, OUT / name)
    listed = []
    for name in wanted():
        source, place = HOME / name, OUT / name
        place.parent.mkdir(parents=True, exist_ok=True)
        place.unlink(missing_ok=True)
        os.link(source, place)
        listed.append([name, source.stat().st_size])
    (OUT / "files.json").write_text(json.dumps(listed))
    print(f"{len(listed)} files, {sum(size for _, size in listed) / 1e6:.1f} MB")


if __name__ == "__main__":
    if "--files" not in sys.argv:
        build()
    gather()
