import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from pathlib import Path

from drive_window import GAME, Session, controls, quit_key

WINE = os.environ.get("WINE", "/usr/lib/wine/wine64")
KEPT = ["PATH", "LANG", "WGPU_BACKEND", "WGPU_DX12_COMPILER", "WINEDLLOVERRIDES", "LP_NUM_THREADS"]

DRIVEN = ["--track=aurora_speedway", "--size=640x360", "--quality=low", "--cars=1"]

RECORDS = {
    "profile.json": {
        "races": 12,
        "wins": 3,
        "podiums": 7,
        "circuits": {"monaco": {"races": 4, "place": 1, "lap": 75.321}},
    },
}

FALLEN = {"settings.json": {"quality": "high"}, "start.json": {"step": 1, "unfinished": True}}

HASTY = {"settings.json": {"quality": "low", "circuit": "spielberg", "opening": False, "qualifying": False, "cars": 4, "fitted": True}}


class Windows(Session):
    def __init__(self, archive, options, clicked, bare, records):
        self.home = tempfile.TemporaryDirectory(prefix="apex windows ")
        home = Path(self.home.name)
        with zipfile.ZipFile(archive) as packed:
            packed.extractall(home / "새 폴더")
        self.folder = home / "새 폴더/Apex"
        if bare:
            shutil.rmtree(self.folder / "assets")
        display = str(100 + os.getpid() % 900)
        self.server = subprocess.Popen(["Xvfb", f":{display}", "-screen", "0", "1600x900x24", "-nolisten", "tcp", "-noreset"], stderr=subprocess.DEVNULL)
        kept = {name: os.environ[name] for name in KEPT if name in os.environ}
        self.env = {"LANG": "C.UTF-8", "WINEDEBUG": "-all", **kept, "DISPLAY": f":{display}", "HOME": str(home), "WINEPREFIX": str(home / "prefix")}
        time.sleep(1.0)
        self.manager = subprocess.Popen(["openbox"], env=self.env, stderr=subprocess.DEVNULL)
        subprocess.run([WINE, "wineboot", "-i"], env=self.env, check=True, capture_output=True, timeout=300)
        if records:
            self.keep(records)
            with zipfile.ZipFile(archive) as packed:
                packed.extractall(self.folder.parent)
        self.output, self.frame, self.count, self.held, self.window = [], {}, 0, set(), ""
        self.gaps, self.seen = [], time.monotonic()
        command = [WINE, "start", "/wait", "/unix", str(self.folder / "Apex.exe")] if clicked else [WINE, str(self.folder / "Apex.exe"), "--trace"]
        self.game = subprocess.Popen([*command, *options], cwd=home, env=self.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
        threading.Thread(target=self.listen, daemon=True).start()

    def keep(self, records):
        user = next(p for p in (Path(self.home.name) / "prefix/drive_c/users").iterdir() if (p / "AppData/Roaming").exists())
        folder = user / "AppData/Roaming/Apex"
        folder.mkdir()
        for name, value in records.items():
            (folder / name).write_text(json.dumps(value), encoding="utf-8")

    def settings(self):
        return next((Path(self.home.name) / "prefix/drive_c/users").glob("*/AppData/Roaming/Apex"), None)

    def record(self):
        folder = self.settings()
        return (folder / "log.txt").read_text(encoding="utf-8") if folder and (folder / "log.txt").exists() else ""

    def titles(self):
        return self.xdo("search", "--onlyvisible", "--name", ".", "getwindowname", "%@").split("\n")

    def appear(self, limit):
        self.wait(lambda: "Apex - loading" in self.titles(), 60, "the window")
        self.wait(lambda: "Apex" in self.titles(), limit, "the end of loading")
        self.window = self.xdo("search", "--onlyvisible", "--name", "^Apex$").split("\n")[0]

    def close(self):
        subprocess.run([Path(WINE).with_name("wineserver"), "-k"], env=self.env, timeout=30)
        super().close()


def clicked(session, pictures, limit):
    started = time.time()
    session.appear(limit)
    print(f"double click ok, ready in {time.time() - started:.0f} s")
    print(session.record().rstrip())
    if "graphics" not in session.record():
        raise SystemExit("the log names no graphics card")
    time.sleep(20)
    session.picture(Path(pictures) / "clicked.png")
    session.xdo("windowactivate", "--sync", session.window, "key", "Escape")


def upgraded(session, pictures, limit):
    session.appear(limit)
    time.sleep(20)
    session.xdo("windowactivate", "--sync", session.window)
    for key in ["Down"] * 5 + ["Return"]:
        session.xdo("key", key)
        time.sleep(3)
    time.sleep(6)
    session.picture(Path(pictures) / "upgraded.png")
    broken = [p.name for p in session.settings().iterdir() if p.name.endswith(".broken")]
    found = json.loads((session.settings() / "profile.json").read_text(encoding="utf-8"))
    if broken or found["races"] != RECORDS["profile.json"]["races"]:
        raise SystemExit(f"the records were lost: {broken} {found}")
    print("records ok")


def fallen(session, pictures, limit):
    session.appear(limit)
    session.wait(lambda: not json.loads((session.settings() / "start.json").read_text(encoding="utf-8"))["unfinished"], limit, "the start to count as finished")
    session.picture(Path(pictures) / "fallen.png")
    print(session.record().rstrip())
    settings = json.loads((session.settings() / "settings.json").read_text(encoding="utf-8"))
    if settings["quality"] != "low" or "Vulkan" not in session.record():
        raise SystemExit("the game did not come back in a lighter way")
    print("fallen ok")


def hasty(session, pictures, limit):
    session.wait(lambda: "Apex - loading" in session.titles(), 60, "the window")
    session.window = session.xdo("search", "--onlyvisible", "--name", "^Apex").split("\n")[0]
    session.xdo("windowactivate", "--sync", session.window)
    time.sleep(3)
    for key in ["Right", "Up", "Up", "Return"]:
        session.xdo("key", key)
        time.sleep(0.5)
    print(f"started with {session.count} frames shown")
    session.wait(lambda: session.count > 1 and session.frame["page"] == "None" and session.frame["kind"] == "Race", limit, "the race")
    session.picture(Path(pictures) / "hasty.png")
    print("\n".join(line for line in session.output if line.startswith(("loading", "loaded", "stage", "broken"))))
    shaders = [line for line in session.output if line.startswith("shader")]
    if len(shaders) != len(set(shaders)):
        print("made twice:", {line for line in shaders if shaders.count(line) > 1})
    print("hasty ok in", session.frame["track"])


def lost(session, pictures):
    session.wait(lambda: "Apex" in session.titles(), 60, "the message box")
    time.sleep(2)
    session.window = session.xdo("search", "--onlyvisible", "--name", "^Apex$").split("\n")[0]
    session.picture(Path(pictures) / "lost.png")
    print(session.record().rstrip())


def driven(session, pictures, limit):
    session.appear(limit)
    session.wait(lambda: session.count > 0, limit, "the first frame")
    session.xdo("windowactivate", "--sync", session.window)
    print("\n".join(session.output))
    controls(session)
    before = session.frame["view"]
    session.xdo("key", "c")
    session.wait(lambda: session.frame["view"] != before, 60, "a new view")
    session.frames(3)
    session.picture(Path(pictures) / "driven.png")
    session.xdo("key", "equal")
    session.wait(lambda: session.settings() and (session.settings() / "settings.json").exists(), 30, "the settings")
    print("settings ok")
    quit_key(session)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("check", choices=["clicked", "driven", "hasty", "lost", "upgraded", "fallen"])
    parser.add_argument("--archive", default=GAME / "dist/apex-windows.zip")
    parser.add_argument("--pictures", default=".")
    parser.add_argument("--limit", type=float, default=600)
    parser.add_argument("options", nargs="*")
    found = parser.parse_args()
    if found.check == "driven" and not found.options:
        found.options = DRIVEN
    if found.check == "hasty":
        found.options = ["--menu=race", "--size=480x270", *found.options]
    session = Windows(found.archive, found.options, found.check not in ["driven", "hasty"], found.check == "lost", {"upgraded": RECORDS, "fallen": FALLEN, "hasty": HASTY}.get(found.check))
    try:
        if found.check == "clicked":
            clicked(session, found.pictures, found.limit)
        elif found.check == "upgraded":
            upgraded(session, found.pictures, found.limit)
        elif found.check == "fallen":
            fallen(session, found.pictures, found.limit)
        elif found.check == "hasty":
            hasty(session, found.pictures, found.limit)
        elif found.check == "lost":
            lost(session, found.pictures)
        else:
            driven(session, found.pictures, found.limit)
    finally:
        session.close()


if __name__ == "__main__":
    sys.exit(main())
