import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
import zipfile
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

GAME = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-gnu"
NAME = "Apex"
PARTS = "assets/parts.json"
LINK = re.compile(r"\[([^\]]+)\]\(([^)]+)\)")
IMPORT = re.compile(r"DLL Name: (\S+)")
GROUPS = {
    "cache/body_": "차체",
    "cache/simpler_": "멀리 있는 차",
    "cache/surface_": "바닥과 벽 표면",
    "cache/people_": "사람 옷과 얼굴",
    "cache/": "운전석과 바퀴",
    "livery/": "차 무늬",
    "logos": "팀 로고",
    "sky": "하늘",
    "font_": "글꼴",
    "songs/": "음악",
    "parts": "프로그램과 글",
}
OWN_LIBRARIES = ("libstdc++", "libgcc", "libwinpthread")


def run(*command):
    print("+", *command, flush=True)
    subprocess.run(command, cwd=GAME, check=True)


def output(*command):
    return subprocess.run(command, cwd=GAME, check=True, stdout=subprocess.PIPE, text=True).stdout


def kind(name):
    return next((label for start, label in GROUPS.items() if name.startswith(start)), "나무")


def alone(program):
    libraries = IMPORT.findall(output("x86_64-w64-mingw32-objdump", "-p", str(program)))
    extra = [name for name in libraries if name.lower().startswith(OWN_LIBRARIES)]
    if extra:
        raise SystemExit(f"함께 넣어야 하는 DLL이 있습니다: {', '.join(extra)}")
    print("윈도우 DLL만 씁니다:", " ".join(sorted({name.lower() for name in libraries})))


def credits():
    rows = [[cell.strip() for cell in line.strip("|").split("|")] for line in (GAME / "data/SOURCES.md").read_text(encoding="utf-8").split("\n") if line.startswith("|")]
    entries = [f"{what}\n  출처: {source}\n  조건: {terms}\n" for what, _, source, terms in rows[2:]]
    return "쓴 자료의 출처\n\n" + "\n".join(LINK.sub(r"\1 (\2)", entry) for entry in entries).replace("`", "")


