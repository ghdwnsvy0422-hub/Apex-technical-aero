import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import astc_encoder as astc

HOME = Path(__file__).resolve().parent.parent
CACHE = HOME / "assets/cache"
QUALITY = 30


def names():
    surfaces = sorted(path.name[: -len("_packed.bin")] for path in CACHE.glob("surface_*_packed.bin"))
    liveries = sorted(f"livery_{path.stem}" for path in (HOME / "assets/livery").glob("*.png"))
    return ["people", *surfaces, *[name for name in liveries if name.endswith(("_left", "_right", "_ground"))]]


def encoders():
    made = {}
    for srgb, profile in ((1, astc.ASTCProfile.LDR_SRGB), (0, astc.ASTCProfile.LDR)):
        made[srgb] = astc.ASTCContext(astc.ASTCConfig(profile, 4, 4, 1, QUALITY))
    return made


def convert(name):
    contexts, swizzle = encoders(), astc.ASTCSwizzle.from_str("RGBA")
    made = bytearray()
    with subprocess.Popen([HOME / "target/release/examples/plain_pictures", name], cwd=HOME, stdout=subprocess.PIPE) as run:
        while line := run.stdout.readline():
            _, srgb, width, height = line.decode().split()
            width, height = int(width), int(height)
            texels = run.stdout.read(width * height * 4)
            picture = astc.ASTCImage(astc.ASTCType.U8, width, height, 1, texels)
            made += contexts[int(srgb)].compress(picture, swizzle)
    if run.returncode:
        sys.exit(f"{name}: plain_pictures failed")
    (CACHE / f"{name}_phone.bin").write_bytes(made)
    return name, len(made)


if __name__ == "__main__":
    subprocess.run(["cargo", "build", "--release", "--example", "plain_pictures", "-j4"], cwd=HOME, check=True)
    wished = sys.argv[1:] or [name for name in names() if not (CACHE / f"{name}_phone.bin").exists()]
    with ThreadPoolExecutor(3) as pool:
        for name, size in pool.map(convert, wished):
            print(f"{name} {size / 1e6:.1f} MB", flush=True)
