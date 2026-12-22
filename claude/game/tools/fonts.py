import base64
import hashlib
import sys
import tempfile
import urllib.request
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

SOURCE = "https://cdn.jsdelivr.net/npm/pretendard@1.3.9/dist/"
OUT = Path(__file__).resolve().parent.parent / "data/fonts"
FONTS = {
    "menu_text.otf": ("Pretendard-SemiBold.otf", "yJvEMCfcfN5XJuliIzdvjuwJMCsvwfgUf9W1fPw3YRg="),
    "menu_title.otf": ("Pretendard-Bold.otf", "LpGRX6tU33HMlZjr9giyvbVMb+PAZqxh3/C8RPynHMc="),
}
LICENCE = ("LICENSE.txt", "sEU4yavsOaPbdRCM8K8P2cdwMv6Kos84NFtNJQ6Y444=")
MARKS = "·×–—…←↑→↓‹›°“”‘’"


def fetch(path, wanted):
    request = urllib.request.Request(SOURCE + path, headers={"User-Agent": "asset-fetch"})
    data = urllib.request.urlopen(request, timeout=60).read()
    if base64.b64encode(hashlib.sha256(data).digest()).decode() != wanted:
        raise SystemExit(f"{path}의 내용이 기록된 값과 다릅니다")
    return data


def letters():
    korean = [bytes([a, b]).decode("euc-kr") for a in range(0xB0, 0xC9) for b in range(0xA1, 0xFF)]
    return "".join(korean) + "".join(map(chr, range(32, 127))) + MARKS


def shrink(data, name):
    with tempfile.NamedTemporaryFile(suffix=".otf") as raw:
        raw.write(data)
        raw.flush()
        font = TTFont(raw.name, recalcTimestamp=False)
    options = subset.Options(layout_features=[], hinting=False, desubroutinize=True, name_IDs=[0, 13, 14])
    maker = subset.Subsetter(options)
    maker.populate(text=letters())
    maker.subset(font)
    for number in (1, 4, 6):
        font["name"].setName(name, number, 3, 1, 0x409)
    table = font["CFF "].cff
    table.fontNames = [name]
    top = table.topDictIndex[0]
    top.FullName = top.FamilyName = name
    for part in top.FDArray:
        part.FontName = name
    font.save(OUT / f"{name}.otf")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "OFL.txt").write_bytes(fetch(*LICENCE))
    for name, (path, wanted) in FONTS.items():
        shrink(fetch("public/static/" + path, wanted), name.removesuffix(".otf"))
        print(name, (OUT / name).stat().st_size)


if __name__ == "__main__":
    sys.exit(main())
