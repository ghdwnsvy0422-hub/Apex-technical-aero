import argparse
import gzip
import json
from pathlib import Path

GAME = Path(__file__).resolve().parent.parent
FOLDER = GAME / "dist/Apex"
SHELF = GAME.parent / "update"
BIGGEST = 95_000_000
OPEN = ("Apex.exe", "assets/songs/", "assets/font_", "assets/sky", "assets/trees", "assets/leaves_", "assets/cache/body_", "assets/cache/simpler_", "assets/cache/surface_", "assets/cache/wheels", "music/", "읽어보기.txt", "자료 출처.txt", "라이브러리 사용 조건.txt")


def pack(part):
    if not part["path"].startswith(OPEN):
        return None
    name = f"{part['sha'][:16]}.gz"
    target = SHELF / name
    if not target.exists():
        target.write_bytes(gzip.compress((FOLDER / part["path"]).read_bytes(), 9, mtime=0))
    if target.stat().st_size > BIGGEST:
        raise SystemExit(f"{part['path']}: 깃허브에 올리기에는 너무 큽니다")
    return name


def main():
    parser = argparse.ArgumentParser(description="dist/Apex에서 바뀐 파일만 골라 자동 업데이트로 내놓습니다")
    parser.add_argument("--whole", help="같은 폴더를 통째로 올린 주소. 이 버전이 새 기준이 됩니다")
    found = parser.parse_args()
    SHELF.mkdir(exist_ok=True)
    built = json.loads((FOLDER / "assets/parts.json").read_text(encoding="utf-8"))
    base_file = SHELF / "base.json"
    if found.whole:
        base = {"whole": found.whole, **built}
        base_file.write_text(json.dumps(base, ensure_ascii=False, indent=1), encoding="utf-8")
    base = json.loads(base_file.read_text(encoding="utf-8"))
    held = {part["path"]: part for part in base["parts"]}
    closed, kept_back = [], []
    for place, part in enumerate(built["parts"]):
        old = held.get(part["path"])
        if old and old["sha"] == part["sha"]:
            continue
        name = pack(part)
        if name:
            part["pack"] = name
        elif old:
            built["parts"][place] = old
            kept_back.append(part["path"])
        else:
            closed.append(part["path"])
    kept = {part.get("pack") for part in built["parts"]}
    for old in SHELF.glob("*.gz"):
        if old.name not in kept:
            old.unlink()
    news = {"number": built["number"], "whole": base["whole"], "parts": built["parts"]}
    (SHELF / "news.json").write_text(json.dumps(news, ensure_ascii=False, indent=1), encoding="utf-8")
    sent = [part for part in built["parts"] if part.get("pack")]
    print(f"{built['number']}: {len(sent)}개, {sum((SHELF / part['pack']).stat().st_size for part in sent) / 1e6:.1f} MB")
    for part in sent:
        print(" ", part["path"], part["pack"])
    if kept_back:
        print("공개할 수 없어 다음에 통째로 줄 때 바뀌는 파일: " + ", ".join(kept_back))
    if closed:
        raise SystemExit("공개할 수 없어 통째로 받아야 하는 파일: " + ", ".join(closed))


if __name__ == "__main__":
    main()