def notices():
    packages = {package["id"]: package for package in json.loads(output("cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET))["packages"]}
    linked = set(output("cargo", "tree", "--target", TARGET, "-e", "normal", "--prefix", "none", "-f", "{p}").replace(" (*)", "").replace(" (proc-macro)", "").split("\n"))
    linked = {tuple(line.split()[:2]) for line in linked if line}
    texts, missing = {}, []
    for package in sorted(packages.values(), key=lambda p: p["name"]):
        if (package["name"], f"v{package['version']}") not in linked or package["source"] is None:
            continue
        label = f"{package['name']} {package['version']} ({package['license']})"
        folder = Path(package["manifest_path"]).parent
        files = sorted(path for path in folder.iterdir() if path.is_file() and path.name.lower().startswith(("license", "licence", "copying", "notice", "unlicense")))
        if not files:
            missing.append(label)
        for path in files:
            texts.setdefault(path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip(), []).append(label)
    print(f"라이브러리 {sum(map(len, texts.values()))}건, 글 {len(texts)}개, 파일이 없는 것 {len(missing)}개")
    parts = ["Apex에 들어간 라이브러리와 사용 조건", *(", ".join(dict.fromkeys(names)) + "\n\n" + text for text, names in texts.items())]
    if missing:
        parts.append("사용 조건 파일이 함께 오지 않은 라이브러리\n\n" + "\n".join(missing))
    return ("\n\n" + "-" * 78 + "\n\n").join(parts) + "\n"


def windows_text(text, target):
    target.write_bytes(text.replace("\n", "\r\n").encode("utf-8-sig"))


def songs():
    wanted = json.loads((GAME / "data/anthems.json").read_text(encoding="utf-8"))["circuits"]
    lines = ["이 폴더에 노래 파일을 넣으면 레이스 오프닝에 나옵니다.", "파일 이름에 노래 제목이나 서킷 이름(왼쪽)이 들어 있으면 됩니다.", ""]
    return "\n".join([*lines, *(f"{name:<16} {song['artist']} - {song['title']}" for name, song in wanted.items())]) + "\n"


def stage(folder, program, names):
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    shutil.copyfile(program, folder / f"{NAME}.exe")
    windows_text((GAME / "data/windows/readme.txt").read_text(encoding="utf-8"), folder / "읽어보기.txt")
    windows_text(credits(), folder / "자료 출처.txt")
    windows_text(notices(), folder / "라이브러리 사용 조건.txt")
    (folder / "music").mkdir()
    windows_text(songs(), folder / "music" / "노래 목록.txt")
    for name in names:
        target = folder / "assets" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(GAME / "assets" / name, target)
    (folder / "assets/songs").mkdir()
    sound = GAME / "data/sound"
    for song in [*sound.glob("anthems/*.ogg"), sound / "theme.ogg", sound / "finish.ogg"]:
        shutil.copyfile(song, folder / "assets/songs" / song.name)
    write_parts(folder)


def write_parts(folder):
    listed = [path for path in sorted(folder.rglob("*")) if path.is_file() and path != folder / PARTS]
    parts = [{"path": path.relative_to(folder).as_posix(), "sha": hashlib.sha256(path.read_bytes()).hexdigest(), "size": path.stat().st_size} for path in listed]
    number = int(datetime.now(timezone.utc).strftime("%Y%m%d%H%M"))
    (folder / PARTS).write_text(json.dumps({"number": number, "parts": parts}, ensure_ascii=False, indent=1), encoding="utf-8")


def pack(folder, target):
    fresh = target.with_suffix(".new")
    with zipfile.ZipFile(fresh, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path in sorted(folder.rglob("*")):
            if path.is_file():
                archive.write(path, f"{NAME}/{path.relative_to(folder).as_posix()}")
    fresh.replace(target)


def squeeze(folder, target):
    fresh = target.with_suffix(".new")
    fresh.unlink(missing_ok=True)
    run("7z", "a", "-t7z", "-m0=lzma2", "-mx=5", "-mmt=4", "-bso0", "-bsp0", str(fresh), str(folder))
    fresh.replace(target)
    print(f"{target}: {target.stat().st_size / 1e6:.1f} MB")


def report(target):
    plain, packed = Counter(), Counter()
    prefix = f"{NAME}/assets/"
    with zipfile.ZipFile(target) as archive:
        for entry in archive.infolist():
            group = kind(entry.filename.removeprefix(prefix)) if entry.filename.startswith(prefix) else "프로그램과 글"
            plain[group] += entry.file_size
            packed[group] += entry.compress_size
    for group, size in packed.most_common():
        print(f"{size / 1e6:7.1f} MB  (풀면 {plain[group] / 1e6:6.1f} MB)  {group}")
    print(f"{target}: {target.stat().st_size / 1e6:.1f} MB, 풀면 {sum(plain.values()) / 1e6:.1f} MB")


def main():
    parser = argparse.ArgumentParser(description="윈도우에서 압축만 풀면 실행되는 파일을 만듭니다")
    parser.add_argument("--quality", nargs="+", default=["high"], help="차체를 미리 만들어 둘 화질")
    parser.add_argument("--jobs", default="2")
    parser.add_argument("--small", action="store_true", help="zip보다 작은 7z 파일 하나로 만든다")
    parser.add_argument("--folder", action="store_true", help="압축하지 않고 폴더만 만든다 (업데이트용)")
    found = parser.parse_args()
    run("cargo", "build", "--release", "--target", TARGET, "--bin", "apex", "-j", found.jobs)
    run("cargo", "build", "--example", "ship", "-j", found.jobs)
    names = output("target/debug/examples/ship", *found.quality).split("\n")[:-1]
    program = GAME / "target" / TARGET / "release/apex.exe"
    alone(program)
    folder = GAME / "dist" / NAME
    target = GAME / "dist/apex-windows.zip"
    stage(folder, program, names)
    if found.folder:
        return
    if found.small:
        squeeze(folder, target.with_suffix(".7z"))
        return
    pack(folder, target)
    report(target)


if __name__ == "__main__":
    sys.exit(main())
